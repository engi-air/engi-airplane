use super::*;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Submission {
    Sending,
    Reconciling,
    Failed(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MessageStatus {
    Sending,
    Sent,
    Failed(String),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageSend {
    pub session: String,
    pub status: MessageStatus,
}
#[derive(Clone, Default, PartialEq)]
pub struct History {
    pub messages: Vec<crate::domain::history::Message>,
    pub cursor: Option<String>,
    pub anchor: Option<crate::domain::history::Anchor>,
    pub loading: bool,
    pub exhausted: bool,
    pub error: Option<String>,
    pub generation: u64,
}
impl History {
    pub fn can_load(&self, count: usize) -> bool {
        // An empty result can become readable after Codex resumes a saved thread.
        // Allow one fresh initial read, while keeping exhausted pagination closed.
        !self.loading && (!self.exhausted || (count == 1 && self.messages.is_empty()))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HistoryClient {
    Window,
    Telegram,
    Web(u64),
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HistoryKey {
    pub session: String,
    pub client: HistoryClient,
}
impl HistoryKey {
    pub fn window(session: String) -> Self {
        Self {
            session,
            client: HistoryClient::Window,
        }
    }
    pub fn telegram(session: String) -> Self {
        Self {
            session,
            client: HistoryClient::Telegram,
        }
    }
}
#[derive(Clone, PartialEq)]
pub struct HookState {
    pub session: Session,
    pub decision: Option<Response>,
}
#[derive(Clone, PartialEq)]
pub struct Notice {
    pub id: u64,
    pub content: core::Notification,
}
#[derive(Clone, Default)]
pub struct State {
    pub pinned_sessions: Vec<String>,
    pub agent_names: std::collections::HashMap<String, String>,
    pub agent_colors: std::collections::HashMap<String, String>,
    pub linear: super::linear::Snapshot,
    pub linear_selection: HashMap<HistoryClient, String>,
    pub frontend_reload: u64,
    pub frontend_assets: String,
    pub repository_action: crate::domain::repository_action::Status,
    pub repository_inventory: Vec<crate::domain::repository_inventory::Inventory>,
    pub repositories: Vec<crate::domain::repository::Repository>,
    pub repositories_error: Option<String>,
    pub github: crate::app::github_auth::Status,
    pub pull_request_selection: HashMap<HistoryClient, String>,
    pub pull_request_details: HashMap<String, Arc<crate::domain::pull_request::ConversationStatus>>,
    pub pull_requests: HashMap<String, crate::domain::pull_request::Status>,
    pub auto_allow: std::collections::BTreeMap<String, Vec<super::auto_allow::AutoAllowRule>>,
    pub auto_allow_error: Option<String>,
    pub revision: u64,
    pub versions: crate::domain::versions::Versions,
    pub sessions: Vec<Session>,
    /// Session key -> completion generation. A stale window acknowledgement
    /// must never clear a later completion of the same session.
    pub unseen_finished: HashMap<String, u64>,
    pub submissions: HashMap<String, Submission>,
    pub message_sends: HashMap<String, MessageSend>,
    /// Explicit stop requests: Sending, acknowledged Sent, or a visible error.
    pub interrupts: HashMap<String, MessageStatus>,
    pub history: HashMap<HistoryKey, Arc<History>>,
    pub tracked_chats: HashMap<String, Arc<crate::domain::history::TrackedChat>>,
    pub hooks: HashMap<String, HookState>,
    pub notices: Vec<Notice>,
    pub usage: Option<crate::domain::usage::Usage>,
    pub usage_resets: crate::domain::usage::Resets,
    pub discovery_error: Option<String>,
    pub agent_errors: HashMap<String, String>,
    pub stopping: bool,
    pub telegram: crate::domain::telegram::Status,
    pub integrations: Vec<crate::domain::integrations::Row>,
    pub integration_busy: bool,
    pub integration_note: String,
    pub preferences: crate::domain::preferences::Preferences,
}
impl State {
    pub fn script_directory(&self, key: &str) -> Option<std::path::PathBuf> {
        if let Some(session) = self.sessions.iter().find(|session| session.key() == key
            && self.preferences.applications.enabled(session.client)) {
            return Some(session.working_directory().to_path_buf());
        }
        self.repository_candidates().into_iter().find(|entry| entry.id == key)
            .and_then(|entry| entry.directory).map(std::path::PathBuf::from)
    }

    pub(super) fn reconcile_finished(&mut self, previous: &[Session]) {
        self.unseen_finished.retain(|key, _| {
            self.sessions.iter().any(|session| {
                session.key() == *key
                    && (!session.authoritative()
                        || matches!(session.activity, Activity::Idle | Activity::Unknown))
            })
        });
        for session in &self.sessions {
            if session.authoritative()
                && session.activity == Activity::Idle
                && previous.iter().any(|old| {
                    old.key() == session.key()
                        && old.authoritative()
                        && old.activity == Activity::Working
                })
            {
                self.unseen_finished
                    .insert(session.key(), self.revision + 1);
            }
        }
    }

    pub fn pending_count(&self) -> usize {
        self.sessions
            .iter()
            .filter(|s| s.approval().is_some())
            .count()
    }
}

impl State {
    pub fn can_resolve_history_anchor(&self, key: &HistoryKey, session: &Session, anchor: Option<&str>) -> bool {
        // Once paging has begun, the consumer's saved cursor is authoritative.
        // Its original message may have left the bounded live activity window.
        self.history.get(key).is_some_and(|history| history.cursor.is_some())
            || anchor.is_none_or(|id| session.activities.iter().any(|activity| {
                matches!(activity, crate::domain::session_activity::SessionActivity::Message(message) if message.id == id)
            }))
    }

    pub fn pull_request(
        &self,
        session: &crate::domain::session::Session,
    ) -> Option<&crate::domain::pull_request::Status> {
        let repository = crate::domain::pull_request::Repository::session(session)?;
        self.pull_requests
            .get(&session.key())
            .filter(|status| status.repository == repository)
    }
}

impl State {
    /// Resolve the main repository from cached roots and linked worktrees.
    pub fn session_repository(&self, session: &Session) -> Option<&str> {
        let directory = session.working_directory();
        self.repository_inventory.iter().flat_map(|inventory| {
            std::iter::once(inventory.repository.as_str())
                .chain(inventory.worktrees.iter().map(|tree| tree.path.as_str()))
                .filter(move |path| directory.starts_with(path))
                .map(move |path| (path.len(), inventory.repository.as_str()))
        }).chain(self.repositories.iter()
            .filter(|repository| directory.starts_with(&repository.path))
            .map(|repository| (repository.path.len(), repository.path.as_str())))
            .max_by_key(|(length, _)| *length)
            .map(|(_, repository)| repository)
    }

    /// Read-only transcript source. Never inserted into the live session list.
    pub fn history_source(&self, key: &str) -> Option<Session> {
        if let Some(session) = self.sessions.iter().find(|session| session.key() == key) {
            return Some(session.clone());
        }
        let candidate = self
            .repository_candidates()
            .into_iter()
            .find(|row| row.id == key)?;
        if !self
            .repositories
            .iter()
            .any(|repo| repo.path == candidate.repository)
        {
            return None;
        }
        let saved = candidate.saved_session?;
        Some(Session {
            agent: "codex",
            id: saved.id,
            title: saved.title,
            cwd: saved.directory.into(),
            workspace: None,
            git_branch: saved.branch,
            model: None,
            model_display_name: None,
            reasoning_effort: None,
            updated_at: saved.updated_at,
            client: crate::domain::session::Client::Unknown,
            activity: crate::domain::session::Activity::Idle,
            target: None,
            connection: crate::domain::session::ConnectionState::Disconnected,
            activities: Default::default(),
        })
    }
    pub fn replace_repository_inventory(
        &mut self,
        snapshot: Vec<crate::domain::repository_inventory::Inventory>,
    ) {
        let sources = |state: &Self| -> HashMap<String, String> {
            crate::domain::repository_inventory::candidates(&state.repository_inventory, &[])
                .into_iter()
                .filter_map(|entry| Some((entry.id, entry.saved_session?.id)))
                .collect()
        };
        let previous = sources(self);
        self.repository_inventory = snapshot;
        let current = sources(self);
        // A worktree can acquire a different newest saved thread. Never reuse its old pages.
        for (key, history) in &mut self.history {
            if previous.contains_key(&key.session)
                && previous.get(&key.session) != current.get(&key.session)
            {
                *history = Arc::new(History {
                    generation: history.generation.saturating_add(1),
                    ..Default::default()
                });
            }
        }
    }
    pub fn repository_candidates(&self) -> Vec<crate::domain::repository_inventory::Candidate> {
        crate::domain::repository_inventory::candidates(&self.repository_inventory, &self.sessions)
    }

    pub fn prune_history(&mut self) {
        let repositories: HashSet<_> = self
            .repositories
            .iter()
            .map(|repo| repo.path.as_str())
            .collect();
        let mut sources: HashSet<_> = self.sessions.iter().map(Session::key).collect();
        sources.extend(
            self.repository_candidates()
                .into_iter()
                .filter(|entry| {
                    entry.saved_session.is_some()
                        && repositories.contains(entry.repository.as_str())
                })
                .map(|entry| entry.id),
        );
        self.history.retain(|key, _| sources.contains(&key.session));
    }
}

#[cfg(test)]
mod saved_history_tests {
    use super::*;
    use crate::domain::repository_inventory::{Inventory, SavedSession, Worktree};
    #[test]
    fn saved_cursor_survives_live_anchor_eviction_without_crossing_clients() {
        let mut state = State {
            repositories: vec![crate::domain::repository::Repository { path: "/demo".into(), name: "Demo".into() }],
            repository_inventory: vec![inventory("saved-thread")],
            ..Default::default()
        };
        let candidate = state.repository_candidates().remove(0).id;
        let source = state.history_source(&candidate).unwrap();
        let key = HistoryKey::window(candidate.clone());
        assert!(!state.can_resolve_history_anchor(&key, &source, Some("evicted-message")));
        state.history.insert(key.clone(), Arc::new(History {
            cursor: Some("saved-transcript-cursor".into()), ..Default::default()
        }));
        assert!(state.can_resolve_history_anchor(&key, &source, Some("evicted-message")));
        let other_client = HistoryKey { session: candidate, client: HistoryClient::Web(5) };
        assert!(!state.can_resolve_history_anchor(&other_client, &source, Some("evicted-message")));
        state.history.remove(&key);
        assert!(!state.can_resolve_history_anchor(&key, &source, Some("evicted-message")));
    }
    #[test]
    fn empty_history_can_be_retried_after_resume_without_reopening_exhausted_pages() {
        let mut history = History {
            exhausted: true,
            ..Default::default()
        };
        assert!(history.can_load(1));
        assert!(!history.can_load(5));
        history.loading = true;
        assert!(!history.can_load(1));
        history.loading = false;
        history.messages.push(crate::domain::history::Message {
            started_at: None,
            text: "Saved response".into(),
            cursor: "cursor".into(),
            role: crate::domain::session_activity::MessageRole::Agent,
            images: vec![],
            question_replies: vec![],
        });
        assert!(!history.can_load(1));
        assert!(!history.can_load(5));
    }
    fn inventory(thread: &str) -> Inventory {
        Inventory {
            repository: "/demo".into(),
            name: "Demo".into(),
            worktrees: vec![Worktree {
                path: "/demo-feature".into(),
                branch: Some("feature".into()),
                head: "a".into(),
                locked: false,
                available: Some(true),
                prunable: None,
                local: None,
            }],
            saved_sessions: vec![SavedSession {
                id: thread.into(),
                title: "Saved task".into(),
                directory: "/demo-feature".into(),
                branch: Some("feature".into()),
                updated_at: 1,
            }],
            ..Default::default()
        }
    }
    #[test]
    fn inactive_history_survives_cleanup_and_reaches_the_window() {
        let mut state = State {
            repositories: vec![crate::domain::repository::Repository {
                path: "/demo".into(),
                name: "Demo".into(),
            }],
            repository_inventory: vec![inventory("saved-thread")],
            ..Default::default()
        };
        state.repository_inventory[0].worktrees[0].branch = Some("renamed-feature".into());
        let candidate = state.repository_candidates().remove(0);
        let key = HistoryKey::window(candidate.id.clone());
        state.history.insert(
            key.clone(),
            Arc::new(History {
                loading: true,
                generation: 1,
                ..Default::default()
            }),
        );
        state.prune_history();
        assert!(
            state.history.contains_key(&key),
            "cleanup discarded an inactive history request"
        );
        assert!(state.history[&key].loading);
        let history = Arc::make_mut(state.history.get_mut(&key).unwrap());
        history.loading = false;
        history.messages.push(crate::domain::history::Message {
            started_at: None,
            cursor: "saved-cursor".into(),
            text: "Saved response from disk".into(),
            role: crate::domain::session_activity::MessageRole::Agent,
            images: vec![],
            question_replies: vec![],
        });
        let web_key = HistoryKey {
            session: candidate.id.clone(),
            client: HistoryClient::Web(7),
        };
        state
            .history
            .insert(web_key.clone(), state.history[&key].clone());
        state.prune_history();
        assert_eq!(state.history[&key].messages.len(), 1);
        assert_eq!(state.history[&web_key].messages.len(), 1);
        #[cfg(target_os = "macos")]
        {
            let snapshot = crate::web::native_snapshot(&state, None);
            let row = snapshot["repositoryEntries"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["id"] == candidate.id)
                .unwrap();
            assert!(
                row["history"]["messages"][0]["html"]
                    .as_str()
                    .unwrap()
                    .contains("Saved response from disk")
            );
        }
        state.repositories.clear();
        state.prune_history();
        assert!(
            state.history.is_empty(),
            "unregistered repository retained its history"
        );
    }

    #[test]
    fn saved_transcript_source_is_registered_read_only_and_not_a_live_session() {
        let mut state = State {
            repositories: vec![crate::domain::repository::Repository {
                path: "/demo".into(),
                name: "Demo".into(),
            }],
            repository_inventory: vec![inventory("saved-thread")],
            ..Default::default()
        };
        let candidate = state.repository_candidates().remove(0);
        let source = state.history_source(&candidate.id).unwrap();
        assert_eq!(source.id, "saved-thread");
        assert!(!source.authoritative());
        assert!(!source.can_send_message());
        assert!(source.target.is_none());
        assert!(source.activities.is_empty());
        assert!(state.sessions.is_empty());
        assert!(state.history_source("codex:unregistered-thread").is_none());
        state.sessions.push(source);
        assert!(
            state.history_source(&candidate.id).is_none(),
            "live occupancy suppresses the dormant source"
        );
        state.sessions.clear();
        state.repositories.clear();
        assert!(
            state.history_source(&candidate.id).is_none(),
            "removed catalogs cannot authorize reads"
        );
    }
    #[test]
    fn changing_saved_thread_invalidates_pages_and_rejects_old_worker_generation() {
        let mut state = State {
            repositories: vec![crate::domain::repository::Repository {
                path: "/demo".into(),
                name: "Demo".into(),
            }],
            repository_inventory: vec![inventory("old")],
            ..Default::default()
        };
        let id = state.repository_candidates().remove(0).id;
        let key = HistoryKey::window(id.clone());
        state.history.insert(
            key.clone(),
            Arc::new(History {
                generation: 8,
                loading: true,
                cursor: Some("old-cursor".into()),
                exhausted: false,
                ..Default::default()
            }),
        );
        state.replace_repository_inventory(vec![inventory("old")]);
        assert!(
            state.history[&key].loading,
            "unrelated refresh must not interrupt reads"
        );
        state.replace_repository_inventory(vec![inventory("new")]);
        let history = &state.history[&key];
        assert_eq!(history.generation, 9);
        assert!(!history.loading);
        assert!(history.cursor.is_none());
        assert!(history.messages.is_empty());
        assert_eq!(state.history_source(&id).unwrap().id, "new");
    }
    #[test]
    fn repository_filter_identity_follows_worktrees_and_directory_boundaries() {
        let state = State {
            repositories: vec![
                crate::domain::repository::Repository {path:"/demo".into(),name:"Demo".into()},
                crate::domain::repository::Repository {path:"/demo/nested".into(),name:"Nested".into()},
            ],
            repository_inventory: vec![inventory("saved")],
            ..Default::default()
        };
        let id = state.repository_candidates().remove(0).id;
        let mut session = state.history_source(&id).unwrap();
        session.cwd = "/demo-feature/src/module".into();
        assert_eq!(state.session_repository(&session), Some("/demo"));
        session.cwd = "/demo/nested/src".into();
        assert_eq!(state.session_repository(&session), Some("/demo/nested"));
        session.cwd = "/demo-unrelated".into();
        assert_eq!(state.session_repository(&session), None);
    }

}
