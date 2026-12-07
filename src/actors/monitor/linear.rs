//! On-demand Linear tasks. No periodic polling and no CLI processes.
use super::State;
use crate::app::linear::{self as api, Bindings, Client, Connection};
use serde::Serialize;
use std::{collections::BTreeMap, sync::Arc};
use tokio::{sync::oneshot, task::JoinSet};

#[derive(Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Entry {
    pub data: Option<serde_json::Value>,
    pub loading: bool,
    pub error: Option<String>,
    pub checked_at: u64,
}
#[derive(Clone, Default, PartialEq)]
pub(crate) struct Snapshot {
    pub connection: Connection,
    pub bindings: Bindings,
    pub selections: BTreeMap<String, String>,
    pub issues: BTreeMap<String, Arc<Entry>>,
}
pub(crate) type Reply = oneshot::Sender<Result<Connection, String>>;
pub(super) struct Linear {
    pub snapshot: Snapshot,
    client: Option<Client>,
    auth: JoinSet<anyhow::Result<(Option<Client>, Connection)>>,
    auth_reply: Option<Reply>,
    oauth_cancel: Option<oneshot::Sender<()>>,
    oauth_cancelled: bool,
    reads: JoinSet<(String, Result<serde_json::Value, String>)>,
}
impl Linear {
    pub async fn load() -> Self {
        let mut snapshot = Snapshot::default();
        match api::load_bindings().await {
            Ok(bindings) => snapshot.bindings = bindings,
            Err(_) => {
                snapshot.connection.error = Some("Could not load saved Linear task bindings".into())
            }
        }
        #[cfg(not(test))]
        let client = match api::load().await {
            Ok(client) => client,
            Err(error) => {
                snapshot.connection.error = Some(error.to_string());
                None
            }
        };
        #[cfg(test)]
        let client: Option<Client> = None;
        snapshot.connection.connected = client.is_some();
        if let Some(client) = client.as_ref() {
            snapshot.connection.method = Some(client.method().await);
            snapshot.connection.client_id = client.oauth_client_id().await;
        }
        if snapshot.connection.client_id.is_none() {
            match api::oauth_client_id().await {
                Ok(client_id) => snapshot.connection.client_id = client_id,
                Err(error) => snapshot.connection.error = Some(error.to_string()),
            }
        }
        Self {
            snapshot,
            client,
            auth: JoinSet::new(),
            auth_reply: None,
            oauth_cancel: None,
            oauth_cancelled: false,
            reads: JoinSet::new(),
        }
    }
    pub fn configure(&mut self, operation: String, token: Option<String>, reply: Reply) {
        if operation == "cancel" {
            if let Some(cancel) = self.oauth_cancel.take() {
                self.oauth_cancelled = true;
                let _ = cancel.send(());
                self.snapshot.connection.authorizing = false;
                self.snapshot.connection.error = None;
            }
            let _ = reply.send(Ok(self.snapshot.connection.clone()));
            return;
        }
        if !self.auth.is_empty() {
            let _ = reply.send(Err("Linear connection is already being updated".into()));
            return;
        }
        self.auth_reply = Some(reply);
        self.oauth_cancelled = false;
        let client = self.client.clone();
        self.auth.spawn(async move {
            match operation.as_str() {
                "connect" => api::connect(token.unwrap_or_default()).await,
                "disconnect" => api::disconnect(client).await,
                _ => anyhow::bail!("Unknown Linear connection action"),
            }
        });
    }
    pub async fn begin_oauth(&mut self, client_id: Option<String>) -> Result<String, String> {
        if !self.auth.is_empty() {
            return Err("Linear connection is already being updated".into());
        }
        let client_id = client_id
            .filter(|value| !value.trim().is_empty())
            .or_else(|| self.snapshot.connection.client_id.clone())
            .ok_or("Register a Linear OAuth application and enter its Client ID first")?;
        let flow = api::oauth_prepare(client_id.trim().into())
            .await
            .map_err(|error| error.to_string())?;
        let url = flow.url.clone();
        let (cancel, cancelled) = oneshot::channel();
        self.oauth_cancel = Some(cancel);
        self.oauth_cancelled = false;
        self.snapshot.connection.client_id = Some(client_id.trim().into());
        self.snapshot.connection.authorizing = true;
        self.snapshot.connection.error = None;
        self.auth.spawn(async move {
            tokio::select! {
                _ = cancelled => anyhow::bail!("Linear sign-in cancelled"),
                result = flow.finish() => result,
            }
        });
        Ok(url)
    }
    pub async fn request(
        &mut self,
        state: &State,
        session: &str,
        identifier: Option<String>,
        force: bool,
    ) -> Result<(), String> {
        let Some(canonical) = source_key(state, session) else {
            return Err("Session is no longer available".into());
        };
        if let Some(input) = identifier {
            let mut bindings = self.snapshot.bindings.clone();
            if input.trim().is_empty() {
                bindings.remove(&canonical);
            } else {
                if bindings.len() >= 1024 && !bindings.contains_key(&canonical) {
                    return Err("Too many saved Linear task links".into());
                }
                bindings.insert(
                    canonical.clone(),
                    api::identifier(&input).map_err(|error| error.to_string())?,
                );
            }
            api::save_bindings(bindings.clone())
                .await
                .map_err(|_| "Could not save Linear task link".to_owned())?;
            self.snapshot.bindings = bindings;
        }
        let key = self
            .snapshot
            .bindings
            .get(&canonical)
            .cloned()
            .or_else(|| detect(state, session));
        let Some(key) = key else {
            self.snapshot.selections.remove(session);
            return Ok(());
        };
        self.snapshot.selections.insert(session.into(), key.clone());
        let Some(client) = self.client.clone() else {
            return Ok(());
        };
        let now = super::now();
        if self.snapshot.issues.get(&key).is_some_and(|entry| {
            entry.loading || (!force && now.saturating_sub(entry.checked_at) < 30)
        }) {
            return Ok(());
        }
        if self.reads.len() >= 4 {
            return Err("Linear is loading other tasks. Try refreshing.".into());
        }
        if self.snapshot.issues.len() >= 64 && !self.snapshot.issues.contains_key(&key) {
            if let Some(oldest) = self
                .snapshot
                .issues
                .iter()
                .filter(|(_, entry)| !entry.loading)
                .min_by_key(|(_, entry)| entry.checked_at)
                .map(|(key, _)| key.clone())
            {
                self.snapshot.issues.remove(&oldest);
            }
        }
        let entry = Arc::make_mut(self.snapshot.issues.entry(key.clone()).or_default());
        entry.loading = true;
        entry.error = None;
        self.reads.spawn(async move {
            let result = match client.issue(&key).await {
                Ok(issue) => {
                    tokio::task::spawn_blocking(move || crate::web::linear_issue_html(&issue))
                        .await
                        .map_err(|_| "Could not render Linear task".to_owned())
                }
                Err(error) => Err(error.to_string()),
            };
            (key, result)
        });
        Ok(())
    }
    pub async fn next(&mut self) {
        tokio::select! {
            Some(result) = self.auth.join_next(), if !self.auth.is_empty() => {
                let result = result.map_err(|_| "Linear connection worker stopped".to_owned())
                    .and_then(|result| result.map_err(|error| error.to_string()));
                self.snapshot.connection.authorizing = false;
                self.oauth_cancel = None;
                let result = if self.oauth_cancelled { Err("Linear sign-in cancelled".to_owned()) } else { result };
                let response = match result {
                    Ok((client, mut status)) => {
                        let saved = if let Some(client) = client.as_ref() {
                            api::replace_authorization(self.client.as_ref(), client).await.map_err(|error| error.to_string())
                        } else { Ok(()) };
                        match saved {
                            Ok(()) => {
                                status.client_id = status.client_id.or_else(|| self.snapshot.connection.client_id.clone());
                                status.revision = self.snapshot.connection.revision.saturating_add(1);
                                self.client = client;
                                self.snapshot.connection = status.clone();
                                self.reads.abort_all();
                                self.reads = JoinSet::new();
                                self.snapshot.issues.clear();
                                Ok(status)
                            }
                            Err(error) => { self.snapshot.connection.error = Some(error.clone()); Err(error) }
                        }
                    }
                    Err(error) => {
                        if !self.oauth_cancelled { self.snapshot.connection.error = Some(error.clone()); }
                        Err(error)
                    }
                };
                self.oauth_cancelled = false;
                if let Some(reply) = self.auth_reply.take() { let _ = reply.send(response); }
            }
            Some(result) = self.reads.join_next(), if !self.reads.is_empty() => {
                match result {
                    Ok((key, result)) => {
                        let entry = Arc::make_mut(self.snapshot.issues.entry(key).or_default());
                        entry.loading = false;
                        entry.checked_at = super::now();
                        match result { Ok(data) => { entry.data = Some(data); entry.error = None; }, Err(error) => entry.error = Some(error) }
                    }
                    Err(_) => for entry in self.snapshot.issues.values_mut().filter(|entry| entry.loading) {
                        let entry = Arc::make_mut(entry);
                        entry.loading = false;
                        entry.error = Some("Linear task worker stopped. Try refreshing.".into());
                    }
                }
            }
            else => std::future::pending::<()>().await,
        }
    }
}
fn source_key(state: &State, id: &str) -> Option<String> {
    if let Some(session) = state.sessions.iter().find(|session| {
        session.key() == id && state.preferences.applications.enabled(session.client)
    }) {
        return Some(session.key());
    }
    let candidate = state
        .repository_candidates()
        .into_iter()
        .find(|candidate| candidate.id == id)?;
    Some(
        candidate
            .saved_session
            .map(|saved| format!("codex:{}", saved.id))
            .unwrap_or(candidate.id),
    )
}
fn detect(state: &State, id: &str) -> Option<String> {
    let mut hints = Vec::new();
    if let Some(session) = state.sessions.iter().find(|session| session.key() == id) {
        hints.extend(
            [
                session.git_branch.as_deref().unwrap_or_default(),
                session.title.as_str(),
            ]
            .map(str::to_owned),
        );
    } else if let Some(candidate) = state
        .repository_candidates()
        .into_iter()
        .find(|candidate| candidate.id == id)
    {
        hints.extend([candidate.branch.unwrap_or_default(), candidate.title]);
    }
    if let Some(request) = state.pull_request_metadata(id) {
        hints.push(request.title);
    }
    // Ambiguous contexts require an explicit choice rather than a guessed link.
    let mut keys = hints
        .iter()
        .flat_map(|hint| api::identifiers(hint))
        .collect::<Vec<_>>();
    keys.sort();
    keys.dedup();
    (keys.len() == 1).then(|| keys.remove(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn manual_links_survive_refresh_and_clear_restores_automatic_detection() {
        let mut state = State::default();
        let mut session = super::super::tests::session("one", "");
        session.git_branch = Some("feature/eng-123-fix".into());
        state.sessions.push(session);
        let mut linear = Linear::load().await;
        linear
            .request(&state, "codex:one", None, false)
            .await
            .unwrap();
        assert_eq!(linear.snapshot.selections["codex:one"], "ENG-123");
        linear
            .request(&state, "codex:one", Some("OPS-42".into()), false)
            .await
            .unwrap();
        linear
            .request(&state, "codex:one", None, true)
            .await
            .unwrap();
        assert_eq!(linear.snapshot.selections["codex:one"], "OPS-42");
        linear
            .request(&state, "codex:one", Some(String::new()), false)
            .await
            .unwrap();
        assert_eq!(linear.snapshot.selections["codex:one"], "ENG-123");
        assert!(
            linear
                .request(&state, "missing", Some("OPS-42".into()), false)
                .await
                .is_err()
        );
        state.sessions[0].title = "Also OPS-42".into();
        assert_eq!(detect(&state, "codex:one"), None);
    }
    #[tokio::test]
    async fn cancelling_oauth_does_not_replace_an_existing_connection() {
        let mut linear = Linear::load().await;
        linear.snapshot.connection.connected = true;
        linear.snapshot.connection.name = Some("Existing".into());
        let (cancel, cancelled) = oneshot::channel();
        linear.oauth_cancel = Some(cancel);
        linear.snapshot.connection.authorizing = true;
        linear.auth.spawn(async move {
            let _ = cancelled.await;
            anyhow::bail!("cancelled")
        });
        let (reply, result) = oneshot::channel();
        linear.configure("cancel".into(), None, reply);
        assert!(!result.await.unwrap().unwrap().authorizing);
        linear.next().await;
        assert!(linear.snapshot.connection.connected);
        assert_eq!(linear.snapshot.connection.name.as_deref(), Some("Existing"));
        assert!(linear.snapshot.connection.error.is_none());
        assert!(linear.auth.is_empty());
    }
}
