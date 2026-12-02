//! Cached repository discovery and non-live rows. Never grants agent authority.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSession {
    pub id: String,
    pub title: String,
    pub directory: String,
    pub branch: Option<String>,
    pub updated_at: i64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Worktree {
    #[serde(default)]
    pub available: Option<bool>,
    #[serde(default)]
    pub prunable: Option<String>,
    #[serde(default)]
    pub local: Option<LocalState>,
    pub path: String,
    pub branch: Option<String>,
    pub head: String,
    pub locked: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    #[serde(default)]
    pub ci: Option<String>,
    #[serde(default)]
    pub authored_by_viewer: Option<bool>,
    #[serde(default = "open_state")]
    pub state: String,
    #[serde(default)]
    pub head: String,
    #[serde(default)]
    pub details: Option<PullDetails>,
    pub number: u64,
    pub title: String,
    pub url: String,
    pub branch: String,
    pub head_repository: String,
    pub base: String,
    pub draft: bool,
}
impl PullRequest {
    pub fn matches_worktree(&self, repository: Option<&str>, worktree: &Worktree) -> bool {
        repository.is_some_and(|repo| repo.eq_ignore_ascii_case(&self.head_repository))
            && worktree.branch.as_deref() == Some(self.branch.as_str())
    }
}
fn open_state() -> String {
    "open".into()
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalState {
    pub dirty: Option<bool>,
    pub ahead: Option<u64>,
    pub added: Option<u64>,
    pub removed: Option<u64>,
    pub binary_files: Vec<String>,
    pub error: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullDetails {
    pub review: Option<String>,
    pub new_comments: Option<bool>,
    pub checked_at: u64,
    pub last_push_at: Option<i64>,
    pub last_comment_at: Option<i64>,
    pub error: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub repository: String,
    pub name: String,
    pub github: Option<String>,
    pub branches: Vec<String>,
    #[serde(default)]
    pub branch_checked_at: std::collections::BTreeMap<String, u64>,
    pub worktrees: Vec<Worktree>,
    pub pull_requests: Vec<PullRequest>,
    pub saved_sessions: Vec<SavedSession>,
    pub local_checked_at: u64,
    pub remote_checked_at: u64,
    pub local_error: Option<String>,
    pub remote_error: Option<String>,
    pub sessions_error: Option<String>,
    pub cache_error: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub repository: String,
    pub repository_name: String,
    pub directory: Option<String>,
    pub branch: Option<String>,
    pub saved_session: Option<SavedSession>,
    pub worktree: Option<Worktree>,
    pub pull_requests: Vec<PullRequest>,
    pub error: Option<String>,
}
/// Open idle sessions still occupy their worktree. Hidden-app preferences must
/// not manufacture a second launch opportunity for an already open session.
pub fn candidates(
    inventories: &[Inventory],
    sessions: &[super::session::Session],
) -> Vec<Candidate> {
    let paths: Vec<_> = inventories
        .iter()
        .flat_map(|i| i.worktrees.iter().map(|t| std::path::Path::new(&t.path)))
        .collect();
    let active: HashSet<_> = sessions
        .iter()
        .filter_map(|s| {
            paths
                .iter()
                .copied()
                .filter(|root| s.working_directory().starts_with(root) || s.cwd.starts_with(root))
                .max_by_key(|root| root.components().count())
        })
        .collect();
    let mut seen_paths = HashSet::new();
    let mut seen_prs = HashSet::new();
    let mut result = Vec::new();
    for inventory in inventories {
        for tree in &inventory.worktrees {
            if !seen_paths.insert(tree.path.clone())
                || active.contains(std::path::Path::new(&tree.path))
                || inventory.saved_sessions.iter().any(|saved| {
                    saved.directory == tree.path
                        && sessions
                            .iter()
                            .any(|s| s.agent == "codex" && s.id == saved.id)
                })
            {
                continue;
            }
            let saved = inventory
                .saved_sessions
                .iter()
                .filter(|saved| saved.directory == tree.path)
                .max_by_key(|saved| {
                    (
                        saved.branch.is_none() || saved.branch == tree.branch,
                        saved.updated_at,
                        &saved.id,
                    )
                })
                .cloned();
            let mut prs: Vec<_> = inventory
                .pull_requests
                .iter()
                .filter(|pr| pr.matches_worktree(inventory.github.as_deref(), tree))
                .cloned()
                .collect();
            prs.sort_by(|a, b| (b.state == "open", b.number).cmp(&(a.state == "open", a.number)));
            let title = saved
                .as_ref()
                .map(|s| s.title.clone())
                .filter(|s| !s.trim().is_empty())
                .or_else(|| tree.branch.clone())
                .unwrap_or_else(|| format!("{} · detached HEAD", inventory.name));
            result.push(Candidate {
                id: format!("worktree:{}", tree.path),
                kind: if saved.is_some() {
                    "resume"
                } else {
                    "worktree"
                }
                .into(),
                title,
                repository: inventory.repository.clone(),
                repository_name: inventory.name.clone(),
                directory: Some(tree.path.clone()),
                branch: tree.branch.clone(),
                worktree: Some(tree.clone()),
                saved_session: saved,
                pull_requests: prs,
                error: inventory
                    .local_error
                    .clone()
                    .or(inventory.sessions_error.clone())
                    .or(inventory.remote_error.clone())
                    .or(inventory.cache_error.clone()),
            });
        }
        for pr in &inventory.pull_requests {
            if pr.state != "open" || pr.authored_by_viewer != Some(true) {
                continue;
            }
            // A PR with any local worktree belongs there, even when that tree's
            // row is suppressed by a live session. Fork heads do not collide.
            if inventory
                .worktrees
                .iter()
                .any(|tree| pr.matches_worktree(inventory.github.as_deref(), tree))
            {
                continue;
            }
            if !seen_prs.insert(pr.url.clone()) {
                continue;
            }
            result.push(Candidate {
                id: format!("pull-request:{}", pr.url),
                kind: "pull_request".into(),
                title: pr.title.clone(),
                repository: inventory.repository.clone(),
                repository_name: inventory.name.clone(),
                directory: None,
                branch: Some(pr.branch.clone()),
                worktree: None,
                saved_session: None,
                pull_requests: vec![pr.clone()],
                error: inventory
                    .remote_error
                    .clone()
                    .or(inventory.cache_error.clone()),
            });
        }
    }
    result.sort_by(|a, b| {
        let kind_rank = |row: &Candidate| match row.kind.as_str() {
            "resume" => 0,
            "worktree" => 1,
            _ => 2,
        };
        let primary = |row: &Candidate| row.pull_requests.first().map(|pr| pr.number);
        (
            kind_rank(a),
            primary(a).is_none(),
            std::cmp::Reverse(primary(a).unwrap_or(0)),
            a.title.to_lowercase(),
            &a.id,
        )
            .cmp(&(
                kind_rank(b),
                primary(b).is_none(),
                std::cmp::Reverse(primary(b).unwrap_or(0)),
                b.title.to_lowercase(),
                &b.id,
            ))
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pr(number: u64, branch: &str, repo: &str) -> PullRequest {
        PullRequest {
            ci: None,
            authored_by_viewer: Some(true),
            state: "open".into(),
            head: String::new(),
            details: None,
            number,
            title: format!("PR {number}"),
            url: format!("https://github.com/example/demo/pull/{number}"),
            branch: branch.into(),
            head_repository: repo.into(),
            base: "main".into(),
            draft: false,
        }
    }
    fn saved(id: &str, branch: &str, time: i64) -> SavedSession {
        SavedSession {
            id: id.into(),
            title: id.into(),
            directory: "/work/feature".into(),
            branch: Some(branch.into()),
            updated_at: time,
        }
    }
    #[test]
    fn only_own_prs_or_worktree_links_are_visible() {
        let foreign = |number, branch, repo| PullRequest {
            authored_by_viewer: Some(false),
            ..pr(number, branch, repo)
        };
        let inventory = Inventory {
            github: Some("example/demo".into()),
            worktrees: vec![Worktree {
                path: "/work/feature".into(),
                branch: Some("feature".into()),
                head: "abc".into(),
                locked: false,
                available: Some(true),
                prunable: None,
                local: None,
            }],
            pull_requests: vec![
                pr(1, "own-remote", "example/demo"),
                foreign(2, "feature", "EXAMPLE/DEMO"),
                foreign(3, "unrelated", "example/demo"),
                foreign(4, "feature", "someone/demo"),
                PullRequest {
                    state: "merged".into(),
                    ..foreign(5, "feature", "example/demo")
                },
                PullRequest {
                    state: "closed".into(),
                    ..pr(6, "old", "example/demo")
                },
                pr(7, "own-fork", "my-fork/demo"),
            ],
            ..Default::default()
        };
        let rows = candidates(&[inventory], &[]);
        assert_eq!(rows.len(), 3);
        let worktree = rows.iter().find(|row| row.kind == "worktree").unwrap();
        assert_eq!(
            worktree
                .pull_requests
                .iter()
                .map(|pr| pr.number)
                .collect::<Vec<_>>(),
            vec![2, 5]
        );
        let remote: Vec<_> = rows
            .iter()
            .filter(|row| row.kind == "pull_request")
            .map(|row| row.pull_requests[0].number)
            .collect();
        assert_eq!(remote, vec![7, 1]);
    }

    #[test]
    fn legacy_cache_without_author_does_not_show_unrelated_prs() {
        let mut value = serde_json::to_value(pr(1, "remote", "example/demo")).unwrap();
        value.as_object_mut().unwrap().remove("authoredByViewer");
        let cached: PullRequest = serde_json::from_value(value).unwrap();
        assert_eq!(cached.authored_by_viewer, None);
        let inventory = Inventory {
            pull_requests: vec![cached],
            ..Default::default()
        };
        assert!(candidates(&[inventory], &[]).is_empty());
    }

    #[test]
    fn closed_links_remain_on_missing_worktrees_and_open_is_primary() {
        let mut open = pr(2, "feature", "example/demo");
        open.state = "open".into();
        let mut closed = pr(10, "feature", "example/demo");
        closed.state = "closed".into();
        let mut merged = pr(11, "feature", "example/demo");
        merged.state = "merged".into();
        let orphan = PullRequest {
            state: "closed".into(),
            ..pr(99, "old", "example/demo")
        };
        let mut inventory = Inventory {
            repository: "/main".into(),
            name: "demo".into(),
            github: Some("example/demo".into()),
            worktrees: vec![Worktree {
                path: "/gone".into(),
                branch: Some("feature".into()),
                head: "abc".into(),
                locked: false,
                available: Some(false),
                prunable: Some("Missing folder".into()),
                local: None,
            }],
            pull_requests: vec![closed, merged, open, orphan],
            ..Default::default()
        };
        let rows = candidates(&[inventory.clone()], &[]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].pull_requests[0].number, 2);
        assert_eq!(rows[0].worktree.as_ref().unwrap().available, Some(false));
        inventory.pull_requests.retain(|p| p.state != "open");
        let rows = candidates(&[inventory], &[]);
        assert_eq!(rows[0].pull_requests[0].state, "merged");
        assert_eq!(rows[0].pull_requests.len(), 2);
    }
    #[test]
    fn candidates_deduplicate_live_scopes_resume_metadata_and_fork_heads() {
        let inventory = Inventory {
            repository: "/work/main".into(),
            name: "demo".into(),
            github: Some("example/demo".into()),
            worktrees: vec![
                Worktree {
                    available: None,
                    prunable: None,
                    local: None,
                    path: "/work/main".into(),
                    branch: Some("main".into()),
                    head: "a".into(),
                    locked: false,
                },
                Worktree {
                    available: None,
                    prunable: None,
                    local: None,
                    path: "/work/feature".into(),
                    branch: Some("feature".into()),
                    head: "b".into(),
                    locked: false,
                },
                Worktree {
                    available: None,
                    prunable: None,
                    local: None,
                    path: "/work/new".into(),
                    branch: Some("new".into()),
                    head: "c".into(),
                    locked: false,
                },
            ],
            saved_sessions: vec![
                saved("older", "feature", 1),
                saved("latest", "feature", 2),
                saved("wrong-branch", "other", 3),
            ],
            pull_requests: vec![
                pr(1, "feature", "example/demo"),
                pr(2, "remote", "example/demo"),
                pr(3, "feature", "fork/demo"),
                pr(4, "main", "example/demo"),
            ],
            ..Default::default()
        };
        let session = super::super::session::Session {
            agent: "codex",
            id: "live".into(),
            title: "Open idle thread".into(),
            cwd: "/work/main/src".into(),
            workspace: None,
            git_branch: Some("main".into()),
            model: None,
            model_display_name: None,
            reasoning_effort: None,
            updated_at: 0,
            client: super::super::session::Client::Terminal,
            activity: super::super::session::Activity::Idle,
            connection: super::super::session::ConnectionState::live(false),
            activities: Default::default(),
            target: None,
        };
        let rows = candidates(
            &[inventory.clone(), inventory.clone()],
            std::slice::from_ref(&session),
        );
        assert_eq!(rows.len(), 4);
        // Category priority wins over the higher PR numbers on remote-only rows.
        assert_eq!(
            rows.iter().map(|row| row.kind.as_str()).collect::<Vec<_>>(),
            vec!["resume", "worktree", "pull_request", "pull_request"]
        );
        assert_eq!(rows[2].pull_requests[0].number, 3);
        assert_eq!(rows[3].pull_requests[0].number, 2);
        assert!(
            !rows
                .iter()
                .any(|row| row.directory.as_deref() == Some("/work/main"))
        );
        let resume = rows.iter().find(|r| r.kind == "resume").unwrap();
        assert_eq!(resume.saved_session.as_ref().unwrap().id, "latest");
        let mut switched = inventory.clone();
        switched.worktrees.iter_mut()
            .find(|tree| tree.path == "/work/feature")
            .unwrap().branch = Some("renamed-feature".into());
        let switched_rows = candidates(&[switched], &[]);
        let switched_row = switched_rows.iter()
            .find(|row| row.directory.as_deref() == Some("/work/feature"))
            .unwrap();
        assert_eq!(switched_row.saved_session.as_ref().unwrap().id, "wrong-branch");
        assert_eq!(resume.pull_requests.len(), 1);
        assert!(
            rows.iter()
                .any(|r| r.kind == "worktree" && r.branch.as_deref() == Some("new"))
        );
        assert_eq!(rows.iter().filter(|r| r.kind == "pull_request").count(), 2);
        assert!(
            rows.iter()
                .filter(|r| r.kind == "pull_request")
                .all(|r| r.directory.is_none())
        );
        let mut active = session;
        active.id = "latest".into();
        active.cwd = "/symlink/feature".into();
        assert!(
            !candidates(&[inventory], &[active])
                .iter()
                .any(|row| row.kind == "resume")
        );
    }
}
