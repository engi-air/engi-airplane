//! Authenticated browser settings commands; no arbitrary IPC/config-file access.
use super::*;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    ReadSource { session: String, target: String },
    RepositorySuggestions {
        query: String,
    },
    Repository {
        path: String,
        add: bool,
    },
    Animation {
        enabled: bool,
    },
    Application {
        id: String,
        enabled: bool,
    },
    Login {
        enabled: bool,
    },
    Setup,
    NewConversation { directory: String, name: Option<String>, color: Option<String>, model: Option<String>, reasoning: Option<String> },
    AgentModels,
    Github { operation: String, token: Option<String> },
    Linear { operation: String, token: Option<String> },
    LinearOauth { client_id: Option<String> },
    Telegram {
        operation: String,
        token: Option<String>,
    },
    Web {
        control: WebAction,
    },
}
// Tokens must never enter debug/error logs.
impl std::fmt::Debug for Action {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Settings")
            .field(&std::mem::discriminant(self))
            .finish()
    }
}
#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum WebAction {
    Status,
    Pair,
    Stop,
    Revoke { id: u64 },
    Cloudflare,
    Ngrok { token: Option<String> },
    Tuna { token: Option<String> },
}
fn command(state: &monitor::State, action: Action) -> Result<Command> {
    Ok(match action {
        Action::ReadSource { .. } => bail!("Source preview requires an asynchronous worker"),
        Action::RepositorySuggestions { .. } => {
            bail!("Folder lookup requires an asynchronous worker")
        }
        Action::Repository { path, add } => {
            anyhow::ensure!(
                !path.is_empty() && path.len() <= 4096,
                "Invalid repository path"
            );
            Command::Repository { path, add }
        }
        Action::Application { id, enabled } => {
            anyhow::ensure!(
                state
                    .preferences
                    .applications
                    .list()
                    .iter()
                    .any(|app| app.id == id),
                "Unknown application"
            );
            Command::SetApplicationEnabled { id, enabled }
        }
        Action::Animation { enabled } => {
            #[cfg(target_os = "macos")]
            {
                Command::Platform(crate::macos::bridge::PlatformCommand::Animation(enabled))
            }
            #[cfg(target_os = "linux")]
            {
                Command::SetAnimation(enabled)
            }
        }
        Action::Login { enabled } => {
            #[cfg(target_os = "macos")]
            {
                Command::Platform(crate::macos::bridge::PlatformCommand::Login(enabled))
            }
            #[cfg(not(target_os = "macos"))]
            {
                let _ = enabled;
                bail!("Change launch-at-login settings on the host computer")
            }
        }
        Action::Setup => {
            #[cfg(target_os = "macos")]
            {
                Command::Platform(crate::macos::bridge::PlatformCommand::Setup(true))
            }
            #[cfg(not(target_os = "macos"))]
            {
                bail!("Set up agents on the host computer")
            }
        }
        Action::Telegram { operation, token } => {
            use crate::actors::human::telegram::Event;
            Command::Telegram(match operation.as_str() {
                "connect" => {
                    let token = token.unwrap_or_default().trim().to_owned();
                    anyhow::ensure!(
                        !token.is_empty() && token.len() <= 4096,
                        "Paste a valid bot token"
                    );
                    Event::Connect(token)
                }
                "begin" => Event::BeginSetup,
                "cancel" => Event::CancelSetup,
                "disconnect" => Event::Disconnect,
                "test" => Event::Test,
                _ => bail!("Unknown Telegram action"),
            })
        }
        Action::AgentModels => bail!("Model discovery requires the monitor worker"),
        Action::NewConversation { .. } => bail!("New conversations require the monitor worker"),
        Action::LinearOauth { .. } => bail!("Linear OAuth requires the monitor worker"),
        Action::Linear { .. } => bail!("Linear settings require an asynchronous worker"),
        Action::Github { .. } => bail!("GitHub settings require an asynchronous worker"),
        Action::Web { .. } => bail!("Web settings require the resident controller"),
    })
}
pub(super) async fn apply(context: &ContextState, action: Action) -> Result<Value> {
    apply_monitor(&context.monitor, action).await
}
pub(super) async fn apply_monitor(monitor: &monitor::Handle, action: Action) -> Result<Value> {
    if matches!(&action, Action::AgentModels) {
        return tokio::task::spawn_blocking(crate::agents::codex::managed::models).await
            .context("Model discovery worker stopped")?;
    }
    if let Action::NewConversation { directory, name, color, model, reasoning } = action {
        anyhow::ensure!(!directory.trim().is_empty() && directory.len() <= 4096 && !directory.contains('\0'), "Choose a valid folder");
        let (reply, result) = tokio::sync::oneshot::channel();
        monitor.enqueue(Command::NewConversation { directory, name, color, model, reasoning, reply }).await.map_err(anyhow::Error::msg)?;
        let created = result.await.context("Conversation worker stopped")?.map_err(anyhow::Error::msg)?;
        return Ok(json!({"session": format!("codex:{}", created.id), "colorError": created.color_error}));
    }
    if let Action::LinearOauth { client_id } = action {
        anyhow::ensure!(client_id.as_ref().is_none_or(|value| value.len() <= 256), "Invalid Linear OAuth Client ID");
        let (reply, result) = tokio::sync::oneshot::channel();
        monitor.enqueue(Command::LinearOAuth { client_id, reply }).await.map_err(anyhow::Error::msg)?;
        let status = result.await.context("Linear sign-in worker stopped")?.map_err(anyhow::Error::msg)?;
        return Ok(json!({"linear":status}));
    }
    if let Action::Linear { operation, token } = action {
        anyhow::ensure!(matches!(operation.as_str(), "connect" | "disconnect" | "cancel"), "Unknown Linear action");
        anyhow::ensure!(token.as_ref().is_none_or(|value| value.len() <= 4096), "Invalid Linear API key");
        let (reply, result) = tokio::sync::oneshot::channel();
        monitor.enqueue(Command::LinearConnection { operation, token, reply }).await.map_err(anyhow::Error::msg)?;
        let status = result.await.context("Linear connection worker stopped")?.map_err(anyhow::Error::msg)?;
        return Ok(json!({"linear":status}));
    }
    if let Action::Github { operation, token } = action {
        anyhow::ensure!(matches!(operation.as_str(), "connect" | "import" | "disconnect"), "Unknown GitHub action");
        anyhow::ensure!(token.as_ref().is_none_or(|token| token.len() <= 4096), "Invalid GitHub token");
        let (reply, response) = tokio::sync::oneshot::channel();
        monitor.enqueue(Command::GitHub { operation, token, reply }).await.map_err(anyhow::Error::msg)?;
        let status = response.await.context("GitHub settings worker stopped")?.map_err(anyhow::Error::msg)?;
        return Ok(json!({"github":status}));
    }
    if let Action::ReadSource { session, target } = action {
        let state = monitor.snapshot();
        let source = state.history_source(&session).context("Conversation is no longer available")?;
        anyhow::ensure!(state.preferences.applications.enabled(source.client), "Conversation is unavailable");
        let directory = source.working_directory().to_owned();
        let mut roots = vec![directory.clone()];
        roots.extend(state.repositories.iter().map(|repo| std::path::PathBuf::from(&repo.path)));
        roots.extend(state.repository_inventory.iter().flat_map(|repo| &repo.worktrees).map(|tree| std::path::PathBuf::from(&tree.path)));
        let preview = tokio::task::spawn_blocking(move || crate::app::source_files::read(&directory, &roots, &target)).await.context("Source reader stopped")??;
        return serde_json::to_value(preview).context("Could not encode source preview");
    }
    if let Action::RepositorySuggestions { query } = action {
        let paths = crate::app::repositories::suggestions(query.clone()).await?;
        return Ok(json!({"query":query,"paths":paths}));
    }
    if let Action::Web { control } = action {
        let control = match control {
            WebAction::Status => Control::Status,
            WebAction::Pair => Control::Pair,
            WebAction::Stop => Control::Stop,
            WebAction::Revoke { id } => Control::Revoke { id },
            WebAction::Cloudflare => Control::TunnelStart,
            WebAction::Ngrok { token: Some(token) } => {
                tunnel::validate_ngrok_token(token.trim())?;
                Control::NgrokConfigure { token }
            }
            WebAction::Ngrok { token: None } => Control::NgrokStart,
            WebAction::Tuna { token: Some(token) } => {
                tuna::validate_key(token.trim())?;
                Control::TunaConfigure { token }
            }
            WebAction::Tuna { token: None } => Control::TunaStart,
        };
        // Same local controller/mailbox used by the native settings human actor.
        // The whitelist above intentionally excludes Dev and arbitrary bind addresses.
        let mut report = tokio::task::spawn_blocking(move || {
            crate::app::ipc::request(&crate::app::ipc::Request::Web { action: control })
        })
        .await
        .context("Settings worker stopped")??;
        if let Some(links) = report["pairingLinks"].as_array() {
            let matrices: Vec<_> = links
                .iter()
                .take(16)
                .map(|link| {
                    link.as_str()
                        .filter(|link| link.len() <= 4096)
                        .and_then(|link| qrcode::QrCode::new(link).ok())
                        .map(|code| {
                            let width = code.width();
                            let cells = code.to_colors();
                            (0..width)
                                .map(|y| {
                                    (0..width)
                                        .map(|x| {
                                            if cells[y * width + x] == qrcode::Color::Dark {
                                                '1'
                                            } else {
                                                '0'
                                            }
                                        })
                                        .collect::<String>()
                                })
                                .collect::<Vec<_>>()
                        })
                })
                .collect();
            report["qrMatrices"] = json!(matrices);
        }
        report.as_object_mut().map(|map| map.remove("qr"));
        return Ok(report);
    }
    let command = command(&monitor.snapshot(), action)?;
    monitor
        .enqueue(command)
        .await
        .map_err(anyhow::Error::msg)?;
    Ok(json!({"accepted":true}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repository_commands_route_through_the_monitor() {
        let state = monitor::State::default();
        assert!(matches!(
            command(
                &state,
                Action::Repository {
                    path: "/host/repo".into(),
                    add: true
                }
            ),
            Ok(Command::Repository { add: true, .. })
        ));
        assert!(
            command(
                &state,
                Action::Repository {
                    path: "".into(),
                    add: true
                }
            )
            .is_err()
        );
        let mut state = state;
        state
            .repositories
            .push(crate::domain::repository::Repository {
                name: "demo".into(),
                path: "/host/repo".into(),
            });
        let projected = crate::actors::human::settings::project(&state);
        assert_eq!(projected["repositories"][0]["path"], "/host/repo");
    }
    #[test]
    fn settings_reject_unknown_apps_actions_and_private_server_controls() {
        assert!(
            command(
                &monitor::State::default(),
                Action::Application {
                    id: "missing".into(),
                    enabled: true
                }
            )
            .is_err()
        );
        assert!(
            command(
                &monitor::State::default(),
                Action::Telegram {
                    operation: "unknown".into(),
                    token: None
                }
            )
            .is_err()
        );
        assert!(
            command(
                &monitor::State::default(),
                Action::Telegram {
                    operation: "connect".into(),
                    token: Some(" ".into())
                }
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<Action>(
                json!({"action":"web","control":{"operation":"dev","directory":"/private"}})
            )
            .is_err()
        );
        assert!(
            serde_json::from_value::<Action>(
                json!({"action":"web","control":{"operation":"start","listen":"0.0.0.0:80"}})
            )
            .is_err()
        );
    }
    #[test]
    fn settings_debug_redacts_tokens() {
        let action = Action::Telegram {
            operation: "connect".into(),
            token: Some("private-token".into()),
        };
        assert!(!format!("{action:?}").contains("private-token"));
    }
}
