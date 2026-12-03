//! Opt-in repository assets. Only the existing public frontend files are served.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, RwLock},
    time::Duration,
};
use tokio::sync::{Notify, watch};

pub(super) const BOOTSTRAP: &str = "<script>\n(() =>";
const FILES: [(&str, &str); 36] = [
    ("index.html", include_str!("../index.html")),
    ("monitor.css", include_str!("../monitor.css")),
    ("monitor.js", include_str!("../monitor.js")),
    ("components/terminal.js", include_str!("../components/terminal.js")),
    ("components/script-options.js", include_str!("../components/script-options.js")),
    ("vendor/xterm.js", include_str!("../vendor/xterm.js")),
    ("vendor/xterm.css", include_str!("../vendor/xterm.css")),
    ("vendor/addon-fit.js", include_str!("../vendor/addon-fit.js")),
    ("vendor/xterm.LICENSE", include_str!("../vendor/xterm.LICENSE")),
    ("vendor/addon-fit.LICENSE", include_str!("../vendor/addon-fit.LICENSE")),
    ("components/session-header.js", include_str!("../components/session-header.js")),
    ("components/session-content.js", include_str!("../components/session-content.js")),
    ("components/chat.js", include_str!("../components/chat.js")),
    ("components/session-summary.js", include_str!("../components/session-summary.js")),
    ("components/pull-request-view.js", include_str!("../components/pull-request-view.js")),
    ("components/run.js", include_str!("../components/run.js")),
    ("components/diff-dialog.js", include_str!("../components/diff-dialog.js")),
    ("vendor/pierre-diffs.LICENSE", include_str!("../vendor/pierre-diffs.LICENSE")),
    ("vendor/pierre-diffs.js", include_str!("../vendor/pierre-diffs.js")),
    ("components/right-panel.js", include_str!("../components/right-panel.js")),
    ("components/core.js", include_str!("../components/core.js")),
    (
        "components/model.js",
        include_str!("../components/model.js"),
    ),
    (
        "components/message.js",
        include_str!("../components/message.js"),
    ),
    (
        "components/composer.js",
        include_str!("../components/composer.js"),
    ),
    (
        "components/session.js",
        include_str!("../components/session.js"),
    ),
    (
        "components/usage.js",
        include_str!("../components/usage.js"),
    ),
    (
        "components/overview.js",
        include_str!("../components/overview.js"),
    ),
    (
        "components/pull-request.js",
        include_str!("../components/pull-request.js"),
    ),
    (
        "components/approval.js",
        include_str!("../components/approval.js"),
    ),
    (
        "components/repository.js",
        include_str!("../components/repository.js"),
    ),
    ("settings.js", include_str!("../settings.js")),
    ("remote.js", include_str!("../remote.js")),
    ("stream.js", include_str!("../stream.js")),
    ("remote.css", include_str!("../remote.css")),
    ("native.js", include_str!("../native.js")),
    ("native.css", include_str!("../native.css")),
];
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;

pub(super) struct Snapshot {
    pub directory: Option<PathBuf>,
    pub version: String,
    files: BTreeMap<&'static str, Cow<'static, str>>,
    etags: BTreeMap<&'static str, String>,
}
impl Snapshot {
    fn new(directory: Option<PathBuf>, files: BTreeMap<&'static str, Cow<'static, str>>) -> Self {
        let mut hash = Sha256::new();
        hash.update(if directory.is_some() {
            b"repository".as_slice()
        } else {
            b"bundled".as_slice()
        });
        for (name, text) in &files {
            hash.update(name.as_bytes());
            hash.update((text.len() as u64).to_le_bytes());
            hash.update(text.as_bytes());
        }
        let etags = files.iter()
            .map(|(&name, text)| {
                // Weak validators describe content across identity and gzip encodings.
                (name, format!("W/\"{:x}\"", Sha256::digest(text.as_bytes())))
            })
            .collect();
        Self {
            directory,
            version: format!("{:x}", hash.finalize()),
            files,
            etags,
        }
    }
    fn bundled() -> Self {
        Self::new(
            None,
            FILES
                .into_iter()
                .map(|(name, text)| (name, Cow::Borrowed(text)))
                .collect(),
        )
    }
    fn load(directory: &Path) -> Result<Self> {
        let directory = directory
            .canonicalize()
            .context("Cannot open web asset directory")?;
        let directory = if directory.join("src/web/index.html").is_file() {
            directory.join("src/web").canonicalize()?
        } else {
            directory
        };
        let mut files: BTreeMap<&'static str, Cow<'static, str>> = BTreeMap::new();
        for (name, _) in FILES {
            // Pierre includes the full offline grammar/theme catalogs and is
            // loaded lazily by the browser. Other frontend files keep their cap.
            let limit = if name == "vendor/pierre-diffs.js" { 16 * 1024 * 1024 } else { MAX_FILE_BYTES };
            let path = directory.join(name);
            let parent = path.parent().expect("frontend asset has a parent");
            ensure!(
                parent == directory || parent.symlink_metadata()?.file_type().is_dir(),
                "Frontend component directory must be a regular directory: {}",
                parent.display()
            );
            let metadata = path
                .symlink_metadata()
                .with_context(|| format!("Cannot read {}", path.display()))?;
            ensure!(
                metadata.file_type().is_file() && metadata.len() <= limit,
                "Frontend asset must be a regular file within its size limit: {}",
                path.display()
            );
            let bytes = std::fs::read(&path)?;
            ensure!(
                bytes.len() <= limit as usize,
                "Frontend asset is too large"
            );
            files.insert(
                name,
                Cow::Owned(String::from_utf8(bytes).context("Frontend assets must be UTF-8")?),
            );
        }
        ensure!(
            files["index.html"].contains(BOOTSTRAP),
            "index.html is missing the shared frontend bootstrap marker"
        );
        Ok(Self::new(Some(directory), files))
    }
    pub fn etag(&self, name: &str) -> &str {
        &self.etags[name]
    }
    pub fn text(&self, name: &str) -> &str {
        self.files[name].as_ref()
    }
}

pub(super) struct Assets {
    monitor: Option<crate::actors::monitor::Handle>,
    current: RwLock<Arc<Snapshot>>,
    error: Mutex<Option<String>>,
    changed: watch::Sender<String>,
    wake: Notify,
}
impl Default for Assets {
    fn default() -> Self {
        let snapshot = Snapshot::bundled();
        Self {
            monitor: None,
            changed: watch::channel(snapshot.version.clone()).0,
            current: RwLock::new(Arc::new(snapshot)),
            error: Mutex::new(None),
            wake: Notify::new(),
        }
    }
}
impl Assets {
    pub fn with_monitor(monitor: crate::actors::monitor::Handle) -> Self {
        Self {
            monitor: Some(monitor),
            ..Self::default()
        }
    }
    async fn announce(&self, force: bool) -> Result<()> {
        if let Some(monitor) = &self.monitor {
            monitor
                .enqueue(crate::actors::monitor::Command::FrontendAssetsChanged {
                    version: self.snapshot().version.clone(),
                    force,
                })
                .await
                .map_err(anyhow::Error::msg)?;
        }
        Ok(())
    }
    pub async fn reload(&self) -> Result<()> {
        self.replace(self.snapshot().directory.clone(), true).await
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.current.read().unwrap().clone()
    }
    pub fn subscribe(&self) -> watch::Receiver<String> {
        self.changed.subscribe()
    }
    pub fn status(&self) -> Value {
        let source = self.snapshot();
        json!({"mode":if source.directory.is_some() {"repository"}else{"bundled"},"directory":source.directory,"version":source.version,"error":*self.error.lock().unwrap()})
    }
    pub async fn configure(&self, directory: Option<PathBuf>) -> Result<()> {
        self.replace(directory, false).await
    }
    async fn replace(&self, directory: Option<PathBuf>, force: bool) -> Result<()> {
        let source = if let Some(directory) = directory {
            tokio::task::spawn_blocking(move || Snapshot::load(&directory)).await??
        } else {
            Snapshot::bundled()
        };
        let version = source.version.clone();
        let changed = version != self.snapshot().version;
        *self.current.write().unwrap() = Arc::new(source);
        *self.error.lock().unwrap() = None;
        self.changed.send_replace(version);
        self.wake.notify_one();
        if changed || force {
            self.announce(force).await?;
        }
        Ok(())
    }
    /// A partial editor save retains the last complete asset set and is retried.
    pub async fn watch(&self) {
        loop {
            let original = self.snapshot();
            let Some(directory) = original.directory.clone() else {
                self.wake.notified().await;
                continue;
            };
            tokio::select! {
                _ = self.wake.notified() => continue,
                _ = tokio::time::sleep(Duration::from_millis(500)) => {},
            }
            let loaded = tokio::task::spawn_blocking(move || Snapshot::load(&directory)).await;
            let loaded = match loaded {
                Ok(Ok(source)) => source,
                error => {
                    if Arc::ptr_eq(&original, &self.snapshot()) {
                        *self.error.lock().unwrap() = Some(match error {
                            Ok(Err(error)) => format!("{error:#}"),
                            Err(error) => error.to_string(),
                            _ => unreachable!(),
                        });
                    }
                    continue;
                }
            };
            let changed = {
                let mut current = self.current.write().unwrap();
                if !Arc::ptr_eq(&original, &current) {
                    continue;
                }
                *self.error.lock().unwrap() = None;
                if loaded.version != current.version {
                    let version = loaded.version.clone();
                    *current = Arc::new(loaded);
                    self.changed.send_replace(version);
                    true
                } else {
                    false
                }
            };
            if changed {
                let _ = self.announce(false).await;
            }
        }
    }
}

#[cfg(test)]
pub(super) fn write_fixture(directory: &Path) {
    std::fs::create_dir_all(directory).unwrap();
    for (name, text) in FILES {
        let path = directory.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    #[tokio::test]
    async fn dev_assets_reject_a_symlinked_component_directory() {
        let root = tempfile::tempdir().unwrap();
        let web = root.path().join("web");
        write_fixture(&web);
        let assets = Assets::default();
        let original = assets.snapshot().version.clone();
        let outside = root.path().join("outside-components");
        std::fs::rename(web.join("components"), &outside).unwrap();
        std::os::unix::fs::symlink(&outside, web.join("components")).unwrap();

        assert!(assets.configure(Some(web)).await.is_err());
        assert_eq!(assets.snapshot().version, original);
    }

    #[tokio::test]
    async fn dev_assets_validate_sources_and_leave_the_current_mode_on_failure() {
        let root = tempfile::tempdir().unwrap();
        let web = root.path().join("src/web");
        write_fixture(&web);
        let assets = Assets::default();
        let bundled = assets.snapshot().version.clone();
        assets
            .configure(Some(root.path().to_owned()))
            .await
            .unwrap();
        let original = assets.snapshot();
        assert_eq!(
            original.directory.as_deref(),
            Some(web.canonicalize().unwrap().as_path())
        );
        assert_ne!(original.version, bundled);
        std::fs::remove_file(web.join("monitor.js")).unwrap();
        assert!(assets.configure(Some(web.clone())).await.is_err());
        assert!(Arc::ptr_eq(&original, &assets.snapshot()));
        write_fixture(&web);
        std::os::unix::fs::symlink(web.join("monitor.css"), web.join("outside.css")).unwrap();
        std::fs::remove_file(web.join("monitor.js")).unwrap();
        std::os::unix::fs::symlink(web.join("outside.css"), web.join("monitor.js")).unwrap();
        assert!(assets.configure(Some(web)).await.is_err());
        assets.configure(None).await.unwrap();
        assert_eq!(assets.snapshot().version, bundled);
    }
    #[tokio::test]
    async fn dev_assets_watch_content_not_timestamps_and_keep_the_last_complete_set() {
        let root = tempfile::tempdir().unwrap();
        write_fixture(root.path());
        let assets = Arc::new(Assets::default());
        assets.configure(Some(root.path().into())).await.unwrap();
        let initial = assets.snapshot();
        let mut changes = assets.subscribe();
        let watcher = tokio::spawn({
            let assets = assets.clone();
            async move { assets.watch().await }
        });
        let path = root.path().join("monitor.css");
        let css = initial.text("monitor.css");
        std::fs::write(&path, format!("{css}\n/* first */")).unwrap();
        tokio::time::timeout(Duration::from_secs(3), changes.changed())
            .await
            .unwrap()
            .unwrap();
        let first = changes.borrow_and_update().clone();
        // Equal length and an unchanged directory do not imply unchanged contents.
        std::fs::write(&path, format!("{css}\n/* other */")).unwrap();
        tokio::time::timeout(Duration::from_secs(3), changes.changed())
            .await
            .unwrap()
            .unwrap();
        assert_ne!(*changes.borrow_and_update(), first);
        let complete = assets.snapshot();
        std::fs::remove_file(&path).unwrap();
        tokio::time::sleep(Duration::from_millis(650)).await;
        assert!(Arc::ptr_eq(&complete, &assets.snapshot()));
        assert!(assets.status()["error"].is_string());
        std::fs::write(&path, css).unwrap();
        tokio::time::timeout(Duration::from_secs(3), changes.changed())
            .await
            .unwrap()
            .unwrap();
        changes.borrow_and_update();
        assert!(assets.status()["error"].is_null());
        // No reload when the bytes were rewritten without changing content.
        std::fs::write(&path, css).unwrap();
        assert!(
            tokio::time::timeout(Duration::from_millis(650), changes.changed())
                .await
                .is_err()
        );
        assets.configure(None).await.unwrap();
        watcher.abort();
    }
}
