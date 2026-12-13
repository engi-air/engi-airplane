//! Observe Codex through the shared App Server. Engi-owned conversations can be
//! restored; other clients' conversations are observed only while already loaded.
use super::{requests, runtime};
use crate::agents::{
    interaction::{Delivery, Interaction, Response},
    sessions::{Activity, Approval, Client, Session},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    os::unix::{
        fs::{FileTypeExt, MetadataExt},
        net::UnixStream,
    },
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket, client::client_with_config, protocol::WebSocketConfig};

const WAIT: Duration = Duration::from_secs(5);
// A restored page can include thirty image messages. Keep inbound frames bounded
// separately from outgoing commands, which still fit the original write budget.
const MAX_MESSAGE: usize = 256 * 1024 * 1024;
const MAX_WRITE_BYTES: usize = 8 * 1024 * 1024;
#[derive(Clone, PartialEq, Eq)]
struct Pending {
    token: String,
    request: Value,
}
#[derive(Clone, PartialEq, Eq)]
struct View {
    activity: Activity,
    pending: Vec<Pending>,
    progress: Option<String>,
    item: Option<String>,
    summary: String,
    activities: std::collections::VecDeque<crate::domain::session_activity::SessionActivity>,
    question_items: Vec<Value>,
}
struct Submit {
    session: String,
    approval: Approval,
    response: Response,
    result: mpsc::SyncSender<Delivery>,
    deadline: Instant,
}
struct SendMessage {
    images: Vec<String>,
    session: String,
    text: String,
    model: Option<String>,
    effort: Option<String>,
    result: mpsc::SyncSender<Result<(), String>>,
    deadline: Instant,
}
struct Interrupt {
    session: String,
    result: mpsc::SyncSender<Result<(), String>>,
    deadline: Instant,
}
enum Command {
    Interrupt(Interrupt),
    Answer(Submit),
    Message(SendMessage),
}
impl Command {
    fn reject(self) {
        match self {
            Self::Interrupt(c) => {
                let _ = c.result.send(Err("No live terminal connection.".into()));
            }
            Self::Answer(c) => {
                let _ = c.result.send(Delivery::NotSent);
            }
            Self::Message(c) => {
                let _ = c
                    .result
                    .send(Err("Message not sent: no live terminal connection.".into()));
            }
        }
    }
}
pub struct Runtime {
    wanted: tokio::sync::watch::Sender<HashSet<String>>,
    observed: tokio::sync::watch::Receiver<Arc<HashMap<String, View>>>,
    submit: mpsc::SyncSender<Command>,
    vscode: bool,
}
impl Default for Runtime {
    fn default() -> Self {
        Self::new(crate::app::core::codex_home().join("app-server-control/app-server-control.sock"))
    }
}
impl Runtime {
    fn new(path: PathBuf) -> Self {
        Self::with_updates(path, Arc::new(tokio::sync::Notify::new()))
    }
    pub(super) fn with_updates(path: PathBuf, updates: Arc<tokio::sync::Notify>) -> Self {
        Self::with_client(path, updates, false)
    }
    pub(super) fn with_vscode_updates(path: PathBuf, updates: Arc<tokio::sync::Notify>) -> Self {
        Self::with_client(path, updates, true)
    }
    fn with_client(path: PathBuf, updates: Arc<tokio::sync::Notify>, vscode: bool) -> Self {
        let (wanted, mut wanted_rx) = tokio::sync::watch::channel(HashSet::new());
        let (published, observed) = tokio::sync::watch::channel(Arc::new(HashMap::new()));
        let (submit, commands) = mpsc::sync_channel(16);
        thread::spawn(move || {
            while wanted_rx.has_changed().is_ok() {
                let has_managed = !vscode
                    && super::managed::ids()
                        .is_ok_and(|ids| wanted_rx.borrow().iter().any(|id| ids.contains(id)));
                if !wanted_rx.borrow().is_empty() && (path.exists() || has_managed) {
                    if has_managed && let Err(error) = super::managed::ensure_daemon() {
                        eprintln!("Could not restore Codex daemon: {error:#}");
                        thread::sleep(Duration::from_secs(2));
                        continue;
                    }
                    static GENERATION: std::sync::atomic::AtomicU64 =
                        std::sync::atomic::AtomicU64::new(1);
                    let generation = GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if let Err(error) = watch(
                        &path,
                        generation,
                        &mut wanted_rx,
                        &published,
                        &commands,
                        &updates,
                    ) {
                        eprintln!("Codex App Server observer disconnected: {error:#}");
                    }
                    if !published.borrow().is_empty() {
                        published.send_replace(Arc::new(HashMap::new()));
                        updates.notify_one();
                    }
                }
                // No server launch, preference changes or API calls on discovery failure.
                while let Ok(command) = commands.try_recv() {
                    command.reject();
                }
                thread::sleep(Duration::from_millis(500));
            }
        });
        Self {
            wanted,
            observed,
            submit,
            vscode,
        }
    }
    pub fn observe(&self, sessions: &mut [Session]) {
        let ids = sessions
            .iter()
            .filter(|s| {
                if self.vscode {
                    s.client == crate::agents::sessions::Client::VSCode
                } else {
                    matches!(
                        s.client,
                        crate::agents::sessions::Client::Terminal
                            | crate::agents::sessions::Client::Monitor
                    )
                }
            })
            .map(|s| s.id.clone())
            .collect();
        if *self.wanted.borrow() != ids {
            self.wanted.send_replace(ids);
        }
        let views = self.observed.borrow();
        for session in sessions {
            if !self.wanted.borrow().contains(&session.id) {
                continue;
            }
            if let Some(view) = views.get(&session.id) {
                session.connection = crate::domain::session::ConnectionState::live(true);
                session.activity = view.activity;
                for activity in
                    super::message_identity::align(session, view.activities.iter().cloned())
                {
                    session.upsert_activity(activity);
                }
                if !view.pending.is_empty() {
                    session.activity = Activity::Confirmation;
                }
                let pending: Vec<_> = view.pending.iter().map(|p| approval(p).id).collect();
                for a in &mut session.activities {
                    if let crate::domain::session_activity::SessionActivity::Request(r) = a
                        && r.status == crate::domain::session_activity::RequestStatus::Pending
                        && !pending.contains(&r.approval.id)
                    {
                        r.status = crate::domain::session_activity::RequestStatus::Resolved;
                    }
                }
                for pending in &view.pending {
                    use crate::domain::session_activity::*;
                    let time = now();
                    let id = format!(
                        "appserver-request:{}:{}:{}",
                        pending.request["params"]["turnId"],
                        pending.request["method"],
                        pending.request["id"]
                    );
                    let old = session.activities.iter().find(|a| a.id() == id);
                    let started = old.map_or(time, SessionActivity::started_at);
                    let updated = old.map_or(time, SessionActivity::updated_at);
                    session.upsert_activity(SessionActivity::Request(SessionRequest {
                        id,
                        started_at: started,
                        updated_at: updated,
                        approval: approval(pending),
                        interaction: requests::interaction(&pending.request),
                        status: RequestStatus::Pending,
                    }));
                }
            }
        }
    }
    pub fn handles(&self, session: &Session) -> bool {
        self.observed.borrow().contains_key(&session.id)
    }
    pub fn owns_pending(&self, session: &Session) -> bool {
        pending_for(&self.observed.borrow(), session).is_some()
    }
    pub fn interaction(&self, session: &Session) -> Interaction {
        let views = self.observed.borrow();
        pending_for(&views, session)
            .map(|p| requests::interaction(&p.request))
            .unwrap_or_default()
    }
    pub fn owns_approval(session: &Session) -> bool {
        session
            .approval()
            .as_ref()
            .is_some_and(|a| a.id.starts_with("appserver:"))
    }
    pub fn deliver(&self, session: &Session, response: &Response) -> Delivery {
        if pending_for(&self.observed.borrow(), session).is_none() {
            return Delivery::NotSent;
        }
        let (result, receiver) = mpsc::sync_channel(1);
        let command = Submit {
            session: session.id.clone(),
            approval: session.approval().cloned().unwrap(),
            response: response.clone(),
            result,
            deadline: Instant::now() + Duration::from_secs(10),
        };
        if self.submit.try_send(Command::Answer(command)).is_err() {
            return Delivery::NotSent;
        }
        // A missing result after admission is uncertain, never a reason to retry automatically.
        receiver
            .recv_timeout(Duration::from_secs(15))
            .unwrap_or(Delivery::Uncertain)
    }
    pub fn interrupt(&self, session: &Session) -> Result<()> {
        ensure!(
            self.observed
                .borrow()
                .get(&session.id)
                .is_some_and(|v| v.activity == Activity::Working && v.pending.is_empty()),
            "Terminal session is unavailable or not running."
        );
        let (result, receiver) = mpsc::sync_channel(1);
        self.submit
            .try_send(Command::Interrupt(Interrupt {
                session: session.id.clone(),
                result,
                deadline: Instant::now() + WAIT,
            }))
            .map_err(|_| anyhow::anyhow!("Terminal connection is busy."))?;
        receiver
            .recv_timeout(Duration::from_secs(15))
            .unwrap_or_else(|_| {
                Err("Could not confirm interruption. Check the agent before trying again.".into())
            })
            .map_err(anyhow::Error::msg)
    }
    pub fn send_message_with_images(
        &self,
        session: &Session,
        text: &str,
        images: &[String],
    ) -> Result<()> {
        crate::domain::message_input::validate(text, images)?;
        ensure!(
            self.observed
                .borrow()
                .get(&session.id)
                .is_some_and(|view| {
                    matches!(view.activity, Activity::Idle | Activity::Unknown)
                        && view.pending.is_empty()
                }),
            "Message not sent: terminal session is unavailable or busy."
        );
        let (result, receiver) = mpsc::sync_channel(1);
        let settings = if session.client == Client::Monitor { super::managed::turn_options(&session.id)? } else { None };
        self.submit
            .try_send(Command::Message(SendMessage {
                images: images.to_vec(),
                session: session.id.clone(),
                text: text.into(),
                model: settings.as_ref().map(|(model, _)| model.clone()),
                effort: settings.and_then(|(_, effort)| effort),
                result,
                deadline: Instant::now() + Duration::from_secs(10),
            }))
            .map_err(|_| anyhow::anyhow!("Message not sent: terminal connection is busy."))?;
        receiver.recv_timeout(Duration::from_secs(20))
            .unwrap_or_else(|_| Err("Could not confirm delivery. Check the agent before sending this message again.".into()))
            .map_err(anyhow::Error::msg)
    }
}
fn merge_question_history(saved: &mut Vec<Value>, live: &[Value], before: &[Value]) {
    for (index, item) in live.iter().enumerate() {
        let changed = !before.contains(item);
        if let Some(current) = saved.iter_mut().find(|saved| saved["id"] == item["id"]) {
            let missing_questions = current["questions"].is_null()
                && item["questions"]
                    .as_array()
                    .is_some_and(|questions| !questions.is_empty());
            if changed || missing_questions {
                *current = item.clone();
            }
            continue;
        }
        let next = live[index + 1..]
            .iter()
            .find_map(|next| saved.iter().position(|saved| saved["id"] == next["id"]));
        let previous = live[..index]
            .iter()
            .rev()
            .find_map(|previous| saved.iter().position(|saved| saved["id"] == previous["id"]));
        let has_reply = saved.iter().any(|item| {
            matches!(
                item["type"].as_str(),
                Some("userMessage" | "steeringUserMessage")
            )
        });
        // Without shared anchors, a newer user message is evidence that the old
        // question may be obsolete. Never append it after that message.
        if changed || next.is_some() || previous.is_some() || !has_reply {
            let position = next
                .or_else(|| previous.map(|index| index + 1))
                .unwrap_or(saved.len());
            saved.insert(position, item.clone());
        }
    }
}

fn approval(p: &Pending) -> Approval {
    Approval {
        id: p.token.clone(),
        body: runtime::body(&p.request),
        expires: u64::MAX,
        can_allow: requests::interaction(&p.request)
            .actions
            .iter()
            .any(|a| a.id == "allow"),
    }
}
fn pending_for<'a>(views: &'a HashMap<String, View>, session: &Session) -> Option<&'a Pending> {
    let expected = session.approval()?;
    views
        .get(&session.id)?
        .pending
        .iter()
        .find(|p| approval(p) == *expected)
}
struct Sent {
    session: String,
    result: mpsc::SyncSender<Delivery>,
    deadline: Instant,
}
struct Connection {
    ws: WebSocket<UnixStream>,
    views: HashMap<String, View>,
    sent: HashMap<String, Sent>,
    next: u64,
    generation: u64,
    next_ticket: u64,
    published: tokio::sync::watch::Sender<Arc<HashMap<String, View>>>,
    updates: Arc<tokio::sync::Notify>,
}

pub(super) fn rename(path: &Path, id: &str, name: &str) -> Result<()> {
    let (published, _) = tokio::sync::watch::channel(Arc::new(HashMap::new()));
    let mut connection =
        Connection::connect(path, 0, &published, &Arc::new(tokio::sync::Notify::new()))?;
    connection.rpc("thread/name/set", json!({"threadId": id, "name": name}))?;
    Ok(())
}

#[derive(Default)]
pub(super) struct LaunchOptions<'a> {
    pub name: Option<&'a str>,
    pub model: Option<&'a str>,
    pub reasoning: Option<&'a str>,
}

pub(super) fn models() -> Result<Value> {
    let path = crate::app::core::codex_home().join("app-server-control/app-server-control.sock");
    models_at(&path)
}

fn models_at(path: &Path) -> Result<Value> {
    let (published, _) = tokio::sync::watch::channel(Arc::new(HashMap::new()));
    let mut connection = Connection::connect(path, 0, &published, &Arc::new(tokio::sync::Notify::new()))?;
    let mut models = Vec::new();
    let mut cursor = Value::Null;
    for _ in 0..10 {
        let page = connection.rpc("model/list", json!({"cursor":cursor,"limit":100}))?;
        let data = page["data"].as_array().context("Codex returned an invalid model list")?;
        for model in data {
            let Some(id) = model["model"].as_str().or_else(|| model["id"].as_str()) else { continue };
            if model["hidden"] == true || models.iter().any(|entry: &Value| entry["id"] == id) { continue; }
            let reasoning = model["supportedReasoningEfforts"].as_array().into_iter().flatten().filter_map(|effort| {
                let id = effort["reasoningEffort"].as_str()?;
                Some(json!({"id":id,"description":effort["description"].as_str().unwrap_or("")}))
            }).collect::<Vec<_>>();
            models.push(json!({"id":id,"name":model["displayName"].as_str().unwrap_or(id),"default":model["isDefault"] == true,
                "reasoning":reasoning,"defaultReasoning":model["defaultReasoningEffort"].as_str()}));
        }
        let next = page["nextCursor"].clone();
        if next.is_null() || next == cursor { return Ok(json!({"models":models})); }
        cursor = next;
    }
    anyhow::bail!("Codex model list is too large")
}

pub(super) fn open_managed(
    options: LaunchOptions<'_>,
    cwd: &Path,
    resume: Option<&str>,
    message: Option<&str>,
    images: &[String],
    register: impl FnOnce(&Value) -> Result<()>,
) -> Result<Value> {
    let path = crate::app::core::codex_home().join("app-server-control/app-server-control.sock");
    open_managed_with_options_at(&path, options, cwd, resume, message, images, register)
}

#[cfg(test)]
fn open_managed_at(
    path: &Path,
    cwd: &Path,
    resume: Option<&str>,
    message: Option<&str>,
    images: &[String],
    register: impl FnOnce(&Value) -> Result<()>,
) -> Result<Value> {
    open_managed_with_options_at(path, LaunchOptions::default(), cwd, resume, message, images, register)
}

fn open_managed_with_options_at(
    path: &Path,
    options: LaunchOptions<'_>,
    cwd: &Path,
    resume: Option<&str>,
    message: Option<&str>,
    images: &[String],
    register: impl FnOnce(&Value) -> Result<()>,
) -> Result<Value> {
    let (published, _) = tokio::sync::watch::channel(Arc::new(HashMap::new()));
    let mut connection =
        Connection::connect(path, 0, &published, &Arc::new(tokio::sync::Notify::new()))?;
    let mut start = json!({"cwd":cwd,"ephemeral":false});
    if let Some(model) = options.model { start["model"] = json!(model); }
    if let Some(reasoning) = options.reasoning { start["config"] = json!({"model_reasoning_effort":reasoning}); }
    let mut result = match resume {
        Some(id) => connection.rpc(
            "thread/resume",
            json!({"threadId": id, "excludeTurns": true}),
        ),
        None => connection.rpc("thread/start", start),
    }?;
    ensure!(
        resume.is_none_or(|id| result["thread"]["id"] == id),
        "Codex resumed a different conversation"
    );
    if message.is_some() {
        ensure!(
            accepts_new_turn(&result["thread"]["status"]),
            "This conversation is already busy. Wait for it to finish before sending."
        );
    }
    register(&result)?;
    if let Some(name) = options.name {
        let id = result["thread"]["id"].as_str().context("Missing Codex conversation ID")?;
        connection.rpc("thread/name/set", json!({"threadId":id,"name":name}))?;
        result["thread"]["name"] = json!(name);
    }
    if let Some(text) = message {
        let id = result["thread"]["id"]
            .as_str()
            .context("Missing Codex conversation ID")?;
        let mut turn = json!({"threadId": id,
                "clientUserMessageId": runtime::client_message_id()?,
                "input": crate::domain::message_input::parts(text, images),
            });
        if resume.is_some() {
            if let Some(model) = options.model { turn["model"] = json!(model); }
            if let Some(effort) = options.reasoning { turn["effort"] = json!(effort); }
        }
        connection.rpc("turn/start", turn)?;
    }
    Ok(result)
}

fn accepts_new_turn(status: &Value) -> bool {
    runtime::activity(status) == Some(Activity::Idle) || status["type"] == "systemError"
}

impl Connection {
    fn join(&mut self, id: &str, managed: bool) -> Result<()> {
        self.views.insert(
            id.to_owned(),
            View {
                activity: Activity::Unknown,
                pending: vec![],
                progress: None,
                item: None,
                summary: String::new(),
                activities: Default::default(),
                question_items: vec![],
            },
        );
        let result = self.rpc(
            "thread/resume",
            json!({"threadId": id, "excludeTurns": true}),
        )?;
        if let Some(view) = self.views.get_mut(id) {
            view.activity =
                runtime::activity(&result["thread"]["status"]).unwrap_or(Activity::Unknown);
        }
        // Questions can predate this connection, including completed idle turns.
        if let Err(error) = self.restore_messages(id, managed) {
            eprintln!("Could not restore Codex conversation questions: {error:#}");
        }
        Ok(())
    }
    fn restore_messages(&mut self, id: &str, messages: bool) -> Result<()> {
        let before = self
            .views
            .get(id)
            .map(|view| view.question_items.clone())
            .unwrap_or_default();
        let page = self.rpc(
            "thread/items/list",
            json!({
                "threadId": id, "limit": 30, "sortDirection": "desc",
                "deferOutput": {},
            }),
        )?;
        if let Some(items) = page["data"].as_array() {
            for entry in items.iter().rev() {
                let item = &entry["item"];
                let method = if item["status"] == "inProgress" {
                    "item/started"
                } else {
                    "item/completed"
                };
                if messages {
                    self.event(json!({"method": method, "params": {
                        "threadId": id, "turnId": entry["turnId"], "item": item,
                        "startedAtMs": entry["startedAtMs"],
                    }}));
                }
            }
        }
        let mut page = page;
        let mut questions = Vec::new();
        let mut cursors = HashSet::new();
        loop {
            let mut boundary = false;
            for entry in page["data"].as_array().into_iter().flatten() {
                let item = &entry["item"];
                if matches!(
                    item["type"].as_str(),
                    Some("agentMessage" | "userMessage" | "steeringUserMessage")
                ) {
                    questions.push(super::async_questions::question_item(item));
                }
                if super::async_questions::resets_questions(item) {
                    boundary = true;
                    break;
                }
            }
            let cursor = page["nextCursor"].clone();
            if boundary || cursor.is_null() {
                break;
            }
            ensure!(
                cursors.len() < 32 && cursors.insert(cursor.to_string()),
                "Question history is too large or has an invalid cursor"
            );
            page = self.rpc("thread/items/list", json!({
                "threadId": id, "limit": 30, "sortDirection": "desc", "cursor": cursor, "deferOutput": {},
            }))?;
        }
        questions.reverse();
        if let Some(view) = self.views.get_mut(id) {
            // The history API can lag behind streamed question events. Keep
            // those questions even when they arrived before this read, while
            // preserving the position of newer external replies after them.
            merge_question_history(&mut questions, &view.question_items, &before);
            view.question_items = questions;
        }
        self.sync_async_questions(id);
        Ok(())
    }
    fn sync_async_questions(&mut self, id: &str) {
        let Some(view) = self.views.get_mut(id) else {
            return;
        };
        let request = super::async_questions::pending(&json!({"id": id, "turns": [{
            "turnId": "app-server-questions", "items": view.question_items,
        }]}));
        let previous = view
            .pending
            .iter()
            .find(|p| p.request["method"] == super::async_questions::METHOD)
            .cloned();
        view.pending
            .retain(|p| p.request["method"] != super::async_questions::METHOD);
        if let Some(request) = request {
            let pending = previous
                .filter(|p| p.request == request)
                .unwrap_or_else(|| {
                    self.next_ticket += 1;
                    Pending {
                        token: format!(
                            "appserver:{}:{}:{}",
                            std::process::id(),
                            self.generation,
                            self.next_ticket
                        ),
                        request,
                    }
                });
            view.pending.push(pending);
        }
    }
    fn loaded_threads(&mut self) -> Result<HashSet<String>> {
        let mut loaded = HashSet::new();
        let mut cursor = Value::Null;
        let mut cursors = HashSet::new();
        loop {
            let page = self.rpc("thread/loaded/list", json!({"cursor":cursor,"limit":100}))?;
            loaded.extend(
                page["data"]
                    .as_array()
                    .context("Missing loaded threads")?
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned),
            );
            cursor = page["nextCursor"].clone();
            if cursor.is_null() {
                return Ok(loaded);
            }
            ensure!(
                loaded.len() < 10000 && cursors.len() < 100 && cursors.insert(cursor.to_string()),
                "Invalid loaded-thread pagination"
            );
        }
    }
    fn interrupt(&mut self, command: Interrupt) {
        let result = (|| -> Result<()> {
            ensure!(
                command.deadline > Instant::now()
                    && self
                        .views
                        .get(&command.session)
                        .is_some_and(|v| v.activity == Activity::Working && v.pending.is_empty()),
                "Terminal session changed before stopping."
            );
            ensure!(
                self.loaded_threads()?.contains(&command.session),
                "Terminal session is no longer loaded."
            );
            let fresh = self.rpc(
                "thread/read",
                json!({"threadId":command.session,"includeTurns":false}),
            )?;
            let thread = &fresh["thread"];
            ensure!(
                thread["id"] == command.session
                    && runtime::activity(&thread["status"]) == Some(Activity::Working),
                "Terminal session is no longer running."
            );
            let turns = self.rpc("thread/turns/list", json!({"threadId":command.session,"limit":1,"itemsView":"notLoaded","sortDirection":"desc"}))?;
            let turn = turns["data"]
                .as_array()
                .and_then(|turns| turns.first())
                .filter(|turn| turn["status"] == "inProgress")
                .and_then(|turn| turn["id"].as_str())
                .context("No active terminal turn to interrupt.")?;
            ensure!(
                command.deadline > Instant::now()
                    && self
                        .views
                        .get(&command.session)
                        .is_some_and(|v| v.activity == Activity::Working && v.pending.is_empty()),
                "Terminal session changed before stopping."
            );
            self.rpc(
                "turn/interrupt",
                json!({"threadId":command.session,"turnId":turn}),
            )?;
            Ok(())
        })();
        let _ = command.result.send(result.map_err(|e| e.to_string()));
    }
    fn send_message(&mut self, command: SendMessage) {
        let mut attempted = false;
        let result = (|| -> Result<()> {
            ensure!(
                command.deadline > Instant::now(),
                "Message expired before sending."
            );
            ensure!(
                self.views
                    .get(&command.session)
                    .is_some_and(|v| matches!(v.activity, Activity::Idle | Activity::Unknown) && v.pending.is_empty()),
                "Terminal session is unavailable or busy."
            );
            ensure!(
                self.loaded_threads()?.contains(&command.session),
                "Terminal session is no longer loaded."
            );
            let fresh = self.rpc(
                "thread/read",
                json!({"threadId":command.session,"includeTurns":false}),
            )?;
            ensure!(
                fresh["thread"]["id"] == command.session
                    && accepts_new_turn(&fresh["thread"]["status"]),
                "Terminal session is no longer idle."
            );
            ensure!(
                command.deadline > Instant::now()
                    && self
                        .views
                        .get(&command.session)
                        .is_some_and(|v| matches!(v.activity, Activity::Idle | Activity::Unknown) && v.pending.is_empty()),
                "Terminal session changed before sending."
            );
            self.next += 1;
            let id = format!("monitor-message-{}", self.next);
            let client_id = runtime::client_message_id()?;
            attempted = true;
            let mut params = json!({
                "threadId":command.session,"clientUserMessageId":client_id,
                "input":crate::domain::message_input::parts(&command.text, &command.images)
            });
            if let Some(model) = &command.model { params["model"] = json!(model); }
            if let Some(effort) = &command.effort { params["effort"] = json!(effort); }
            self.send(json!({"id":id,"method":"turn/start","params":params}))?;
            let deadline = Instant::now() + WAIT;
            while Instant::now() < deadline {
                if let Some(message) = self.read()? {
                    if message["id"] == id && message.get("method").is_none() {
                        if let Some(error) = message.get("error") {
                            attempted = false;
                            anyhow::bail!("Codex rejected the message: {error}");
                        }
                        ensure!(
                            message["result"]["turn"]["id"].is_string(),
                            "Missing turn acknowledgement"
                        );
                        return Ok(());
                    }
                    self.event(message);
                }
            }
            anyhow::bail!("Turn acknowledgement timed out")
        })();
        let result = result.map_err(|error| {
            if attempted {
                "Could not confirm delivery. Check the agent before sending this message again."
                    .into()
            } else {
                format!("Message not sent: {error}")
            }
        });
        let _ = command.result.send(result);
    }
    fn connect(
        path: &Path,
        generation: u64,
        published: &tokio::sync::watch::Sender<Arc<HashMap<String, View>>>,
        updates: &Arc<tokio::sync::Notify>,
    ) -> Result<Self> {
        // Codex exposes its control socket through a same-user symlink to a
        // short path in /tmp (Unix socket paths have a small length limit).
        let entry = fs::symlink_metadata(path)?;
        let uid = unsafe { libc::geteuid() };
        ensure!(entry.uid() == uid, "Untrusted App Server socket entry");
        let resolved = fs::canonicalize(path)?;
        let meta = fs::symlink_metadata(&resolved)?;
        ensure!(
            meta.file_type().is_socket() && meta.uid() == uid && meta.mode() & 0o022 == 0,
            "Untrusted App Server socket"
        );
        let socket = UnixStream::connect(&resolved)?;
        socket.set_read_timeout(Some(WAIT))?;
        socket.set_write_timeout(Some(Duration::from_secs(1)))?;
        let config = WebSocketConfig::default()
            .read_buffer_size(64 * 1024)
            .write_buffer_size(0)
            .max_write_buffer_size(MAX_WRITE_BYTES + 1024)
            .max_message_size(Some(MAX_MESSAGE))
            .max_frame_size(Some(MAX_MESSAGE));
        let (ws, _) = client_with_config("ws://localhost/", socket, Some(config))?;
        let mut c = Self {
            ws,
            views: HashMap::new(),
            sent: HashMap::new(),
            next: 0,
            generation,
            next_ticket: 0,
            published: published.clone(),
            updates: updates.clone(),
        };
        c.ws.get_mut()
            .set_read_timeout(Some(Duration::from_millis(100)))?;
        c.rpc("initialize", json!({"clientInfo":{"name":"engi_airplane","version":env!("CARGO_PKG_VERSION")},"capabilities":{"experimentalApi":true,"requestAttestation":false,"requiredHumanApproval":true,"optOutNotificationMethods":["item/agentMessage/delta","item/reasoning/textDelta"]}}))?;
        c.send(json!({"method":"initialized","params":{}}))?;
        Ok(c)
    }
    fn send(&mut self, value: Value) -> Result<()> {
        self.ws.send(Message::Text(value.to_string().into()))?;
        Ok(())
    }
    fn publish(&self) {
        let changed = **self.published.borrow() != self.views;
        if changed {
            self.published.send_replace(Arc::new(self.views.clone()));
            self.updates.notify_one();
        }
    }
    fn read(&mut self) -> Result<Option<Value>> {
        match self.ws.read() {
            Ok(Message::Text(text)) => Ok(Some(serde_json::from_str(&text)?)),
            Ok(Message::Close(_)) => anyhow::bail!("App Server closed the connection"),
            Ok(_) => {
                self.ws.flush()?;
                Ok(None)
            }
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error.into()),
        }
    }
    fn rpc(&mut self, method: &str, params: Value) -> Result<Value> {
        self.next += 1;
        let id = format!("monitor-{}", self.next);
        self.send(json!({"id":id,"method":method,"params":params}))?;
        let deadline = Instant::now() + WAIT;
        while Instant::now() < deadline {
            if let Some(message) = self.read()? {
                if message["id"] == id && message.get("method").is_none() {
                    ensure!(
                        message.get("error").is_none(),
                        "App Server {method}: {}",
                        message["error"]
                    );
                    return Ok(message["result"].clone());
                }
                self.event(message);
            }
        }
        anyhow::bail!("App Server {method} timed out")
    }
    fn event(&mut self, message: Value) {
        super::tooling::observe_event(&message);
        let params = &message["params"];
        let Some(id) = params["threadId"].as_str() else {
            return;
        };
        let id = id.to_owned();
        let Some(view) = self.views.get_mut(&id) else {
            return;
        };
        use crate::domain::session_activity::*;
        let method = message["method"].as_str();
        if matches!(method, Some("item/started" | "item/completed")) {
            let item = &params["item"];
            if matches!(
                item["type"].as_str(),
                Some("agentMessage" | "userMessage" | "steeringUserMessage")
            ) && item["id"].is_string()
            {
                let projected = super::async_questions::question_item(item);
                if let Some(previous) = view
                    .question_items
                    .iter_mut()
                    .find(|old| old["id"] == item["id"])
                {
                    *previous = projected;
                } else {
                    view.question_items.push(projected);
                    if view.question_items.len() > 256 {
                        view.question_items.remove(0);
                    }
                }
            }
            if let Some(item_id) = item["id"].as_str() {
                let event_id = format!("appserver-item:{}:{item_id}", params["turnId"]);
                let time = params["startedAtMs"]
                    .as_i64()
                    .map(millis)
                    .unwrap_or_else(now);
                if method == Some("item/started") {
                    for a in &mut view.activities {
                        if let SessionActivity::Action(a) = a {
                            a.current = false;
                        }
                    }
                }
                let generated = super::images::generated_images(item);
                if !generated.is_empty() {
                    upsert(
                        &mut view.activities,
                        SessionActivity::Message(SessionMessage {
                            id: super::message_activity_id(item_id),
                            started_at: time,
                            updated_at: time,
                            role: MessageRole::Agent,
                            text: "[Image]".into(),
                            images: generated,
                            question_replies: vec![],
                        }),
                    );
                } else if let Some(text) = super::progress::caption(item) {
                    let kind = match item["type"].as_str() {
                        Some("commandExecution") => ActionKind::Command,
                        Some("reasoning") => ActionKind::Reasoning,
                        _ => ActionKind::Tool,
                    };
                    upsert(
                        &mut view.activities,
                        SessionActivity::Action(SessionAction {
                            id: event_id,
                            started_at: time,
                            updated_at: time,
                            kind,
                            current: method == Some("item/started")
                                || view.item.as_deref() == Some(item_id),
                            text,
                            status: if method == Some("item/completed") {
                                if item["status"] == "failed" {
                                    ActionStatus::Failed
                                } else {
                                    ActionStatus::Completed
                                }
                            } else {
                                ActionStatus::Running
                            },
                        }),
                    );
                } else if item["type"] == "agentMessage"
                    && let Some(text) = item["text"].as_str().filter(|s| !s.is_empty())
                {
                    upsert(
                        &mut view.activities,
                        SessionActivity::Message(SessionMessage {
                            question_replies: vec![],
                            id: super::message_activity_id(item_id),
                            started_at: time,
                            updated_at: time,
                            role: MessageRole::Agent,
                            text: text.to_owned(),
                            images: vec![],
                        }),
                    );
                } else if item["type"] == "userMessage"
                    && let Some(content) = item["content"].as_array()
                {
                    let text = content
                        .iter()
                        .filter_map(|part| part["text"].as_str())
                        .collect::<Vec<_>>()
                        .join("\n");
                    let displayed = super::user_text::display(&text);
                    let images = super::images::input_images(&item["content"]);
                    if !displayed.trim().is_empty() || !images.is_empty() {
                        upsert(
                            &mut view.activities,
                            SessionActivity::Message(SessionMessage {
                                question_replies: super::user_text::question_replies(&text),
                                id: super::message_activity_id(item_id),
                                started_at: time,
                                updated_at: time,
                                role: MessageRole::User,
                                text: displayed,
                                images,
                            }),
                        );
                    }
                }
            }
        }
        match message["method"].as_str() {
            Some("thread/status/changed") => {
                if let Some(activity) = runtime::activity(&params["status"]) {
                    view.activity = activity;
                    if matches!(activity, Activity::Idle | Activity::Unknown) {
                        view.progress = None;
                        view.item = None;
                        view.summary.clear();
                    }
                }
            }
            Some("item/started") => {
                let item = &params["item"];
                view.item = item["id"].as_str().map(str::to_owned);
                view.summary.clear();
                if matches!(item["type"].as_str(), Some("agentMessage" | "userMessage")) {
                    view.progress = None;
                } else if !(super::progress::empty_summary(item) && view.progress.is_some())
                    && let Some(caption) = super::progress::caption(item)
                {
                    view.progress = Some(caption);
                }
            }
            Some("item/completed") if params["item"]["id"].as_str() == view.item.as_deref() => {
                // Retain the last caption after completion, as Codex does.
                // A newer item/message or terminal thread state supersedes it.
                if params["item"]["type"] == "reasoning"
                    && !super::progress::empty_summary(&params["item"])
                {
                    view.progress = super::progress::caption(&params["item"]);
                }
            }
            Some("item/reasoning/summaryTextDelta")
                if params["itemId"].as_str().is_some()
                    && params["itemId"].as_str() == view.item.as_deref() =>
            {
                if let Some(delta) = params["delta"].as_str() {
                    view.summary.extend(
                        delta
                            .chars()
                            .take(512usize.saturating_sub(view.summary.chars().count())),
                    );
                    if !view.summary.trim().is_empty() {
                        view.progress = Some(super::progress::bounded(&format!(
                            "Thinking: {}",
                            view.summary
                        )));
                        if let Some(SessionActivity::Action(action))=view.activities.iter_mut().rev().find(|a|matches!(a,SessionActivity::Action(v) if v.kind==ActionKind::Reasoning)) {action.text=view.progress.clone().unwrap();action.updated_at=now();}
                    }
                }
            }
            Some("turn/started" | "turn/completed") => {
                for a in &mut view.activities {
                    if let SessionActivity::Action(a) = a {
                        a.current = false;
                    }
                }
                view.progress = None;
                view.item = None;
                view.summary.clear();
            }
            Some("thread/closed" | "thread/archived") => {
                self.views.remove(&id);
            }
            Some("serverRequest/resolved") => {
                let key = params["requestId"].to_string();
                view.pending
                    .retain(|p| p.request["id"] != params["requestId"]);
                if self.sent.get(&key).is_some_and(|sent| sent.session == id)
                    && let Some(sent) = self.sent.remove(&key)
                {
                    let _ = sent.result.send(Delivery::Confirmed);
                }
            }
            Some(method)
                if supported(method)
                    && (message["id"].is_string() || message["id"].is_number())
                    && !view.pending.iter().any(|p| p.request == message)
                    && view.pending.len() < 128 =>
            {
                view.pending.retain(|p| p.request["id"] != message["id"]);
                self.next_ticket += 1;
                view.pending.push(Pending {
                    token: format!(
                        "appserver:{}:{}:{}",
                        std::process::id(),
                        self.generation,
                        self.next_ticket
                    ),
                    request: message,
                });
            }
            _ => {}
        }
        self.sync_async_questions(&id);
        self.publish();
    }
    fn submit_async(&mut self, command: Submit) {
        let mut attempted = false;
        let result = (|| -> Result<bool> {
            // Re-read persisted questions before accepting a response from an old UI.
            self.restore_messages(&command.session, false)?;
            let Some(pending) = self
                .views
                .get(&command.session)
                .and_then(|v| v.pending.iter().find(|p| approval(p) == command.approval))
            else {
                return Ok(false);
            };
            let Some(text) =
                super::async_questions::reply_text(&pending.request, &command.response)
            else {
                return Ok(false);
            };
            let state = self.rpc(
                "thread/read",
                json!({"threadId": command.session, "includeTurns": false}),
            )?;
            let input = json!([{"type": "text", "text": text, "text_elements": []}]);
            let client_id = runtime::client_message_id()?;
            let (method, params) = match state["thread"]["status"]["type"].as_str() {
                Some("idle") => (
                    "turn/start",
                    json!({"threadId": command.session,
                    "clientUserMessageId": client_id, "input": input}),
                ),
                Some("active") => {
                    let turns = self.rpc(
                        "thread/turns/list",
                        json!({"threadId": command.session,
                        "limit": 1, "itemsView": "notLoaded", "sortDirection": "desc"}),
                    )?;
                    let Some(turn) = turns["data"].as_array().and_then(|turns| turns.first())
                    else {
                        return Ok(false);
                    };
                    if turn["status"] != "inProgress" || !turn["id"].is_string() {
                        return Ok(false);
                    }
                    (
                        "turn/steer",
                        json!({"threadId": command.session, "expectedTurnId": turn["id"],
                        "clientUserMessageId": client_id, "input": input}),
                    )
                }
                _ => return Ok(false),
            };
            if command.deadline <= Instant::now()
                || !self
                    .views
                    .get(&command.session)
                    .is_some_and(|v| v.pending.iter().any(|p| approval(p) == command.approval))
            {
                return Ok(false);
            }
            attempted = true;
            self.rpc(method, params)?;
            // Resolve the admitted questions without inventing a transcript item;
            // the daemon will publish the real user-message identity separately.
            if let Some(view) = self.views.get_mut(&command.session) {
                view.question_items
                    .push(super::async_questions::question_item(
                        &json!({"type": "userMessage", "id": client_id,
                    "content": [{"type": "text", "text": text}]}),
                    ));
            }
            self.sync_async_questions(&command.session);
            Ok(true)
        })();
        let delivery = match result {
            Ok(true) => Delivery::Confirmed,
            _ if attempted => Delivery::Uncertain,
            _ => Delivery::NotSent,
        };
        let _ = command.result.send(delivery);
        self.publish();
    }
    fn submit(&mut self, command: Submit) -> Result<()> {
        if command.deadline <= Instant::now() {
            let _ = command.result.send(Delivery::NotSent);
            return Ok(());
        }
        let pending = self
            .views
            .get(&command.session)
            .and_then(|v| v.pending.iter().find(|p| approval(p) == command.approval));
        if pending.is_some_and(|p| p.request["method"] == super::async_questions::METHOD) {
            self.submit_async(command);
            return Ok(());
        }
        let wire = pending.and_then(|p| {
            let result = requests::app_server_response(&p.request, &command.response)?;
            Some((p.request["id"].clone(), result))
        });
        let Some((id, result)) = wire else {
            let _ = command.result.send(Delivery::NotSent);
            return Ok(());
        };
        let key = id.to_string();
        if self.sent.contains_key(&key) {
            let _ = command.result.send(Delivery::Uncertain);
            return Ok(());
        }
        // Preserve the original JSON request ID and answer on the observing connection.
        self.sent.insert(
            key,
            Sent {
                session: command.session,
                result: command.result,
                deadline: Instant::now() + WAIT,
            },
        );
        self.send(json!({"id":id,"result":result}))
    }
    fn expire(&mut self) {
        self.sent.retain(|_, s| {
            if s.deadline <= Instant::now() {
                let _ = s.result.send(Delivery::Uncertain);
                false
            } else {
                true
            }
        });
    }
}
impl Drop for Connection {
    fn drop(&mut self) {
        for (_, s) in self.sent.drain() {
            let _ = s.result.send(Delivery::Uncertain);
        }
    }
}
fn supported(method: &str) -> bool {
    matches!(
        method,
        "item/commandExecution/requestApproval"
            | "item/fileChange/requestApproval"
            | "item/permissions/requestApproval"
            | "item/tool/requestUserInput"
            | "mcpServer/elicitation/request"
    )
}
fn watch(
    path: &Path,
    generation: u64,
    wanted: &mut tokio::sync::watch::Receiver<HashSet<String>>,
    published: &tokio::sync::watch::Sender<Arc<HashMap<String, View>>>,
    commands: &mpsc::Receiver<Command>,
    updates: &Arc<tokio::sync::Notify>,
) -> Result<()> {
    let mut c = Connection::connect(path, generation, published, updates)?;
    let mut checked = Instant::now() - WAIT;
    loop {
        if wanted.has_changed().is_err() || wanted.borrow().is_empty() {
            return Ok(());
        }
        if wanted.has_changed()? || checked.elapsed() >= WAIT {
            let requested = wanted.borrow_and_update().clone();
            let loaded = c.loaded_threads()?;
            let managed = super::managed::ids()?;
            let active: HashSet<_> = requested
                .iter()
                .filter(|id| loaded.contains(*id) || managed.contains(*id))
                .cloned()
                .collect();
            for id in c
                .views
                .keys()
                .filter(|id| !active.contains(*id))
                .cloned()
                .collect::<Vec<_>>()
            {
                c.views.remove(&id);
                c.rpc("thread/unsubscribe", json!({"threadId":id}))?;
            }
            for id in active {
                if !c.views.contains_key(&id) {
                    // Restore only conversations explicitly opened in Engi. Other applications'
                    // threads must already be loaded. Never override saved permissions.
                    if let Err(error) = c.join(&id, managed.contains(&id)) {
                        c.views.remove(&id);
                        if !managed.contains(&id) {
                            return Err(error);
                        }
                        eprintln!("Could not restore Engi conversation {id}: {error:#}");
                    }
                }
            }
            checked = Instant::now();
            c.publish();
        }
        // Process an incoming resolution before admitting a queued human response.
        let mut drained = false;
        for _ in 0..512 {
            if let Some(message) = c.read()? {
                c.event(message);
            } else {
                drained = true;
                break;
            }
        }
        ensure!(drained, "App Server observer fell behind");
        while let Ok(command) = commands.try_recv() {
            match command {
                Command::Interrupt(command) => {
                    if wanted.borrow().contains(&command.session) {
                        c.interrupt(command);
                    } else {
                        Command::Interrupt(command).reject();
                    }
                }
                Command::Answer(command) => c.submit(command)?,
                Command::Message(command) => {
                    if wanted.borrow().contains(&command.session) {
                        c.send_message(command);
                    } else {
                        Command::Message(command).reject();
                    }
                }
            }
        }
        c.expire();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    #[test]
    fn resumed_agent_uses_edited_settings_for_its_next_message() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("resume.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut ws = tungstenite::accept(socket).unwrap();
            let init = read(&mut ws); write(&mut ws, json!({"id":init["id"],"result":{}}));
            assert_eq!(read(&mut ws)["method"], "initialized");
            let resume = read(&mut ws);
            assert_eq!(resume["method"], "thread/resume");
            write(&mut ws, json!({"id":resume["id"],"result":{"thread":{"id":"saved","status":{"type":"idle"}}}}));
            let turn = read(&mut ws);
            assert_eq!(turn["method"], "turn/start");
            assert_eq!(turn["params"]["model"], "selected-model");
            assert_eq!(turn["params"]["effort"], "high");
            write(&mut ws, json!({"id":turn["id"],"result":{"turn":{"id":"turn"}}}));
        });
        let options = LaunchOptions {name:None, model:Some("selected-model"), reasoning:Some("high")};
        open_managed_with_options_at(&path, options, directory.path(), Some("saved"), Some("Hello"), &[], |_| Ok(())).unwrap();
        server.join().unwrap();
    }
    #[test]
    fn inactive_message_resumes_the_exact_saved_thread_or_starts_a_new_one() {
        for (resume, busy) in [(false, false), (true, false), (true, true)] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("open.sock");
            let cwd = directory.path().canonicalize().unwrap();
            let expected_cwd = cwd.clone();
            let listener = UnixListener::bind(&path).unwrap();
            let server = thread::spawn(move || {
                let (socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut ws = tungstenite::accept(socket).unwrap();
                let init = read(&mut ws);
                write(&mut ws, json!({"id":init["id"],"result":{}}));
                assert_eq!(read(&mut ws)["method"], "initialized");
                let open = read(&mut ws);
                if resume {
                    assert_eq!(open["method"], "thread/resume");
                    assert_eq!(
                        open["params"],
                        json!({"threadId":"saved-thread","excludeTurns":true})
                    );
                } else {
                    assert_eq!(open["method"], "thread/start");
                    assert_eq!(
                        open["params"],
                        json!({"cwd":expected_cwd,"ephemeral":false})
                    );
                }
                write(
                    &mut ws,
                    json!({"id":open["id"],"result":{"thread":{"id":if resume {"saved-thread"}else{"new-thread"},"cwd":expected_cwd,"status":{"type":if busy {"active"}else{"idle"}}}}}),
                );
                if !busy {
                    let turn = read(&mut ws);
                    assert_eq!(turn["method"], "turn/start");
                    assert_eq!(
                        turn["params"]["threadId"],
                        if resume { "saved-thread" } else { "new-thread" }
                    );
                    assert_eq!(turn["params"]["input"][0]["text"], "Continue the task");
                    assert_eq!(
                        turn["params"].as_object().unwrap().len(),
                        3,
                        "Saved permissions must not be overridden"
                    );
                    write(
                        &mut ws,
                        json!({"id":turn["id"],"result":{"turn":{"id":"turn","status":"inProgress"}}}),
                    );
                }
                assert!(
                    ws.read().is_err(),
                    "Do not send a duplicate turn or write into a busy conversation"
                );
            });
            let mut registered = false;
            let result = open_managed_at(
                &path,
                &cwd,
                resume.then_some("saved-thread"),
                Some("Continue the task"),
                &[],
                |_| {
                    registered = true;
                    Ok(())
                },
            );
            server.join().unwrap();
            assert_eq!(result.is_ok(), !busy);
            assert_eq!(registered, !busy);
        }
    }

    #[test]
    fn new_agent_passes_the_selected_model_and_sets_its_name_without_starting_a_turn() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("agent.sock");
        let cwd = directory.path().canonicalize().unwrap();
        let expected = cwd.clone();
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut ws = tungstenite::accept(socket).unwrap();
            let init = read(&mut ws);
            write(&mut ws, json!({"id":init["id"],"result":{}}));
            assert_eq!(read(&mut ws)["method"], "initialized");
            let create = read(&mut ws);
            assert_eq!(create["method"], "thread/start");
            assert_eq!(create["params"], json!({"cwd":expected,"ephemeral":false,"model":"test-model","config":{"model_reasoning_effort":"high"}}));
            write(&mut ws, json!({"id":create["id"],"result":{"model":"test-model","thread":{"id":"fresh","cwd":expected}}}));
            let name = read(&mut ws);
            assert_eq!(name["method"], "thread/name/set");
            assert_eq!(name["params"], json!({"threadId":"fresh","name":"Reviewer"}));
            write(&mut ws, json!({"id":name["id"],"result":{}}));
            assert!(ws.read().is_err(), "Creating an agent must not submit a prompt");
        });
        let mut registered = false;
        let result = open_managed_with_options_at(&path, LaunchOptions {name:Some("Reviewer"),model:Some("test-model"),reasoning:Some("high")},
            &cwd, None, None, &[], |_| { registered = true; Ok(()) }).unwrap();
        assert!(registered);
        assert_eq!(result["thread"]["name"], "Reviewer");
        assert_eq!(result["model"], "test-model");
        server.join().unwrap();
    }

    #[test]
    #[ignore = "reads the running local daemon model catalog without creating a conversation"]
    fn inspect_local_agent_models() {
        let result = super::models().unwrap();
        let models = result["models"].as_array().unwrap();
        assert!(!models.is_empty());
        assert!(models.iter().any(|model| model["reasoning"].as_array().is_some_and(|efforts| !efforts.is_empty())));
        println!("Local Codex returned {} selectable models with reasoning options", models.len());
    }

    #[test]
    fn model_catalog_pages_use_model_slugs_and_filter_hidden_or_duplicate_models() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("models.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut ws = tungstenite::accept(socket).unwrap();
            let init = read(&mut ws);
            write(&mut ws, json!({"id":init["id"],"result":{}}));
            assert_eq!(read(&mut ws)["method"], "initialized");
            let first = read(&mut ws);
            assert_eq!(first["method"], "model/list");
            write(&mut ws, json!({"id":first["id"],"result":{"data":[
                {"id":"internal-id","model":"model-one","displayName":"Model One","isDefault":true,
                 "defaultReasoningEffort":"medium","supportedReasoningEfforts":[{"reasoningEffort":"medium","description":"Balanced"},{"reasoningEffort":"high","description":"Thorough"}]},
                {"model":"hidden","hidden":true}],"nextCursor":"page-two"}}));
            let second = read(&mut ws);
            assert_eq!(second["method"], "model/list");
            assert_eq!(second["params"]["cursor"], "page-two");
            write(&mut ws, json!({"id":second["id"],"result":{"data":[
                {"model":"model-one"},{"model":"model-two","displayName":"Model Two"}],"nextCursor":null}}));
        });
        let result = models_at(&path).unwrap();
        assert_eq!(result["models"], json!([
            {"id":"model-one","name":"Model One","default":true,"defaultReasoning":"medium","reasoning":[{"id":"medium","description":"Balanced"},{"id":"high","description":"Thorough"}]},
            {"id":"model-two","name":"Model Two","default":false,"defaultReasoning":null,"reasoning":[]}]));
        server.join().unwrap();
    }

    #[test]
    fn new_folder_conversation_does_not_resume_or_start_a_model_turn() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("new.sock");
        let cwd = directory.path().canonicalize().unwrap();
        let expected = cwd.clone();
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut ws = tungstenite::accept(socket).unwrap();
            let init = read(&mut ws);
            write(&mut ws,json!({"id":init["id"],"result":{}}));
            assert_eq!(read(&mut ws)["method"],"initialized");
            let create = read(&mut ws);
            assert_eq!(create["method"],"thread/start");
            assert_eq!(create["params"],json!({"cwd":expected,"ephemeral":false}));
            write(&mut ws,json!({"id":create["id"],"result":{"thread":{"id":"fresh","cwd":expected}}}));
            assert!(ws.read().is_err(),"Choosing a folder must not resume a thread or invoke the model");
        });
        let mut registered = false;
        let result = open_managed_at(&path,&cwd,None,None,&[],|result| {
            assert_eq!(result["thread"]["id"],"fresh"); registered=true; Ok(())
        }).unwrap();
        assert_eq!(result["thread"]["id"],"fresh");
        assert!(registered);
        server.join().unwrap();
    }

    #[test]
    fn explicit_resume_attaches_the_saved_thread_without_replaying_a_turn() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("resume.sock");
        let cwd = directory.path().canonicalize().unwrap();
        let expected = cwd.clone();
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut ws = tungstenite::accept(socket).unwrap();
            let init = read(&mut ws);
            write(&mut ws, json!({"id":init["id"],"result":{}}));
            assert_eq!(read(&mut ws)["method"], "initialized");
            let resume = read(&mut ws);
            assert_eq!(resume["method"], "thread/resume");
            assert_eq!(resume["params"], json!({"threadId":"saved-error","excludeTurns":true}));
            write(&mut ws, json!({"id":resume["id"],"result":{"thread":{"id":"saved-error","cwd":expected,"status":{"type":"systemError"}}}}));
            assert!(ws.read().is_err(), "Resume alone must not retry the failed turn");
        });
        let mut registered = false;
        open_managed_at(&path, &cwd, Some("saved-error"), None, &[], |_| {
            registered = true; Ok(())
        }).unwrap();
        assert!(registered);
        server.join().unwrap();
    }

    #[test]
    fn rename_changes_metadata_without_resuming_or_starting_a_turn() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("rename.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut ws = tungstenite::accept(socket).unwrap();
            let init = read(&mut ws);
            assert_eq!(init["method"], "initialize");
            write(&mut ws, json!({"id": init["id"], "result": {}}));
            assert_eq!(read(&mut ws)["method"], "initialized");
            let rename = read(&mut ws);
            assert_eq!(rename["method"], "thread/name/set");
            assert_eq!(
                rename["params"],
                json!({"threadId": "external-chat", "name": "Новая задача"})
            );
            write(&mut ws, json!({"id": rename["id"], "result": {}}));
            assert!(
                ws.read().is_err(),
                "Rename must not issue a resume or turn request"
            );
        });
        rename(&path, "external-chat", "Новая задача").unwrap();
        server.join().unwrap();
    }
    #[test]
    #[ignore = "read-only inspection of an explicitly selected loaded conversation"]
    fn inspect_loaded_question_routing() {
        let id = std::env::var("ENGI_AIRPLANE_TEST_THREAD").unwrap();
        let path =
            crate::app::core::codex_home().join("app-server-control/app-server-control.sock");
        let (published, _) = tokio::sync::watch::channel(Arc::new(HashMap::new()));
        let mut connection =
            Connection::connect(&path, 0, &published, &Arc::new(tokio::sync::Notify::new()))
                .unwrap();
        let state = connection
            .rpc("thread/read", json!({"threadId":id,"includeTurns":false}))
            .unwrap();
        println!("runtime status: {}", state["thread"]["status"]);
        let turns = connection
            .rpc(
                "thread/turns/list",
                json!({"threadId":id,"limit":3,"itemsView":"notLoaded","sortDirection":"desc"}),
            )
            .unwrap();
        for turn in turns["data"].as_array().into_iter().flatten() {
            println!(
                "turn keys {:?}, id {}, turnId {}, status {}",
                turn.as_object().unwrap().keys().collect::<Vec<_>>(),
                turn["id"],
                turn["turnId"],
                turn["status"]
            );
        }
    }

    fn question_item() -> Value {
        json!({"type": "agentMessage", "id": "question-one", "text": "",
            "questions": [{"title": "Which option?", "options": ["A", "B"]}]})
    }
    fn question_history(ws: &mut WebSocket<UnixStream>, answered: bool) {
        let request = read(ws);
        assert_eq!(request["method"], "thread/items/list");
        let mut items = vec![json!({"turnId": "turn", "item": question_item()})];
        if answered {
            items.insert(0, json!({"turnId": "new-turn", "item": {
                "type": "userMessage", "id": "external-reply", "content": [{"type": "text", "text": "Continue"}],
            }}));
        }
        write(
            ws,
            json!({"id": request["id"], "result": {"data": items, "nextCursor": "older"}}),
        );
        if !answered {
            let page = read(ws);
            assert_eq!(page["method"], "thread/items/list");
            assert_eq!(page["params"]["cursor"], "older");
            write(
                ws,
                json!({"id": page["id"], "result": {"data": [{"turnId": "turn", "item": {
                "type": "userMessage", "id": "initial", "content": [{"type": "text", "text": "Task"}],
            }}], "nextCursor": null}}),
            );
        }
    }
    fn question_connection(
        peer: impl FnOnce(&mut WebSocket<UnixStream>) + Send + 'static,
    ) -> (Connection, thread::JoinHandle<()>) {
        let (socket, other) = UnixStream::pair().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        other
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let server = thread::spawn(move || {
            let mut ws =
                WebSocket::from_raw_socket(other, tungstenite::protocol::Role::Server, None);
            peer(&mut ws);
        });
        let (published, _) = tokio::sync::watch::channel(Arc::new(HashMap::new()));
        let mut connection = Connection {
            ws: WebSocket::from_raw_socket(socket, tungstenite::protocol::Role::Client, None),
            views: HashMap::from([(
                "terminal".into(),
                View {
                    activity: Activity::Idle,
                    pending: vec![],
                    progress: None,
                    item: None,
                    summary: String::new(),
                    activities: Default::default(),
                    question_items: vec![],
                },
            )]),
            sent: HashMap::new(),
            next: 0,
            generation: 1,
            next_ticket: 0,
            published,
            updates: Arc::new(tokio::sync::Notify::new()),
        };
        connection.event(json!({"method": "item/completed", "params": {
            "threadId": "terminal", "turnId": "turn", "item": question_item(),
        }}));
        (connection, server)
    }
    #[test]
    fn async_question_answers_start_idle_turns_and_steer_active_turns() {
        for active in [false, true] {
            let (mut connection, server) = question_connection(move |ws| {
                question_history(ws, false);
                let state = read(ws);
                assert_eq!(state["method"], "thread/read");
                assert_eq!(state["params"]["includeTurns"], false);
                write(
                    ws,
                    json!({"id": state["id"], "result": {"thread": {"status": {"type": if active {"active"} else {"idle"}}}}}),
                );
                if active {
                    let turns = read(ws);
                    assert_eq!(turns["method"], "thread/turns/list");
                    assert_eq!(turns["params"]["itemsView"], "notLoaded");
                    write(
                        ws,
                        json!({"id": turns["id"], "result": {"data": [{"id": "current-turn", "status": "inProgress"}]}}),
                    );
                }
                let answer = read(ws);
                assert_eq!(
                    answer["method"],
                    if active { "turn/steer" } else { "turn/start" }
                );
                if active {
                    assert_eq!(answer["params"]["expectedTurnId"], "current-turn");
                }
                assert!(answer["params"].get("approvalPolicy").is_none());
                assert!(answer["params"].get("sandbox").is_none());
                let text = answer["params"]["input"][0]["text"].as_str().unwrap();
                assert!(text.contains("send_user_message_question_reply"));
                assert!(
                    text.contains("question-one")
                        && text.contains("Which option?")
                        && text.contains("\"answer\":\"B\"")
                );
                write(
                    ws,
                    json!({"id": answer["id"], "result": if active { json!({"turnId": "current-turn"}) } else { json!({"turn": {"id": "answer-turn"}}) }}),
                );
                assert!(
                    ws.read().is_err(),
                    "A resolved question must not be answered twice"
                );
            });
            let pending = connection.views["terminal"].pending[0].clone();
            let question = requests::interaction(&pending.request).questions[0]
                .id
                .clone();
            for expected in [Delivery::Confirmed, Delivery::NotSent] {
                let (result, receiver) = mpsc::sync_channel(1);
                connection
                    .submit(Submit {
                        session: "terminal".into(),
                        approval: approval(&pending),
                        response: Response::Answers(std::collections::BTreeMap::from([(
                            question.clone(),
                            vec!["B".into()],
                        )])),
                        result,
                        deadline: Instant::now() + WAIT,
                    })
                    .unwrap();
                assert_eq!(receiver.recv_timeout(WAIT).unwrap(), expected);
            }
            assert!(connection.views["terminal"].pending.is_empty());
            drop(connection);
            server.join().unwrap();
        }
    }
    #[test]
    fn streamed_async_question_survives_history_lag_during_submission() {
        for (missing_item, active) in [(true, false), (false, false), (true, true), (false, true)] {
            let (mut connection, server) = question_connection(move |ws| {
                let request = read(ws);
                assert_eq!(request["method"], "thread/items/list");
                let data = if missing_item {
                    vec![]
                } else {
                    vec![
                        json!({"item":{"type":"agentMessage","id":"question-one","text":"Question"}}),
                    ]
                };
                write(
                    ws,
                    json!({"id":request["id"],"result":{"data":data,"nextCursor":null}}),
                );
                let state = read(ws);
                assert_eq!(state["method"], "thread/read");
                write(
                    ws,
                    json!({"id":state["id"],"result":{"thread":{"status":{"type":if active {"active"} else {"idle"}}}}}),
                );
                if active {
                    let turns = read(ws);
                    assert_eq!(turns["method"], "thread/turns/list");
                    write(
                        ws,
                        json!({"id":turns["id"],"result":{"data":[{"id":"current","status":"inProgress"}]}}),
                    );
                }
                let answer = read(ws);
                assert_eq!(
                    answer["method"],
                    if active { "turn/steer" } else { "turn/start" }
                );
                assert!(
                    answer["params"]["input"][0]["text"]
                        .as_str()
                        .unwrap()
                        .contains("question-one")
                );
                write(
                    ws,
                    json!({"id":answer["id"],"result":{"turn":{"id":"answer-turn"}}}),
                );
                assert!(ws.read().is_err());
            });
            let pending = connection.views["terminal"].pending[0].clone();
            let question = requests::interaction(&pending.request).questions[0]
                .id
                .clone();
            let (result, receiver) = mpsc::sync_channel(1);
            connection
                .submit(Submit {
                    session: "terminal".into(),
                    approval: approval(&pending),
                    response: Response::Answers(std::collections::BTreeMap::from([(
                        question,
                        vec!["A".into()],
                    )])),
                    result,
                    deadline: Instant::now() + WAIT,
                })
                .unwrap();
            assert_eq!(receiver.recv_timeout(WAIT).unwrap(), Delivery::Confirmed);
            drop(connection);
            server.join().unwrap();
        }
    }
    #[test]
    fn late_questions_stay_before_newer_replies_and_do_not_resurrect() {
        let user = json!({"type":"userMessage","id":"user","content":[{"type":"text","text":"Initial prompt"}]});
        let question = super::super::async_questions::question_item(&question_item());
        let live = vec![user.clone(), question.clone()];
        let reply = json!({"type":"userMessage","id":"reply","content":[{"type":"text","text":"Continue"}]});
        let mut saved = vec![user, reply.clone()];
        merge_question_history(&mut saved, &live, &live);
        assert_eq!(saved[1], question);
        assert_eq!(saved[2], reply);
        assert!(
            super::super::async_questions::pending(
                &json!({"id":"chat","turns":[{"turnId":"one","items":saved}]})
            )
            .is_none()
        );
        let mut saved = vec![reply.clone()];
        merge_question_history(&mut saved, &[question.clone()], &[question]);
        assert_eq!(saved, vec![reply]);
    }

    #[test]
    fn external_reply_invalidates_async_question_before_submission() {
        for in_flight in [false, true] {
            let (mut connection, server) = question_connection(move |ws| {
                if in_flight {
                    let request = read(ws);
                    assert_eq!(request["method"], "thread/items/list");
                    write(
                        ws,
                        json!({"method": "item/completed", "params": {
                            "threadId": "terminal", "turnId": "new-turn", "item": {
                                "type": "userMessage", "id": "external-answer", "content": [{"type": "text", "text": "Continue"}],
                            },
                        }}),
                    );
                    write(
                        ws,
                        json!({"id": request["id"], "result": {
                            "data": [{"turnId": "turn", "item": question_item()}], "nextCursor": null,
                        }}),
                    );
                } else {
                    question_history(ws, true);
                }
                assert!(
                    ws.read().is_err(),
                    "External answer must prevent a new turn"
                );
            });
            let pending = connection.views["terminal"].pending[0].clone();
            let question = requests::interaction(&pending.request).questions[0]
                .id
                .clone();
            let (result, receiver) = mpsc::sync_channel(1);
            connection
                .submit(Submit {
                    session: "terminal".into(),
                    approval: approval(&pending),
                    response: Response::Answers(std::collections::BTreeMap::from([(
                        question,
                        vec!["A".into()],
                    )])),
                    result,
                    deadline: Instant::now() + WAIT,
                })
                .unwrap();
            assert_eq!(receiver.recv_timeout(WAIT).unwrap(), Delivery::NotSent);
            drop(connection);
            server.join().unwrap();
        }
    }
    #[test]
    fn reconnect_restores_idle_async_questions_across_history_pages() {
        let (mut connection, server) = question_connection(|ws| question_history(ws, false));
        connection
            .views
            .get_mut("terminal")
            .unwrap()
            .pending
            .clear();
        connection
            .views
            .get_mut("terminal")
            .unwrap()
            .question_items
            .clear();
        connection.restore_messages("terminal", false).unwrap();
        let pending = &connection.views["terminal"].pending;
        assert_eq!(pending.len(), 1);
        assert_eq!(
            requests::interaction(&pending[0].request).questions[0].title,
            "Which option?"
        );
        drop(connection);
        server.join().unwrap();
    }
    #[test]
    #[ignore = "creates a temporary conversation and runs sleep 12 in the user's Codex daemon"]
    fn managed_conversation_survives_client_restart() {
        let directory = tempfile::tempdir().unwrap();
        let cwd = directory.path().canonicalize().unwrap();
        let registry = cwd.join("conversations.json");
        let prompt = "Connection lifecycle test: run exactly /bin/sleep 12 using your shell tool, then reply exactly ENGI_AIRPLANE_MANAGED_RESTART_OK. Do not read or modify files, access the network, or run other commands.";
        let id = super::super::managed::open_at(&registry, &cwd, None, Some(prompt)).unwrap();
        assert_eq!(
            super::super::managed::open_at(&registry, &cwd, Some(&id), None).unwrap(),
            id
        );
        println!("Created conversation with first message and resumed {id}");
        let path =
            crate::app::core::codex_home().join("app-server-control/app-server-control.sock");
        let (published, _) = tokio::sync::watch::channel(Arc::new(HashMap::new()));
        let updates = Arc::new(tokio::sync::Notify::new());
        let mut connection = Connection::connect(&path, 1, &published, &updates).unwrap();
        connection.join(&id, true).unwrap();
        let deadline = Instant::now() + Duration::from_secs(60);
        while !connection.views[&id].activities.iter().any(|activity| {
            matches!(activity,
            crate::domain::session_activity::SessionActivity::Action(action)
            if action.kind == crate::domain::session_activity::ActionKind::Command
            && action.status == crate::domain::session_activity::ActionStatus::Running)
        }) {
            assert!(
                Instant::now() < deadline,
                "Codex did not start the test command"
            );
            if let Some(message) = connection.read().unwrap() {
                let running = message["method"] == "item/started"
                    && message["params"]["item"]["type"] == "commandExecution";
                connection.event(message);
                if running {
                    break;
                }
            }
        }
        drop(connection);
        println!("Disconnected while command was running");
        thread::sleep(Duration::from_secs(25));
        let mut restored = Connection::connect(&path, 2, &published, &updates).unwrap();
        restored.join(&id, true).unwrap();
        let result = restored
            .rpc(
                "thread/read",
                json!({"threadId": id, "includeTurns": false}),
            )
            .unwrap();
        assert_eq!(
            runtime::activity(&result["thread"]["status"]),
            Some(Activity::Idle)
        );
        use crate::domain::session_activity::{MessageRole, SessionActivity};
        let messages = &restored.views[&id].activities;
        assert!(messages.iter().any(|activity| matches!(activity, SessionActivity::Message(message) if message.role == MessageRole::Agent && message.text == "ENGI_AIRPLANE_MANAGED_RESTART_OK")));
        assert!(messages.iter().any(|activity| matches!(activity, SessionActivity::Message(message) if message.role == MessageRole::User)));
        let count = messages.len();
        restored.restore_messages(&id, true).unwrap();
        assert_eq!(
            restored.views[&id].activities.len(),
            count,
            "Rehydration duplicated conversation items"
        );
        rename(&path, &id, "Engi rename verification").unwrap();
        let renamed = restored
            .rpc(
                "thread/read",
                json!({"threadId": id, "includeTurns": false}),
            )
            .unwrap();
        assert_eq!(renamed["thread"]["name"], "Engi rename verification");
        restored
            .rpc("thread/archive", json!({"threadId": id}))
            .unwrap();
        println!(
            "PASS: completed without a client; restored status and both message roles; archived test conversation"
        );
    }
    #[test]
    fn interrupt_reads_one_turn_without_history_and_never_resumes_a_thread() {
        for running in [true, false] {
            let (socket, other) = UnixStream::pair().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_millis(100)))
                .unwrap();
            other
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let server = thread::spawn(move || {
                let mut ws =
                    WebSocket::from_raw_socket(other, tungstenite::protocol::Role::Server, None);
                message_loaded(&mut ws, true);
                let fresh = read(&mut ws);
                assert_eq!(fresh["method"], "thread/read");
                assert_eq!(fresh["params"]["includeTurns"], false);
                write(
                    &mut ws,
                    json!({"id":fresh["id"],"result":{"thread":{"id":"terminal","status":{"type":if running {"active"}else{"idle"}}}}}),
                );
                if running {
                    let turns = read(&mut ws);
                    assert_eq!(turns["method"], "thread/turns/list");
                    assert_eq!(
                        turns["params"],
                        json!({"threadId":"terminal","limit":1,"itemsView":"notLoaded","sortDirection":"desc"})
                    );
                    write(
                        &mut ws,
                        json!({"id":turns["id"],"result":{"data":[{"id":"active","status":"inProgress"}]}}),
                    );
                    let stop = read(&mut ws);
                    assert_eq!(stop["method"], "turn/interrupt");
                    assert_eq!(
                        stop["params"],
                        json!({"threadId":"terminal","turnId":"active"})
                    );
                    write(&mut ws, json!({"id":stop["id"],"result":{}}));
                }
                assert!(ws.read().is_err());
            });
            let (published, _) = tokio::sync::watch::channel(Arc::new(HashMap::new()));
            let mut connection = Connection {
                ws: WebSocket::from_raw_socket(socket, tungstenite::protocol::Role::Client, None),
                views: HashMap::from([(
                    "terminal".into(),
                    View {
                        activity: Activity::Working,
                        pending: vec![],
                        progress: None,
                        item: None,
                        summary: String::new(),
                        activities: Default::default(),
                        question_items: vec![],
                    },
                )]),
                sent: HashMap::new(),
                next: 0,
                generation: 1,
                next_ticket: 0,
                published,
                updates: Arc::new(tokio::sync::Notify::new()),
            };
            let (result, receiver) = mpsc::sync_channel(1);
            connection.interrupt(Interrupt {
                session: "terminal".into(),
                result,
                deadline: Instant::now() + WAIT,
            });
            assert_eq!(receiver.recv().unwrap().is_ok(), running);
            drop(connection);
            server.join().unwrap();
        }
    }
    fn message_probe(
        peer: impl FnOnce(&mut WebSocket<UnixStream>) + Send + 'static,
    ) -> Result<(), String> {
        message_probe_with_images(vec![], peer)
    }
    fn message_probe_with_images(
        images: Vec<String>,
        peer: impl FnOnce(&mut WebSocket<UnixStream>) + Send + 'static,
    ) -> Result<(), String> {
        message_probe_with_state(images, Activity::Idle, peer)
    }
    fn message_probe_with_state(
        images: Vec<String>, activity: Activity,
        peer: impl FnOnce(&mut WebSocket<UnixStream>) + Send + 'static,
    ) -> Result<(), String> {
        message_probe_with_settings(images, activity, None, None, peer)
    }
    fn message_probe_with_settings(
        images: Vec<String>, activity: Activity, model: Option<String>, effort: Option<String>,
        peer: impl FnOnce(&mut WebSocket<UnixStream>) + Send + 'static,
    ) -> Result<(), String> {
        let (socket, other) = UnixStream::pair().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        other
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let server = thread::spawn(move || {
            let mut ws =
                WebSocket::from_raw_socket(other, tungstenite::protocol::Role::Server, None);
            peer(&mut ws);
        });
        let (published, _observed) = tokio::sync::watch::channel(Arc::new(HashMap::new()));
        let mut c = Connection {
            ws: WebSocket::from_raw_socket(socket, tungstenite::protocol::Role::Client, None),
            views: HashMap::from([(
                "terminal".into(),
                View {
                    activity,
                    pending: vec![],
                    progress: None,
                    item: None,
                    summary: String::new(),
                    activities: Default::default(),
                    question_items: vec![],
                },
            )]),
            sent: HashMap::new(),
            next: 0,
            generation: 1,
            next_ticket: 0,
            published,
            updates: Arc::new(tokio::sync::Notify::new()),
        };
        let (result, receiver) = mpsc::sync_channel(1);
        c.send_message(SendMessage {
            images,
            session: "terminal".into(),
            text: "Synthetic message".into(),
            model,
            effort,
            result,
            deadline: Instant::now() + Duration::from_secs(10),
        });
        server.join().unwrap();
        receiver.recv().unwrap()
    }
    fn message_loaded(ws: &mut WebSocket<UnixStream>, loaded: bool) {
        let list = read(ws);
        assert_eq!(list["method"], "thread/loaded/list");
        write(
            ws,
            json!({"id":list["id"],"result":{"data":if loaded {vec!["terminal"]}else{vec![]},"nextCursor":null}}),
        );
    }
    fn message_idle(ws: &mut WebSocket<UnixStream>, idle: bool) {
        let fresh = read(ws);
        assert_eq!(fresh["method"], "thread/read");
        assert_eq!(
            fresh["params"],
            json!({"threadId":"terminal","includeTurns":false})
        );
        write(
            ws,
            json!({"id":fresh["id"],"result":{"thread":{"id":"terminal","status":{"type":if idle {"idle"}else{"active"}}}}}),
        );
    }
    #[test]
    fn sends_to_loaded_idle_terminal_without_resuming_or_overriding_configuration() {
        assert!(message_probe(|ws| {
            message_loaded(ws, true);
            message_idle(ws, true);
            let turn = read(ws);
            assert_eq!(turn["method"], "turn/start");
            assert_eq!(turn["params"]["threadId"], "terminal");
            assert_eq!(turn["params"]["input"][0]["text"], "Synthetic message");
            assert!(turn["params"]["clientUserMessageId"].is_string());
            assert_eq!(turn["params"].as_object().unwrap().len(),3);
            write(ws,json!({"id":turn["id"],"result":{"turn":{"id":"new-turn","status":"inProgress"}}}));
        }).is_ok());
    }
    #[test]
    fn selected_model_and_effort_are_applied_to_the_next_turn() {
        assert!(message_probe_with_settings(vec![], Activity::Idle, Some("model-a".into()), Some("high".into()), |ws| {
            message_loaded(ws, true);
            message_idle(ws, true);
            let turn = read(ws);
            assert_eq!(turn["params"]["model"], "model-a");
            assert_eq!(turn["params"]["effort"], "high");
            write(ws, json!({"id":turn["id"],"result":{"turn":{"id":"new-turn","status":"inProgress"}}}));
        }).is_ok());
    }
    #[test]
    fn runtime_admits_explicit_messages_after_system_error_but_not_while_running() {
        for (activity, admitted) in [
            (Activity::Unknown, true),
            (Activity::Idle, true),
            (Activity::Working, false),
            (Activity::Confirmation, false),
        ] {
            let (wanted, _requests) = tokio::sync::watch::channel(HashSet::new());
            let (_published, observed) = tokio::sync::watch::channel(Arc::new(HashMap::from([(
                "terminal".into(),
                View {
                    activity,
                    pending: vec![],
                    progress: None,
                    item: None,
                    summary: String::new(),
                    activities: Default::default(),
                    question_items: vec![],
                },
            )])));
            let (submit, commands) = mpsc::sync_channel(1);
            let runtime = Runtime {
                wanted,
                observed,
                submit,
                vscode: false,
            };
            let worker = thread::spawn(move || {
                runtime.send_message_with_images(&session(), "Synthetic message", &[])
            });
            if admitted {
                let Command::Message(message) =
                    commands.recv_timeout(Duration::from_secs(2)).unwrap()
                else {
                    panic!("Wrong command");
                };
                assert_eq!(message.session, "terminal");
                assert_eq!(message.text, "Synthetic message");
                message.result.send(Ok(())).unwrap();
            }
            assert_eq!(worker.join().unwrap().is_ok(), admitted);
        }
    }

    #[test]
    fn a_new_explicit_message_can_start_after_a_terminal_system_error() {
        assert!(message_probe_with_state(vec![], Activity::Unknown, |ws| {
            message_loaded(ws, true);
            let fresh = read(ws);
            assert_eq!(fresh["method"], "thread/read");
            write(ws, json!({"id":fresh["id"],"result":{"thread":{"id":"terminal","status":{"type":"systemError"}}}}));
            let turn = read(ws);
            assert_eq!(turn["method"], "turn/start");
            assert_eq!(turn["params"]["input"][0]["text"], "Synthetic message");
            assert_eq!(turn["params"].as_object().unwrap().len(), 3);
            write(ws, json!({"id":turn["id"],"result":{"turn":{"id":"new-turn","status":"inProgress"}}}));
        }).is_ok());
        assert!(!accepts_new_turn(&json!({"type":"active"})));
        assert!(!accepts_new_turn(&json!({"type":"notLoaded"})));
        assert!(!accepts_new_turn(&json!({"type":"unrecognized"})));
    }

    #[test]
    fn image_heavy_server_replies_do_not_disconnect_message_delivery() {
        assert!(message_probe(|ws| {
            let list = read(ws);
            write(ws, json!({"id":list["id"],"result":{"data":["terminal"],"nextCursor":null,"cachedImage":"x".repeat(9*1024*1024)}}));
            message_idle(ws, true);
            let turn = read(ws);
            write(ws,json!({"id":turn["id"],"result":{"turn":{"id":"new-turn","status":"inProgress"}}}));
        }).is_ok());
    }

    #[test]
    fn sends_images_as_inline_input_without_host_file_paths() {
        let image = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jf0kAAAAASUVORK5CYII=".to_owned();
        let expected = image.clone();
        assert!(message_probe_with_images(vec![image], move |ws| {
            message_loaded(ws, true);
            message_idle(ws, true);
            let turn = read(ws);
            assert_eq!(turn["params"]["input"][0]["text"], "Synthetic message");
            assert_eq!(turn["params"]["input"][1], json!({"type":"image","url":expected}));
            write(ws,json!({"id":turn["id"],"result":{"turn":{"id":"new-turn","status":"inProgress"}}}));
        }).is_ok());
    }

    #[test]
    fn closed_or_newly_busy_terminal_never_receives_a_turn() {
        for loaded in [false, true] {
            let error = message_probe(move |ws| {
                message_loaded(ws, loaded);
                if loaded {
                    message_idle(ws, false);
                }
                assert!(
                    ws.read().is_err(),
                    "unexpected write after failed revalidation"
                );
            })
            .unwrap_err();
            assert!(error.starts_with("Message not sent:"));
        }
    }
    #[test]
    fn terminal_rejection_is_not_confused_with_uncertain_delivery() {
        let error = message_probe(|ws| {
            message_loaded(ws, true);
            message_idle(ws, true);
            let turn = read(ws);
            write(
                ws,
                json!({"id":turn["id"],"error":{"code":-32600,"message":"Synthetic rejection"}}),
            );
        })
        .unwrap_err();
        assert!(error.contains("Codex rejected"));
    }
    #[test]
    fn terminal_disconnect_after_message_is_uncertain_without_retry() {
        let error = message_probe(|ws| {
            message_loaded(ws, true);
            message_idle(ws, true);
            assert_eq!(read(ws)["method"], "turn/start");
            ws.close(None).unwrap();
        })
        .unwrap_err();
        assert!(error.contains("Could not confirm delivery"));
    }
    fn session() -> Session {
        {
            let mut __session = Session {
                agent: "codex",
                id: "terminal".into(),
                title: "Synthetic terminal".into(),
                cwd: PathBuf::from("/tmp"),
                workspace: None,
                git_branch: None,
                model: None,
                model_display_name: None,
                reasoning_effort: None,
                updated_at: 0,
                client: crate::agents::sessions::Client::Terminal,
                activity: Activity::Working,
                target: None,
                connection: if false {
                    crate::domain::session::ConnectionState::live(true)
                } else {
                    Default::default()
                },
                activities: Default::default(),
            };
            __session.seed_snapshot(String::new(), vec![], None, None, Interaction::default());
            __session
        }
    }
    fn read(ws: &mut WebSocket<UnixStream>) -> Value {
        loop {
            if let Message::Text(text) = ws.read().unwrap() {
                return serde_json::from_str(&text).unwrap();
            }
        }
    }
    fn write(ws: &mut WebSocket<UnixStream>, value: Value) {
        ws.send(Message::Text(value.to_string().into())).unwrap();
    }
    fn handshake(listener: &UnixListener, request: Value) -> WebSocket<UnixStream> {
        let (socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(4)))
            .unwrap();
        let mut ws = tungstenite::accept(socket).unwrap();
        let init = read(&mut ws);
        assert_eq!(init["method"], "initialize");
        write(&mut ws, json!({"id":init["id"],"result":{}}));
        assert_eq!(read(&mut ws)["method"], "initialized");
        let list = read(&mut ws);
        assert_eq!(list["method"], "thread/loaded/list");
        write(
            &mut ws,
            json!({"id":list["id"],"result":{"data":["terminal"],"nextCursor":null}}),
        );
        let join = read(&mut ws);
        assert_eq!(join["method"], "thread/resume");
        assert_eq!(
            join["params"],
            json!({"threadId":"terminal","excludeTurns":true})
        );
        write(&mut ws, request);
        write(
            &mut ws,
            json!({"id":join["id"],"result":{"thread":{"id":"terminal","status":{"type":"active","activeFlags":["waitingOnApproval"]}}}}),
        );
        let history = read(&mut ws);
        assert_eq!(history["method"], "thread/items/list");
        write(
            &mut ws,
            json!({"id": history["id"], "result": {"data": [], "nextCursor": null}}),
        );
        ws
    }
    fn request(id: Value) -> Value {
        json!({"id":id,"method":"item/commandExecution/requestApproval","params":{"threadId":"terminal","turnId":"turn","itemId":"item","command":"echo synthetic","reason":"Synthetic confirmation","availableDecisions":["accept","decline"]}})
    }
    #[test]
    fn live_and_rollout_messages_share_identity_without_deduplicating_text() {
        use crate::domain::session_activity::SessionActivity;
        let (socket, _peer) = UnixStream::pair().unwrap();
        let (published, _observed) = tokio::sync::watch::channel(Arc::new(HashMap::new()));
        let mut connection = Connection {
            ws: WebSocket::from_raw_socket(socket, tungstenite::protocol::Role::Client, None),
            views: HashMap::from([(
                "terminal".into(),
                View {
                    activity: Activity::Working,
                    pending: vec![],
                    progress: None,
                    item: None,
                    summary: String::new(),
                    activities: Default::default(),
                    question_items: vec![],
                },
            )]),
            sent: HashMap::new(),
            next: 0,
            generation: 1,
            next_ticket: 0,
            published,
            updates: Arc::new(tokio::sync::Notify::new()),
        };
        for method in ["item/started", "item/completed"] {
            for id in ["message-one", "message-two"] {
                connection.event(json!({"method":method,"params":{
                    "threadId":"terminal","turnId":"turn","item":{
                        "id":id,"type":"agentMessage","text":"Repeated"}}}));
            }
        }
        let live = connection.views["terminal"].activities.clone();
        assert_eq!(live.len(), 2);
        let journal: String = ["message-one", "message-two"]
            .into_iter()
            .map(|id| {
                json!({"timestamp":"2026-11-20T19:34:33.579Z","type":"response_item",
                "payload":{"id":id,"type":"message","role":"assistant",
                    "content":[{"type":"output_text","text":"Repeated"}]}})
                .to_string()
                    + "\n"
            })
            .collect();
        for live_first in [false, true] {
            let mut session = session();
            if live_first {
                for a in &live {
                    session.upsert_activity(a.clone());
                }
            }
            super::super::parse_events_at(&mut session, &journal, 0);
            for a in &live {
                session.upsert_activity(a.clone());
            }
            let messages: Vec<_> = session
                .activities
                .iter()
                .filter_map(|a| match a {
                    SessionActivity::Message(m) => Some(m),
                    _ => None,
                })
                .collect();
            assert_eq!(
                messages.len(),
                2,
                "arrival order must not duplicate messages"
            );
            assert!(messages.iter().all(|m| m.text.trim() == "Repeated"));
            assert_ne!(messages[0].id, messages[1].id);
        }
    }
    #[test]
    fn progress_survives_completion_until_replaced_or_a_message_arrives() {
        let (socket, _peer) = UnixStream::pair().unwrap();
        let (published, _observed) = tokio::sync::watch::channel(Arc::new(HashMap::new()));
        let mut connection = Connection {
            ws: WebSocket::from_raw_socket(socket, tungstenite::protocol::Role::Client, None),
            views: HashMap::from([(
                "terminal".into(),
                View {
                    activity: Activity::Working,
                    pending: vec![],
                    progress: None,
                    item: None,
                    summary: String::new(),
                    activities: Default::default(),
                    question_items: vec![],
                },
            )]),
            sent: HashMap::new(),
            next: 0,
            generation: 1,
            next_ticket: 0,
            published,
            updates: Arc::new(tokio::sync::Notify::new()),
        };
        let fixture = super::super::images::fixture();
        let url = fixture["payload"]["output"][0]["image_url"].as_str().unwrap();
        let image = json!({"type":"imageGeneration","id":"picture","status":"completed","result":url.split_once(',').unwrap().1});
        for _ in 0..2 {
            connection.event(json!({"method":"item/completed","params":{"threadId":"terminal","item":image}}));
        }
        let images: Vec<_> = connection.views["terminal"].activities.iter().filter_map(|activity| {
            if let crate::domain::session_activity::SessionActivity::Message(message) = activity { Some(message) } else { None }
        }).collect();
        assert_eq!(images.len(), 1, "A repeated completion must not duplicate the image");
        assert_eq!(images[0].id, "rollout-message:picture");
        assert_eq!(images[0].images[0].dimensions(), Some((1, 1)));
        connection.event(json!({"method":"item/started","params":{"threadId":"terminal","item":{"type":"commandExecution","id":"cmd","status":"inProgress","command":"cargo test"}}}));
        assert_eq!(
            connection.views["terminal"].progress.as_deref(),
            Some("Running cargo test")
        );
        connection.event(
            json!({"method":"item/completed","params":{"threadId":"terminal","item":{"id":"cmd"}}}),
        );
        assert_eq!(
            connection.views["terminal"].progress.as_deref(),
            Some("Running cargo test")
        );
        connection.event(json!({"method":"item/started","params":{"threadId":"terminal","turnId":"turn","item":{"id":"compact","type":"contextCompaction"}}}));
        assert_eq!(
            connection.views["terminal"].progress.as_deref(),
            Some("Compacting context…")
        );
        let compact = connection.views["terminal"]
            .activities
            .iter()
            .find_map(|activity| match activity {
                crate::domain::session_activity::SessionActivity::Action(action)
                    if action.text == "Compacting context…" =>
                {
                    Some(action)
                }
                _ => None,
            })
            .unwrap();
        assert!(compact.current);
        assert_eq!(
            compact.status,
            crate::domain::session_activity::ActionStatus::Running
        );
        connection.event(json!({"method":"item/completed","params":{"threadId":"terminal","turnId":"turn","item":{"id":"compact","type":"contextCompaction"}}}));
        assert_eq!(
            connection.views["terminal"].progress.as_deref(),
            Some("Compacting context…")
        );
        connection.event(json!({"method":"item/started","params":{"threadId":"terminal","item":{"id":"thought","type":"reasoning"}}}));
        connection.event(json!({"method":"item/reasoning/textDelta","params":{"threadId":"terminal","itemId":"thought","delta":"RAW REASONING"}}));
        assert_eq!(
            connection.views["terminal"].progress.as_deref(),
            Some("Compacting context…"),
            "empty reasoning and raw text must not replace the last public caption"
        );
        connection.event(json!({"method":"item/reasoning/summaryTextDelta","params":{"threadId":"terminal","itemId":"thought","delta":"   "}}));
        assert_eq!(
            connection.views["terminal"].progress.as_deref(),
            Some("Compacting context…")
        );
        connection.event(json!({"method":"item/reasoning/summaryTextDelta","params":{"threadId":"terminal","itemId":"thought","delta":"Checking "}}));
        connection.event(json!({"method":"item/reasoning/summaryTextDelta","params":{"threadId":"terminal","itemId":"thought","delta":"tests"}}));
        assert_eq!(
            connection.views["terminal"].progress.as_deref(),
            Some("Thinking: Checking tests")
        );
        connection.event(json!({"method":"item/completed","params":{"threadId":"terminal","item":{"id":"thought"}}}));
        assert_eq!(
            connection.views["terminal"].progress.as_deref(),
            Some("Thinking: Checking tests")
        );
        connection.event(json!({"method":"item/started","params":{"threadId":"terminal","item":{"id":"answer","type":"agentMessage"}}}));
        assert!(
            connection.views["terminal"].progress.is_none(),
            "the next agent message replaces the caption"
        );
        connection.event(json!({"method":"thread/status/changed","params":{"threadId":"terminal","status":{"type":"idle"}}}));
        assert!(connection.views["terminal"].progress.is_none());
    }
    fn observe(runtime: &Runtime, session: &mut Session, predicate: impl Fn(&Session) -> bool) {
        let end = Instant::now() + Duration::from_secs(4);
        while Instant::now() < end {
            runtime.observe(std::slice::from_mut(session));
            if predicate(session) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("observation timed out: {session:?}");
    }
    #[test]
    #[ignore = "requires an explicitly supplied isolated App Server with a synthetic pending approval"]
    fn local_server_roundtrip() {
        let path = PathBuf::from(
            std::env::var_os("ENGI_AIRPLANE_TEST_APP_SERVER_SOCKET").expect("isolated test socket"),
        );
        let id = std::env::var("ENGI_AIRPLANE_TEST_APP_SERVER_THREAD").expect("synthetic test thread");
        assert!(
            path.starts_with(std::env::temp_dir()),
            "only temporary test servers are allowed"
        );
        let runtime = Runtime::new(path);
        let mut s = session();
        s.id = id;
        observe(&runtime, &mut s, |s| s.approval().is_some());
        let interaction = runtime.interaction(&s);
        let deny = interaction
            .actions
            .iter()
            .find(|a| a.label == "Deny")
            .expect("deny control");
        assert_eq!(
            runtime.deliver(&s, &Response::Action(deny.id.clone())),
            Delivery::Confirmed
        );
    }
    #[test]
    fn replays_pending_request_and_answers_on_same_connection_with_exact_id() {
        for (id, vscode, mcp) in [
            (json!(42), false, false),
            (json!("42"), false, false),
            (json!("vscode-request"), true, false),
            (json!(71), false, true),
            (json!("mcp-request"), true, true),
        ] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("server.sock");
            let listener = UnixListener::bind(&path).unwrap();
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
            let expected = id.clone();
            let server = thread::spawn(move || {
                let pending = if mcp {
                    json!({"id":expected,"method":"mcpServer/elicitation/request","params":{"threadId":"terminal","turnId":"turn","mode":"form","message":"Allow GitHub to update PR?","requestedSchema":{"type":"object","properties":{}},"_meta":{"codex_approval_kind":"mcp_tool_call","tool_params":{"pr_number":3110}}}})
                } else {
                    request(expected.clone())
                };
                let mut ws = handshake(&listener, pending);
                let reply = read(&mut ws);
                assert_eq!(
                    reply,
                    json!({"id":expected,"result":if mcp { json!({"action":"decline"}) } else { json!({"decision":"decline"}) }})
                );
                write(
                    &mut ws,
                    json!({"method":"serverRequest/resolved","params":{"threadId":"terminal","requestId":expected}}),
                );
                write(
                    &mut ws,
                    json!({"method":"thread/status/changed","params":{"threadId":"terminal","status":{"type":"idle"}}}),
                );
                thread::sleep(Duration::from_millis(150));
            });
            let runtime = if vscode {
                Runtime::with_vscode_updates(path, Arc::new(tokio::sync::Notify::new()))
            } else {
                Runtime::new(path)
            };
            let mut s = session();
            if vscode {
                s.client = crate::agents::sessions::Client::VSCode;
            }
            observe(&runtime, &mut s, |s| s.approval().is_some());
            assert_eq!(s.activity, Activity::Confirmation);
            assert!(s.authoritative());
            assert_eq!(
                runtime.interaction(&s).command.as_deref(),
                Some(if mcp {
                    "{\n  \"pr_number\": 3110\n}"
                } else {
                    "echo synthetic"
                })
            );
            assert_eq!(
                runtime.deliver(
                    &s,
                    &Response::Action(if mcp { "mcp:decline" } else { "decision:1" }.into())
                ),
                Delivery::Confirmed
            );
            observe(&runtime, &mut s, |s| {
                s.approval().is_none() && s.activity == Activity::Idle
            });
            server.join().unwrap();
        }
    }
    #[test]
    fn external_answer_invalidates_the_old_ticket_without_writing_a_reply() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("server.sock");
        let listener = UnixListener::bind(&path).unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let (release, wait) = mpsc::sync_channel(1);
        let server = thread::spawn(move || {
            let mut ws = handshake(&listener, request(json!("external")));
            wait.recv().unwrap();
            write(
                &mut ws,
                json!({"method":"serverRequest/resolved","params":{"threadId":"terminal","requestId":"external"}}),
            );
            write(
                &mut ws,
                json!({"method":"thread/status/changed","params":{"threadId":"terminal","status":{"type":"idle"}}}),
            );
            ws.get_mut()
                .set_read_timeout(Some(Duration::from_millis(300)))
                .unwrap();
            assert!(
                matches!(ws.read(),Err(tungstenite::Error::Io(e)) if matches!(e.kind(),io::ErrorKind::WouldBlock|io::ErrorKind::TimedOut))
            );
        });
        let runtime = Runtime::new(path);
        let mut s = session();
        observe(&runtime, &mut s, |s| s.approval().is_some());
        let stale = s.clone();
        release.send(()).unwrap();
        observe(&runtime, &mut s, |s| s.approval().is_none());
        assert_eq!(
            runtime.deliver(&stale, &Response::Action("allow".into())),
            Delivery::NotSent
        );
        server.join().unwrap();
    }
    #[test]
    fn disconnect_after_write_is_uncertain_and_reconnect_cannot_reuse_ticket() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("server.sock");
        let listener = UnixListener::bind(&path).unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let (done, wait) = mpsc::sync_channel(1);
        let server = thread::spawn(move || {
            {
                let mut ws = handshake(&listener, request(json!(7)));
                let reply = read(&mut ws);
                assert_eq!(reply["id"], 7);
            }
            let mut ws = handshake(&listener, request(json!(7)));
            wait.recv().unwrap();
            ws.get_mut()
                .set_read_timeout(Some(Duration::from_millis(200)))
                .unwrap();
            assert!(matches!(ws.read(), Err(tungstenite::Error::Io(_))));
        });
        let runtime = Runtime::new(path);
        let mut s = session();
        observe(&runtime, &mut s, |s| s.approval().is_some());
        let stale = s.clone();
        assert_eq!(
            runtime.deliver(&s, &Response::Action("decision:1".into())),
            Delivery::Uncertain
        );
        let old = stale.approval().unwrap().id.clone();
        observe(&runtime, &mut s, |s| {
            s.approval().is_some_and(|a| a.id != old)
        });
        assert_eq!(
            runtime.deliver(&stale, &Response::Action("allow".into())),
            Delivery::NotSent
        );
        done.send(()).unwrap();
        server.join().unwrap();
    }
    #[test]
    fn absent_thread_is_never_resumed_and_invalid_action_is_not_sent() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("server.sock");
        let listener = UnixListener::bind(&path).unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let server = thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut ws = tungstenite::accept(socket).unwrap();
            let init = read(&mut ws);
            write(&mut ws, json!({"id":init["id"],"result":{}}));
            read(&mut ws);
            let list = read(&mut ws);
            write(
                &mut ws,
                json!({"id":list["id"],"result":{"data":[],"nextCursor":null}}),
            );
            ws.get_mut()
                .set_read_timeout(Some(Duration::from_millis(300)))
                .unwrap();
            assert!(matches!(ws.read(), Err(tungstenite::Error::Io(_))));
        });
        let runtime = Runtime::new(path);
        let mut s = session();
        runtime.observe(std::slice::from_mut(&mut s));
        assert_eq!(
            runtime.deliver(&s, &Response::Action("allow".into())),
            Delivery::NotSent
        );
        server.join().unwrap();
        assert!(runtime.observed.borrow().is_empty());
    }
}
