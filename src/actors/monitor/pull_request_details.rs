//! On-demand GitHub discussion cache. Periodic PR status scans never populate it.
use super::State;
use crate::app::pull_requests::RemoteDetails;
use crate::domain::pull_request::{ConversationStatus, PullRequest};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
};
use tokio::task::JoinSet;

pub(super) struct Details {
    entries: HashMap<String, Arc<ConversationStatus>>,
    pending: VecDeque<(String, Option<PullRequest>)>,
    jobs: JoinSet<(String, anyhow::Result<RemoteDetails>)>,
    reader: Arc<dyn Fn(&str, Option<&PullRequest>) -> anyhow::Result<RemoteDetails> + Send + Sync>,
}
impl Details {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            pending: VecDeque::new(),
            jobs: JoinSet::new(),
            reader: Arc::new(crate::app::pull_requests::read_details),
        }
    }
    pub fn configure(&mut self, github: crate::app::github_auth::GitHub) {
        self.reader = Arc::new(move |url, previous| crate::app::pull_requests::read_details_with(Some(&github), url, previous));
    }
    pub fn reset(&mut self) {
        self.jobs.abort_all();
        self.jobs = JoinSet::new();
        self.pending.clear();
        self.entries.clear();
    }
    pub fn state(&self) -> HashMap<String, Arc<ConversationStatus>> {
        self.entries.clone()
    }
    pub fn request(&mut self, url: String, force: bool, now: u64, previous: Option<PullRequest>) {
        let cached = self.entries.entry(url.clone()).or_default();
        if cached.loading {
            return;
        }
        if !force && cached.data.is_some() && now.saturating_sub(cached.checked_at) < 30 {
            return;
        }
        let status = Arc::make_mut(cached);
        status.loading = true;
        status.error = None;
        self.pending.push_back((url, previous));
        self.start();
    }
    fn start(&mut self) {
        while self.jobs.len() < 2 {
            let Some((url, previous)) = self.pending.pop_front() else {
                break;
            };
            let reader = self.reader.clone();
            self.jobs.spawn(async move {
                let worker_url = url.clone();
                let result =
                    tokio::task::spawn_blocking(move || reader(&worker_url, previous.as_ref()))
                        .await
                        .unwrap_or_else(|error| {
                            Err(anyhow::anyhow!(
                                "Pull request details worker failed: {error}"
                            ))
                        });
                (url, result)
            });
        }
    }
    pub async fn next(&mut self) -> (String, HashMap<String, Arc<ConversationStatus>>) {
        loop {
            if self.jobs.is_empty() {
                std::future::pending::<()>().await;
            }
            let Some(result) = self.jobs.join_next().await else {
                continue;
            };
            let completed_url = if let Ok((url, result)) = result {
                let status = Arc::make_mut(self.entries.entry(url.clone()).or_default());
                status.loading = false;
                match result {
                    Ok(data) => {
                        status.data = Some(Arc::new(data.conversation));
                        status.pull_request = Some(data.pull_request);
                        status.checked_at = super::now();
                        status.error = None;
                    }
                    Err(error) => status.error = Some(error.to_string()),
                }
                url
            } else {
                // A failed worker cannot leave its cache entry permanently busy.
                for status in self.entries.values_mut().filter(|status| status.loading) {
                    let status = Arc::make_mut(status);
                    status.loading = false;
                    status.error =
                        Some("Pull request details worker failed. Try refreshing.".into());
                }
                String::new()
            };
            self.start();
            // Bound idle cached discussions without evicting an in-flight request.
            if self.entries.len() > 64 {
                let mut idle: Vec<_> = self
                    .entries
                    .iter()
                    .filter(|(_, s)| !s.loading)
                    .map(|(url, s)| (s.checked_at, url.clone()))
                    .collect();
                idle.sort();
                for (_, url) in idle.into_iter().take(self.entries.len() - 64) {
                    self.entries.remove(&url);
                }
            }
            return (completed_url, self.state());
        }
    }
}

impl State {
    /// Resolve from currently visible monitor data, never from a client-supplied URL.
    pub fn pull_request_metadata(&self, key: &str) -> Option<PullRequest> {
        if let Some(session) = self.sessions.iter().find(|s| s.key() == key) {
            if !self.preferences.applications.enabled(session.client) {
                return None;
            }
            return self.pull_request(session)?.pull_request.as_ref().cloned();
        }
        self.repository_candidates()
            .into_iter()
            .find(|entry| entry.id == key)?
            .pull_requests
            .first()
            .map(|pr| PullRequest {
                number: pr.number,
                title: pr.title.clone(),
                url: pr.url.clone(),
                head: pr.head.clone(),
                state: Some(pr.state.clone()),
                base: Some(pr.base.clone()),
                ci: pr.ci.clone(),
                draft: pr.draft,
                last_push_at: pr.details.as_ref().and_then(|d| d.last_push_at),
                last_comment_at: pr.details.as_ref().and_then(|d| d.last_comment_at),
                ..Default::default()
            })
    }
    pub fn pull_request_url(&self, key: &str) -> Option<String> {
        self.pull_request_metadata(key).map(|request| request.url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::pull_request::Conversation;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn selection_reuses_data_for_thirty_seconds_and_refreshes_when_it_expires() {
        let mut cache = Details::new();
        cache.reader = Arc::new(|_, _| {
            Ok(RemoteDetails {
                conversation: Conversation::default(),
                pull_request: PullRequest::default(),
            })
        });
        let url = "https://github.com/example/demo/pull/42".to_owned();
        cache.entries.insert(
            url.clone(),
            Arc::new(ConversationStatus {
                data: Some(Arc::new(Conversation::default())),
                checked_at: 100,
                ..Default::default()
            }),
        );
        cache.request(url.clone(), false, 129, None);
        assert!(cache.jobs.is_empty());
        assert!(!cache.entries[&url].loading);
        cache.request(url.clone(), false, 130, None);
        assert_eq!(cache.jobs.len(), 1);
        assert!(cache.entries[&url].loading);
        let refreshed = cache.next().await.1;
        assert!(!refreshed[&url].loading);
        assert!(refreshed[&url].checked_at > 100);
    }

    #[tokio::test]
    async fn concurrent_consumers_share_one_read_and_manual_refresh_retains_cached_data_on_error() {
        let reads = Arc::new(AtomicUsize::new(0));
        let calls = reads.clone();
        let mut cache = Details::new();
        cache.reader = Arc::new(move |_, _| {
            if calls.fetch_add(1, Ordering::SeqCst) > 0 {
                anyhow::bail!("GitHub unavailable");
            }
            Ok(RemoteDetails {
                conversation: Conversation {
                    html: "<p>Description</p>".into(),
                    ..Default::default()
                },
                pull_request: PullRequest::default(),
            })
        });
        let url = "https://github.com/example/demo/pull/42".to_owned();
        cache.request(url.clone(), false, 100, None);
        cache.request(url.clone(), true, 100, None);
        assert_eq!(cache.jobs.len(), 1);
        let first = cache.next().await.1;
        let data = first[&url].data.clone().unwrap();
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        cache.request(url.clone(), true, 101, None);
        assert!(cache.entries[&url].loading);
        assert!(Arc::ptr_eq(
            cache.entries[&url].data.as_ref().unwrap(),
            &data
        ));
        let failed = cache.next().await.1;
        assert_eq!(reads.load(Ordering::SeqCst), 2);
        assert!(!failed[&url].loading);
        assert_eq!(failed[&url].error.as_deref(), Some("GitHub unavailable"));
        assert!(Arc::ptr_eq(failed[&url].data.as_ref().unwrap(), &data));
        assert_eq!(failed[&url].checked_at, first[&url].checked_at);
    }
}
