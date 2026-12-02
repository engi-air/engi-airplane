//! Validated UI input translated into existing monitor commands.
use crate::{
    actors::monitor::{self, Command, State},
    domain::{interaction::Response, session::Session},
};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};

fn history_page_size() -> usize {
    5
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub(super) enum Input {
    RepositoryAction {
        request: crate::domain::repository_action::Request,
    },
    RepositorySuggestions {
        query: String,
    },
    Repository {
        path: String,
        add: bool,
    },
    Closed,
    Resync,
    Settings,
    Preference {
        name: String,
        enabled: Option<bool>,
        application: Option<String>,
        key_code: Option<u16>,
        modifiers: Option<u64>,
        characters: Option<String>,
    },
    Telegram {
        action: String,
        token: Option<String>,
    },
    Web {
        control: crate::web::Control,
    },
    OpenUrl {
        url: String,
    },
    Pin,
    CloseMenu,
    Project,
    Release,
    Resize {
        height: f64,
    },
    PullRequestDetails { session: String, #[serde(default)] force: bool },
    RefreshPullRequest {
        session: String,
    },
    ReadUsageResets,
    History {
        session: String,
        anchor: Option<String>,
        #[serde(default = "history_page_size")]
        count: usize,
    },
    Latest {
        session: String,
    },
    Quit,
    RememberAutoAllow {
        session: String,
        context: String,
    },
    RemoveAutoAllow {
        session: String,
        rule: String,
    },
    Respond {
        session: String,
        context: String,
        action: String,
    },
    Answers {
        session: String,
        context: String,
        answers: BTreeMap<String, Vec<String>>,
    },
    Message {
        #[serde(default)]
        images: Vec<String>,
        session: String,
        id: String,
        text: String,
    },
    Interrupt {
        session: String,
    },
    Seen {
        session: String,
        generation: u64,
    },
    Open {
        session: String,
    },
    ActivateApplication {
        session: String,
    },
}
fn current(state: &State, key: &str) -> Result<Session, String> {
    state
        .sessions
        .iter()
        .find(|s| s.key() == key && state.preferences.applications.enabled(s.client))
        .cloned()
        .ok_or_else(|| "This session is no longer available.".into())
}
pub(super) fn command(state: &State, input: Input) -> Result<Command, String> {
    Ok(match input {
        Input::RepositoryAction { request } => Command::RepositoryAction(request),
        Input::Repository { path, add } => {
            if path.is_empty() || path.len() > 4096 {
                return Err("Invalid repository path".into());
            }
            Command::Repository { path, add }
        }
        Input::RepositorySuggestions { .. }
        | Input::Closed
        | Input::Resync
        | Input::Settings
        | Input::Web { .. }
        | Input::OpenUrl { .. }
        | Input::Pin
        | Input::CloseMenu
        | Input::Project
        | Input::Release
        | Input::Resize { .. } => return Err("This is a window presentation command.".into()),
        Input::Preference {
            name,
            enabled,
            application,
            key_code,
            modifiers,
            characters,
        } => {
            use crate::macos::bridge::PlatformCommand as P;
            Command::Platform(match name.as_str() {
                "login" => P::Login(enabled.ok_or("Missing preference value")?),
                "animation" => P::Animation(enabled.ok_or("Missing preference value")?),
                "application" => {
                    let mut apps = state.preferences.applications.clone();
                    let id = application.ok_or("Missing application")?;
                    if !apps.list().iter().any(|a| a.id == id) {
                        return Err("Unknown application".into());
                    }
                    apps.set_enabled(&id, enabled.ok_or("Missing preference value")?);
                    P::Applications(apps)
                }
                "setup" => P::Setup(true),
                "loginSettings" => P::LoginSettings,
                "shortcutClear" => P::Shortcut(None),
                "shortcut" => {
                    let shortcut = crate::macos::hotkey::Shortcut::from_event(
                        key_code.ok_or("Missing key")?,
                        objc2_app_kit::NSEventModifierFlags::from_bits_retain(
                            modifiers.ok_or("Missing modifiers")? as usize,
                        ),
                        characters.as_deref().unwrap_or(""),
                    );
                    P::Shortcut(Some(
                        shortcut.ok_or("Use Command, Option or Control with a key")?,
                    ))
                }
                _ => return Err("Unknown preference".into()),
            })
        }
        Input::Telegram { action, token } => Command::Telegram(match action.as_str() {
            "connect" => crate::actors::human::telegram::Event::Connect(
                token
                    .filter(|t| !t.trim().is_empty())
                    .ok_or("Paste your bot token")?,
            ),
            "begin" => crate::actors::human::telegram::Event::BeginSetup,
            "cancel" => crate::actors::human::telegram::Event::CancelSetup,
            "disconnect" => crate::actors::human::telegram::Event::Disconnect,
            "test" => crate::actors::human::telegram::Event::Test,
            _ => return Err("Unknown Telegram action".into()),
        }),
        Input::PullRequestDetails { session, force } => {
            if state.pull_request_url(&session).is_none() { return Err("This session has no pull request".into()); }
            Command::ReadPullRequestDetails { session, force, client: monitor::HistoryClient::Window }
        }
        Input::RefreshPullRequest { session } => Command::RefreshPullRequest {
            session: current(state, &session)?.key(),
        },
        Input::ReadUsageResets => Command::ReadUsageResets,
        Input::Quit => Command::Shutdown,
        Input::Latest { session } => {
            current(state, &session).or_else(|_| {
                state
                    .history_source(&session)
                    .filter(|_| !state.sessions.iter().any(|s| s.key() == session))
                    .ok_or_else(|| "This saved session is no longer available.".to_owned())
            })?;
            Command::ResetHistory {
                key: monitor::HistoryKey::window(session),
            }
        }
        Input::History {
            session,
            anchor,
            count,
        } => {
            if !(1..=5).contains(&count) {
                return Err("History page size must be between 1 and 5.".into());
            }
            let value = current(state, &session).or_else(|_| {
                state
                    .history_source(&session)
                    .filter(|_| !state.sessions.iter().any(|s| s.key() == session))
                    .ok_or_else(|| "This saved session is no longer available.".to_owned())
            })?;
            let key = monitor::HistoryKey::window(session);
            if !state.can_resolve_history_anchor(&key, &value, anchor.as_deref()) {
                return Err("The visible history boundary changed. Return to the latest message and retry.".into());
            }
            let history = state.history.get(&key);
            if history.is_some_and(|h| !h.can_load(count)) {
                return Err("History is already loading or exhausted.".into());
            }
            Command::ConversationHistory {
                generation: history.map_or(1, |h| h.generation.saturating_add(1)),
                key,
                anchor,
                count,
            }
        }
        Input::RememberAutoAllow { session, context } => {
            let s = current(state, &session)?;
            if monitor::auto_allow::context(&s).as_deref() != Some(context.as_str())
                || !monitor::auto_allow::eligible(&s)
            {
                return Err("This request cannot be allowed automatically.".into());
            }
            Command::RememberAutoAllow {
                session: Box::new(s),
            }
        }
        Input::RemoveAutoAllow { session, rule } => {
            let s = current(state, &session)?;
            Command::RemoveAutoAllow {
                session: s.key(),
                rule,
            }
        }
        Input::Respond {
            session,
            context,
            action,
        } => {
            let s = current(state, &session)?;
            if s.approval_key().as_deref() != Some(context.as_str())
                || !s.interaction().actions.iter().any(|a| a.id == action)
            {
                return Err("This request has changed.".into());
            }
            Command::Submit {
                session: Box::new(s),
                response: Response::Action(action),
            }
        }
        Input::Answers {
            session,
            context,
            answers,
        } => {
            let s = current(state, &session)?;
            if s.approval_key().as_deref() != Some(context.as_str())
                || !s.interaction().valid_answers(&answers)
            {
                return Err("Complete the current question before sending.".into());
            }
            Command::Submit {
                session: Box::new(s),
                response: Response::Answers(answers),
            }
        }
        Input::Message {
            session,
            id,
            text,
            images,
        } => {
            current(state, &session)?;
            Command::SendMessage {
                id,
                session,
                text,
                images,
            }
        }
        Input::Interrupt { session } => {
            current(state, &session)?;
            Command::Interrupt { session }
        }
        Input::ActivateApplication { session } => {
            current(state, &session)?;
            Command::ActivateApplication(session)
        }
        Input::Open { session } => {
            current(state, &session)?;
            Command::Open(session)
        }
        Input::Seen {
            session,
            generation,
        } => Command::FinishedSeen {
            completions: HashMap::from([(session, generation)]),
        },
    })
}
