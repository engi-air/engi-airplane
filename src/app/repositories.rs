//! Atomic persistence for the manually maintained local repository catalog.
use crate::domain::repository::Repository;
use anyhow::{Context, Result, ensure};
use std::path::PathBuf;

pub(crate) struct Store {
    path: Option<PathBuf>,
    pub entries: Vec<Repository>,
    pub error: Option<String>,
}
impl Store {
    pub async fn load() -> Self {
        #[cfg(test)]
        let path = None;
        #[cfg(not(test))]
        let path = Some(super::core::state_home().join("repositories.json"));
        Self::from_path(path).await
    }
    async fn from_path(path: Option<PathBuf>) -> Self {
        let source = path.clone();
        let result = tokio::task::spawn_blocking(move || -> Result<Vec<Repository>> {
            let Some(path) = source.filter(|p| p.exists()) else {
                return Ok(Vec::new());
            };
            use std::io::Read;
            let mut bytes = Vec::new();
            std::fs::File::open(path)?
                .take(1024 * 1024 + 1)
                .read_to_end(&mut bytes)?;
            ensure!(bytes.len() <= 1024 * 1024, "Repository list is too large");
            Ok(serde_json::from_slice(&bytes)?)
        })
        .await;
        match result {
            Ok(Ok(entries)) => Self {
                path,
                entries,
                error: None,
            },
            _ => Self {
                path,
                entries: Vec::new(),
                error: Some("Could not load repository settings.".into()),
            },
        }
    }
    pub async fn change(&mut self, directory: String, add: bool) {
        let mut next = self.entries.clone();
        let path = self.path.clone();
        let result = tokio::task::spawn_blocking(move || -> Result<Vec<Repository>> {
            ensure!(
                !directory.trim().is_empty()
                    && directory.len() <= 4096
                    && !directory.contains('\0'),
                "Enter a repository folder path"
            );
            if add {
                let directory = resolve_directory(&directory, &super::core::home())?;
                let directory = directory
                    .to_str()
                    .context("Repository path must be valid Unicode")?
                    .to_owned();
                if !next.iter().any(|entry| entry.path == directory) {
                    ensure!(next.len() < 256, "Repository limit reached");
                    let name = PathBuf::from(&directory)
                        .file_name()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_else(|| directory.clone());
                    next.push(Repository {
                        name,
                        path: directory,
                    });
                }
                next.sort_by(|a, b| {
                    a.name
                        .to_lowercase()
                        .cmp(&b.name.to_lowercase())
                        .then(a.path.cmp(&b.path))
                });
            } else {
                next.retain(|entry| entry.path != directory);
            }
            if let Some(path) = path {
                use std::{io::Write, os::unix::fs::PermissionsExt};
                let parent = path
                    .parent()
                    .context("Repository settings path is invalid")?;
                std::fs::create_dir_all(parent)?;
                let mut file = tempfile::NamedTempFile::new_in(parent)?;
                file.as_file()
                    .set_permissions(std::fs::Permissions::from_mode(0o600))?;
                file.write_all(&serde_json::to_vec(&next)?)?;
                file.as_file().sync_all()?;
                file.persist(path)?;
            }
            Ok(next)
        })
        .await;
        match result {
            Ok(Ok(next)) => {
                self.entries = next;
                self.error = None;
            }
            Ok(Err(error)) => self.error = Some(error.to_string()),
            Err(_) => self.error = Some("Could not save repository settings.".into()),
        }
    }
}

pub(crate) async fn suggestions(query: String) -> Result<Vec<String>> {
    ensure!(
        query.len() <= 4096 && !query.contains('\0'),
        "Invalid folder path"
    );
    tokio::task::spawn_blocking(move || suggest_in(&query, &super::core::home()))
        .await
        .context("Folder lookup stopped")?
}

fn suggest_in(query: &str, home: &std::path::Path) -> Result<Vec<String>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let expanded = if query == "~" {
        home.to_path_buf()
    } else if let Some(tail) = query.strip_prefix("~/") {
        home.join(tail)
    } else {
        PathBuf::from(query)
    };
    if !expanded.is_absolute() {
        return Ok(Vec::new());
    }
    let (parent, prefix) = if expanded.is_dir() {
        (expanded.clone(), String::new())
    } else {
        (
            expanded.parent().unwrap_or(&expanded).to_path_buf(),
            expanded
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_owned(),
        )
    };
    if !parent.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(parent).context("Could not read folder")? {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !name.starts_with(&prefix) || (name.starts_with('.') && !prefix.starts_with('.')) {
            continue;
        }
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let display = match path.strip_prefix(home) {
            Ok(relative) if relative.as_os_str().is_empty() => "~".to_owned(),
            Ok(relative) => {
                let Some(relative) = relative.to_str() else { continue };
                format!("~/{relative}")
            }
            Err(_) => {
                let Some(path) = path.to_str() else { continue };
                path.to_owned()
            }
        };
        paths.push(format!("{}/", display.trim_end_matches('/')));
        paths.sort_by(|a, b| a.chars().count().cmp(&b.chars().count()).then(a.cmp(b)));
        paths.truncate(10);
    }
    Ok(paths)
}

pub(crate) fn working_directory(value: &str, home: &std::path::Path) -> Result<PathBuf> {
    let value = value.trim();
    let directory = if value == "~" {
        home.to_path_buf()
    } else if let Some(tail) = value.strip_prefix("~/") {
        home.join(tail)
    } else {
        PathBuf::from(value)
    };
    ensure!(
        directory.is_absolute(),
        "Enter an absolute folder path or a path starting with ~/"
    );
    ensure!(
        directory.exists(),
        "Repository folder does not exist on the host computer"
    );
    ensure!(directory.is_dir(), "Repository path is not a folder");
    let directory = directory.canonicalize()?;
    Ok(directory)
}

fn resolve_directory(value: &str, home: &std::path::Path) -> Result<PathBuf> {
    let directory = working_directory(value, home)?;
    let git = directory.join(".git");
    ensure!(
        git.is_dir() || git.is_file(),
        "Choose the root folder of a Git repository"
    );
    Ok(directory)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_working_folder_does_not_require_a_git_repository() {
        let directory = tempfile::tempdir().unwrap();
        let home = directory.path();
        std::fs::create_dir(home.join("new-work")).unwrap();
        assert_eq!(
            working_directory("~/new-work", home).unwrap(),
            home.join("new-work").canonicalize().unwrap()
        );
        assert!(resolve_directory("~/new-work", home).is_err());
        assert!(working_directory("relative", home).is_err());
        assert!(working_directory("~/missing", home).is_err());
    }
    #[test]
    fn completions_are_existing_children_shortest_first_and_limited_to_ten() {
        let home = tempfile::tempdir().unwrap();
        for name in [
            "aa",
            "b",
            "ab",
            "a-long",
            "a",
            "ccc",
            "dddd",
            "eeeee",
            "ffffff",
            "ggggggg",
            "hhhhhhhh",
            "iiiiiiiii",
            ".hidden",
        ] {
            std::fs::create_dir(home.path().join(name)).unwrap();
        }
        std::fs::write(home.path().join("file"), "ignored").unwrap();
        let all = suggest_in("~/", home.path()).unwrap();
        assert_eq!(all.len(), 10);
        assert!(all.iter().all(|path| path.starts_with("~/")));
        let absolute = suggest_in(home.path().to_str().unwrap(), home.path()).unwrap();
        assert_eq!(absolute, all);
        assert!(all[0].ends_with("/a/") && all[1].ends_with("/b/"));
        assert!(
            all.windows(2)
                .all(|pair| pair[0].chars().count() <= pair[1].chars().count())
        );
        assert!(
            all.iter()
                .all(|p| !p.contains(".hidden") && !p.ends_with("/file/"))
        );
        let partial = suggest_in("~/a", home.path()).unwrap();
        assert!(
            partial.is_empty(),
            "An existing folder suggests its own children"
        );
        let partial = suggest_in("~/a-", home.path()).unwrap();
        assert_eq!(partial.len(), 1);
        assert!(partial[0].ends_with("/a-long/"));
        assert!(
            suggest_in("~/missing/child", home.path())
                .unwrap()
                .is_empty()
        );
        assert!(suggest_in("", home.path()).unwrap().is_empty());
    }
    #[test]
    fn tilde_paths_expand_before_folder_validation() {
        let home = tempfile::tempdir().unwrap();
        let repo = home.path().join("projects/demo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        assert_eq!(
            resolve_directory("  ~/projects/demo  ", home.path()).unwrap(),
            repo.canonicalize().unwrap()
        );
        assert!(
            resolve_directory("~/missing", home.path())
                .unwrap_err()
                .to_string()
                .contains("does not exist")
        );
        let file = home.path().join("file");
        std::fs::write(&file, "not a folder").unwrap();
        assert!(
            resolve_directory("~/file", home.path())
                .unwrap_err()
                .to_string()
                .contains("not a folder")
        );
        assert!(resolve_directory("relative/path", home.path()).is_err());
        assert!(
            resolve_directory("~", home.path())
                .unwrap_err()
                .to_string()
                .contains("Git repository")
        );
    }
    #[tokio::test]
    async fn catalog_validates_deduplicates_persists_and_only_removes_the_entry() {
        let dir = tempfile::tempdir().unwrap();
        let repo = dir.path().join("demo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        let path = dir.path().join("settings.json");
        let mut store = Store::from_path(Some(path.clone())).await;
        let folder = repo.to_str().unwrap().to_owned();
        store.change(folder.clone(), true).await;
        store.change(folder, true).await;
        assert_eq!(store.entries.len(), 1);
        assert_eq!(
            Store::from_path(Some(path.clone())).await.entries,
            store.entries
        );
        store
            .change(dir.path().to_str().unwrap().into(), true)
            .await;
        assert!(store.error.is_some());
        assert_eq!(store.entries.len(), 1);
        let saved = store.entries[0].path.clone();
        store.change(saved, false).await;
        assert!(store.entries.is_empty());
        assert!(repo.join(".git").exists());
        assert!(Store::from_path(Some(path)).await.entries.is_empty());
    }
}
