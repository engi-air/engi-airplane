//! Explicit, one-at-a-time repository actions; plans are kept only in this actor.
use super::*;
use crate::app::worktree_operations::{self, Outcome, Plan};
use crate::domain::repository_action::{Request, Status};
use tokio::task::JoinSet;
pub(super) enum ResultValue {
    ReadyPullRequest { id: String, url: String },
    Plan(Plan),
    Done {
        outcome: Outcome,
        inventory: crate::domain::repository_inventory::Inventory,
        pull_requests: Vec<crate::domain::pull_request::Status>,
    },
    Open(String),
    Managed,
    Renamed {
        id: String,
        name: String,
        operation: String,
    },
}
pub(super) struct Actions {
    github: Option<crate::app::github_auth::GitHub>,
    cache: Arc<crate::app::local_git::Cache>,
    plan: Option<Plan>,
    jobs: JoinSet<Result<ResultValue, String>>,
}
impl Actions {
    pub fn new() -> Self {
        Self {
            github: None,
            cache: Arc::new(Default::default()),
            plan: None,
            jobs: JoinSet::new(),
        }
    }
    pub fn configure(&mut self, github: crate::app::github_auth::GitHub, cache: Arc<crate::app::local_git::Cache>) {
        self.github = Some(github); self.cache = cache;
    }
    pub fn busy(&self) -> bool {
        !self.jobs.is_empty()
    }
    pub async fn next(&mut self) -> Result<ResultValue, String> {
        match self.jobs.join_next().await {
            Some(Ok(v)) => v,
            _ => Err("Repository operation worker stopped".into()),
        }
    }
    fn open_conversation(
        &mut self,
        state: &mut State,
        candidate: &str,
        message: Option<String>,
        images: Vec<String>,
    ) -> Result<(), String> {
        let row = state
            .repository_candidates()
            .into_iter()
            .find(|row| row.id == candidate)
            .ok_or("This row changed. Refresh the list")?;
        if !state
            .repositories
            .iter()
            .any(|repo| repo.path == row.repository)
        {
            return Err("This repository is no longer registered".into());
        }
        if let Some(message) = &message {
            crate::domain::message_input::validate(message, &images)
                .map_err(|error| error.to_string())?;
        }
        state.repository_action = Status {
            phase: "opening".into(),
            ..Default::default()
        };
        self.jobs.spawn(async move {
            tokio::task::spawn_blocking(move || {
                let path =
                    std::path::Path::new(row.directory.as_ref().ok_or("Create a worktree first")?);
                match message {
                    Some(message) => crate::agents::codex::managed::open_with_message(
                        path,
                        row.saved_session
                            .as_ref()
                            .map(|session| session.id.as_str()),
                        &message,
                        &images,
                    ),
                    None => crate::agents::codex::managed::open(
                        path,
                        row.saved_session.as_ref().map(|s| s.id.as_str()),
                    ),
                }
                .map_err(|error| format!("{error:#}"))?;
                Ok(ResultValue::Managed)
            })
            .await
            .map_err(|_| "Could not open Codex conversation".to_owned())?
        });
        Ok(())
    }
    pub fn request(
        &mut self,
        state: &mut State,
        request: Request,
        inventory: &mut super::repository_inventory::Checker,
    ) {
        let operation_id = match &request {
            Request::Rename { id, .. } | Request::ReadyPullRequest { id, .. } => Some(id.clone()),
            _ => None,
        };
        let result = (|| -> Result<(), String> {
            if matches!(request, Request::Cancel) {
                if !self.busy() {
                    self.plan = None;
                    state.repository_action = Status::default();
                }
                return Ok(());
            }
            if self.busy() {
                return Err("A repository operation is already running".into());
            }
            match request {
                Request::ReadyPullRequest { id, url } => {
                    if id.is_empty() || id.len() > 128 {
                        return Err("Invalid pull request operation".into());
                    }
                    let known = state.pull_requests.values().any(|status| {
                        status.pull_request.as_ref().is_some_and(|pr| pr.url == url && pr.draft)
                    }) || state.repository_inventory.iter().any(|inventory| {
                        inventory.pull_requests.iter().any(|pr| pr.url == url && pr.draft && pr.state == "open")
                    });
                    if !known {
                        return Err("This draft pull request is no longer available. Refresh the list".into());
                    }
                    state.repository_action = Status {
                        phase: "running".into(), operation_id: Some(id.clone()), ..Default::default()
                    };
                    let github = self.github.clone();
                self.jobs.spawn(async move {
                        tokio::task::spawn_blocking(move || {
                            crate::app::pull_requests::github::mark_ready(github.as_ref(), &url)
                                .map_err(|error| format!("{error:#}"))?;
                            Ok(ResultValue::ReadyPullRequest { id, url })
                        }).await.map_err(|_| "Could not mark pull request ready".to_owned())?
                    });
                }
                Request::Leave { session } => {
                    let source = state
                        .sessions
                        .iter()
                        .find(|source| source.key() == session)
                        .cloned()
                        .ok_or("This conversation is no longer available")?;
                    if source.agent != "codex"
                        || source.client != crate::domain::session::Client::Monitor
                        || !state.preferences.applications.enabled(source.client)
                    {
                        return Err("Only Engi conversations can be left".into());
                    }
                    state.repository_action = Status {
                        phase: "leaving".into(),
                        ..Default::default()
                    };
                    self.jobs.spawn(async move {
                        tokio::task::spawn_blocking(move || {
                            crate::agents::codex::managed::leave(&source)
                                .map_err(|error| format!("{error:#}"))?;
                            Ok(ResultValue::Managed)
                        })
                        .await
                        .map_err(|_| "Could not leave Codex conversation".to_owned())?
                    });
                }
                Request::Rename { id, session, name } => {
                    if id.is_empty() || id.len() > 128 {
                        return Err("Invalid rename operation".into());
                    }
                    let source = state
                        .history_source(&session)
                        .ok_or("This conversation is no longer available")?;
                    if source.agent != "codex"
                        || !state.preferences.applications.enabled(source.client)
                    {
                        return Err("This conversation cannot be renamed".into());
                    }
                    let name = name.trim().to_owned();
                    if name.is_empty()
                        || name.chars().count() > 200
                        || name.chars().any(char::is_control)
                    {
                        return Err("Enter a name of 1–200 characters on one line".into());
                    }
                    state.repository_action = Status {
                        phase: "renaming".into(),
                        operation_id: Some(id.clone()),
                        ..Default::default()
                    };
                    self.jobs.spawn(async move {
                        tokio::task::spawn_blocking(move || {
                            crate::agents::codex::managed::rename(&source, &name)
                                .map_err(|error| format!("{error:#}"))?;
                            Ok(ResultValue::Renamed {
                                id: source.id,
                                name,
                                operation: id,
                            })
                        })
                        .await
                        .map_err(|_| "Could not rename conversation".to_owned())?
                    });
                }
                Request::Start {
                    candidate,
                    message,
                    images,
                } => {
                    self.open_conversation(state, &candidate, Some(message), images)?;
                }
                Request::Plan {
                    candidate,
                    operation,
                } => {
                    let source = state
                        .repository_candidates()
                        .into_iter()
                        .find(|e| e.id == candidate)
                        .ok_or("This row changed. Refresh the list")?;
                    if source
                        .directory
                        .as_ref()
                        .is_some_and(|path| state.repositories.iter().any(|r| r.path == *path))
                        && operation == "delete"
                    {
                        return Err("Registered repository roots cannot be removed".into());
                    }
                    self.plan = None;
                    state.repository_action = Status {
                        phase: "planning".into(),
                        ..Default::default()
                    };
                    self.jobs.spawn(async move {
                        tokio::task::spawn_blocking(move || {
                            worktree_operations::prepare(source, &operation)
                        })
                        .await
                        .map_err(|_| "Worktree preview failed".to_owned())?
                        .map(ResultValue::Plan)
                        .map_err(|e| e.to_string())
                    });
                }
                Request::Confirm {
                    id,
                    option,
                    message,
                } => {
                    let plan = self
                        .plan
                        .as_ref()
                        .filter(|p| p.view.id == id)
                        .ok_or("This confirmation expired. Open a new preview")?;
                    if !state
                        .repository_candidates()
                        .iter()
                        .any(|row| row.id == plan.source.id)
                        || !state
                            .repositories
                            .iter()
                            .any(|r| r.path == plan.source.repository)
                    {
                        return Err(
                            "Repository or session state changed. Open a new preview".into()
                        );
                    }
                    if !plan.view.choices.iter().any(|c| c.id == option) {
                        return Err("Unknown confirmation choice".into());
                    }
                    if plan.view.message_required && message.trim().is_empty() {
                        return Err("Enter a commit message".into());
                    }
                    if message.len() > 16000 {
                        return Err("Commit message is too long".into());
                    }
                    let plan = self.plan.take().unwrap();
                    let repository = state
                        .repositories
                        .iter()
                        .find(|repository| repository.path == plan.source.repository)
                        .cloned()
                        .ok_or("This repository is no longer registered")?;
                    let previous = state
                        .repository_inventory
                        .iter()
                        .find(|inventory| inventory.repository == repository.path)
                        .cloned()
                        .unwrap_or_default();
                    let affected_path = std::path::PathBuf::from(&plan.view.path);
                    let pull_requests: std::collections::HashMap<_, _> = state
                        .pull_requests
                        .values()
                        .filter(|status| status.repository.directory == affected_path)
                        .map(|status| (status.repository.clone(), status.clone()))
                        .collect();
                    state.repository_action = Status {
                        phase: "running".into(),
                        plan: Some(plan.view.clone()),
                        ..Default::default()
                    };
                    let cache = self.cache.clone();
                    self.jobs.spawn(async move {
                        tokio::task::spawn_blocking(move || {
                            let outcome = worktree_operations::execute(plan, &option, &message);
                            cache.invalidate(&affected_path);
                            let now = super::now();
                            let inventory =
                                crate::app::repository_inventory::inspect_after_operation(
                                    &repository,
                                    previous,
                                    &affected_path,
                                    now,
                                );
                            let pull_requests = pull_requests
                                .into_iter()
                                .map(|(repository, status)| {
                                    crate::app::pull_requests::inspect(
                                        repository,
                                        Some(status),
                                        false,
                                        now,
                                    )
                                })
                                .collect();
                            ResultValue::Done {
                                outcome,
                                inventory,
                                pull_requests,
                            }
                        })
                        .await
                        .map_err(|_| {
                            "Worktree operation failed. Inspect the repository before retrying"
                                .into()
                        })
                    });
                }
                Request::Refresh { candidate } => {
                    let row = state
                        .repository_candidates()
                        .into_iter()
                        .find(|e| e.id == candidate)
                        .ok_or("Row is no longer available")?;
                    inventory.refresh(&row.repository, true);
                }
                Request::ResumeSession { session, message, images } => {
                    let source = state.sessions.iter().find(|source| source.key() == session)
                        .cloned().ok_or("This conversation is no longer available")?;
                    if source.agent != "codex" || source.authoritative()
                        || !state.preferences.applications.enabled(source.client) {
                        return Err("Only disconnected Codex conversations can be resumed".into());
                    }
                    if let Some(message) = &message {
                        crate::domain::message_input::validate(message, &images).map_err(|error| error.to_string())?;
                    } else if !images.is_empty() {
                        return Err("Images require a message submission".into());
                    }
                    state.repository_action = Status {phase: "opening".into(), ..Default::default()};
                    self.jobs.spawn(async move {
                        tokio::task::spawn_blocking(move || {
                            // Explicitly attach this exact saved thread. Do not retry its
                            // failed turn or replace its saved permission settings.
                            match message {
                                Some(message) => crate::agents::codex::managed::open_with_message(
                                    source.working_directory(), Some(&source.id), &message, &images),
                                None => crate::agents::codex::managed::open(source.working_directory(), Some(&source.id)),
                            }.map_err(|error| format!("{error:#}"))?;
                            Ok(ResultValue::Managed)
                        }).await.map_err(|_| "Could not resume Codex conversation".to_owned())?
                    });
                }
                Request::OpenSession { session, target } => {
                    let source = state.sessions.iter()
                        .find(|source| source.key() == session)
                        .cloned().ok_or("This conversation is no longer available")?;
                    if source.agent != "codex" || source.client != Client::Monitor
                        || !state.preferences.applications.enabled(source.client) {
                        return Err("Only Engi conversations can be opened in another application".into());
                    }
                    if !["vscode", "terminal"].contains(&target.as_str()) {
                        return Err("Unknown application".into());
                    }
                    self.jobs.spawn(async move {
                        tokio::task::spawn_blocking(move || {
                            let path = source.working_directory();
                            if !path.is_dir() {
                                return Err("Restore the missing folder first".into());
                            }
                            let url = if target == "vscode" {
                                crate::app::core::vscode_file_target(source.workspace.as_deref().unwrap_or(path))
                            } else {
                                #[cfg(target_os = "macos")]
                                { crate::macos::terminal::launch_target(path, Some(&source.id)) }
                                #[cfg(not(target_os = "macos"))]
                                { return Err("Opening a terminal conversation is unavailable on this platform".into()); }
                            };
                            Ok(ResultValue::Open(url))
                        }).await.map_err(|_| "Could not open conversation".to_owned())?
                    });
                }
                Request::Open { candidate, target } => {
                    let row = state
                        .repository_candidates()
                        .into_iter()
                        .find(|e| e.id == candidate)
                        .ok_or("Row is no longer available")?;
                    if !state
                        .repositories
                        .iter()
                        .any(|repo| repo.path == row.repository)
                    {
                        return Err("This repository is no longer registered".into());
                    }
                    if !["vscode", "terminal", "monitor"].contains(&target.as_str()) {
                        return Err("Unknown application".into());
                    }
                    if target == "monitor" {
                        self.open_conversation(state, &candidate, None, vec![])?;
                        return Ok(());
                    }
                    self.jobs.spawn(async move{tokio::task::spawn_blocking(move||{
                        let path=row.directory.as_ref().ok_or("Create a worktree first")?;
                        if !std::path::Path::new(path).is_dir(){return Err("Restore the missing folder first".into());}
                        let url=if target=="vscode" {crate::app::core::vscode_file_target(std::path::Path::new(path))}else{
                            #[cfg(target_os="macos")]
                            {crate::macos::terminal::launch_target(std::path::Path::new(path),row.saved_session.as_ref().map(|session|session.id.as_str()))}
                            #[cfg(not(target_os="macos"))]
                            {return Err("Opening a terminal worktree is unavailable on this platform".into());}
                        };
                        Ok(ResultValue::Open(url))
                    }).await.map_err(|_|"Could not open worktree".to_owned())?});
                }
                Request::Cancel => {}
            }
            Ok(())
        })();
        if let Err(error) = result {
            state.repository_action.error = Some(error);
            if operation_id.is_some() {
                state.repository_action.phase = "done".into();
                state.repository_action.operation_id = operation_id;
            }
        }
    }
    pub fn complete(
        &mut self,
        state: &mut State,
        result: Result<ResultValue, String>,
        inventory: &mut super::repository_inventory::Checker,
        ui: &crate::platform::Sender,
    ) {
        match result {
            Ok(ResultValue::ReadyPullRequest { id, url }) => {
                for mut updated in state.repository_inventory.clone() {
                    if updated.pull_requests.iter().any(|pr| pr.url == url) {
                        for pr in &mut updated.pull_requests {
                            if pr.url == url { pr.draft = false; }
                        }
                        let repository = updated.repository.clone();
                        inventory.apply_operation(updated);
                        inventory.refresh(&repository, true);
                    }
                }
                state.replace_repository_inventory(inventory.state());
                state.repository_action = Status {
                    phase: "ready".into(), operation_id: Some(id), ..Default::default()
                };
            }
            Ok(ResultValue::Renamed {
                id,
                name,
                operation,
            }) => {
                for session in &mut state.sessions {
                    if session.agent == "codex" && session.id == id {
                        session.title = name.clone();
                    }
                }
                for inventory in &mut state.repository_inventory {
                    for session in &mut inventory.saved_sessions {
                        if session.id == id {
                            session.title = name.clone();
                        }
                    }
                }
                for repository in &state.repository_inventory {
                    if repository
                        .saved_sessions
                        .iter()
                        .any(|session| session.id == id)
                    {
                        inventory.refresh(&repository.repository, false);
                    }
                }
                state.repository_action = Status {
                    phase: "renamed".into(),
                    operation_id: Some(operation),
                    ..Default::default()
                };
            }
            Ok(ResultValue::Managed) => {
                state.repository_action = Status::default();
            }
            Ok(ResultValue::Plan(plan)) => {
                state.repository_action = Status {
                    phase: "preview".into(),
                    plan: Some(plan.view.clone()),
                    ..Default::default()
                };
                self.plan = Some(plan);
            }
            Ok(ResultValue::Done {
                outcome,
                inventory: updated,
                ..
            }) => {
                inventory.apply_operation(updated);
                state.replace_repository_inventory(inventory.state());
                state.repository_action = Status {
                    phase: "done".into(),
                    operation_id: None,
                    message: Some(format!(
                        "{}{}{}",
                        outcome.completed.join(" · "),
                        if outcome.completed.is_empty() {
                            ""
                        } else {
                            "\n"
                        },
                        outcome.path
                    )),
                    error: outcome.error,
                    plan: state.repository_action.plan.clone(),
                };
            }
            Ok(ResultValue::Open(target)) => {
                let result = ui.try_send(crate::platform::Event::Platform(
                    crate::platform::PlatformCommand::Open(target),
                ));
                if result.is_err() {
                    state.repository_action = Status {
                        phase: "done".into(),
                        error: Some("Application navigation queue is unavailable".into()),
                        ..Default::default()
                    };
                }
            }
            Err(error) => {
                self.plan = None;
                state.repository_action = Status {
                    phase: "done".into(),
                    operation_id: state.repository_action.operation_id.clone(),
                    error: Some(error),
                    ..Default::default()
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn engi_destinations_use_the_current_session_without_starting_another_conversation() {
        let directory = tempfile::tempdir().unwrap();
        let mut source = super::super::tests::session("managed-thread", "approval");
        source.client = Client::Monitor;
        source.cwd = directory.path().to_owned();
        let key = source.key();
        let mut state = State { sessions: vec![source], ..Default::default() };
        let mut actions = Actions::new();
        let mut inventory = super::super::repository_inventory::Checker::new().await;
        for target in ["terminal", "vscode"] {
            actions.request(&mut state, Request::OpenSession {
                session: key.clone(), target: target.into(),
            }, &mut inventory);
            let ResultValue::Open(url) = actions.next().await.unwrap() else {
                panic!("Expected a platform navigation target");
            };
            if target == "terminal" {
                let parsed = url::Url::parse(&url).unwrap();
                assert_eq!(parsed.scheme(), "engi-airplane-terminal");
                let fields = parsed.query_pairs().into_owned().collect::<std::collections::HashMap<_, _>>();
                assert_eq!(fields["id"], "managed-thread");
                assert_eq!(fields["cwd"], directory.path().to_string_lossy());
            } else {
                assert_eq!(url, crate::app::core::vscode_file_target(directory.path()));
            }
            assert_eq!(state.sessions.len(), 1);
        }
        actions.request(&mut state, Request::OpenSession {
            session: key.clone(), target: "unknown".into(),
        }, &mut inventory);
        assert!(!actions.busy());
        assert!(state.repository_action.error.as_deref().unwrap().contains("Unknown application"));
        state.sessions.clear();
        actions.request(&mut state, Request::OpenSession {
            session: key, target: "terminal".into(),
        }, &mut inventory);
        assert!(!actions.busy());
        assert!(state.repository_action.error.as_deref().unwrap().contains("no longer available"));
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn terminal_inventory_action_builds_exact_resume_or_fresh_launch_without_starting_agents()
    {
        use crate::domain::repository_inventory::{Inventory, SavedSession, Worktree};
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().to_string_lossy().into_owned();
        let mut state = State {
            repositories: vec![crate::domain::repository::Repository {
                name: "Demo".into(),
                path: path.clone(),
            }],
            repository_inventory: vec![Inventory {
                repository: path.clone(),
                name: "Demo".into(),
                worktrees: vec![Worktree {
                    path: path.clone(),
                    branch: Some("feature".into()),
                    head: "a".into(),
                    locked: false,
                    available: Some(true),
                    prunable: None,
                    local: None,
                }],
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut actions = Actions::new();
        let mut inventory = super::super::repository_inventory::Checker::new().await;
        for id in [Some("saved-thread"), None] {
            state.repository_inventory[0].saved_sessions = id
                .map(|id| SavedSession {
                    id: id.into(),
                    title: "Saved".into(),
                    directory: path.clone(),
                    branch: Some("feature".into()),
                    updated_at: 1,
                })
                .into_iter()
                .collect();
            let candidate = state.repository_candidates().remove(0).id;
            actions.request(
                &mut state,
                Request::Open {
                    candidate: candidate.clone(),
                    target: "terminal".into(),
                },
                &mut inventory,
            );
            let value = actions.next().await.unwrap();
            let ResultValue::Open(target) = value else {
                panic!("Expected a platform navigation target")
            };
            let url = url::Url::parse(&target).unwrap();
            assert_eq!(url.host_str(), Some("launch"));
            let fields = url
                .query_pairs()
                .into_owned()
                .collect::<std::collections::HashMap<_, _>>();
            assert_eq!(fields.get("cwd"), Some(&path));
            assert_eq!(fields.get("id").map(String::as_str), id);
            assert_eq!(fields.get("agent").map(String::as_str), Some("codex"));
            assert!(state.sessions.is_empty());
            state.repositories.clear();
            actions.request(
                &mut state,
                Request::Open {
                    candidate,
                    target: "terminal".into(),
                },
                &mut inventory,
            );
            assert!(!actions.busy());
            assert!(
                state
                    .repository_action
                    .error
                    .as_deref()
                    .unwrap()
                    .contains("no longer registered")
            );
            state
                .repositories
                .push(crate::domain::repository::Repository {
                    name: "Demo".into(),
                    path: path.clone(),
                });
            state.repository_action = Status::default();
        }
    }

    use super::*;
    #[tokio::test]
    async fn unknown_draft_action_never_starts_a_worker() {
        let mut actions = Actions::new();
        let mut state = State::default();
        let mut inventory = super::super::repository_inventory::Checker::new().await;
        actions.request(&mut state, Request::ReadyPullRequest {
            id: "ready-test".into(), url: "https://github.com/example/demo/pull/42".into(),
        }, &mut inventory);
        assert!(!actions.busy());
        assert_eq!(state.repository_action.phase, "done");
        assert_eq!(state.repository_action.operation_id.as_deref(), Some("ready-test"));
        assert!(state.repository_action.error.is_some());
    }
    #[tokio::test]
    async fn commit_and_discard_publish_fresh_worktrees_with_the_command_result() {
        use crate::domain::{repository::Repository, repository_inventory::Inventory};
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().canonicalize().unwrap();
        let git = |args: &[&str]| {
            let output = std::process::Command::new("git")
                .arg("-C")
                .arg(&path)
                .args(args)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
        };
        git(&["init", "-q", "-b", "main"]);
        git(&["config", "user.name", "Test"]);
        git(&["config", "user.email", "test@example.invalid"]);
        std::fs::write(path.join("tracked.txt"), "initial\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-qm", "Initial"]);
        let repository = Repository {
            name: "Demo".into(),
            path: path.to_string_lossy().into_owned(),
        };
        let mut state = State {
            repositories: vec![repository.clone()],
            ..Default::default()
        };
        let mut inventory = super::super::repository_inventory::Checker::new().await;
        inventory.observe(&state.repositories);
        let mut actions = Actions::new();
        let (ui, _receiver) = tokio::sync::mpsc::channel(8);
        for (operation, option) in [("commit", "commit"), ("discard", "keep_new")] {
            std::fs::write(path.join("tracked.txt"), format!("{operation} changes\n")).unwrap();
            let previous = crate::app::repository_inventory::inspect(
                &repository,
                Inventory::default(),
                false,
                super::super::now(),
            );
            assert_eq!(
                previous.worktrees[0].local.as_ref().unwrap().dirty,
                Some(true)
            );
            inventory.apply_operation(previous);
            state.replace_repository_inventory(inventory.state());
            let candidate = state.repository_candidates()[0].id.clone();
            actions.request(
                &mut state,
                Request::Plan {
                    candidate,
                    operation: operation.into(),
                },
                &mut inventory,
            );
            let result = actions.next().await;
            actions.complete(&mut state, result, &mut inventory, &ui);
            let id = state.repository_action.plan.as_ref().unwrap().id.clone();
            actions.request(
                &mut state,
                Request::Confirm {
                    id,
                    option: option.into(),
                    message: "Reviewed changes".into(),
                },
                &mut inventory,
            );
            let result = actions.next().await;
            let Ok(ResultValue::Done {
                outcome,
                inventory: updated,
                ..
            }) = &result
            else {
                panic!("Operation failed");
            };
            assert!(outcome.error.is_none(), "{:?}", outcome.error);
            assert_eq!(
                updated.worktrees[0].local.as_ref().unwrap().dirty,
                Some(false),
                "The command result must already contain fresh local state"
            );
            actions.complete(&mut state, result, &mut inventory, &ui);
            assert_eq!(state.repository_action.phase, "done");
            assert_eq!(
                state.repository_inventory[0].worktrees[0]
                    .local
                    .as_ref()
                    .unwrap()
                    .dirty,
                Some(false)
            );
            assert_eq!(state.repository_inventory, inventory.state());
        }
    }

    #[tokio::test]
    async fn forged_or_expired_plans_do_not_start_workers() {
        let mut state = State::default();
        let mut actions = Actions::new();
        let mut inventory = super::super::repository_inventory::Checker::new().await;
        actions.request(
            &mut state,
            Request::Confirm {
                id: "fake".into(),
                option: "remote".into(),
                message: String::new(),
            },
            &mut inventory,
        );
        assert!(!actions.busy());
        assert!(
            state
                .repository_action
                .error
                .as_deref()
                .unwrap()
                .contains("expired")
        );
        actions.request(&mut state, Request::Cancel, &mut inventory);
        assert!(state.repository_action.error.is_none());
        actions.request(
            &mut state,
            Request::Plan {
                candidate: "not-registered".into(),
                operation: "delete".into(),
            },
            &mut inventory,
        );
        assert!(!actions.busy());
        assert!(state.repository_action.error.is_some());
    }
}
