//! Monitor-owned session pins, shared by desktop and paired browsers.
use super::State;
use anyhow::{Context, Result, ensure};
use std::path::PathBuf;

pub(super) struct Store {
    path: Option<PathBuf>,
    pub entries: Vec<String>,
}
impl Store {
    pub async fn load() -> Self {
        #[cfg(not(test))]
        let path = Some(crate::app::core::state_home().join("pinned-sessions.json"));
        #[cfg(test)]
        let path = None;
        Self::load_from(path).await
    }

    async fn load_from(path: Option<PathBuf>) -> Self {
        let source = path.clone();
        let entries = tokio::task::spawn_blocking(move || -> Result<Vec<String>> {
            let Some(path) = source.filter(|path| path.exists()) else {
                return Ok(Vec::new());
            };
            use std::io::Read;
            let mut bytes = Vec::new();
            std::fs::File::open(path)?
                .take(4 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)?;
            ensure!(
                bytes.len() <= 4 * 1024 * 1024,
                "Pinned session file is too large"
            );
            let entries: Vec<String> = serde_json::from_slice(&bytes)?;
            ensure!(
                entries.len() <= 512
                    && entries
                        .iter()
                        .all(|key| !key.is_empty() && key.len() <= 8192 && !key.contains('\0')),
                "Invalid pinned session list"
            );
            Ok(entries)
        })
        .await;
        let entries = match entries {
            Ok(Ok(entries)) => entries,
            error => {
                eprintln!("Could not load pinned sessions: {error:?}");
                Vec::new()
            }
        };
        Self { path, entries }
    }
    pub async fn set(&mut self, key: String, pinned: bool) -> Result<()> {
        let mut entries = self.entries.clone();
        if pinned {
            if entries.contains(&key) {
                return Ok(());
            }
            ensure!(entries.len() < 512, "Pinned session limit reached");
            entries.push(key);
        } else {
            entries.retain(|entry| entry != &key);
        }
        if entries == self.entries {
            return Ok(());
        }
        let path = self.path.clone();
        let saved = entries.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            if let Some(path) = path {
                use std::{io::Write, os::unix::fs::PermissionsExt};
                let parent = path
                    .parent()
                    .context("Pinned sessions directory is unavailable")?;
                std::fs::create_dir_all(parent)?;
                let mut file = tempfile::NamedTempFile::new_in(parent)?;
                file.as_file()
                    .set_permissions(std::fs::Permissions::from_mode(0o600))?;
                serde_json::to_writer(file.as_file_mut(), &saved)?;
                file.as_file_mut().flush()?;
                file.as_file().sync_all()?;
                file.persist(path).map_err(|error| error.error)?;
            }
            Ok(())
        })
        .await??;
        self.entries = entries;
        Ok(())
    }
}

/// Saved conversations keep their pin when moving between live and inactive rows.
pub(super) fn key(state: &State, source: &str, pinned: bool) -> Option<String> {
    if !pinned && state.pinned_sessions.iter().any(|key| key == source) {
        return Some(source.into());
    }
    if let Some(session) = state.sessions.iter().find(|session| {
        session.key() == source && state.preferences.applications.enabled(session.client)
    }) {
        if state.pinned_sessions.iter().any(|key| key == source) {
            return Some(source.into());
        }
        let directory = session.working_directory().to_string_lossy();
        return Some(
            state
                .pinned_sessions
                .iter()
                .find(|key| {
                    key.strip_prefix("worktree:").is_some_and(|path| {
                        directory == path || directory.starts_with(&format!("{path}/"))
                    })
                })
                .cloned()
                .unwrap_or_else(|| source.into()),
        );
    }
    let candidate = state
        .repository_candidates()
        .into_iter()
        .find(|candidate| candidate.id == source)?;
    if state.pinned_sessions.contains(&candidate.id) {
        return Some(candidate.id);
    }
    Some(
        candidate
            .saved_session
            .map(|saved| format!("codex:{}", saved.id))
            .unwrap_or(candidate.id),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn pins_are_persistent_ordered_and_idempotent() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("pins.json");
        let mut store = Store {
            path: Some(path.clone()),
            entries: vec![],
        };
        store.set("codex:one".into(), true).await.unwrap();
        store.set("worktree:/repo".into(), true).await.unwrap();
        store.set("codex:one".into(), true).await.unwrap();
        let saved: Vec<String> = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved, vec!["codex:one", "worktree:/repo"]);
        let restored = Store::load_from(Some(path.clone())).await;
        assert_eq!(restored.entries, saved);
        store.set("codex:one".into(), false).await.unwrap();
        assert_eq!(store.entries, vec!["worktree:/repo"]);
        assert_eq!(Store::load_from(Some(path)).await.entries, store.entries);
    }
}

#[cfg(test)]
mod identity_tests {
    use super::*;
    use crate::domain::repository_inventory::{Inventory, SavedSession, Worktree};

    #[test]
    fn saved_chat_keeps_pin_when_it_becomes_live() {
        let mut state = State {
            repository_inventory: vec![Inventory {
                repository: "/work".into(),
                worktrees: vec![Worktree {
                    path: "/work".into(),
                    branch: Some("main".into()),
                    head: "abc".into(),
                    locked: false,
                    available: Some(true),
                    prunable: None,
                    local: None,
                }],
                saved_sessions: vec![SavedSession {
                    id: "thread".into(),
                    title: "Chat".into(),
                    directory: "/work".into(),
                    branch: Some("main".into()),
                    updated_at: 1,
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        let candidate = state.repository_candidates().remove(0);
        assert_eq!(
            key(&state, &candidate.id, true).as_deref(),
            Some("codex:thread")
        );
        state.pinned_sessions.push("codex:thread".into());
        state
            .sessions
            .push(super::super::tests::session("thread", ""));
        assert_eq!(
            key(&state, "codex:thread", true).as_deref(),
            Some("codex:thread")
        );
        assert_eq!(
            key(&state, "codex:thread", false).as_deref(),
            Some("codex:thread")
        );
        assert_eq!(key(&state, "codex:missing", true), None);
    }
}
