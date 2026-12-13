//! Monitor-owned, revisioned state replication. Checkpoints are explicit; normal
//! updates contain only changed fields. Slow consumers recover from a checkpoint.
use super::*;
use tokio::sync::broadcast;

#[derive(Clone)]
pub struct SessionChanges {
    pub upsert: Vec<Session>,
    pub removed: Vec<String>,
    pub order: Option<Vec<String>>,
}
impl SessionChanges {
    fn between(old: &[Session], new: &[Session]) -> Self {
        let before: HashMap<_, _> = old.iter().map(|s| (s.key(), s)).collect();
        let after: HashSet<_> = new.iter().map(Session::key).collect();
        let old_order: Vec<_> = old.iter().map(Session::key).collect();
        let new_order: Vec<_> = new.iter().map(Session::key).collect();
        Self {
            upsert: new
                .iter()
                .filter(|s| before.get(&s.key()).is_none_or(|previous| *previous != *s))
                .cloned()
                .collect(),
            removed: old
                .iter()
                .map(Session::key)
                .filter(|key| !after.contains(key))
                .collect(),
            order: (old_order != new_order).then_some(new_order),
        }
    }
    fn apply(&self, sessions: &mut Vec<Session>) {
        sessions.retain(|s| !self.removed.contains(&s.key()));
        for session in &self.upsert {
            if let Some(old) = sessions.iter_mut().find(|s| s.key() == session.key()) {
                *old = session.clone();
            } else {
                sessions.push(session.clone());
            }
        }
        if let Some(order) = &self.order {
            let mut rows: HashMap<_, _> = sessions.drain(..).map(|s| (s.key(), s)).collect();
            *sessions = order.iter().filter_map(|key| rows.remove(key)).collect();
        }
    }
}
macro_rules! fields {
    ($($field:ident : $ty:ty),* $(,)?) => {
        #[derive(Clone, Default)]
        pub struct StateDiff {
            pub base_revision: u64,
            pub revision: u64,
            pub sessions: Option<SessionChanges>,
            $(pub $field: Option<$ty>,)*
        }
        impl StateDiff {
            fn between(old: &State, new: &State) -> Self {
                Self {
                    base_revision: old.revision,
                    revision: new.revision,
                    sessions: (old.sessions != new.sessions).then(|| SessionChanges::between(&old.sessions,&new.sessions)),
                    $($field: (old.$field != new.$field).then(|| new.$field.clone()),)*
                }
            }
            pub fn apply(&self, state: &mut State) -> Result<(), &'static str> {
                if state.revision != self.base_revision || self.revision <= self.base_revision {
                    return Err("State revision mismatch; request a checkpoint");
                }
                $(if let Some(value) = &self.$field { state.$field = value.clone(); })*
                if let Some(changes) = &self.sessions { changes.apply(&mut state.sessions); }
                state.revision = self.revision;
                Ok(())
            }
        }
    }
}
fields! {
    pinned_sessions: Vec<String>,
    agent_names: HashMap<String, String>,
    agent_colors: HashMap<String, String>,
    linear: super::linear::Snapshot,
    linear_selection: HashMap<HistoryClient, String>,
    frontend_reload: u64,
    frontend_assets: String,
    repository_action: crate::domain::repository_action::Status,
    repository_inventory: Vec<crate::domain::repository_inventory::Inventory>,
    repositories: Vec<crate::domain::repository::Repository>,
    repositories_error: Option<String>,
    github: crate::app::github_auth::Status,
    pull_requests: HashMap<String, crate::domain::pull_request::Status>,
    pull_request_selection: HashMap<HistoryClient, String>,
    pull_request_details: HashMap<String, Arc<crate::domain::pull_request::ConversationStatus>>,
    auto_allow: std::collections::BTreeMap<String, Vec<super::auto_allow::AutoAllowRule>>,
    auto_allow_error: Option<String>,
    versions: crate::domain::versions::Versions,
    unseen_finished: HashMap<String, u64>,
    submissions: HashMap<String, Submission>,
    message_sends: HashMap<String, MessageSend>,
    interrupts: HashMap<String, MessageStatus>,
    history: HashMap<HistoryKey, Arc<History>>,
    tracked_chats: HashMap<String, Arc<crate::domain::history::TrackedChat>>,
    hooks: HashMap<String, HookState>,
    notices: Vec<Notice>,
    usage: Option<crate::domain::usage::Usage>,
    usage_resets: crate::domain::usage::Resets,
    discovery_error: Option<String>,
    agent_errors: HashMap<String, String>,
    stopping: bool,
    telegram: crate::domain::telegram::Status,
    integrations: Vec<crate::domain::integrations::Row>,
    integration_busy: bool,
    integration_note: String,
    preferences: crate::domain::preferences::Preferences,
}

#[derive(Clone)]
pub enum StateUpdate {
    Checkpoint(Arc<State>),
    Diff(Arc<StateDiff>),
}

/// The monitor is the only publisher. The watch value is the checkpoint store,
/// not the payload of the incremental channel. Diff retention is bounded.
pub struct Publisher {
    checkpoint: watch::Sender<Arc<State>>,
    updates: Option<broadcast::Sender<Arc<StateDiff>>>,
}
impl From<watch::Sender<Arc<State>>> for Publisher {
    fn from(checkpoint: watch::Sender<Arc<State>>) -> Self {
        Self {
            checkpoint,
            updates: None,
        }
    }
}
impl Publisher {
    pub fn channel(
        mut initial: State,
    ) -> (
        Self,
        watch::Receiver<Arc<State>>,
        broadcast::WeakSender<Arc<StateDiff>>,
    ) {
        super::worktree_associations::apply(&mut initial);
        let (checkpoint, receiver) = watch::channel(Arc::new(initial));
        let (updates, _) = broadcast::channel(64);
        (
            Self {
                checkpoint,
                updates: Some(updates.clone()),
            },
            receiver,
            updates.downgrade(),
        )
    }
    pub fn borrow(&self) -> watch::Ref<'_, Arc<State>> {
        self.checkpoint.borrow()
    }
    pub fn send_replace(&self, mut state: Arc<State>) {
        super::worktree_associations::apply(Arc::make_mut(&mut state));
        let diff = self
            .updates
            .as_ref()
            .map(|_| Arc::new(StateDiff::between(&self.checkpoint.borrow(), &state)));
        // Store the checkpoint before signalling. A consumer never observes a
        // diff whose target checkpoint is not available for recovery.
        self.checkpoint.send_replace(state);
        if let (Some(sender), Some(diff)) = (&self.updates, diff) {
            let _ = sender.send(diff);
        }
    }
}

pub struct Updates {
    checkpoint: watch::Receiver<Arc<State>>,
    changes: Option<broadcast::Receiver<Arc<StateDiff>>>,
    initial: bool,
    revision: u64,
}
impl Updates {
    pub(super) fn new(handle: &Handle) -> Self {
        // Subscribe first, then take the checkpoint: overlapping diffs are
        // discarded by revision, so no update can fall between these operations.
        Self {
            changes: handle
                .updates
                .as_ref()
                .and_then(|s| s.upgrade())
                .map(|s| s.subscribe()),
            checkpoint: handle.state.clone(),
            initial: true,
            revision: 0,
        }
    }
    pub fn checkpoint(&mut self) -> StateUpdate {
        self.changes = self.changes.as_ref().map(|receiver| receiver.resubscribe());
        let state = self.checkpoint.borrow_and_update().clone();
        self.initial = false;
        self.revision = state.revision;
        StateUpdate::Checkpoint(state)
    }
    pub async fn recv(&mut self) -> Result<StateUpdate, watch::error::RecvError> {
        if self.initial {
            return Ok(self.checkpoint());
        }
        loop {
            if let Some(changes) = &mut self.changes {
                match changes.recv().await {
                    Ok(diff) if diff.revision <= self.revision => continue,
                    Ok(diff) if diff.base_revision == self.revision => {
                        self.revision = diff.revision;
                        return Ok(StateUpdate::Diff(diff));
                    }
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {
                        return Ok(self.checkpoint());
                    }
                    Err(broadcast::error::RecvError::Closed) => {
                        self.checkpoint.changed().await?;
                        return Ok(self.checkpoint());
                    }
                }
            } else {
                self.checkpoint.changed().await?;
                return Ok(self.checkpoint());
            }
        }
    }
}

/// Compatibility view for existing observers. Its local replica is advanced by
/// diffs; the full monitor state is read only at subscription/resynchronization.
pub struct Replica {
    wake: watch::Receiver<Arc<State>>,
    changes: Option<broadcast::Receiver<Arc<StateDiff>>>,
    state: Arc<State>,
}
impl Replica {
    pub(super) fn new(handle: &Handle) -> Self {
        let changes = handle
            .updates
            .as_ref()
            .and_then(|s| s.upgrade())
            .map(|s| s.subscribe());
        Self {
            changes,
            wake: handle.state.clone(),
            state: handle.snapshot(),
        }
    }
    #[cfg(test)]
    pub fn borrow(&self) -> watch::Ref<'_, Arc<State>> {
        self.wake.borrow()
    }
    pub fn borrow_and_update(&mut self) -> Arc<State> {
        if let Some(changes) = &mut self.changes {
            loop {
                match changes.try_recv() {
                    Ok(diff) if diff.revision <= self.state.revision => {}
                    Ok(diff) if diff.apply(Arc::make_mut(&mut self.state)).is_ok() => {}
                    Ok(_) | Err(broadcast::error::TryRecvError::Lagged(_)) => {
                        self.state = self.wake.borrow().clone();
                    }
                    Err(_) => break,
                }
            }
            // Publisher stores checkpoint before emitting the diff; if the
            // receiver woke in that tiny interval, request its checkpoint once.
            if self.wake.borrow().revision != self.state.revision {
                self.state = self.wake.borrow().clone();
            }
        } else {
            self.state = self.wake.borrow().clone();
        }
        self.wake.borrow_and_update();
        self.state.clone()
    }
    pub async fn changed(&mut self) -> Result<(), watch::error::RecvError> {
        self.wake.changed().await
    }
    pub fn has_changed(&self) -> Result<bool, watch::error::RecvError> {
        self.wake.has_changed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn checkpoints_diffs_recovery_and_independent_subscribers() {
        let (publisher, state, updates) = Publisher::channel(State::default());
        let handle = Handle {
            tx: mpsc::channel(1).0,
            state,
            updates: Some(updates),
        };
        let mut stream = handle.subscribe_updates();
        assert!(
            matches!(stream.recv().await.unwrap(), StateUpdate::Checkpoint(s) if s.revision == 0)
        );
        let mut replica = State::default();
        let mut next = replica.clone();
        next.revision = 1;
        next.discovery_error = Some("Disconnected".into());
        next.pinned_sessions = vec!["codex:thread".into()];
        next.linear.connection.connected = true;
        publisher.send_replace(Arc::new(next.clone()));
        let StateUpdate::Diff(diff) = stream.recv().await.unwrap() else {
            panic!("expected diff")
        };
        assert!(diff.sessions.is_none());
        assert!(diff.discovery_error.is_some());
        diff.apply(&mut replica).unwrap();
        assert_eq!(replica.discovery_error, next.discovery_error);
        assert_eq!(replica.pinned_sessions, next.pinned_sessions);
        assert!(replica.linear.connection.connected);
        assert!(diff.apply(&mut replica).is_err());
        let mut late = handle.subscribe_updates();
        assert!(
            matches!(late.recv().await.unwrap(), StateUpdate::Checkpoint(s) if s.revision == 1)
        );
        for revision in 2..100 {
            next.revision = revision;
            publisher.send_replace(Arc::new(next.clone()));
        }
        assert!(
            matches!(stream.recv().await.unwrap(), StateUpdate::Checkpoint(s) if s.revision == 99)
        );
        assert!(matches!(late.checkpoint(), StateUpdate::Checkpoint(s) if s.revision == 99));
        next.revision = 100;
        next.discovery_error = None;
        publisher.send_replace(Arc::new(next));
        let StateUpdate::Diff(diff) = stream.recv().await.unwrap() else {
            panic!("expected diff")
        };
        assert_eq!(diff.discovery_error, Some(None));
    }
}
