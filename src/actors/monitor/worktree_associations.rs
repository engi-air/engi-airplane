//! Presentation fallback for registered worktrees whose checkout cannot answer Git.
//! Use cached registrations only; never infer local changes or repair a checkout.
use super::State;
use crate::domain::{
    pull_request::{PullRequest, Repository, Review, Status},
    repository_inventory::{Inventory, Worktree},
};
use std::path::{Path, PathBuf};

fn registered_path(path: &Path) -> PathBuf {
    // macOS sessions can use either spelling of its temporary directory.
    #[cfg(target_os = "macos")]
    if let Ok(relative) = path.strip_prefix("/tmp") {
        return Path::new("/private/tmp").join(relative);
    }
    path.to_owned()
}

fn lookup<'a>(
    directory: &Path,
    inventories: &[&'a Inventory],
) -> Option<(&'a Inventory, &'a Worktree)> {
    let directory = registered_path(directory);
    let mut selected: Option<(usize, &Inventory, &Worktree)> = None;
    let mut ambiguous = false;
    for inventory in inventories {
        for tree in &inventory.worktrees {
            let path = registered_path(Path::new(&tree.path));
            if !directory.starts_with(&path) {
                continue;
            }
            let depth = path.components().count();
            match selected {
                Some((best_depth, _, _)) if depth < best_depth => {}
                Some((best_depth, previous_inventory, previous_tree)) if depth == best_depth => {
                    ambiguous |= previous_inventory.repository != inventory.repository
                        || previous_tree.branch != tree.branch;
                }
                _ => {
                    selected = Some((depth, inventory, tree));
                    ambiguous = false;
                }
            }
        }
    }
    if ambiguous {
        return None;
    }
    selected.map(|(_, inventory, tree)| (inventory, tree))
}

pub(super) fn apply(state: &mut State) {
    let inventories: Vec<&Inventory> = state
        .repository_inventory
        .iter()
        .filter(|inventory| {
            state
                .repositories
                .iter()
                .any(|repository| repository.path == inventory.repository)
        })
        .collect();
    if inventories.is_empty() {
        return;
    }
    for session in &mut state.sessions {
        if session.git_branch.is_some() {
            continue;
        }
        let Some((inventory, tree)) = lookup(session.working_directory(), &inventories) else {
            continue;
        };
        let Some(branch) = tree.branch.as_ref().filter(|branch| !branch.is_empty()) else {
            continue;
        };
        let matching: Vec<_> = inventory
            .pull_requests
            .iter()
            .filter(|pr| pr.matches_worktree(inventory.github.as_deref(), tree))
            .collect();
        let open: Vec<_> = matching
            .iter()
            .copied()
            .filter(|pr| pr.state == "open")
            .collect();
        let ambiguous = open.len() > 1;
        let request = open.first().copied().or_else(|| {
            matching
                .into_iter()
                .max_by_key(|pr| (pr.head == tree.head, pr.number))
        });
        let pull_request = request.filter(|_| !ambiguous).map(|pr| PullRequest {
            state: Some(pr.state.clone()),
            ci: pr.ci.clone(),
            draft: pr.draft,
            number: pr.number,
            title: pr.title.clone(),
            url: pr.url.clone(),
            head: pr.head.clone(),
            base: Some(pr.base.clone()),
            last_push_at: pr.details.as_ref().and_then(|details| details.last_push_at),
            last_comment_at: pr
                .details
                .as_ref()
                .and_then(|details| details.last_comment_at),
            review: (pr.state == "open")
                .then_some(pr)
                .and_then(|pr| pr.details.as_ref())
                .and_then(|details| match details.review.as_deref() {
                    Some("waiting") => Some(Review::Waiting),
                    Some("approved") => Some(Review::Approved),
                    Some("changes") => Some(Review::Changes),
                    Some("missing") => Some(Review::Missing),
                    _ => None,
                }),
            new_comments: (pr.state == "open")
                .then_some(pr)
                .and_then(|pr| pr.details.as_ref())
                .and_then(|details| details.new_comments),
            local_changes: None,
            local_diff: None,
        });
        let status = Status {
            repository: Repository {
                directory: session.working_directory().to_owned(),
                branch: branch.clone(),
            },
            pull_request,
            checked_at: inventory.remote_checked_at,
            loading: inventory.remote_checked_at == 0 && inventory.remote_error.is_none(),
            error: if ambiguous {
                Some("Multiple open pull requests for this branch".into())
            } else {
                inventory.remote_error.clone()
            },
            local_error: None,
            local_changes: None,
            local_diff: None,
        };
        session.git_branch = Some(branch.clone());
        state.pull_requests.insert(session.key(), status);
    }
}

pub(super) fn repository_for<'a>(
    state: &'a State,
    session: &crate::domain::session::Session,
) -> Option<&'a str> {
    let inventories: Vec<_> = state
        .repository_inventory
        .iter()
        .filter(|inventory| {
            state
                .repositories
                .iter()
                .any(|repository| repository.path == inventory.repository)
        })
        .collect();
    lookup(session.working_directory(), &inventories)
        .map(|(inventory, _)| inventory.repository.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{repository, repository_inventory, session::Session};

    fn fixture() -> State {
        let session = Session {
            agent: "codex",
            id: "worktree-session".into(),
            title: "Review".into(),
            cwd: "/private/tmp/registered/checkout".into(),
            workspace: None,
            git_branch: None,
            model: None,
            model_display_name: None,
            reasoning_effort: None,
            updated_at: 0,
            client: Default::default(),
            activity: Default::default(),
            target: None,
            connection: Default::default(),
            activities: Default::default(),
        };
        State {
            sessions: vec![session],
            repositories: vec![repository::Repository {
                name: "Demo".into(),
                path: "/repo".into(),
            }],
            repository_inventory: vec![Inventory {
                repository: "/repo".into(),
                github: Some("example/demo".into()),
                remote_checked_at: 100,
                worktrees: vec![Worktree {
                    path: "/private/tmp/registered/checkout".into(),
                    branch: Some("feature".into()),
                    head: "abc".into(),
                    locked: false,
                    available: Some(false),
                    prunable: Some("gitdir file points to non-existent location".into()),
                    local: None,
                }],
                pull_requests: vec![repository_inventory::PullRequest {
                    ci: None,
                    authored_by_viewer: None,
                    state: "open".into(),
                    head: "abc".into(),
                    details: None,
                    number: 42,
                    title: "Feature".into(),
                    url: "https://github.com/example/demo/pull/42".into(),
                    branch: "feature".into(),
                    head_repository: "example/demo".into(),
                    base: "main".into(),
                    draft: false,
                }],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn publication_attaches_registered_branch_and_pr_without_claiming_local_changes() {
        let source = fixture();
        let mut snapshot = source.clone();
        apply(&mut snapshot);
        let session = &snapshot.sessions[0];
        assert_eq!(session.git_branch.as_deref(), Some("feature"));
        let request = snapshot
            .pull_request(session)
            .unwrap()
            .pull_request
            .as_ref()
            .unwrap();
        assert_eq!(request.number, 42);
        assert_eq!(request.local_changes, None);
        assert_eq!(request.local_diff, None);
        assert_eq!(source.sessions[0].git_branch, None);
        assert!(source.pull_requests.is_empty());
    }

    #[test]
    fn merged_and_closed_prs_remain_attached_and_open_prs_take_priority() {
        for closed_state in ["merged", "closed"] {
            let mut state = fixture();
            state.repository_inventory[0].pull_requests[0].state = closed_state.into();
            apply(&mut state);
            let pr = state
                .pull_request(&state.sessions[0])
                .unwrap()
                .pull_request
                .as_ref()
                .unwrap();
            assert_eq!(pr.number, 42);
            assert_eq!(pr.state.as_deref(), Some(closed_state));
            assert_eq!(pr.review, None);
        }
        let mut state = fixture();
        let mut historical = state.repository_inventory[0].pull_requests[0].clone();
        historical.state = "merged".into();
        historical.number = 100;
        state.repository_inventory[0].pull_requests.push(historical);
        apply(&mut state);
        assert_eq!(
            state
                .pull_request(&state.sessions[0])
                .unwrap()
                .pull_request
                .as_ref()
                .unwrap()
                .number,
            42
        );
    }

    #[test]
    fn closed_history_prefers_the_registered_head_over_a_reused_branch_name() {
        let mut state = fixture();
        state.repository_inventory[0].pull_requests[0].state = "merged".into();
        let mut reused = state.repository_inventory[0].pull_requests[0].clone();
        reused.number = 100;
        reused.head = "different-head".into();
        state.repository_inventory[0].pull_requests.push(reused);
        apply(&mut state);
        assert_eq!(
            state
                .pull_request(&state.sessions[0])
                .unwrap()
                .pull_request
                .as_ref()
                .unwrap()
                .number,
            42
        );
    }

    #[test]
    fn removing_registration_removes_the_published_association() {
        let (publisher, receiver, _) = super::super::Publisher::channel(State::default());
        let mut source = fixture();
        source.revision = 1;
        publisher.send_replace(std::sync::Arc::new(source.clone()));
        assert_eq!(
            receiver.borrow().sessions[0].git_branch.as_deref(),
            Some("feature")
        );
        assert_eq!(repository_for(&source, &source.sessions[0]), Some("/repo"));
        source.revision = 2;
        source.repository_inventory.clear();
        publisher.send_replace(std::sync::Arc::new(source));
        assert_eq!(receiver.borrow().sessions[0].git_branch, None);
        assert!(receiver.borrow().pull_requests.is_empty());
    }

    #[test]
    fn direct_git_wins_and_unregistered_or_ambiguous_paths_are_not_guessed() {
        let mut state = fixture();
        state.sessions[0].git_branch = Some("actual-branch".into());
        apply(&mut state);
        assert_eq!(
            state.sessions[0].git_branch.as_deref(),
            Some("actual-branch")
        );
        assert!(state.pull_requests.is_empty());
        let mut state = fixture();
        state.repositories.clear();
        apply(&mut state);
        assert_eq!(state.sessions[0].git_branch, None);
        let mut state = fixture();
        let mut conflict = state.repository_inventory[0].worktrees[0].clone();
        conflict.branch = Some("different".into());
        state.repository_inventory[0].worktrees.push(conflict);
        apply(&mut state);
        assert_eq!(state.sessions[0].git_branch, None);
    }

    #[test]
    fn subdirectories_match_but_sibling_prefixes_forks_and_detached_heads_do_not() {
        let mut state = fixture();
        state.sessions[0].cwd.push("src");
        apply(&mut state);
        assert_eq!(state.sessions[0].git_branch.as_deref(), Some("feature"));
        let mut state = fixture();
        state.sessions[0].cwd = "/private/tmp/registered/checkout-other".into();
        apply(&mut state);
        assert_eq!(state.sessions[0].git_branch, None);
        let mut state = fixture();
        state.repository_inventory[0].pull_requests[0].head_repository = "someone/fork".into();
        apply(&mut state);
        assert!(
            state
                .pull_request(&state.sessions[0])
                .unwrap()
                .pull_request
                .is_none()
        );
        let mut state = fixture();
        state.repository_inventory[0].worktrees[0].branch = None;
        apply(&mut state);
        assert_eq!(state.sessions[0].git_branch, None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn tmp_and_private_tmp_refer_to_the_same_registration() {
        let mut state = fixture();
        state.sessions[0].cwd = "/tmp/registered/checkout".into();
        apply(&mut state);
        assert_eq!(state.sessions[0].git_branch.as_deref(), Some("feature"));
    }
}
