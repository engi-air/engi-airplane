//! Names chosen in Engi, independent of provider conversation titles.
use super::State;
use anyhow::{Context, Result, ensure};
use std::{collections::HashMap, path::PathBuf};

pub(super) struct Store {
    path: Option<PathBuf>,
    pub entries: HashMap<String, String>,
    error: Option<String>,
    colors: bool,
}

impl Store {
    pub fn ensure_writable(&self) -> Result<()> {
        if let Some(error) = &self.error { anyhow::bail!("{error}"); }
        Ok(())
    }
    pub async fn load() -> Self {
        #[cfg(not(test))]
        let path = Some(crate::app::core::state_home().join("agent-names.json"));
        #[cfg(test)]
        let path = None;
        Self::load_from(path, false).await
    }

    pub async fn load_colors() -> Self {
        #[cfg(not(test))]
        let path = Some(crate::app::core::state_home().join("agent-colors.json"));
        #[cfg(test)]
        let path = None;
        Self::load_from(path, true).await
    }

    async fn load_from(path: Option<PathBuf>, colors: bool) -> Self {
        let source = path.clone();
        let entries = tokio::task::spawn_blocking(move || -> Result<HashMap<String, String>> {
            let Some(path) = source else { return Ok(HashMap::new()) };
            use std::io::Read;
            let file = match std::fs::File::open(path) {
                Ok(file) => file,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(HashMap::new()),
                Err(error) => return Err(error.into()),
            };
            let mut bytes = Vec::new();
            file.take(4 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
            ensure!(bytes.len() <= 4 * 1024 * 1024, "Agent names file is too large");
            let entries: HashMap<String, String> = serde_json::from_slice(&bytes)?;
            ensure!(entries.len() <= 4096 && entries.iter().all(|(key, name)| valid_key(key) && if colors { valid_color(name) } else { valid_name(name) }), "Invalid agent names");
            Ok(entries)
        }).await;
        let (entries, error) = match entries {
            Ok(Ok(entries)) => (entries, None),
            error => {
                let message = format!("Could not load agent {}: {error:?}; the file will not be overwritten", if colors { "colors" } else { "names" });
                eprintln!("{message}");
                (HashMap::new(), Some(message))
            }
        };
        Self { path, entries, error, colors }
    }

    pub async fn set(&mut self, key: String, name: String) -> Result<()> {
        self.ensure_writable()?;
        let name = name.trim().to_owned();
        ensure!(valid_key(&key) && if self.colors { valid_color(&name) } else { valid_name(&name) }, "Invalid agent name or color");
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
pub(super) fn valid_color(color: &str) -> bool { color.len() == 7 && color.starts_with('#') && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit()) }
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
        let mut store = Store { path:Some(path.clone()), entries:HashMap::new(), error:None, colors:false };
        store.set("codex:one".into(), "  Ревьюер  ".into()).await.unwrap();
        assert!(store.set("codex:one".into(), "bad\nname".into()).await.is_err());
        assert_eq!(Store::load_from(Some(path), false).await.entries["codex:one"], "Ревьюер");
    }
    #[tokio::test]
    async fn damaged_file_is_not_overwritten() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("names.json");
        std::fs::write(&path, b"{broken").unwrap();
        let mut store = Store::load_from(Some(path.clone()), false).await;
        assert!(store.set("codex:one".into(), "Name".into()).await.is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"{broken");
    }
    #[tokio::test]
    async fn colors_persist_and_validate() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("colors.json");
        let mut store = Store::load_from(Some(path.clone()), true).await;
        store.set("codex:one".into(), "#aabbcc".into()).await.unwrap();
        assert!(store.set("codex:one".into(), "red".into()).await.is_err());
        assert_eq!(Store::load_from(Some(path), true).await.entries["codex:one"], "#aabbcc");
    }
    #[tokio::test]
    async fn created_conversation_survives_color_write_failure() {
        let directory = tempfile::tempdir().unwrap();
        let parent = directory.path().join("not-a-directory");
        std::fs::write(&parent, b"file").unwrap();
        let mut store = Store { path:Some(parent.join("colors.json")), entries:HashMap::new(), error:None, colors:true };
        let created = super::super::finish_new_conversation(Ok("new-id".into()), Some("#aabbcc".into()), &mut store).await.unwrap();
        assert_eq!(created.id, "new-id");
        assert!(created.color_error.is_some());
    }

}
