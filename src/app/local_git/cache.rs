//! One cached scan per worktree, shared by inventory and session PR readers.
use super::{Snapshot, open, snapshot};
use anyhow::{Context, Result};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const VERIFY_INTERVAL: Duration = Duration::from_secs(60);
const FALLBACK_INTERVAL: Duration = Duration::from_secs(15);
const MAX_ENTRIES: usize = 128;
const MAX_EVENT_PATHS: usize = 512;

#[derive(Default)]
struct Changes {
    generation: u64,
    full_scan: bool,
    paths: BTreeSet<PathBuf>,
}
struct Cached {
    generation: u64,
    checked: Instant,
    snapshot: Arc<Snapshot>,
}
struct Worktree {
    root: PathBuf,
    git: PathBuf,
    common: PathBuf,
    watching: AtomicBool,
    changes: Mutex<Changes>,
    // Serializes scans for this worktree only, including simultaneous callers.
    cached: Mutex<Option<Cached>>,
}
impl Worktree {
    fn roots(&self) -> impl Iterator<Item = &PathBuf> {
        [&self.root, &self.git, &self.common].into_iter()
    }
    fn invalidate(&self) {
        let mut changes = self.changes.lock().unwrap();
        changes.generation = changes.generation.wrapping_add(1);
        changes.full_scan = true;
    }
    fn observe(&self, event: &Event) {
        let paths = event
            .paths
            .iter()
            .filter(|path| self.roots().any(|root| path.starts_with(root)));
        let mut changes = self.changes.lock().unwrap();
        if event.need_rescan() {
            changes.full_scan = true;
            changes.generation = changes.generation.wrapping_add(1);
        }
        for path in paths {
            changes.generation = changes.generation.wrapping_add(1);
            if changes.paths.len() < MAX_EVENT_PATHS {
                changes.paths.insert(path.clone());
            } else {
                changes.full_scan = true;
            }
        }
    }
    fn read(&self, watcher_healthy: bool) -> Result<Arc<Snapshot>> {
        let mut cached = self.cached.lock().unwrap();
        let interval = if watcher_healthy && self.watching.load(Ordering::Acquire) {
            VERIFY_INTERVAL
        } else {
            FALLBACK_INTERVAL
        };
        let (generation, full_scan, paths) = {
            let mut changes = self.changes.lock().unwrap();
            let value = (
                changes.generation,
                changes.full_scan,
                std::mem::take(&mut changes.paths),
            );
            changes.full_scan = false;
            value
        };
        if let Some(value) = cached.as_mut()
            && value.checked.elapsed() < interval
        {
            if value.generation == generation {
                return Ok(value.snapshot.clone());
            }
            // File events are hints. Ignore generated output only if Git also
            // confirms that it is ignored and not tracked in the index.
            if !full_scan && !paths.is_empty() && self.only_ignored(&paths) {
                value.generation = generation;
                return Ok(value.snapshot.clone());
            }
        }
        let value = Arc::new(snapshot(&self.root)?);
        *cached = Some(Cached {
            generation,
            checked: Instant::now(),
            snapshot: value.clone(),
        });
        Ok(value)
    }
    fn only_ignored(&self, paths: &BTreeSet<PathBuf>) -> bool {
        let Ok(repo) = open(&self.root) else {
            return false;
        };
        let Ok(index) = repo.index() else {
            return false;
        };
        paths.iter().all(|path| {
            let Ok(relative) = path.strip_prefix(&self.root) else {
                return false;
            };
            if relative.as_os_str().is_empty() || relative.starts_with(".git") {
                return false;
            }
            let mut prefix = relative.as_os_str().as_encoded_bytes().to_vec();
            prefix.push(b'/');
            (0..=3).all(|stage| index.get_path(relative, stage).is_none())
                && index.find_prefix(prefix.as_slice()).is_err()
                && repo.status_should_ignore(relative).unwrap_or(false)
        })
    }
}

struct Watches {
    watcher: Option<RecommendedWatcher>,
    paths: BTreeSet<PathBuf>,
}
pub(crate) struct Cache {
    entries: Mutex<BTreeMap<PathBuf, Arc<Worktree>>>,
    aliases: Mutex<BTreeMap<PathBuf, PathBuf>>,
    registry: Arc<Mutex<Vec<Weak<Worktree>>>>,
    healthy: Arc<AtomicBool>,
    watches: Mutex<Watches>,
}
impl Default for Cache {
    fn default() -> Self {
        let registry = Arc::new(Mutex::new(Vec::<Weak<Worktree>>::new()));
        let healthy = Arc::new(AtomicBool::new(true));
        let watched = registry.clone();
        let status = healthy.clone();
        let watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
            let registry = watched.lock().unwrap();
            match result {
                Ok(event) if !matches!(event.kind, EventKind::Access(_)) || event.need_rescan() => {
                    for entry in registry.iter().filter_map(Weak::upgrade) {
                        entry.observe(&event);
                    }
                }
                Err(_) => {
                    status.store(false, Ordering::Release);
                    for entry in registry.iter().filter_map(Weak::upgrade) {
                        entry.invalidate();
                    }
                }
                _ => {}
            }
        })
        .ok();
        healthy.store(watcher.is_some(), Ordering::Release);
        Self {
            entries: Mutex::new(BTreeMap::new()),
            aliases: Mutex::new(BTreeMap::new()),
            registry,
            healthy,
            watches: Mutex::new(Watches {
                watcher,
                paths: BTreeSet::new(),
            }),
        }
    }
}
impl Cache {
    fn entry(&self, path: &Path) -> Result<Arc<Worktree>> {
        let path = path
            .canonicalize()
            .context("Cannot resolve worktree directory")?;
        if let Some(root) = self.aliases.lock().unwrap().get(&path).cloned()
            && let Some(entry) = self.entries.lock().unwrap().get(&root).cloned()
        {
            return Ok(entry);
        }
        let repo = open(&path)?;
        let root = repo
            .workdir()
            .context("Repository has no working tree")?
            .canonicalize()?;
        let (entry, inserted) = {
            let mut entries = self.entries.lock().unwrap();
            if let Some(entry) = entries.get(&root) {
                (entry.clone(), false)
            } else {
                if entries.len() >= MAX_ENTRIES {
                    // Bound watches too; the removed entry's reader can finish safely.
                    if let Some(key) = entries.keys().next().cloned() {
                        entries.remove(&key);
                    }
                }
                let entry = Arc::new(Worktree {
                    root: root.clone(),
                    git: repo.path().canonicalize()?,
                    common: repo.commondir().canonicalize()?,
                    watching: AtomicBool::new(false),
                    changes: Mutex::new(Changes::default()),
                    cached: Mutex::new(None),
                });
                entries.insert(root.clone(), entry.clone());
                (entry, true)
            }
        };
        {
            let mut aliases = self.aliases.lock().unwrap();
            if aliases.len() >= MAX_ENTRIES * 2 {
                aliases.clear();
            }
            aliases.insert(path, root);
        }
        if inserted {
            self.update_watches();
        }
        Ok(entry)
    }
    fn update_watches(&self) {
        let mut watches = self.watches.lock().unwrap();
        let entries = self
            .entries
            .lock()
            .unwrap()
            .values()
            .cloned()
            .collect::<Vec<_>>();
        *self.registry.lock().unwrap() = entries.iter().map(Arc::downgrade).collect();
        let roots = entries
            .iter()
            .flat_map(|entry| entry.roots().cloned())
            .collect::<BTreeSet<_>>();
        let wanted = roots
            .iter()
            .filter(|path| {
                !roots
                    .iter()
                    .any(|parent| *path != parent && path.starts_with(parent))
            })
            .cloned()
            .collect::<BTreeSet<_>>();
        let removed = watches
            .paths
            .difference(&wanted)
            .cloned()
            .collect::<Vec<_>>();
        for path in removed {
            if let Some(watcher) = &mut watches.watcher {
                let _ = watcher.unwatch(&path);
            }
            watches.paths.remove(&path);
        }
        for path in wanted {
            if !watches.paths.contains(&path)
                && watches
                    .watcher
                    .as_mut()
                    .is_some_and(|watcher| watcher.watch(&path, RecursiveMode::Recursive).is_ok())
            {
                watches.paths.insert(path);
            }
        }
        for entry in entries {
            entry.watching.store(
                entry
                    .roots()
                    .all(|path| watches.paths.iter().any(|root| path.starts_with(root))),
                Ordering::Release,
            );
        }
    }
    pub(crate) fn snapshot(&self, path: &Path) -> Result<Arc<Snapshot>> {
        self.entry(path)?.read(self.healthy.load(Ordering::Acquire))
    }
    pub(crate) fn invalidate(&self, path: &Path) {
        if let Ok(entry) = self.entry(path) {
            entry.invalidate();
        }
    }
    pub(crate) fn invalidate_repository(&self, path: &Path) {
        let Ok(repo) = open(path) else { return };
        let Ok(common) = repo.commondir().canonicalize() else {
            return;
        };
        let entries = self
            .entries
            .lock()
            .unwrap()
            .values()
            .filter(|entry| entry.common == common)
            .cloned()
            .collect::<Vec<_>>();
        for entry in entries {
            entry.invalidate();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, Cache) {
        let directory = tempfile::tempdir().unwrap();
        let repo = git2::Repository::init(directory.path()).unwrap();
        std::fs::write(directory.path().join("file.txt"), "one\ntwo\n").unwrap();
        std::fs::write(directory.path().join(".gitignore"), "generated/\n").unwrap();
        let mut index = repo.index().unwrap();
        index
            .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
            .unwrap();
        index.write().unwrap();
        let tree_id = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_id).unwrap();
        let signature = git2::Signature::now("Test", "test@example.invalid").unwrap();
        repo.commit(Some("HEAD"), &signature, &signature, "initial", &tree, &[])
            .unwrap();
        let cache = Cache::default();
        // Test the invalidation decisions deterministically, independently of
        // platform-specific event delivery latency. A separate test uses the OS.
        cache.watches.lock().unwrap().watcher = None;
        cache.healthy.store(false, Ordering::Release);
        (directory, cache)
    }
    fn modified(path: PathBuf) -> Event {
        let path = path.canonicalize().unwrap_or(path);
        Event::new(EventKind::Modify(notify::event::ModifyKind::Any)).add_path(path)
    }
    #[test]
    fn simultaneous_readers_and_nested_aliases_share_one_scan() {
        let (directory, cache) = fixture();
        let cache = Arc::new(cache);
        let nested = directory.path().join("subdirectory");
        std::fs::create_dir(&nested).unwrap();
        let barrier = Arc::new(std::sync::Barrier::new(8));
        let readers = (0..8)
            .map(|_| {
                let cache = cache.clone();
                let barrier = barrier.clone();
                let path = nested.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    cache.snapshot(&path).unwrap()
                })
            })
            .collect::<Vec<_>>();
        let values = readers
            .into_iter()
            .map(|reader| reader.join().unwrap())
            .collect::<Vec<_>>();
        let root = cache.snapshot(directory.path()).unwrap();
        assert!(values.iter().all(|value| Arc::ptr_eq(value, &root)));
    }
    #[test]
    fn generated_output_is_ignored_but_tracked_file_changes_refresh_counts() {
        let (directory, cache) = fixture();
        let first = cache.snapshot(directory.path()).unwrap();
        let entry = cache.entry(directory.path()).unwrap();
        let generated = directory.path().join("generated/output");
        std::fs::create_dir_all(generated.parent().unwrap()).unwrap();
        std::fs::write(&generated, "build output\n").unwrap();
        entry.observe(&modified(generated));
        assert!(Arc::ptr_eq(
            &first,
            &cache.snapshot(directory.path()).unwrap()
        ));
        let file = directory.path().join("file.txt");
        std::fs::write(&file, "one\ntwo\nthree\n").unwrap();
        entry.observe(&modified(file));
        let changed = cache.snapshot(directory.path()).unwrap();
        assert!(!Arc::ptr_eq(&first, &changed));
        assert_eq!(changed.diff.as_ref().unwrap().added, 1);
        assert_eq!(changed.diff.as_ref().unwrap().removed, 0);
    }
    #[test]
    fn explicit_invalidation_and_dropped_events_force_a_rescan() {
        let (directory, cache) = fixture();
        let first = cache.snapshot(directory.path()).unwrap();
        cache.invalidate(directory.path());
        let second = cache.snapshot(directory.path()).unwrap();
        assert!(!Arc::ptr_eq(&first, &second));
        let entry = cache.entry(directory.path()).unwrap();
        let mut event = modified(directory.path().to_path_buf());
        event.attrs.set_flag(notify::event::Flag::Rescan);
        entry.observe(&event);
        assert!(!Arc::ptr_eq(
            &second,
            &cache.snapshot(directory.path()).unwrap()
        ));
    }
    #[test]
    fn a_tracked_file_matching_ignore_rules_still_invalidates() {
        let (directory, cache) = fixture();
        std::fs::write(
            directory.path().join(".gitignore"),
            "generated/\nfile.txt\n",
        )
        .unwrap();
        let first = cache.snapshot(directory.path()).unwrap();
        let file = directory.path().join("file.txt");
        std::fs::write(&file, "modified\n").unwrap();
        cache
            .entry(directory.path())
            .unwrap()
            .observe(&modified(file));
        let second = cache.snapshot(directory.path()).unwrap();
        assert!(!Arc::ptr_eq(&first, &second));
        assert_eq!(second.diff.as_ref().unwrap().removed, 2);
    }
    #[test]
    fn a_coalesced_directory_event_keeps_tracked_ignored_descendants_fresh() {
        let (directory, cache) = fixture();
        let generated = directory.path().join("generated");
        std::fs::create_dir(&generated).unwrap();
        let file = generated.join("tracked.txt");
        std::fs::write(&file, "one\n").unwrap();
        let repo = open(directory.path()).unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("generated/tracked.txt")).unwrap();
        index.write().unwrap();
        let first = cache.snapshot(directory.path()).unwrap();
        std::fs::write(file, "one\ntwo\n").unwrap();
        cache
            .entry(directory.path())
            .unwrap()
            .observe(&modified(generated));
        let changed = cache.snapshot(directory.path()).unwrap();
        assert!(!Arc::ptr_eq(&first, &changed));
        assert_eq!(changed.diff.as_ref().unwrap().added, 2);
    }

    #[test]
    fn repository_refresh_invalidates_all_its_linked_worktrees() {
        let (directory, cache) = fixture();
        let repo = open(directory.path()).unwrap();
        let commit = repo.head().unwrap().peel_to_commit().unwrap();
        repo.branch("linked", &commit, false).unwrap();
        let reference = repo.find_reference("refs/heads/linked").unwrap();
        let parent = tempfile::tempdir().unwrap();
        let linked = parent.path().join("linked");
        let mut options = git2::WorktreeAddOptions::new();
        options.reference(Some(&reference));
        repo.worktree("linked", &linked, Some(&options)).unwrap();
        let main_before = cache.snapshot(directory.path()).unwrap();
        let linked_before = cache.snapshot(&linked).unwrap();
        cache.invalidate_repository(directory.path());
        assert!(!Arc::ptr_eq(
            &main_before,
            &cache.snapshot(directory.path()).unwrap()
        ));
        assert!(!Arc::ptr_eq(
            &linked_before,
            &cache.snapshot(&linked).unwrap()
        ));
    }

    #[test]
    fn filesystem_events_invalidate_a_live_cache() {
        let (directory, _) = fixture();
        let cache = Cache::default();
        let first = cache.snapshot(directory.path()).unwrap();
        let entry = cache.entry(directory.path()).unwrap();
        assert!(
            entry.watching.load(Ordering::Acquire),
            "Expected a system watcher"
        );
        let generation = entry.changes.lock().unwrap().generation;
        std::fs::write(directory.path().join("file.txt"), "changed\n").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while entry.changes.lock().unwrap().generation == generation && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(entry.changes.lock().unwrap().generation > generation);
        let second = cache.snapshot(directory.path()).unwrap();
        assert!(!Arc::ptr_eq(&first, &second));
        assert_eq!(second.diff.as_ref().unwrap().removed, 2);
    }
}
