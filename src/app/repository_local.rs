//! Read-only local state for all worktrees, including those without a PR.
use super::repository_inventory::git;
use crate::domain::repository_inventory::LocalState;
use std::path::Path;
pub(crate) fn inspect(path: &Path) -> LocalState {
    let mut state = LocalState::default();
    let run = || -> anyhow::Result<(bool, Option<u64>, u64, u64, Vec<String>)> {
        let dirty = !git(
            path,
            &["status", "--porcelain=v1", "--untracked-files=normal"],
        )?
        .trim()
        .is_empty();
        let upstream = git(path, &["rev-parse", "--verify", "@{upstream}"])
            .ok()
            .map(|s| s.trim().to_owned());
        let ahead = upstream.as_ref().and_then(|head| {
            git(path, &["rev-list", "--count", &format!("{head}..HEAD")])
                .ok()?
                .trim()
                .parse()
                .ok()
        });
        let diff = super::pull_requests::local_diff(path)?;
        let mut binary: Vec<String> = git(
            path,
            &[
                "diff",
                "--numstat",
                "-z",
                "--no-ext-diff",
                "--no-textconv",
                "HEAD",
                "--",
            ],
        )?
        .split('\0')
        .filter_map(|line| line.strip_prefix("-\t-\t").map(str::to_owned))
        .collect();
        for name in git(path, &["ls-files", "--others", "--exclude-standard", "-z"])?
            .split('\0')
            .filter(|s| !s.is_empty())
        {
            let file = path.join(name);
            let metadata = std::fs::symlink_metadata(&file)?;
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                continue;
            }
            use std::io::Read;
            let mut bytes = Vec::new();
            std::fs::File::open(file)?
                .take(8000)
                .read_to_end(&mut bytes)?;
            if bytes.contains(&0) {
                binary.push(name.into());
            }
        }
        binary.sort();
        binary.dedup();
        Ok((dirty, ahead, diff.added, diff.removed, binary))
    };
    match run() {
        Ok((dirty, ahead, added, removed, binary)) => {
            state.dirty = Some(dirty);
            state.ahead = ahead;
            state.added = Some(added);
            state.removed = Some(removed);
            state.binary_files = binary;
            if ahead.is_none() {
                state.error=Some("Upstream is unavailable; unpushed commits are unknown. Line counts include working-copy changes only.".into());
            }
        }
        Err(_) => state.error = Some("Local changes could not be checked.".into()),
    }
    state
}
