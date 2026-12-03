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

/// Stop reconnecting to this conversation. Its saved history stays available for Resume.
pub(crate) fn leave(session: &Session) -> Result<()> {
    ensure!(
        session.agent == "codex" && session.client == Client::Monitor,
        "Only Engi conversations can be left"
    );
    leave_at(&registry_path(), &session.id)
}

fn leave_at(path: &Path, id: &str) -> Result<()> {
    let _lock = REGISTRY_LOCK
        .lock()
        .map_err(|_| anyhow::anyhow!("Conversation registry is busy"))?;
    let mut conversations = read_registry(path)?;
    ensure!(
        conversations
            .iter()
            .any(|conversation| conversation.id == id),
        "This Engi conversation is no longer open"
    );
    conversations.retain(|conversation| conversation.id != id);
    save_registry(path, &conversations)
}

pub(super) fn ids() -> Result<HashSet<String>> {
    Ok(read_registry(&registry_path())?
        .into_iter()
        .map(|c| c.id)
        .collect())
}

pub(super) fn include_sessions(sessions: &mut Vec<Session>) -> Result<()> {
    include_sessions_from(&crate::app::core::codex_home(), &registry_path(), sessions)
}

fn include_sessions_from(home: &Path, path: &Path, sessions: &mut Vec<Session>) -> Result<()> {
    let records = read_registry(path)?;
    let ids = records.iter().map(|c| c.id.clone()).collect();
    let stored = read_open(home, &ids)?;
    for record in records {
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
                reasoning_effort: None,
                updated_at: 0,
                client: Client::Monitor,
                activity: Activity::Unknown,
                target: None,
                connection: Default::default(),
                activities: Default::default(),
            });
        session.client = Client::Monitor;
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
pub(crate) fn create(cwd: &Path) -> Result<String> {
    open_at_with_images_mode(&registry_path(), cwd, None, None, &[], true)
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
                    .find(|c| c.cwd == cwd)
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
    let result = super::app_server::open_managed(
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
            if !conversations.iter().any(|c| c.id == id) {
                conversations.push(Conversation {
                    id: id.clone(),
                    cwd: cwd.to_owned(),
                    model: result["model"].as_str().map(str::to_owned),
                    title: thread["name"]
                        .as_str()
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
            })
            .collect();
        save_registry(&path, &conversations).unwrap();
        leave_at(&path, "one").unwrap();
        let records = read_registry(&path).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].id, "two");
        assert!(leave_at(&path, "missing").is_err());
        let mut sessions = vec![];
        include_sessions_from(directory.path(), &path, &mut sessions).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, "two");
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
        };
        save_registry(&path, &[record]).unwrap();
        let restored = read_registry(&path).unwrap();
        assert_eq!(restored[0].id, "thread-1");
        assert_eq!(restored[0].cwd, directory.path());
        let mut sessions = vec![];
        include_sessions_from(directory.path(), &path, &mut sessions).unwrap();
        assert_eq!(
            sessions.len(),
            1,
            "Empty conversations must survive without a terminal or transcript"
        );
        assert_eq!(sessions[0].client, Client::Monitor);
        assert!(
            !sessions[0].can_send_message(),
            "Wait for a live daemon connection"
        );
        fs::write(&path, b"invalid").unwrap();
        assert!(read_registry(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"invalid");
    }
}
