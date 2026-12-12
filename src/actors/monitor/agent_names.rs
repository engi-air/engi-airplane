//! Names chosen in Engi, independent of provider conversation titles.
use super::State;
use anyhow::{Context, Result, ensure};
use std::{collections::HashMap, path::PathBuf};

pub(super) struct Store {
    path: Option<PathBuf>,
    pub entries: HashMap<String, String>,
}

impl Store {
    pub async fn load() -> Self {
        #[cfg(not(test))]
        let path = Some(crate::app::core::state_home().join("agent-names.json"));
        #[cfg(test)]
        let path = None;
        Self::load_from(path).await
    }

    async fn load_from(path: Option<PathBuf>) -> Self {
        let source = path.clone();
        let entries = tokio::task::spawn_blocking(move || -> Result<HashMap<String, String>> {
            let Some(path) = source.filter(|path| path.exists()) else { return Ok(HashMap::new()) };
            use std::io::Read;
            let mut bytes = Vec::new();
            std::fs::File::open(path)?.take(4 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
            ensure!(bytes.len() <= 4 * 1024 * 1024, "Agent names file is too large");
            let entries: HashMap<String, String> = serde_json::from_slice(&bytes)?;
            ensure!(entries.len() <= 4096 && entries.iter().all(|(key, name)| valid_key(key) && valid_name(name)), "Invalid agent names");
            Ok(entries)
        }).await;
        let entries = match entries {
            Ok(Ok(entries)) => entries,
            error => { eprintln!("Could not load agent names: {error:?}"); HashMap::new() }
        };
        Self { path, entries }
    }

    pub async fn set(&mut self, key: String, name: String) -> Result<()> {
        let name = name.trim().to_owned();
        ensure!(valid_key(&key) && valid_name(&name), "Invalid agent name");
        let mut entries = self.entries.clone();
        ensure!(entries.contains_key(&key) || entries.len() < 4096, "Agent name limit reached");
        entries.insert(key, name);
        let path = self.path.clone();
        let saved = entries.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            if let Some(path) = path {
                use std::{io::Write, os::unix::fs::PermissionsExt};
                let parent = path.parent().context("Agent names directory is unavailable")?;
                std::fs::create_dir_all(parent)?;
                let mut file = tempfile::NamedTempFile::new_in(parent)?;
                file.as_file().set_permissions(std::fs::Permissions::from_mode(0o600))?;
                serde_json::to_writer(file.as_file_mut(), &saved)?;
                file.as_file_mut().flush()?;
                file.as_file().sync_all()?;
                file.persist(path).map_err(|error| error.error)?;
            }
            Ok(())
        }).await??;
        self.entries = entries;
        Ok(())
    }
}

fn valid_key(key: &str) -> bool { !key.is_empty() && key.len() <= 8192 && !key.contains('\0') }
fn valid_name(name: &str) -> bool { !name.trim().is_empty() && name.chars().count() <= 120 && !name.chars().any(char::is_control) }

pub(super) fn key(state: &State, source: &str) -> Option<String> {
    if let Some(session) = state.sessions.iter().find(|s| s.key() == source && state.preferences.applications.enabled(s.client)) {
        return Some(session.key());
    }
    state.repository_candidates().into_iter().find(|candidate| candidate.id == source)?
        .saved_session.map(|saved| format!("codex:{}", saved.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn names_persist_and_invalid_names_are_rejected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("names.json");
        let mut store = Store { path:Some(path.clone()), entries:HashMap::new() };
        store.set("codex:one".into(), "  Ревьюер  ".into()).await.unwrap();
        assert!(store.set("codex:one".into(), "bad\nname".into()).await.is_err());
        assert_eq!(Store::load_from(Some(path)).await.entries["codex:one"], "Ревьюер");
    }
}
