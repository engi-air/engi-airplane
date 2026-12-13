//! Conversations opened by Engi. The daemon owns execution; this file owns only
//! the list of conversations to reconnect to. New threads start with a first message.
use super::*;
use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};
use std::{io::Write, sync::Mutex};

static REGISTRY_LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Conversation {
    id: String,
    cwd: PathBuf,
    title: String,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    reasoning_effort: Option<String>,
    #[serde(default)]
    model_override: bool,
    #[serde(default)]
    left: bool,
    #[serde(default)]
    awaiting_first_message: bool,
}

fn registry_path() -> PathBuf {
    crate::app::core::codex_home().join("engi-airplane/managed-sessions.json")
}

fn read_registry(path: &Path) -> Result<Vec<Conversation>> {
    match fs::read(path) {
        Ok(bytes) => {
            ensure!(
                bytes.len() <= 2 * 1024 * 1024,
                "Engi conversation registry is too large"
            );
            serde_json::from_slice(&bytes).context("Cannot read Engi conversation registry")
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(error) => Err(error).context("Cannot read Engi conversation registry"),
    }
}

fn save_registry(path: &Path, conversations: &[Conversation]) -> Result<()> {
    let directory = path
        .parent()
        .context("Missing conversation registry directory")?;
    fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(&serde_json::to_vec(conversations)?)?;
    file.as_file().sync_all()?;
    file.persist(path)
        .context("Cannot save Engi conversation registry")?;
    Ok(())
}

/// Store explicit settings for the next turn of an Engi-managed agent.
pub(crate) fn configure(id: &str, model: &str, effort: Option<&str>) -> Result<()> {
    let catalog = models()?;
    let entry = catalog["models"].as_array().and_then(|items| items.iter().find(|item| item["id"] == model))
        .context("This model is no longer available")?;
    if let Some(effort) = effort {
        ensure!(entry["reasoning"].as_array().is_some_and(|items| items.iter().any(|item| item["id"] == effort)), "This reasoning effort is not supported by the selected model");
    }
    configure_at(&registry_path(), id, model, effort)
}
fn configure_at(path: &Path, id: &str, model: &str, effort: Option<&str>) -> Result<()> {
    ensure!(!model.is_empty() && model.len() <= 256 && !model.chars().any(char::is_control), "Choose a valid model");
    ensure!(effort.is_none_or(|value| !value.is_empty() && value.len() <= 64 && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))), "Choose a valid reasoning effort");
    let _lock = REGISTRY_LOCK.lock().map_err(|_| anyhow::anyhow!("Conversation registry is busy"))?;
    let mut records = read_registry(path)?;
    let record = records.iter_mut().find(|record| record.id == id && !record.left).context("Agent is not managed by Engi")?;
    record.model = Some(model.to_owned());
    record.reasoning_effort = effort.map(str::to_owned);
    record.model_override = true;
    save_registry(path, &records)
}
pub(super) fn turn_options(id: &str) -> Result<Option<(String, Option<String>)>> {
    let _lock = REGISTRY_LOCK.lock().map_err(|_| anyhow::anyhow!("Conversation registry is busy"))?;
    let records = read_registry(&registry_path())?;
    Ok(records.into_iter().find(|record| record.id == id && !record.left && record.model_override)
        .and_then(|record| record.model.map(|model| (model, record.reasoning_effort))))
}

/// Stop reconnecting to this conversation. Its saved history stays available for Resume.
pub(crate) fn leave(session: &Session) -> Result<()> {
    ensure!(
        session.agent == "codex" && session.client == Client::Monitor,
        "Only Engi conversations can be left"
    );
    leave_at(
        &registry_path(),
        Conversation {
            id: session.id.clone(),
            cwd: session.cwd.clone(),
            title: session.title.clone(),
            model: session.model.clone(),
            reasoning_effort: session.reasoning_effort.clone(),
            model_override: false,
            left: true,
            awaiting_first_message: false,
        },
    )
}

fn leave_at(path: &Path, mut conversation: Conversation) -> Result<()> {
    let _lock = REGISTRY_LOCK
        .lock()
        .map_err(|_| anyhow::anyhow!("Conversation registry is busy"))?;
    let mut conversations = read_registry(path)?;
    conversation.left = true;
    if let Some(record) = conversations
        .iter_mut()
        .find(|record| record.id == conversation.id)
    {
        record.left = true;
    } else {
        conversations.push(conversation);
    }
    save_registry(path, &conversations)
}

/// A saved failure or a still-loaded daemon thread must not reopen a left chat.
pub(super) fn exclude_left(sessions: &mut Vec<Session>) -> Result<()> {
    exclude_left_at(&registry_path(), sessions)
}

fn exclude_left_at(path: &Path, sessions: &mut Vec<Session>) -> Result<()> {
    let left: HashSet<_> = read_registry(path)?
        .into_iter()
        .filter(|record| record.left)
        .map(|record| record.id)
        .collect();
    sessions.retain(|session| !left.contains(&session.id));
    Ok(())
}

/// A freshly created thread has no durable transcript until its first message.
pub(super) fn is_empty(home: &Path, session: &Session) -> Result<bool> {
    is_empty_at(&home.join("engi-airplane/managed-sessions.json"), session)
}

fn is_empty_at(path: &Path, session: &Session) -> Result<bool> {
    if session.activities.iter().any(|activity| {
        matches!(
            activity,
            crate::domain::session_activity::SessionActivity::Message(_)
        )
    }) {
        return Ok(false);
    }
    Ok(read_registry(path)?
        .iter()
        .any(|record| record.id == session.id && record.awaiting_first_message))
}

/// Clear before submitting input: an uncertain delivery must not hide missing history.
pub(super) fn begin_message(id: &str) -> Result<()> {
    begin_message_at(&registry_path(), id)
}

fn begin_message_at(path: &Path, id: &str) -> Result<()> {
    let _lock = REGISTRY_LOCK
        .lock()
        .map_err(|_| anyhow::anyhow!("Conversation registry is busy"))?;
    let mut records = read_registry(path)?;
    if let Some(record) = records
        .iter_mut()
        .find(|record| record.id == id && record.awaiting_first_message)
    {
        record.awaiting_first_message = false;
        save_registry(path, &records)?;
    }
    Ok(())
}

pub(super) fn ids() -> Result<HashSet<String>> {
    Ok(read_registry(&registry_path())?
        .into_iter()
        .filter(|c| !c.left)
        .map(|c| c.id)
        .collect())
}

pub(super) fn include_sessions(sessions: &mut Vec<Session>) -> Result<()> {
    include_sessions_from(&crate::app::core::codex_home(), &registry_path(), sessions)
}

fn include_sessions_from(home: &Path, path: &Path, sessions: &mut Vec<Session>) -> Result<()> {
    let records = read_registry(path)?;
    let ids = records
        .iter()
        .filter(|c| !c.left)
        .map(|c| c.id.clone())
        .collect();
    let stored = read_open(home, &ids)?;
    for record in records.into_iter().filter(|record| !record.left) {
        let mut session = sessions
            .iter()
            .find(|s| s.id == record.id)
            .cloned()
            .or_else(|| stored.iter().find(|s| s.id == record.id).cloned())
            .unwrap_or_else(|| Session {
                agent: "codex",
                id: record.id.clone(),
                title: record.title.clone(),
                cwd: record.cwd.clone(),
                workspace: None,
                git_branch: None,
                model: record.model.clone(),
                model_display_name: None,
                reasoning_effort: record.reasoning_effort.clone(),
                updated_at: 0,
                client: Client::Monitor,
                activity: Activity::Unknown,
                target: None,
                connection: Default::default(),
                activities: Default::default(),
            });
        session.client = Client::Monitor;
        if record.model_override {
            session.model = record.model.clone();
            session.model_display_name = None;
            session.reasoning_effort = record.reasoning_effort.clone();
        }
        if session.title == "Untitled" {
            session.title = record.title;
        }
        session.connection = Default::default();
        sessions.retain(|s| s.id != record.id);
        sessions.push(session);
    }
    Ok(())
}

pub(super) fn ensure_daemon() -> Result<()> {
    let (status, output, error) = output_with_timeout(
        Command::new(super::usage_resets::executable()?).args(["app-server", "daemon", "start"]),
        Duration::from_secs(30),
    )?;
    ensure!(
        status == Some(0),
        "Cannot start Codex daemon: {}",
        error.trim()
    );
    let response: serde_json::Value =
        serde_json::from_str(&output).context("Invalid Codex daemon response")?;
    ensure!(
        response["socketPath"].is_string(),
        "Codex daemon did not report its local socket"
    );
    Ok(())
}

/// Explicit resume action. Saved conversation permissions are left unchanged.
pub(crate) fn open(cwd: &Path, resume: Option<&str>) -> Result<String> {
    open_at(&registry_path(), cwd, resume, None)
}

pub(crate) fn open_with_message(
    cwd: &Path,
    resume: Option<&str>,
    message: &str,
    images: &[String],
) -> Result<String> {
    crate::domain::message_input::validate(message, images)?;
    open_at_with_images(&registry_path(), cwd, resume, Some(message), images)
}

/// New → choose a folder creates a fresh, empty conversation. No model turn
/// starts until the user sends its first message; existing threads are untouched.
pub(crate) fn create(cwd: &Path, name: Option<&str>, model: Option<&str>, reasoning: Option<&str>) -> Result<String> {
    if let Some(name) = name { ensure!(!name.trim().is_empty() && name.len() <= 256 && !name.chars().any(char::is_control), "Enter a valid agent name"); }
    if let Some(model) = model { ensure!(!model.is_empty() && model.len() <= 256 && !model.chars().any(char::is_control), "Choose a valid model"); }
    if let Some(reasoning) = reasoning { ensure!(!reasoning.is_empty() && reasoning.len() <= 64 && reasoning.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')), "Choose a valid reasoning effort"); }
    open_at_with_options(&registry_path(), cwd, None, None, &[], true, super::app_server::LaunchOptions {name, model, reasoning})
}

pub(crate) fn models() -> Result<serde_json::Value> {
    ensure_daemon()?;
    super::app_server::models()
}

/// Metadata-only action, also available for another client's saved conversation.
pub(crate) fn rename(session: &Session, name: &str) -> Result<()> {
    ensure!(
        session.agent == "codex",
        "Only Codex conversations can be renamed"
    );
    let bridge = crate::app::codex_bridge::socket_path();
    let path = if session.client == Client::VSCode && bridge.exists() {
        bridge
    } else {
        ensure_daemon()?;
        crate::app::core::codex_home().join("app-server-control/app-server-control.sock")
    };
    super::app_server::rename(&path, &session.id, name)
}

pub(super) fn open_at(
    path: &Path,
    cwd: &Path,
    resume: Option<&str>,
    message: Option<&str>,
) -> Result<String> {
    open_at_with_images(path, cwd, resume, message, &[])
}

fn open_at_with_images(
    path: &Path,
    cwd: &Path,
    resume: Option<&str>,
    message: Option<&str>,
    images: &[String],
) -> Result<String> {
    open_at_with_images_mode(path, cwd, resume, message, images, false)
}
fn open_at_with_images_mode(
    path: &Path,
    cwd: &Path,
    resume: Option<&str>,
    message: Option<&str>,
    images: &[String],
    fresh: bool,
) -> Result<String> {
    open_at_with_options(path, cwd, resume, message, images, fresh, super::app_server::LaunchOptions::default())
}

fn open_at_with_options(
    path: &Path, cwd: &Path, resume: Option<&str>, message: Option<&str>, images: &[String],
    fresh: bool, options: super::app_server::LaunchOptions<'_>,
) -> Result<String> {
    ensure!(
        cwd.is_absolute() && cwd.is_dir(),
        "Restore the worktree folder first"
    );
    let _lock = REGISTRY_LOCK
        .lock()
        .map_err(|_| anyhow::anyhow!("Conversation registry is busy"))?;
    let mut conversations = read_registry(path)?;
    let existing = if fresh {
        None
    } else {
        resume
            .or_else(|| {
                conversations
                    .iter()
                    .find(|c| !c.left && c.cwd == cwd)
                    .map(|c| c.id.as_str())
            })
            .map(str::to_owned)
    };
    ensure!(
        fresh || existing.is_some() || message.is_some(),
        "Enter the first message to create a conversation"
    );
    ensure!(
        conversations.len() < 2048 || existing.is_some(),
        "Too many Engi conversations"
    );
    ensure_daemon()?;
    // An explicit resume-and-send always carries this new message. A retried
    // fresh start can reuse its registered conversation without duplicating the first task.
    let outgoing_message = if resume.is_some() || existing.is_none() {
        message
    } else {
        None
    };
    let requested_name = options.name;
    let requested_reasoning = options.reasoning;
    let selected = existing.as_deref().and_then(|id| conversations.iter().find(|record| record.id == id && record.model_override));
    let selected_model = selected.and_then(|record| record.model.clone());
    let selected_effort = selected.and_then(|record| record.reasoning_effort.clone());
    let options = super::app_server::LaunchOptions {
        name:options.name, model:selected_model.as_deref().or(options.model),
        reasoning:if selected.is_some() { selected_effort.as_deref() } else { options.reasoning },
    };
    let result = super::app_server::open_managed(
        options,
        cwd,
        existing.as_deref(),
        outgoing_message,
        if outgoing_message.is_some() {
            images
        } else {
            &[]
        },
        |result| {
            let thread = &result["thread"];
            let id = thread["id"]
                .as_str()
                .context("Codex returned no conversation ID")?
                .to_owned();
            ensure!(
                thread["cwd"].as_str().map(Path::new) == Some(cwd),
                "Codex conversation belongs to another folder"
            );
            if let Some(record) = conversations.iter_mut().find(|c| c.id == id) {
                record.left = false;
                if outgoing_message.is_some() {
                    record.awaiting_first_message = false;
                }
                save_registry(path, &conversations)?;
            } else {
                conversations.push(Conversation {
                    id: id.clone(),
                    cwd: cwd.to_owned(),
                    model: result["model"].as_str().map(str::to_owned),
                    reasoning_effort: requested_reasoning.or_else(|| result["reasoningEffort"].as_str()).map(str::to_owned),
                    model_override: false,
                    left: false,
                    awaiting_first_message: fresh,
                    title: requested_name.or_else(|| thread["name"].as_str())
                        .filter(|s| !s.trim().is_empty())
                        .or_else(|| cwd.file_name().and_then(|s| s.to_str()))
                        .unwrap_or("New conversation")
                        .to_owned(),
                });
                save_registry(path, &conversations)?;
            }
            Ok(())
        },
    )?;
    Ok(result["thread"]["id"]
        .as_str()
        .context("Missing conversation ID")?
        .to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edited_model_and_effort_survive_reload_and_reject_invalid_values() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sessions.json");
        save_registry(&path, &[Conversation {
            id:"one".into(), cwd:directory.path().to_owned(), title:"Agent".into(),
            model:Some("old".into()), reasoning_effort:Some("low".into()), model_override:false,
            left:false, awaiting_first_message:false,
        }]).unwrap();
        configure_at(&path, "one", "new-model", Some("high")).unwrap();
        assert!(configure_at(&path, "one", "new-model", Some("bad\neffort")).is_err());
        let saved = read_registry(&path).unwrap();
        assert!(saved[0].model_override);
        assert_eq!(saved[0].model.as_deref(), Some("new-model"));
        assert_eq!(saved[0].reasoning_effort.as_deref(), Some("high"));
        let mut sessions = vec![];
        include_sessions_from(directory.path(), &path, &mut sessions).unwrap();
        assert_eq!(sessions[0].model.as_deref(), Some("new-model"));
        assert_eq!(sessions[0].reasoning_effort.as_deref(), Some("high"));
    }
    #[test]
    fn leaving_removes_only_the_selected_conversation_and_survives_restart() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sessions.json");
        let conversations: Vec<_> = ["one", "two"]
            .into_iter()
            .map(|id| Conversation {
                id: id.into(),
                cwd: directory.path().to_owned(),
                title: id.into(),
                model: None,
                reasoning_effort: None,
                model_override: false,
                left: false,
                awaiting_first_message: false,
            })
            .collect();
        save_registry(&path, &conversations).unwrap();
        leave_at(&path, conversations[0].clone()).unwrap();
        let records = read_registry(&path).unwrap();
        assert_eq!(records.len(), 2);
        assert!(records[0].left);
        assert!(!records[1].left);
        let mut sessions = vec![];
        include_sessions_from(directory.path(), &path, &mut sessions).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, "two");
        let mut resurrected = sessions[0].clone();
        resurrected.id = "one".into();
        sessions.push(resurrected);
        exclude_left_at(&path, &mut sessions).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, "two");
        // Metadata can identify an Engi thread whose registry entry was lost.
        let mut recovered = conversations[0].clone();
        recovered.id = "recovered".into();
        leave_at(&path, recovered).unwrap();
        assert!(
            read_registry(&path)
                .unwrap()
                .iter()
                .any(|c| c.id == "recovered" && c.left)
        );
    }

    #[test]
    fn new_chat_history_is_empty_until_input_but_missing_old_history_is_an_error() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("engi-airplane/managed-sessions.json");
        save_registry(
            &path,
            &[Conversation {
                id: "fresh".into(),
                cwd: home.path().to_owned(),
                title: "New chat".into(),
                model: None,
                reasoning_effort: None,
                model_override: false,
                left: false,
                awaiting_first_message: true,
            }],
        )
        .unwrap();
        let mut sessions = vec![];
        include_sessions_from(home.path(), &path, &mut sessions).unwrap();
        let session = &sessions[0];
        let page =
            super::super::conversation_page_at(home.path(), session, None, 20, None).unwrap();
        assert!(page.messages.is_empty());
        assert!(page.exhausted);
        assert!(page.error.is_none());
        // A cursor proves earlier content existed, even for an inconsistent marker.
        assert!(
            super::super::conversation_page_at(home.path(), session, Some("1:2:3:4:5"), 20, None)
                .is_err()
        );
        begin_message_at(&path, "fresh").unwrap();
        assert!(super::super::conversation_page_at(home.path(), session, None, 20, None).is_err());
        let transcript = home.path().join("fresh.jsonl");
        fs::write(&transcript, "{\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"role\":\"user\",\"content\":[{\"type\":\"input_text\",\"text\":\"Hello\"}]}}\n").unwrap();
        let db = Connection::open(home.path().join("state_5.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE threads (id TEXT, rollout_path TEXT);")
            .unwrap();
        db.execute(
            "INSERT INTO threads VALUES ('fresh', ?1)",
            [transcript.to_str().unwrap()],
        )
        .unwrap();
        let page =
            super::super::conversation_page_at(home.path(), session, None, 20, None).unwrap();
        assert_eq!(page.messages.len(), 1);
        assert_eq!(page.messages[0].text, "Hello");
    }

    #[test]
    fn registry_survives_restart_and_does_not_overwrite_corrupt_data() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("sessions.json");
        assert!(read_registry(&path).unwrap().is_empty());
        let record = Conversation {
            id: "thread-1".into(),
            cwd: directory.path().to_owned(),
            title: "Task".into(),
            model: None,
            reasoning_effort: Some("high".into()),
            model_override: false,
            left: false,
            awaiting_first_message: false,
        };
        save_registry(&path, &[record]).unwrap();
        let restored = read_registry(&path).unwrap();
        assert_eq!(restored[0].id, "thread-1");
        assert_eq!(restored[0].reasoning_effort.as_deref(), Some("high"));
        assert_eq!(restored[0].cwd, directory.path());
        let mut sessions = vec![];
        include_sessions_from(directory.path(), &path, &mut sessions).unwrap();
        assert_eq!(
            sessions.len(),
            1,
            "Empty conversations must survive without a terminal or transcript"
        );
        assert_eq!(sessions[0].client, Client::Monitor);
        assert_eq!(sessions[0].reasoning_effort.as_deref(), Some("high"));
        assert!(
            !sessions[0].can_send_message(),
            "Wait for a live daemon connection"
        );
        fs::write(&path, b"invalid").unwrap();
        assert!(read_registry(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"invalid");
    }
}
