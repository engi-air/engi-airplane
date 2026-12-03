//! Bounded read-only worktree/GitHub discovery. No fetch, checkout, prune or launch.
use crate::domain::repository_inventory::{Inventory, Worktree};
use anyhow::{Context, Result, ensure};
use std::path::Path;

/// Porcelain decoding retained only for explicitly requested worktree operations.
pub(crate) fn trees(text: &str) -> Vec<Worktree> {
    let mut result = Vec::new();
    let mut row: Option<Worktree> = None;
    let mut exclude = false;
    for field in text.split('\0') {
        if field.is_empty() {
            if !exclude {
                if let Some(tree) = row.take() {
                    result.push(tree);
                }
            } else {
                row = None;
            }
            exclude = false;
            continue;
        }
        if let Some(path) = field.strip_prefix("worktree ") {
            row = Some(Worktree {
                available: None,
                prunable: None,
                local: None,
                path: path.into(),
                branch: None,
                head: String::new(),
                locked: false,
            });
        } else if field == "bare" {
            exclude = true;
        } else if let Some(row) = row.as_mut() {
            if let Some(branch) = field.strip_prefix("branch refs/heads/") {
                row.branch = Some(branch.into());
            } else if let Some(head) = field.strip_prefix("HEAD ") {
                row.head = head.into();
            } else if field.starts_with("locked") {
                row.locked = true;
            } else if let Some(reason) = field.strip_prefix("prunable") {
                row.prunable = Some(reason.trim().into());
            }
        }
    }
    if !exclude {
        if let Some(tree) = row {
            result.push(tree);
        }
    }
    result
}
fn local(
    path: &Path,
    previous: Option<&Inventory>,
    changed: Option<&Path>,
    cache: Option<&super::local_git::Cache>,
) -> Result<(Vec<Worktree>, Vec<String>)> {
    let (mut worktrees, branches) = super::local_git::inventory(path)?;
    ensure!(worktrees.len() <= 1024, "Too many repository worktrees");
    for tree in &mut worktrees {
        tree.available = Some(Path::new(&tree.path).is_dir());
        if tree.available == Some(true) {
            tree.path = std::fs::canonicalize(&tree.path)?
                .to_str()
                .context("Non-Unicode worktree path")?
                .into();
            let cached_tree = previous.and_then(|inventory| {
                inventory.worktrees.iter().find(|old| {
                    old.path == tree.path && old.head == tree.head && old.branch == tree.branch
                })
            });
            tree.local = if changed.is_some_and(|changed| changed != Path::new(&tree.path)) {
                cached_tree.and_then(|old| old.local.clone())
            } else {
                None
            }
            .or_else(|| {
                Some(if let Some(cache) = cache {
                    super::repository_local::inspect_cached(Path::new(&tree.path), cache)
                } else {
                    super::repository_local::inspect(Path::new(&tree.path))
                })
            });
        }
    }
    worktrees.sort_by(|a, b| a.path.cmp(&b.path));
    worktrees.dedup_by(|a, b| a.path == b.path);
    Ok((worktrees, branches))
}
#[cfg(test)]
pub(crate) fn inspect(
    repository: &crate::domain::repository::Repository,
    previous: Inventory,
    network: bool,
    now: u64,
) -> Inventory {
    inspect_scoped(repository, previous, network, now, None, None, None)
}

pub(crate) fn inspect_background(
    github: Option<&super::github_auth::GitHub>,
    cache: &super::local_git::Cache,
    repository: &crate::domain::repository::Repository,
    previous: Inventory,
    network: bool,
    now: u64,
) -> Inventory {
    inspect_scoped(
        repository,
        previous,
        network,
        now,
        None,
        Some(cache),
        github,
    )
}

/// Refresh the changed worktree before publishing an operation result. Other
/// unchanged worktrees retain their cached statistics; no GitHub request is made.
pub(crate) fn inspect_after_operation(
    repository: &crate::domain::repository::Repository,
    previous: Inventory,
    changed: &Path,
    now: u64,
) -> Inventory {
    inspect_scoped(repository, previous, false, now, Some(changed), None, None)
}

fn inspect_scoped(
    repository: &crate::domain::repository::Repository,
    mut previous: Inventory,
    network: bool,
    now: u64,
    changed: Option<&Path>,
    cache: Option<&super::local_git::Cache>,
    github: Option<&super::github_auth::GitHub>,
) -> Inventory {
    let path = Path::new(&repository.path);
    previous.repository = repository.path.clone();
    previous.name = repository.name.clone();
    match local(path, Some(&previous), changed, cache) {
        Ok((worktrees, branches)) => {
            previous.worktrees = worktrees;
            previous.branches = branches;
            previous.local_checked_at = now;
            previous.local_error = None;
            match crate::agents::codex::saved_sessions::find(&previous.worktrees) {
                Ok(rows) => {
                    previous.saved_sessions = rows;
                    previous.sessions_error = None;
                }
                Err(_) => {
                    previous.sessions_error = Some("Saved Codex sessions could not be read.".into())
                }
            }
        }
        Err(_) => {
            previous.local_error = Some("Could not refresh worktrees. Showing cached data.".into());
            return previous;
        }
    }
    let rebases: std::collections::BTreeMap<_, _> = previous
        .worktrees
        .iter()
        .filter(|t| t.available != Some(false))
        .filter_map(|tree| {
            let branch = tree.branch.as_ref()?;
            let time =
                super::pull_requests::last_rebase(&crate::domain::pull_request::Repository {
                    directory: tree.path.clone().into(),
                    branch: branch.clone(),
                });
            Some((branch.clone(), time))
        })
        .collect();
    if network {
        let remote = super::local_git::origin(path)
            .ok()
            .and_then(|s| super::pull_requests::slug(s.trim()))
            .map(|repo| repo.to_ascii_lowercase());
        if remote != previous.github {
            previous.pull_requests.clear();
            previous.branch_checked_at.clear();
            previous.remote_checked_at = 0;
        }
        previous.github = remote;
        match previous.github.as_deref() {
            Some(repo) => match super::repository_prs::collect(github,repo,&previous,now) {
                Ok((rows,checked,error))=>{previous.pull_requests=rows;previous.branch_checked_at=checked;previous.remote_checked_at=now;previous.remote_error=error;},
                Err(_)=>previous.remote_error=Some("Could not refresh GitHub PRs. Connect GitHub in Settings and check the network; cached PRs are retained.".into()),
            },
            None=>{previous.remote_checked_at=now;previous.remote_error=Some("No GitHub origin remote. Local worktrees are available.".into());}
        }
    }
    for pr in &mut previous.pull_requests {
        if !previous
            .github
            .as_deref()
            .is_some_and(|repo| repo.eq_ignore_ascii_case(&pr.head_repository))
        {
            continue;
        }
        if let Some(details) = &mut pr.details {
            if let Some(push) = details.last_push_at {
                let cutoff = rebases
                    .get(&pr.branch)
                    .copied()
                    .flatten()
                    .unwrap_or(push)
                    .max(push);
                details.new_comments =
                    Some(details.last_comment_at.is_some_and(|time| time > cutoff));
            }
        }
    }
    previous
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nul_worktree_records_preserve_paths_and_skip_bare_and_prunable() {
        let parsed = trees(
            "worktree /work/a\nspace\0HEAD 123\0branch refs/heads/feature\0locked reason\0\0worktree /gone\0prunable missing\0\0worktree /bare\0bare\0\0worktree /detached\0HEAD abc\0detached\0\0",
        );
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].path, "/work/a\nspace");
        assert!(parsed[0].locked);
        assert_eq!(parsed[0].branch.as_deref(), Some("feature"));
        assert_eq!(parsed[1].prunable.as_deref(), Some("missing"));
        assert!(parsed[2].branch.is_none());
    }
    #[test]
    fn local_scan_discovers_real_linked_worktree_without_modifying_git() {
        let tmp = tempfile::tempdir().unwrap();
        let main = tmp.path().join("main");
        let linked = tmp.path().join("linked");
        let run = |path: &Path, args: &[&str]| {
            let mut c = std::process::Command::new("git");
            c.arg("-C").arg(path).args(args);
            assert!(c.output().unwrap().status.success());
        };
        std::fs::create_dir(&main).unwrap();
        run(&main, &["init", "-q"]);
        run(
            &main,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "--allow-empty",
                "-qm",
                "Initial",
            ],
        );
        run(
            &main,
            &[
                "worktree",
                "add",
                "-qb",
                "feature",
                linked.to_str().unwrap(),
            ],
        );
        let (trees, branches) = local(&main, None, None, None).unwrap();
        assert_eq!(trees.len(), 2);
        assert!(branches.contains(&"feature".into()));
        assert!(trees.iter().any(|t| t.branch.as_deref() == Some("feature")
            && t.path == linked.canonicalize().unwrap().to_str().unwrap()));
    }
}
