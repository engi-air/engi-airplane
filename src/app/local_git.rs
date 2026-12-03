//! Read-only repository snapshots. No hooks, credential helpers, transports or
//! custom filters are registered. Never writes the index or launches a process.
use crate::domain::{
    pull_request::LocalDiff,
    repository_inventory::{LocalState, Worktree},
};
use anyhow::{Context, Result, ensure};
use git2::{BranchType, DiffOptions, ErrorCode, Repository, RepositoryOpenFlags, StatusOptions};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const MAX_FILES: usize = 100_000;
// Includes large generated text bundles while keeping a bounded total scan.
const FILE_LIMIT: u64 = 16 * 1024 * 1024;
const READ_LIMIT: u64 = 32 * 1024 * 1024;

pub(crate) fn open(path: &Path) -> Result<Repository> {
    // Explicit paths, never GIT_DIR/GIT_WORK_TREE from the parent's environment.
    Ok(Repository::open_ext(
        path,
        RepositoryOpenFlags::empty(),
        &[] as &[&Path],
    )?)
}

pub(crate) fn origin(path: &Path) -> Result<String> {
    let repo = open(path)?;
    let remote = repo.find_remote("origin")?;
    Ok(remote.url().context("Origin has no URL")?.to_owned())
}

pub(crate) fn last_rebase(path: &Path, branch: &str) -> Option<i64> {
    let repo = open(path).ok()?;
    let log = repo.reflog(&format!("refs/heads/{branch}")).ok()?;
    log.iter()
        .take(128)
        .filter(|entry| {
            entry.message().ok().flatten().is_some_and(|text| {
                text.starts_with("rebase (finish):") || text.starts_with("rebase finished:")
            })
        })
        .filter_map(|entry| entry.committer().when().seconds().checked_mul(1000))
        .max()
}

pub(crate) struct Snapshot {
    pub dirty: bool,
    pub diff: Result<LocalDiff>,
    pub ahead: Option<u64>,
    pub binary_files: Vec<String>,
}

// Shared by the monitor's two background readers; never held while scanning.
#[derive(Default)]
pub(crate) struct Cache {
    entries: std::sync::Mutex<
        std::collections::BTreeMap<std::path::PathBuf, (Instant, std::sync::Arc<Snapshot>)>,
    >,
}
impl Cache {
    pub(crate) fn snapshot(&self, path: &Path) -> Result<std::sync::Arc<Snapshot>> {
        {
            let cache = self.entries.lock().unwrap();
            if let Some((at, value)) = cache.get(path) {
                if at.elapsed() < Duration::from_secs(1) {
                    return Ok(value.clone());
                }
            }
        }
        // Never hold the cache lock while scanning: the monitor must be able to
        // invalidate a result without waiting for filesystem IO. Each scheduler
        // retains its one in-flight job rather than spawning replacements on timeout.
        let value = std::sync::Arc::new(snapshot(path)?);
        let mut cache = self.entries.lock().unwrap();
        if cache.len() >= 256 {
            if let Some(oldest) = cache
                .iter()
                .min_by_key(|(_, (at, _))| *at)
                .map(|(key, _)| key.clone())
            {
                cache.remove(&oldest);
            }
        }
        cache.insert(path.to_owned(), (Instant::now(), value.clone()));
        Ok(value)
    }
    pub(crate) fn invalidate(&self, path: &Path) {
        self.entries.lock().unwrap().remove(path);
    }
}

pub(crate) fn snapshot(path: &Path) -> Result<Snapshot> {
    let deadline = Instant::now() + Duration::from_secs(4);
    let repo = open(path)?;
    let workdir = repo.workdir().context("Repository has no working tree")?;
    let mut options = StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false)
        .update_index(false);
    let status = repo.statuses(Some(&mut options))?;
    ensure!(
        status.len() <= MAX_FILES && Instant::now() < deadline,
        "Git status exceeded its scan limit"
    );
    let dirty = !status.is_empty();
    let ahead = repo.head().ok().and_then(|head| {
        let branch = git2::Branch::wrap(head);
        let local = branch.get().target()?;
        let upstream_branch = branch.upstream().ok()?;
        let upstream = upstream_branch.get().target()?;
        repo.graph_ahead_behind(local, upstream)
            .ok()
            .map(|(ahead, _)| ahead as u64)
    });
    let mut binary_files = Vec::new();
    let diff = (|| -> Result<LocalDiff> {
        let head = match repo.head() {
            Ok(head) => Some(head.peel_to_tree()?),
            Err(error) if matches!(error.code(), ErrorCode::UnbornBranch | ErrorCode::NotFound) => {
                None
            }
            Err(error) => return Err(error.into()),
        };
        let mut options = DiffOptions::new();
        options.update_index(false).include_typechange(true);
        // Do not cap max_size: silently classifying a large text file as binary
        // would hide line counts. Reject it explicitly before generating patches.
        let diff = repo.diff_tree_to_workdir_with_index(head.as_ref(), Some(&mut options))?;
        ensure!(diff.deltas().len() <= MAX_FILES, "Too many changed files");
        let mut remaining = READ_LIMIT;
        for delta in diff.deltas() {
            for file in [delta.old_file(), delta.new_file()] {
                let size = file.size();
                ensure!(
                    size <= FILE_LIMIT && size <= remaining,
                    "Changed files exceed the line-count limit"
                );
                remaining -= size;
            }
        }
        let mut stats = LocalDiff::default();
        diff.foreach(
            &mut |_, _| Instant::now() < deadline,
            Some(&mut |delta, _| {
                if let Some(path) = delta.new_file().path().or(delta.old_file().path()) {
                    binary_files.push(path.to_string_lossy().into_owned());
                }
                Instant::now() < deadline
            }),
            None,
            Some(&mut |_, _, line| {
                match line.origin() {
                    '+' => stats.added += 1,
                    '-' => stats.removed += 1,
                    _ => {}
                }
                Instant::now() < deadline
            }),
        )?;
        for entry in status
            .iter()
            .filter(|entry| entry.status().contains(git2::Status::WT_NEW))
        {
            ensure!(Instant::now() < deadline, "Git scan timed out");
            let name = entry.path().context("Non-Unicode untracked path")?;
            let file = workdir.join(name);
            let metadata = std::fs::symlink_metadata(&file)?;
            if metadata.file_type().is_symlink() {
                stats.added += 1;
            } else if metadata.is_file() {
                ensure!(
                    metadata.len() <= FILE_LIMIT && metadata.len() <= remaining,
                    "Untracked files exceed the line-count limit"
                );
                // O_NOFOLLOW also protects the gap between lstat and open.
                use std::{io::Read, os::unix::fs::OpenOptionsExt};
                let mut bytes = Vec::new();
                std::fs::OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                    .open(file)?
                    .take(FILE_LIMIT + 1)
                    .read_to_end(&mut bytes)?;
                ensure!(
                    bytes.len() as u64 <= FILE_LIMIT && bytes.len() as u64 <= remaining,
                    "Untracked files exceed the line-count limit"
                );
                remaining -= bytes.len() as u64;
                if bytes.iter().take(8000).any(|byte| *byte == 0) {
                    binary_files.push(name.to_owned());
                } else {
                    stats.added += bytes.iter().filter(|byte| **byte == b'\n').count() as u64
                        + u64::from(!bytes.is_empty() && bytes.last() != Some(&b'\n'));
                }
            }
        }
        Ok(stats)
    })();
    binary_files.sort();
    binary_files.dedup();
    Ok(Snapshot {
        dirty,
        diff,
        ahead,
        binary_files,
    })
}

impl Snapshot {
    pub fn local_state(&self) -> LocalState {
        match &self.diff {
            Ok(diff) => LocalState {
                dirty: Some(self.dirty), ahead: self.ahead,
                added: Some(diff.added), removed: Some(diff.removed), binary_files: self.binary_files.clone(),
                error: self.ahead.is_none().then(|| "Upstream is unavailable; unpushed commits are unknown. Line counts include working-copy changes only.".into()),
            },
            Err(_) => LocalState { dirty: Some(self.dirty), error: Some("Local changes detected; line counts are unavailable.".into()), ..Default::default() },
        }
    }
}

pub(crate) fn inventory(path: &Path) -> Result<(Vec<Worktree>, Vec<String>)> {
    let opened = open(path)?;
    let main = open(opened.commondir())?;
    let mut trees = Vec::new();
    if let Some(path) = main.workdir() {
        trees.push(worktree(&main, path, false, None)?);
    }
    let names = main.worktrees()?;
    ensure!(names.len() <= 1024, "Too many repository worktrees");
    for name in names.iter() {
        let name = name?.context("Non-Unicode worktree name")?;
        let tree = main.find_worktree(name)?;
        let locked = !matches!(tree.is_locked()?, git2::WorktreeLockStatus::Unlocked);
        let unavailable = tree.validate().is_err();
        // Opening the admin directory retains HEAD for a registered worktree
        // whose working directory has been deleted. Never prune registrations.
        let repo = open(&main.commondir().join("worktrees").join(name))?;
        trees.push(worktree(
            &repo,
            tree.path(),
            locked,
            unavailable.then(|| "Worktree is unavailable".to_owned()),
        )?);
    }
    let branches = main
        .branches(Some(BranchType::Local))?
        .map(|branch| {
            let (branch, _) = branch?;
            Ok(branch.name()?.context("Non-Unicode branch")?.to_owned())
        })
        .collect::<Result<Vec<_>>>()?;
    Ok((trees, branches))
}

fn worktree(
    repo: &Repository,
    path: &Path,
    locked: bool,
    prunable: Option<String>,
) -> Result<Worktree> {
    let head = repo.find_reference("HEAD")?;
    Ok(Worktree {
        path: path
            .to_str()
            .context("Non-Unicode worktree path")?
            .to_owned(),
        branch: head
            .symbolic_target()?
            .and_then(|name| name.strip_prefix("refs/heads/"))
            .map(str::to_owned),
        head: head
            .resolve()
            .ok()
            .and_then(|head| head.target())
            .map(|id| id.to_string())
            .unwrap_or_default(),
        locked,
        prunable,
        available: Some(path.is_dir()),
        local: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(repo: &Repository, message: &str) -> git2::Oid {
        let mut index = repo.index().unwrap();
        index
            .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
            .unwrap();
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let author = git2::Signature::now("Test", "test@example.invalid").unwrap();
        let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
        repo.commit(
            Some("HEAD"),
            &author,
            &author,
            message,
            &tree,
            &parent.iter().collect::<Vec<_>>(),
        )
        .unwrap()
    }

    #[test]
    fn repository_configuration_cannot_run_hooks_filters_or_diff_drivers() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let repo = Repository::init(tmp.path()).unwrap();
        std::fs::write(tmp.path().join("tracked"), "first\n").unwrap();
        commit(&repo, "base");
        let sentinel = tmp.path().join("executed");
        let script = tmp.path().join("hook");
        std::fs::write(
            &script,
            format!("#!/bin/sh\ntouch '{}'\n", sentinel.display()),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut config = repo.config().unwrap();
        for key in [
            "core.fsmonitor",
            "diff.external",
            "diff.unsafe.command",
            "diff.unsafe.textconv",
            "filter.unsafe.clean",
            "filter.unsafe.smudge",
            "filter.unsafe.process",
        ] {
            config.set_str(key, script.to_str().unwrap()).unwrap();
        }
        std::fs::write(
            tmp.path().join(".gitattributes"),
            "tracked diff=unsafe filter=unsafe\n",
        )
        .unwrap();
        std::fs::write(tmp.path().join("tracked"), "second\n").unwrap();
        let before = std::fs::read(repo.path().join("index")).unwrap();
        let state = snapshot(tmp.path()).unwrap();
        assert!(state.dirty);
        assert!(state.diff.is_ok());
        assert!(super::super::git::branch(tmp.path()).is_some());
        assert_eq!(inventory(tmp.path()).unwrap().0.len(), 1);
        assert!(!sentinel.exists(), "repository configuration executed code");
        assert_eq!(before, std::fs::read(repo.path().join("index")).unwrap());
        assert!(!repo.path().join("index.lock").exists());
    }

    #[test]
    fn unborn_repo_ignored_files_and_untracked_text_binary_and_symlink() {
        let tmp = tempfile::tempdir().unwrap();
        Repository::init(tmp.path()).unwrap();
        std::fs::write(tmp.path().join(".gitignore"), "ignored\n").unwrap();
        std::fs::write(tmp.path().join("ignored"), "ignored\n").unwrap();
        std::fs::write(tmp.path().join("text"), "one\ntwo").unwrap();
        std::fs::write(tmp.path().join("binary"), [0, 1, 2]).unwrap();
        std::os::unix::fs::symlink("/missing", tmp.path().join("link")).unwrap();
        let state = snapshot(tmp.path()).unwrap();
        assert!(state.dirty);
        assert_eq!(state.ahead, None);
        assert_eq!(
            state.diff.unwrap(),
            LocalDiff {
                added: 4,
                removed: 0,
                ahead: 0
            }
        );
        assert_eq!(state.binary_files, ["binary"]);
    }

    #[test]
    fn worktree_inventory_keeps_locked_detached_and_missing_registrations() {
        let tmp = tempfile::tempdir().unwrap();
        let main_path = tmp.path().canonicalize().unwrap().join("main");
        let repo = Repository::init(&main_path).unwrap();
        commit(&repo, "initial");
        let linked = tmp.path().canonicalize().unwrap().join("linked");
        let tree = repo.worktree("linked", &linked, None).unwrap();
        tree.lock(Some("keep")).unwrap();
        let other = open(&linked).unwrap();
        let id = other.head().unwrap().target().unwrap();
        other.set_head_detached(id).unwrap();
        assert_eq!(inventory(&linked).unwrap().0.len(), 2);
        // Move rather than remove: this fixture simulates an externally missing tree.
        std::fs::rename(&linked, tmp.path().join("moved")).unwrap();
        let (trees, _) = inventory(&main_path).unwrap();
        let tree = trees
            .iter()
            .find(|tree| Path::new(&tree.path) == linked)
            .unwrap_or_else(|| panic!("{trees:?}"));
        assert!(tree.locked);
        assert!(tree.branch.is_none());
        assert_eq!(tree.head, id.to_string());
        assert_eq!(tree.available, Some(false));
        assert!(repo.commondir().join("worktrees/linked").exists());
    }

    #[test]
    fn ahead_counts_only_commits_after_the_upstream() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = Repository::init(tmp.path()).unwrap();
        let initial = commit(&repo, "initial");
        repo.remote("origin", "https://example.invalid/repo")
            .unwrap();
        repo.reference("refs/remotes/origin/main", initial, true, "upstream")
            .unwrap();
        let name = repo.head().unwrap().shorthand().unwrap().to_owned();
        let mut config = repo.config().unwrap();
        config
            .set_str(&format!("branch.{name}.remote"), "origin")
            .unwrap();
        config
            .set_str(&format!("branch.{name}.merge"), "refs/heads/main")
            .unwrap();
        config
            .set_str("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*")
            .unwrap();
        commit(&repo, "local");
        let state = snapshot(tmp.path()).unwrap();
        assert!(!state.dirty);
        assert_eq!(state.ahead, Some(1));
        assert_eq!(state.diff.unwrap(), LocalDiff::default());
    }

    #[test]
    fn large_text_bundle_keeps_actual_line_counts_available() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = Repository::init(tmp.path()).unwrap();
        commit(&repo, "base");
        let mut bytes = vec![b'x'; 10 * 1024 * 1024];
        bytes.extend_from_slice(b"\nsecond line\n");
        std::fs::write(tmp.path().join("bundle.js"), bytes).unwrap();
        let state = snapshot(tmp.path()).unwrap();
        assert!(state.dirty);
        assert_eq!(state.diff.unwrap().added, 2);
    }

    #[test]
    fn nested_session_directory_reads_the_repository_root_and_url_rewrites() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = Repository::init(tmp.path()).unwrap();
        commit(&repo, "base");
        let nested = tmp.path().join("src/nested");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(tmp.path().join("new.txt"), "one\ntwo\n").unwrap();
        let state = snapshot(&nested).unwrap();
        assert_eq!(state.diff.unwrap().added, 2);
        assert!(super::super::git::branch(&nested).is_some());
        repo.remote("origin", "github-alias:owner/repo.git")
            .unwrap();
        repo.config()
            .unwrap()
            .set_str("url.git@github.com:.insteadOf", "github-alias:")
            .unwrap();
        assert_eq!(origin(&nested).unwrap(), "git@github.com:owner/repo.git");
    }

    #[test]
    fn conflicted_index_is_dirty_and_explicit_cache_invalidation_is_immediate() {
        let tmp = tempfile::tempdir().unwrap();
        let repo = Repository::init(tmp.path()).unwrap();
        std::fs::write(tmp.path().join("file"), "base\n").unwrap();
        let base = commit(&repo, "base");
        repo.branch("other", &repo.find_commit(base).unwrap(), false)
            .unwrap();
        std::fs::write(tmp.path().join("file"), "ours\n").unwrap();
        commit(&repo, "ours");
        let name = repo.head().unwrap().name().unwrap().to_owned();
        repo.set_head("refs/heads/other").unwrap();
        repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
            .unwrap();
        std::fs::write(tmp.path().join("file"), "theirs\n").unwrap();
        let theirs = commit(&repo, "theirs");
        repo.set_head(&name).unwrap();
        repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force()))
            .unwrap();
        let cache = Cache::default();
        assert!(!cache.snapshot(tmp.path()).unwrap().dirty);
        repo.merge(&[&repo.find_annotated_commit(theirs).unwrap()], None, None)
            .unwrap();
        assert!(repo.index().unwrap().has_conflicts());
        cache.invalidate(tmp.path());
        let state = cache.snapshot(tmp.path()).unwrap();
        assert!(state.dirty);
        assert_eq!(state.local_state().dirty, Some(true));
    }

    #[test]
    #[ignore = "manual comparison on a real checkout; no network or repository writes"]
    fn benchmark_native_and_cli_readers() {
        let directory = std::env::var_os("ENGI_AIRPLANE_GIT_BENCH_REPO")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).to_owned());
        let commands: &[&[&str]] = &[
            &["status", "--porcelain=v1", "--untracked-files=normal"],
            &["rev-parse", "--verify", "@{upstream}"],
            &["rev-list", "--count", "@{upstream}..HEAD"],
            &[
                "diff",
                "--numstat",
                "-z",
                "--no-renames",
                "--no-ext-diff",
                "--no-textconv",
                "HEAD",
                "--",
            ],
            &["ls-files", "--others", "--exclude-standard", "-z"],
            &[
                "diff",
                "--numstat",
                "-z",
                "--no-ext-diff",
                "--no-textconv",
                "HEAD",
                "--",
            ],
            &["ls-files", "--others", "--exclude-standard", "-z"],
        ];
        fn cpu_seconds(who: libc::c_int) -> f64 {
            let mut usage = std::mem::MaybeUninit::<libc::rusage>::uninit();
            assert_eq!(unsafe { libc::getrusage(who, usage.as_mut_ptr()) }, 0);
            let usage = unsafe { usage.assume_init() };
            usage.ru_utime.tv_sec as f64
                + usage.ru_stime.tv_sec as f64
                + (usage.ru_utime.tv_usec + usage.ru_stime.tv_usec) as f64 / 1_000_000.0
        }
        let cli_cpu_started = cpu_seconds(libc::RUSAGE_SELF) + cpu_seconds(libc::RUSAGE_CHILDREN);
        let started = Instant::now();
        for _ in 0..5 {
            for arguments in commands {
                let mut command = std::process::Command::new("git");
                command
                    .args([
                        "-c",
                        "core.fsmonitor=false",
                        "-c",
                        "core.hooksPath=/dev/null",
                        "-C",
                    ])
                    .arg(&directory)
                    .args(*arguments)
                    .env("GIT_OPTIONAL_LOCKS", "0");
                let _ = super::super::process::output_with_timeout(
                    &mut command,
                    Duration::from_secs(10),
                )
                .unwrap();
            }
        }
        let cli = started.elapsed();
        let cli_cpu =
            cpu_seconds(libc::RUSAGE_SELF) + cpu_seconds(libc::RUSAGE_CHILDREN) - cli_cpu_started;
        let native_cpu_started = cpu_seconds(libc::RUSAGE_SELF);
        let started = Instant::now();
        for _ in 0..5 {
            snapshot(&directory).unwrap().diff.unwrap();
        }
        println!(
            "{}: 5 local snapshots: CLI {cli:?}, native {:?}; CPU seconds {cli_cpu:.4} → {:.4}; child processes 35 → 0",
            directory.display(),
            started.elapsed(),
            cpu_seconds(libc::RUSAGE_SELF) - native_cpu_started
        );
    }
}
