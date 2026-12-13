//! The resident's single state owner. Commands are one-way; consumers observe snapshots.
use crate::app::{core, ipc::Owner};
use crate::domain::{
    interaction::{Interaction, Response},
    session::{Activity, Approval, Client, Session},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::{mpsc, watch};

pub use state::*;
pub(crate) mod auto_allow;
mod input_history;
mod pinned_sessions;
mod agent_names;
pub(crate) mod linear;
mod chat_history;
mod pull_requests;
mod pull_request_details;
mod releases;
mod repository_actions;
mod repository_inventory;
mod state;
pub use handle::Handle;
mod handle;
mod updates;
mod worktree_associations;
pub(crate) use command::AgentCommand;
pub use command::Command;
pub use updates::{Publisher, StateDiff, StateUpdate, Updates};
#[cfg(target_os = "linux")]
pub use updates::Replica;
mod command;
fn publish(publisher: &Publisher, state: &mut State, github: &crate::app::github_auth::GitHub) {
    state.github = github.status();
    publisher.send_replace(Arc::new(state.clone()));
}
async fn finish_new_conversation(
    result: Result<String, String>, color: Option<String>, colors: &mut agent_names::Store,
) -> Result<command::NewConversationResult, String> {
    let id = result?;
    let color_error = match color {
        Some(color) => colors.set(format!("codex:{id}"), color).await.err().map(|error| error.to_string()),
        None => None,
    };
    Ok(command::NewConversationResult { id, color_error })
}
pub(crate) async fn run(
    mut rx: mpsc::Receiver<Command>,
    published: impl Into<Publisher>,
    mut agents: HashMap<&'static str, mpsc::Sender<AgentCommand>>,
    telegram: mpsc::Sender<crate::actors::human::telegram::Event>,
    ui: crate::platform::Sender,
) {
    let published = published.into();
    let mut state = State::default();
    let mut pins = pinned_sessions::Store::load().await;
    state.pinned_sessions = pins.entries.clone();
    let mut names = agent_names::Store::load().await;
    state.agent_names = names.entries.clone();
    let mut colors = agent_names::Store::load_colors().await;
    state.agent_colors = colors.entries.clone();
    let mut linear = linear::Linear::load().await;
    state.linear = linear.snapshot.clone();
    let github = crate::app::github_auth::GitHub::new(tokio::runtime::Handle::current());
    #[cfg(not(test))]
    { let source = github.clone(); let _ = tokio::task::spawn_blocking(move || source.load()).await; }
    state.github = github.status();
    let git_cache = Arc::new(crate::app::local_git::Cache::default());
    type GithubReply = tokio::sync::oneshot::Sender<Result<crate::app::github_auth::Status, String>>;
    let mut github_settings = tokio::task::JoinSet::<(GithubReply, Result<crate::app::github_auth::Status, String>)>::new();
    type NewReply = tokio::sync::oneshot::Sender<Result<command::NewConversationResult, String>>;
    let mut new_conversations = tokio::task::JoinSet::<(NewReply, Result<String, String>, Option<String>)>::new();
    type ConfigureReply = tokio::sync::oneshot::Sender<Result<(), String>>;
    let mut agent_settings = tokio::task::JoinSet::<(ConfigureReply, String, String, Option<String>, Result<(), String>)>::new();
    let mut repositories = crate::app::repositories::Store::load().await;
    state.repositories = repositories.entries.clone();
    state.repositories_error = repositories.error.clone();
    let mut automation = auto_allow::Store::load().await;
    state.auto_allow = automation.rules();
    state.auto_allow_error = automation.error.clone();
    let mut repository_actions = repository_actions::Actions::new();
    let mut inventory = repository_inventory::Checker::new().await;
    inventory.observe(&state.repositories);
    state.repository_inventory = inventory.state();
    let mut pulls = pull_requests::Checker::new().await;
    let mut pull_details = pull_request_details::Details::new();
    let mut script_runner = crate::app::script_runner::Runner::default();
    inventory.configure(github.clone(), git_cache.clone());
    pulls.configure(github.clone(), git_cache.clone());
    repository_actions.configure(github.clone(), git_cache.clone());
    pull_details.configure(github.clone());
    let mut releases = releases::Checker::new().await;
    state.versions = releases.state();
    state.revision = published.borrow().revision + 1;
    publish(&published, &mut state, &github);
    let mut usage_resets: tokio::task::JoinSet<anyhow::Result<crate::domain::usage::Resets>> =
        tokio::task::JoinSet::new();
    let mut preferences_loaded = false;
    let mut stopped = HashSet::new();
    let mut discovered = Vec::new();
    let mut sources = HashMap::<&'static str, Vec<Session>>::new();
    let mut resolved = HashMap::<String, Approval>::new();
    let mut inputs = input_history::PendingInputs::default();
    let mut chats = chat_history::Chats::default();
    let mut chat_tick = tokio::time::interval(std::time::Duration::from_secs(5));
    loop {
        let command = tokio::select! {
            () = linear.next() => {
                state.linear = linear.snapshot.clone();
                state.revision += 1;
                publish(&published, &mut state, &github);
                continue;
            },
            command=rx.recv()=>match command {Some(command)=>command,None=>break},
            Some(Ok((reply, result, color))) = new_conversations.join_next(), if !new_conversations.is_empty() => {
                let created = result.is_ok();
                let result = finish_new_conversation(result, color, &mut colors).await;
                if state.agent_colors != colors.entries {
                    state.agent_colors = colors.entries.clone();
                    state.revision += 1;
                    publish(&published, &mut state, &github);
                }
                if created { if let Some(agent) = agents.get("codex") { let _ = agent.try_send(AgentCommand::Refresh); } }
                let _ = reply.send(result);
                continue;
            },
            Some(Ok((reply, session, model, effort, result))) = agent_settings.join_next(), if !agent_settings.is_empty() => {
                if result.is_ok() {
                    if let Some(target) = state.sessions.iter_mut().find(|source| source.key() == session) {
                        target.model = Some(model); target.model_display_name = None; target.reasoning_effort = effort;
                    }
                    state.revision += 1; publish(&published, &mut state, &github);
                    if let Some(agent) = agents.get("codex") { let _ = agent.try_send(AgentCommand::Refresh); }
                }
                let _ = reply.send(result);
                continue;
            },
            Some(Ok((reply, result))) = github_settings.join_next(), if !github_settings.is_empty() => {
                if result.is_ok() {
                    state.github = github.status();
                    for repository in &state.repositories { inventory.refresh(&repository.path, true); }
                    pulls.refresh_all();
                    pull_details.reset();
                    state.pull_request_details = pull_details.state();
                    state.repository_inventory = inventory.state();
                    state.pull_requests = pulls.state();
                    state.revision += 1;
                    publish(&published, &mut state, &github);
                }
                let _ = reply.send(result);
                continue;
            },
            _=chat_tick.tick(), if !chats.is_empty()=>{
                chats.reconcile(&mut state);
                chats.refresh_heads(&mut state);
                chats.drive(&mut state, &agents);
                state.revision += 1;
                publish(&published, &mut state, &github);
                continue;
            },
            Some(result)=usage_resets.join_next(), if !usage_resets.is_empty()=>{
                let generation=state.usage_resets.generation;
                state.usage_resets=match result {
                    Ok(Ok(value))=>value,
                    Ok(Err(error))=>crate::domain::usage::Resets{phase:crate::domain::usage::ResetPhase::Error,error:Some(error.to_string()),..Default::default()},
                    Err(_)=>crate::domain::usage::Resets{phase:crate::domain::usage::ResetPhase::Error,error:Some("Codex usage limit resets request failed. Try again.".into()),..Default::default()},
                };
                state.usage_resets.generation=generation;
                state.revision+=1;publish(&published, &mut state, &github);continue;
            },
            result=repository_actions.next(), if repository_actions.busy()=>{
                if matches!(&result, Ok(repository_actions::ResultValue::Managed | repository_actions::ResultValue::Renamed { .. })) {
                    if let Some(agent) = agents.get("codex") {
                        let _ = agent.try_send(AgentCommand::Refresh);
                    }
                }
                if let Ok(repository_actions::ResultValue::Done { pull_requests, .. }) = &result {
                    for status in pull_requests { pulls.apply_operation(status.clone()); }
                    state.pull_requests = pulls.state();
                }
                if let Ok(repository_actions::ResultValue::ReadyPullRequest { url, .. }) = &result {
                    pulls.mark_ready(url);
                    state.pull_requests = pulls.state();
                }
                repository_actions.complete(&mut state,result,&mut inventory,&ui);
                state.revision+=1;publish(&published, &mut state, &github);continue;
            },
            snapshot=inventory.next()=>{
                if state.repository_inventory!=snapshot {state.replace_repository_inventory(snapshot);chats.reconcile(&mut state);chats.drive(&mut state, &agents);state.revision+=1;publish(&published, &mut state, &github);}
                continue;
            },
            (url,snapshot)=pull_details.next()=>{
                if let Some(details) = snapshot.get(&url)
                    && let Some(request) = &details.pull_request
                    && details.error.is_none()
                {
                    pulls.apply_details(request, details.checked_at);
                    inventory.apply_details(request, details.checked_at);
                }
                state.pull_requests=pulls.state();
                state.replace_repository_inventory(inventory.state());
                state.pull_request_details=snapshot;state.revision+=1;
                publish(&published, &mut state, &github);continue;
            },
            snapshot=pulls.next()=>{
                if state.pull_requests!=snapshot {state.pull_requests=snapshot;state.revision+=1;publish(&published, &mut state, &github);}
                continue;
            },
            versions=releases.next()=>{
                state.versions=versions;state.revision+=1;
                publish(&published, &mut state, &github);continue;
            }
        };
        let conversation_request = matches!(&command, Command::ConversationHistory { .. });
        let (command, history_anchor, history_count) = match command {
            Command::ConversationHistory {
                key,
                generation,
                anchor,
                count,
            } => {
                let source = state.history_source(&key.session);
                let session = source.as_ref();
                let selected = session
                    .and_then(|session| {
                        anchor.as_ref().and_then(|id| {
                            session
                                .activities
                                .iter()
                                .find_map(|activity| match activity {
                                    crate::domain::session_activity::SessionActivity::Message(
                                        message,
                                    ) if message.id == *id => {
                                        Some(crate::domain::history::Anchor {
                                            message_id: message.id.strip_prefix("rollout-message:")
                                                .filter(|id| id.starts_with("msg_") || message.role == crate::domain::session_activity::MessageRole::User)
                                                .map(str::to_owned),
                                            images: message
                                                .images
                                                .iter()
                                                .map(|image| image.id.clone())
                                                .collect(),
                                            text: message.text.clone(),
                                            role: message.role,
                                        })
                                    }
                                    _ => None,
                                })
                        })
                    })
                    .or_else(|| {
                        session.map(|session| crate::domain::history::Anchor {
                            message_id: None,
                            images: session
                                .images()
                                .iter()
                                .map(|image| image.id.clone())
                                .collect(),
                            text: session.last_message().to_owned(),
                            role: crate::domain::session_activity::MessageRole::Agent,
                        })
                    });
                let cursor = state
                    .history
                    .get(&key)
                    .and_then(|history| history.cursor.clone());
                (
                    Command::History {
                        key,
                        generation,
                        cursor,
                    },
                    selected,
                    count.clamp(1, 5),
                )
            }
            Command::HistoryObserved {
                key,
                generation,
                result,
            } => {
                let mut page = crate::domain::history::Page::default();
                match result {
                    Ok(Some(message)) => page.messages.push(message),
                    Ok(None) => page.exhausted = true,
                    Err(error) => page.error = Some(error),
                }
                (
                    Command::HistoryPageObserved {
                        key,
                        generation,
                        page,
                    },
                    None,
                    1,
                )
            }
            command => (command, None, 1),
        };
        let previous_sessions = state.sessions.clone();
        match command {
            Command::NewConversation { directory, name, color, model, reasoning, reply } => {
                if color.as_ref().is_some_and(|value| !agent_names::valid_color(value)) { let _ = reply.send(Err("Invalid agent color".into())); continue; }
                if color.is_some() { if let Err(error) = colors.ensure_writable() { let _ = reply.send(Err(error.to_string())); continue; } }
                if !new_conversations.is_empty() { let _ = reply.send(Err("A new conversation is already opening".into())); continue; }
                new_conversations.spawn_blocking(move || {
                    let result = (|| -> anyhow::Result<String> {
                        let path = crate::app::repositories::working_directory(&directory, &crate::app::core::home())?;
                        crate::agents::codex::managed::create(&path, name.as_deref(), model.as_deref(), reasoning.as_deref())
                    })().map_err(|error| error.to_string());
                    (reply, result, color)
                });
            },
            Command::GitHub { operation, token, reply } => {
                if !github_settings.is_empty() {
                    let _ = reply.send(Err("GitHub settings are already being updated".into()));
                    continue;
                }
                let backend = github.clone();
                github_settings.spawn_blocking(move || {
                    let result = backend.apply(&operation, token).map_err(|error| error.to_string());
                    (reply, result)
                });
            },
            Command::ObserveChats { client, sessions, selected } => {
                chats.observe(&mut state, client, sessions);
                chats.select(&mut state, client, selected);
            }
            Command::ReadSentMessages { session, client, before, reply } => {
                let hidden = state.sessions.iter().any(|source| source.key() == session
                    && !state.preferences.applications.enabled(source.client));
                if let Some(source) = (!hidden).then(|| state.history_source(&session)).flatten() {
                    chats.inputs(&mut state, HistoryKey { session, client }, source, before, reply);
                } else {
                    let _ = reply.send(Err("This conversation is no longer available".into()));
                }
            }
            Command::ChatPageObserved { source, token, page } => {
                chats.observed(&mut state, &source, token, page);
            }
            Command::FrontendAssetsChanged { version, force } => {
                state.frontend_assets = version;
                if force {
                    state.frontend_reload = state.frontend_reload.saturating_add(1);
                }
            }
            Command::LinearOAuth { client_id, reply } => {
                let result = match linear.begin_oauth(client_id).await {
                    Ok(url) => {
                        #[cfg(target_os = "macos")]
                        let event = crate::platform::Event::SwiftUI(crate::actors::human::swiftui::WindowAction::OpenLink(url));
                        #[cfg(not(target_os = "macos"))]
                        let event = crate::platform::Event::Platform(crate::platform::PlatformCommand::Open(url));
                        match ui.try_send(event) {
                            Ok(()) => Ok(linear.snapshot.connection.clone()),
                            Err(_) => {
                                let (cancel_reply, _) = tokio::sync::oneshot::channel();
                                linear.configure("cancel".into(), None, cancel_reply);
                                Err("Could not open the browser on the host computer. Try again.".into())
                            }
                        }
                    }
                    Err(error) => Err(error),
                };
                state.linear = linear.snapshot.clone();
                state.revision += 1;
                publish(&published, &mut state, &github);
                let _ = reply.send(result);
                continue;
            }
            Command::LinearConnection { operation, token, reply } => {
                linear.configure(operation, token, reply);
                if state.linear != linear.snapshot {
                    state.linear = linear.snapshot.clone();
                    state.revision += 1;
                    publish(&published, &mut state, &github);
                }
                continue;
            }
            Command::LinearIssue { client, session, identifier, force, reply } => {
                let result = linear.request(&state, &session, identifier, force).await;
                if result.is_ok() || state.linear != linear.snapshot {
                    if result.is_ok() { state.linear_selection.insert(client, session); }
                    state.linear = linear.snapshot.clone();
                    state.revision += 1;
                    publish(&published, &mut state, &github);
                }
                let _ = reply.send(result);
                continue;
            }
            Command::PinSession { session, pinned, reply } => {
                let result = if let Some(key) = pinned_sessions::key(&state, &session, pinned) {
                    pins.set(key, pinned).await.map_err(|error| error.to_string())
                } else {
                    Err("Session is no longer available".into())
                };
                if result.is_ok() && state.pinned_sessions != pins.entries {
                    state.pinned_sessions = pins.entries.clone();
                    state.revision += 1;
                    publish(&published, &mut state, &github);
                }
                let _ = reply.send(result);
                continue;
            }
            Command::ConfigureAgent { session, model, effort, reply } => {
                let target = state.sessions.iter().find(|source| source.key() == session && source.agent == "codex" && source.client == Client::Monitor).cloned();
                if let Some(target) = target {
                    let id = target.id.clone();
                    agent_settings.spawn_blocking(move || {
                        let result = crate::agents::codex::managed::configure(&id, &model, effort.as_deref()).map_err(|error| error.to_string());
                        (reply, session, model, effort, result)
                    });
                } else { let _ = reply.send(Err("Model settings are available for Engi-managed Codex agents only".into())); }
                continue;
            }
            Command::ColorAgent { session, color, only_if_unset, reply } => {
                let result = if let Some(key) = agent_names::key(&state, &session) {
                    if only_if_unset && colors.entries.contains_key(&key) { Ok(()) }
                    else { colors.set(key, color).await.map_err(|error| error.to_string()) }
                } else { Err("Agent is no longer available".into()) };
                if result.is_ok() && state.agent_colors != colors.entries {
                    state.agent_colors = colors.entries.clone();
                    state.revision += 1;
                    publish(&published, &mut state, &github);
                }
                let _ = reply.send(result);
                continue;
            }
            Command::NameAgent { session, name, reply } => {
                let result = if let Some(key) = agent_names::key(&state, &session) {
                    names.set(key, name).await.map_err(|error| error.to_string())
                } else { Err("Agent is no longer available".into()) };
                if result.is_ok() && state.agent_names != names.entries {
                    state.agent_names = names.entries.clone();
                    state.revision += 1;
                    publish(&published, &mut state, &github);
                }
                let _ = reply.send(result);
                continue;
            }
            Command::Script { client, request, reply } => {
                let directory = if matches!(&request, crate::app::script_runner::Request::Start { .. }) {
                    state.script_directory(request.session())
                } else { None };
                let result = script_runner.request(&format!("{client:?}"), request, directory.as_deref());
                let _ = reply.send(result);
                continue;
            }
            Command::CheckForUpdates { reply } => {
                releases.request(reply);
                continue;
            }
            Command::ReloadFrontend => {
                state.frontend_reload = state.frontend_reload.saturating_add(1);
            }
            Command::ReadPullRequestDetails { session, force, client } => {
                if let Some(request) = state.pull_request_metadata(&session) {
                    let url = request.url.clone();
                    state.pull_request_selection.insert(client, url.clone());
                    pull_details.request(url, force, now(), Some(request));
                    state.pull_request_details = pull_details.state();
                }
            }
            Command::RefreshPullRequest { session } => {
                if state
                    .sessions
                    .iter()
                    .any(|s| s.key() == session && state.preferences.applications.enabled(s.client))
                {
                    pulls.refresh(&session);
                    if let Some(source) = state.sessions.iter().find(|source| source.key() == session)
                        && source.git_branch.is_none()
                        && let Some(repository) = worktree_associations::repository_for(&state, source)
                    {
                        inventory.refresh(repository, true);
                    }
                }
            }
            Command::ReadUsageResets => {
                if !usage_resets.is_empty() {
                    continue;
                }
                state.usage_resets = crate::domain::usage::Resets {
                    generation: state.usage_resets.generation.saturating_add(1),
                    phase: crate::domain::usage::ResetPhase::Loading,
                    ..Default::default()
                };
                usage_resets.spawn(crate::agents::codex::usage_resets::read());
            }
            Command::ConversationHistory { .. } => unreachable!("normalized above"),
            Command::ResetHistory { key } => {
                chats.reset(&key);
                let history = state.history.entry(key).or_default();
                let generation = history.generation.saturating_add(1);
                *history = Arc::new(History {
                    generation,
                    ..Default::default()
                });
            }
            Command::ForgetHistory { client } => {
                chats.forget(client);
                state.pull_request_selection.remove(&client);
                state.history.retain(|key, _| key.client != client);
            }
            Command::FinishedSeen { completions } => {
                for (key, generation) in completions {
                    if state.unseen_finished.get(&key) == Some(&generation)
                        && state
                            .sessions
                            .iter()
                            .any(|s| s.key() == key && s.activity == Activity::Idle)
                    {
                        state.unseen_finished.remove(&key);
                    }
                }
            }
            Command::Observe {
                source,
                sessions,
                usage,
            } => {
                if stopped.contains(source) {
                    continue;
                }
                let usage_changed = source == "codex" && state.usage != usage;
                if source == "codex" {
                    state.usage = usage.clone();
                }
                match sessions {
                    Ok(mut sessions) => {
                        sessions.sort_by_key(Session::key);
                        if sources.get(source) == Some(&sessions)
                            && !state.agent_errors.contains_key(source)
                            && !usage_changed
                        {
                            continue;
                        }
                        let previous = &state.sessions;
                        let observed = sessions
                            .into_iter()
                            .map(|mut session| {
                                if !previous.iter().any(|s|s.key()==session.key()){ automation.restore(&mut session); }
                                if let Some(old) =
                                    previous.iter().find(|s| s.key() == session.key())
                                {
                                    let replayed_closed_request = session.pending_request().is_some_and(|request| {
                                        old.activities.iter().any(|activity| {
                                            matches!(activity, crate::domain::session_activity::SessionActivity::Request(previous)
                                                if previous.status != crate::domain::session_activity::RequestStatus::Pending
                                                    && previous.approval == request.approval
                                                    && previous.interaction == request.interaction)
                                        })
                                    });
                                    let previous = input_history::reconcile_echoes(old, &mut session);
                                    session.merge_previous(&previous);
                                    if session.approval().is_some() {
                                        session.activity = Activity::Confirmation;
                                    } else if replayed_closed_request
                                        && session.activity == Activity::Confirmation
                                        && !resolved.contains_key(&session.key())
                                    {
                                        session.activity = Activity::Working;
                                    }
                                }
                                session
                            })
                            .collect();
                        sources.insert(source, observed);
                        discovered = sources.values().flatten().cloned().collect();
                        discovered.sort_by_key(Session::key);
                        state.agent_errors.remove(source);
                    }
                    Err(e) => {
                        state.agent_errors.insert(source.into(), e);
                    }
                }
                state.discovery_error = (!state.agent_errors.is_empty()).then(|| {
                    state
                        .agent_errors
                        .values()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("; ")
                });
            }
            Command::AgentStopped { source, error } => {
                stopped.insert(source);
                agents.remove(source);
                for send in state.message_sends.values_mut() {
                    if send.session.starts_with(&format!("{source}:"))
                        && send.status == MessageStatus::Sending
                    {
                        send.status = MessageStatus::Failed(error.clone());
                    }
                }
                if let Some(sessions) = sources.get_mut(source) {
                    for session in sessions {
                        session.set_authoritative(false);
                        session.activity = Activity::Unknown;
                        if let Some(key) = session.approval_key() {
                            state
                                .submissions
                                .insert(key, Submission::Failed(error.clone()));
                        }
                    }
                }
                for (key, history) in &mut state.history {
                    if key.session.starts_with(&format!("{source}:")) {
                        let history = Arc::make_mut(history);
                        history.loading = false;
                        history.error = Some(error.clone());
                    }
                }
                discovered = sources.values().flatten().cloned().collect();
                discovered.sort_by_key(Session::key);
                state.agent_errors.insert(source.into(), error);
                state.discovery_error = Some(
                    state
                        .agent_errors
                        .values()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("; "),
                );
            }
            #[cfg(target_os = "linux")]
            Command::SetAnimation(enabled) => {
                state.preferences.animation = enabled;
                let _ = ui.try_send(crate::platform::Event::Platform(
                    crate::platform::PlatformCommand::Animation(enabled),
                ));
            }
            Command::SetApplicationEnabled { id, enabled } => {
                if state.preferences.applications.set_enabled(&id, enabled) {
                    let _ = ui.try_send(crate::platform::Event::Platform(
                        crate::platform::PlatformCommand::Applications(
                            state.preferences.applications.clone(),
                        ),
                    ));
                }
            }
            Command::Hook {
                key,
                session,
                target,
            } => {
                let mut session = *session;
                session.target = Some(target);
                state.hooks.insert(
                    key,
                    HookState {
                        session,
                        decision: None,
                    },
                );
            }
            Command::HookGone(key) => {
                state.hooks.remove(&key);
            }
            Command::CancelSession { agent, id } => {
                state
                    .hooks
                    .retain(|_, h| h.session.agent != agent || h.session.id != id);
            }
            Command::Interrupt { session } => {
                if matches!(
                    state.interrupts.get(&session),
                    Some(MessageStatus::Sending | MessageStatus::Sent)
                ) {
                    continue;
                }
                let current = state
                    .sessions
                    .iter()
                    .find(|s| {
                        s.key() == session
                            && s.agent == "codex"
                            && s.activity == Activity::Working
                            && s.approval().is_none()
                            && s.authoritative()
                            && state.preferences.applications.enabled(s.client)
                    })
                    .cloned();
                let status = if let Some(current) = current {
                    match agents.get(current.agent).map(|agent| {
                        agent.try_send(AgentCommand::Interrupt {
                            session: Box::new(current),
                        })
                    }) {
                        Some(Ok(())) => MessageStatus::Sending,
                        _ => MessageStatus::Failed("Agent connection is unavailable.".into()),
                    }
                } else {
                    MessageStatus::Failed(
                        "This session is no longer running or has no live connection.".into(),
                    )
                };
                state.interrupts.insert(session, status);
            }
            Command::Interrupted { session, result } => {
                if state.interrupts.get(&session) == Some(&MessageStatus::Sending) {
                    state.interrupts.insert(
                        session,
                        match result {
                            Ok(()) => MessageStatus::Sent,
                            Err(error) => MessageStatus::Failed(error),
                        },
                    );
                }
            }
            Command::SendMessage {
                id,
                session,
                text,
                images,
            } => {
                if state.message_sends.contains_key(&id) {
                    continue;
                }
                while state.message_sends.len() >= 256 {
                    let finished = state
                        .message_sends
                        .iter()
                        .find(|(_, send)| send.status != MessageStatus::Sending)
                        .map(|(id, _)| id.clone());
                    if let Some(id) = finished {
                        state.message_sends.remove(&id);
                    } else {
                        break;
                    }
                }
                let current = state.sessions.iter().find(|s| s.key() == session).cloned();
                let decoded_images = crate::domain::message_input::validate(&text, &images);
                let error = if decoded_images.is_err() {
                    Some("Enter a message or up to 4 images totaling at most 4 MB.")
                } else if current.is_none() {
                    Some("This session is no longer open.")
                } else if !state
                    .preferences
                    .applications
                    .enabled(current.as_ref().unwrap().client)
                {
                    Some("This application is hidden in monitor settings.")
                } else if !current.as_ref().unwrap().can_send_message() {
                    Some("No live message connection to this session. Open it in the agent app.")
                } else if state.message_sends.len() >= 256 {
                    Some("Message queue is busy. Try again later.")
                } else {
                    None
                };
                let pending_text = error.is_none().then(|| text.clone());
                let status = if let Some(error) = error {
                    MessageStatus::Failed(error.into())
                } else if let Some(current) = current {
                    match agents.get(current.agent).map(|agent| {
                        agent.try_send(AgentCommand::SendMessage {
                            images,
                            id: id.clone(),
                            session: Box::new(current),
                            text,
                        })
                    }) {
                        Some(Ok(())) => MessageStatus::Sending,
                        _ => MessageStatus::Failed("Agent message queue is unavailable.".into()),
                    }
                } else {
                    unreachable!()
                };
                if status == MessageStatus::Sending {
                    if let Some(text) = pending_text {
                        inputs.message_with_images(
                            &id,
                            &session,
                            text,
                            decoded_images.unwrap_or_default(),
                        );
                    }
                }
                state
                    .message_sends
                    .insert(id, MessageSend { session, status });
            }
            Command::MessageSent {
                id,
                session,
                result,
            } => {
                if let Some(send) = state.message_sends.get_mut(&id)
                    && send.session == session
                    && send.status == MessageStatus::Sending
                {
                    if let Some(message) = inputs.message_result(&id, &session, result.is_ok()) {
                        input_history::record(&mut discovered, &mut sources, &session, message);
                    }
                    send.status = match result {
                        Ok(()) => MessageStatus::Sent,
                        Err(error) => MessageStatus::Failed(error),
                    };
                }
            }
            Command::RememberAutoAllow { session } => {
                if auto_allow::ENABLED
                    && state.sessions.iter().any(|current| {
                        current.key() == session.key()
                            && current.approval() == session.approval()
                            && current.interaction() == session.interaction()
                            && current.authoritative()
                            && current.approval().is_some_and(|a| a.expires > now())
                            && !current.approval_key().is_some_and(|key| {
                                matches!(
                                    state.submissions.get(&key),
                                    Some(Submission::Sending | Submission::Reconciling)
                                )
                            })
                    })
                {
                    if automation.remember(&session).await {
                        if let Some(key) = session.approval_key() {
                            if matches!(state.submissions.get(&key), Some(Submission::Failed(_))) {
                                state.submissions.remove(&key);
                            }
                        }
                    } else {
                        if let Some(key) = session.approval_key() {
                            state.submissions.insert(
                                key,
                                Submission::Failed(automation.error.clone().unwrap_or_else(|| {
                                    "This request cannot be allowed automatically.".into()
                                })),
                            );
                        }
                    }
                }
            }
            Command::RemoveAutoAllow { session, rule } => {
                automation.remove(&session, &rule).await;
            }
            Command::Submit { session, response } => {
                if let Some(current) = state
                    .sessions
                    .iter()
                    .find(|s| {
                        s.key() == session.key()
                            && s.approval().is_some()
                            && s.approval() == session.approval()
                            && s.interaction() == session.interaction()
                            && s.authoritative()
                            && s.approval().is_some_and(|a| a.expires > now())
                    })
                    .cloned()
                {
                    let key = current.approval_key().unwrap();
                    if !matches!(
                        state.submissions.get(&key),
                        Some(Submission::Sending | Submission::Reconciling)
                    ) && valid_response(&current, &response)
                    {
                        if let Some(hook) = state.hooks.get_mut(&current.approval().unwrap().id) {
                            if hook.decision.is_none() {
                                inputs.answer(&current, &response);
                                hook.decision = Some(response);
                                state.submissions.insert(key, Submission::Sending);
                            }
                        } else {
                            let Some(agent) = agents.get(current.agent) else {
                                continue;
                            };
                            match agent.try_reserve() {
                                Ok(permit) => {
                                    inputs.answer(&current, &response);
                                    state.submissions.insert(key, Submission::Sending);
                                    permit.send(AgentCommand::Respond {
                                        session: Box::new(current),
                                        response,
                                    });
                                }
                                Err(_) => {
                                    state.submissions.insert(
                                        key,
                                        Submission::Failed(
                                            "Agent queue is busy. Try again.".into(),
                                        ),
                                    );
                                }
                            }
                        }
                    }
                }
            }
            Command::Delivery {
                key,
                approval,
                delivery,
            } => {
                if let Some(message) = inputs.answer_result(&key, &approval, &delivery) {
                    automation.confirmed(&key, &message).await;
                    for hook in state
                        .hooks
                        .values_mut()
                        .filter(|hook| hook.session.key() == key && !message.id.starts_with("monitor-auto-allow:"))
                    {
                        hook.session.upsert_activity(
                            crate::domain::session_activity::SessionActivity::Message(
                                message.clone(),
                            ),
                        );
                    }
                    input_history::record(&mut discovered, &mut sources, &key, message);
                }
                if let Some(session) = state
                    .sessions
                    .iter()
                    .find(|s| s.key() == key && s.approval() == Some(&approval))
                {
                    let request = session.approval_key().unwrap();
                    if delivery == crate::agents::interaction::Delivery::Confirmed {
                        resolved.insert(key, approval);
                        state.submissions.remove(&request);
                    } else if delivery == crate::agents::interaction::Delivery::Uncertain {
                        state.submissions.insert(request, Submission::Reconciling);
                    } else {
                        state.submissions.insert(
                            request,
                            Submission::Failed(
                                "Could not send the answer. The request may have changed.".into(),
                            ),
                        );
                    }
                }
            }
            Command::Passive(content) => {
                state.notices.push(Notice {
                    id: state.revision,
                    content,
                });
                if state.notices.len() > 64 {
                    state.notices.remove(0);
                }
            }
            Command::Refresh => {
                for agent in agents.values() {
                    let _ = agent.try_send(AgentCommand::Refresh);
                }
            }
            Command::ShowWindow => {
                let _ = ui.try_send(crate::platform::Event::Toggle);
            }
            Command::ActivateApplication(key) => {
                if let Some(session) = state.sessions.iter().find(|s| s.key() == key) {
                    let _ = ui.try_send(crate::platform::Event::Platform(
                        crate::platform::PlatformCommand::ActivateApplication {
                            client: session.client,
                            target: session.open_target(),
                        },
                    ));
                }
            }
            Command::Open(key) => {
                if let Some(target) = state
                    .sessions
                    .iter()
                    .find(|s| s.key() == key)
                    .and_then(Session::open_target)
                {
                    let _ = ui.try_send(crate::platform::Event::Platform(
                        crate::platform::PlatformCommand::Open(target),
                    ));
                }
            }
            Command::History { key, cursor, generation } => {
                if let Some(source) = state.history_source(&key.session) {
                    let anchor = history_anchor.or_else(|| (!conversation_request).then(|| {
                        crate::domain::history::Anchor {
                            message_id: None,
                            text: source.last_message().to_owned(),
                            images: source.images().iter().map(|image| image.id.clone()).collect(),
                            role: crate::domain::session_activity::MessageRole::Agent,
                        }
                    }));
                    chats.conversation(
                        &mut state, key, source, generation, cursor, anchor,
                        history_count, !conversation_request,
                    );
                }
            }
            Command::HistoryObserved { .. } => unreachable!("normalized above"),
            Command::HistoryPageObserved {
                key,
                generation,
                page,
            } => {
                if let Some(h) = state.history.get_mut(&key)
                    && h.generation == generation
                    && h.loading
                {
                    let h = Arc::make_mut(h);
                    h.loading = false;
                    if let Some(oldest) = page.messages.first() {
                        h.cursor = Some(oldest.cursor.clone());
                    }
                    h.messages.splice(0..0, page.messages);
                    h.exhausted = page.exhausted;
                    h.error = page.error;
                    // Keep the most recently requested history page's images.
                    let mut image_bytes = 0;
                    for message in &mut h.messages {
                        image_bytes += message.images.iter().map(|i| i.data.len()).sum::<usize>();
                        if image_bytes > 40 * 1024 * 1024 {
                            message.images.clear();
                        }
                    }
                }
            }
            Command::Telegram(event) => {
                let _ = telegram.try_send(event);
            }
            Command::TelegramObserved(status) => {
                if state.telegram == status {
                    continue;
                }
                state.telegram = status;
            }
            #[cfg(target_os = "macos")]
            Command::Platform(effect) => {
                let _ = ui.try_send(crate::platform::Event::Platform(effect));
            }
            Command::IntegrationsObserved { rows, busy, note } => {
                state.integrations = rows;
                state.integration_busy = busy;
                state.integration_note = note;
            }
            Command::RepositoryAction(request) => {
                repository_actions.request(&mut state, request, &mut inventory)
            }
            Command::Repository { path, add } => {
                repositories.change(path, add).await;
                state.repositories = repositories.entries.clone();
                state.repositories_error = repositories.error.clone();
            }
            Command::PreferencesObserved(mut preferences) => {
                // Persistence acknowledgements must not overwrite newer application commands.
                if preferences_loaded {
                    preferences.applications = state.preferences.applications.clone();
                }
                preferences_loaded = true;
                state.preferences = preferences;
            }
            Command::Shutdown => {
                state.stopping = true;
                state.hooks.clear();
            }
        }
        if preferences_loaded
            && state
                .preferences
                .applications
                .observe(discovered.iter().map(|s| s.client))
        {
            let _ = ui.try_send(crate::platform::Event::Platform(
                crate::platform::PlatformCommand::Applications(
                    state.preferences.applications.clone(),
                ),
            ));
        }
        state.sessions = discovered.clone();
        for session in &mut state.sessions {
            if let Some(approval) = resolved.get(&session.key()) {
                if session.approval() == Some(approval) {
                    session.settle_request(
                        approval,
                        crate::domain::session_activity::RequestStatus::Answered,
                    );
                }
                if session.activity == Activity::Confirmation && session.approval().is_none() {
                    session.activity = Activity::Working;
                }
            }
        }
        resolved.retain(|key, approval| {
            discovered.iter().any(|s| {
                s.key() == *key
                    && (s.approval() == Some(approval)
                        || (s.approval().is_none() && s.activity == Activity::Confirmation))
            })
        });
        inputs.retain(&state);
        let now = now();
        for hook in state.hooks.values().filter(|h| {
            h.decision.is_none() && h.session.approval().is_some_and(|a| a.expires > now)
        }) {
            if let Some(s) = state
                .sessions
                .iter_mut()
                .find(|s| s.key() == hook.session.key())
            {
                s.set_approval(hook.session.approval().cloned());
                s.set_interaction(hook.session.interaction().clone());
                s.activity = Activity::Confirmation;
                s.connection = crate::domain::session::ConnectionState::live(false);
            } else {
                state.sessions.push(hook.session.clone());
            }
        }
        state.prune_history();
        chats.reconcile(&mut state);
        chats.drive(&mut state, &agents);
        let active: HashSet<_> = state
            .sessions
            .iter()
            .filter_map(Session::approval_key)
            .collect();
        state.submissions.retain(|key, _| active.contains(key));
        state.interrupts.retain(|key, _| {
            state.sessions.iter().any(|s| {
                s.key() == *key && s.activity == Activity::Working && s.approval().is_none()
            })
        });
        inventory.observe(&state.repositories);
        state.repository_inventory = inventory.state();
        pulls.observe(&state.sessions, &state.preferences);
        state.pull_requests = pulls.state();
        automation.dispatch(&mut state, &agents, &mut inputs);
        state.auto_allow = automation.rules();
        state.auto_allow_error = automation.error.clone();
        state.reconcile_finished(&previous_sessions);
        state.revision += 1;
        publish(&published, &mut state, &github);
        if state.stopping {
            break;
        }
    }
}
fn valid_response(session: &Session, response: &Response) -> bool {
    let interaction = session.interaction();
    match response {
        Response::Action(id) => interaction.actions.iter().any(|a| a.id == *id),
        Response::Answers(answers) => interaction.valid_answers(answers),
    }
}
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn hook_session(
    content: &core::Notification,
    event: &serde_json::Value,
    owner: Option<&Owner>,
    key: &str,
) -> Session {
    let agent = if event["_agent"] == "claude" {
        "claude"
    } else {
        "codex"
    };
    {
        let mut __session = Session {
            agent,
            id: event["session_id"].as_str().unwrap_or(key).into(),
            title: content.title.clone(),
            cwd: event["cwd"]
                .as_str()
                .map(Into::into)
                .unwrap_or_else(core::home),
            workspace: None,
            git_branch: None,
            model: None,
            model_display_name: None,
            reasoning_effort: None,
            updated_at: now() as i64,
            client: if owner.is_some_and(|o| o.2 == "vscode") {
                Client::VSCode
            } else {
                Client::Terminal
            },
            activity: Activity::Confirmation,
            target: Some(content.target.clone()),
            connection: if true {
                crate::domain::session::ConnectionState::live(true)
            } else {
                Default::default()
            },
            activities: Default::default(),
        };
        __session.seed_snapshot(
            String::new(),
            vec![],
            None,
            Some(Approval {
                id: key.into(),
                body: content.body.clone(),
                expires: now() + core::WAIT.as_secs(),
                can_allow: true,
            }),
            Interaction {
                command: event["tool_input"]["command"].as_str().map(str::to_owned),
                ..if event["_test_extended_choices"] == true {
                    Interaction {
                        actions: [
                            ("allow", "Allow once"),
                            ("test:always", "Allow always"),
                            ("test:deny", "Deny"),
                        ]
                        .into_iter()
                        .map(|(id, label)| crate::domain::interaction::Action {
                            id: id.into(),
                            label: label.into(),
                            detail: if id == "test:always" {
                                event["_test_always_command"]
                                    .as_str()
                                    .unwrap_or_default()
                                    .into()
                            } else {
                                String::new()
                            },
                        })
                        .collect(),
                        ..Interaction::default()
                    }
                } else {
                    Interaction::allow()
                }
            },
        );
        __session
    }
}

#[cfg(test)]
mod tests;
