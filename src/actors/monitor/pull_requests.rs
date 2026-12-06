//! Monitor-owned PR cache and scheduler. Frontends only render and request refresh.
use std::sync::Arc;
use crate::domain::{
    pull_request::{Repository, Status},
    session::Session,
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, future::Future, path::Path, pin::Pin, time::Duration};
const REMOTE_TTL: u64 = 300;
const LOCAL_TTL: u64 = 15;
const RETRY: u64 = 60;
#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    status: Status,
    #[serde(skip)]
    next: u64,
    #[serde(skip)]
    generation: u64,
}
type Job = Pin<Box<dyn Future<Output = (Repository, u64, Status)> + Send>>;
pub(super) struct Checker {
    github: Option<crate::app::github_auth::GitHub>,
    cache: Arc<crate::app::local_git::Cache>,
    entries: HashMap<Repository, Entry>,
    wanted: HashMap<String, Repository>,
    job: Option<Job>,
    enabled: bool,
}
impl Checker {
    pub async fn new() -> Self {
        #[cfg(not(test))]
        let entries = tokio::task::spawn_blocking(|| load(&cache_path(), super::now()))
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        #[cfg(test)]
        let entries = HashMap::new();
        Self {
            github: None,
            cache: Arc::new(Default::default()),
            entries,
            wanted: HashMap::new(),
            job: None,
            enabled: !cfg!(test),
        }
    }
    pub fn configure(&mut self, github: crate::app::github_auth::GitHub, cache: Arc<crate::app::local_git::Cache>) {
        self.github = Some(github);
        self.cache = cache;
    }
    pub fn observe(
        &mut self,
        sessions: &[Session],
        preferences: &crate::domain::preferences::Preferences,
    ) {
        self.wanted = sessions
            .iter()
            .filter(|s| preferences.applications.enabled(s.client))
            .filter_map(|s| Some((s.key(), Repository::session(s)?)))
            .collect();
        for key in self.wanted.values() {
            self.entries.entry(key.clone()).or_insert_with(|| Entry {
                status: Status::loading(key.clone()),
                next: 0,
                generation: 0,
            });
        }
        // Keep persisted inactive entries bounded without evicting visible scopes.
        if self.entries.len() > 256 {
            let mut old: Vec<_> = self
                .entries
                .iter()
                .filter(|(key, _)| !self.wanted.values().any(|k| k == *key))
                .map(|(key, value)| (key.clone(), value.status.checked_at))
                .collect();
            old.sort_by_key(|(_, time)| *time);
            for (key, _) in old.into_iter().take(self.entries.len() - 256) {
                self.entries.remove(&key);
            }
        }
    }
    pub fn refresh_all(&mut self) {
        for key in self.wanted.values() { self.cache.invalidate(&key.directory); }
        for entry in self.entries.values_mut() {
            entry.generation = entry.generation.saturating_add(1);
            entry.next = 0;
            entry.status.loading = true;
        }
    }
    pub fn refresh(&mut self, session: &str) {
        if let Some(key) = self.wanted.get(session) { self.cache.invalidate(&key.directory); }
        if let Some(key) = self.wanted.get(session)
            && let Some(entry) = self.entries.get_mut(key)
        {
            if entry.status.loading {
                return;
            }
            entry.generation = entry.generation.saturating_add(1);
            entry.next = 0;
            entry.status.loading = true;
        }
    }
    pub fn mark_ready(&mut self, url: &str) {
        for entry in self.entries.values_mut() {
            if let Some(pr) = &mut entry.status.pull_request
                && pr.url == url
            {
                pr.draft = false;
                entry.generation = entry.generation.saturating_add(1);
                entry.next = 0;
                entry.status.loading = true;
            }
        }
    }
    pub fn apply_operation(&mut self, status: Status) {
        let Some(entry) = self.entries.get_mut(&status.repository) else {
            return;
        };
        entry.generation = entry.generation.saturating_add(1);
        entry.status.local_error = status.local_error;
        entry.status.local_changes = status.local_changes;
        entry.status.local_diff = status.local_diff.clone();
        match (&mut entry.status.pull_request, status.pull_request) {
            (Some(current), Some(updated))
                if current.number == updated.number && current.head == updated.head =>
            {
                current.local_changes = updated.local_changes;
                current.local_diff = updated.local_diff;
                if current.last_push_at == updated.last_push_at
                    && current.last_comment_at == updated.last_comment_at
                {
                    current.new_comments = updated.new_comments;
                }
            }
            (None, None) => {}
            _ => {
                entry.next = 0;
                return;
            }
        }
        entry.next = if entry.status.loading {
            0
        } else {
            super::now() + LOCAL_TTL
        };
    }

    pub fn apply_details(&mut self, request: &crate::domain::pull_request::PullRequest, checked_at: u64) {
        for entry in self.entries.values_mut() {
            let Some(current) = &entry.status.pull_request else { continue; };
            if current.url != request.url || entry.status.checked_at > checked_at { continue; }
            let mut fresh = request.clone();
            fresh.local_changes = current.local_changes;
            fresh.local_diff = current.local_diff.clone();
            if current.last_push_at == fresh.last_push_at && current.last_comment_at == fresh.last_comment_at {
                fresh.new_comments = current.new_comments;
            }
            if current == &fresh && entry.status.checked_at == checked_at { continue; }
            entry.generation = entry.generation.saturating_add(1);
            entry.status.pull_request = Some(fresh);
            entry.status.checked_at = checked_at;
            entry.status.loading = false;
            entry.status.error = None;
            entry.next = super::now() + LOCAL_TTL;
        }
    }

    pub fn state(&self) -> HashMap<String, Status> {
        self.wanted
            .iter()
            .filter_map(|(session, key)| {
                Some((session.clone(), self.entries.get(key)?.status.clone()))
            })
            .collect()
    }
    pub async fn next(&mut self) -> HashMap<String, Status> {
        if !self.enabled {
            return std::future::pending().await;
        }
        loop {
            if self.job.is_none() {
                let Some((key, due)) = self
                    .wanted
                    .values()
                    .filter_map(|key| Some((key, self.entries.get(key)?.next)))
                    .min_by_key(|(_, due)| *due)
                else {
                    std::future::pending::<()>().await;
                    unreachable!()
                };
                tokio::time::sleep(Duration::from_secs(due.saturating_sub(super::now()))).await;
                let key = key.clone();
                let entry = self.entries[&key].clone();
                let generation = entry.generation;
                let network = entry.status.loading
                    || entry.status.error.is_some()
                    || entry.status.checked_at.saturating_add(REMOTE_TTL) <= super::now();
                #[cfg(not(test))]
                let mut saved: Vec<_> = self.entries.values().cloned().collect();
                let github = self.github.clone();
                let cache = self.cache.clone();
                self.job = Some(Box::pin(async move {
                    let input = key.clone();
                    let previous = entry.status.clone();
                    let status = tokio::task::spawn_blocking(move || {
                        crate::app::pull_requests::inspect_background(
                            github.as_ref(), &cache,
                            input,
                            Some(previous),
                            network,
                            super::now(),
                        )
                    })
                    .await
                    .unwrap_or_else(|_| {
                        let mut status = entry.status;
                        status.loading = false;
                        status.error = Some("Pull request refresh failed. Try again.".into());
                        status
                    });
                    #[cfg(not(test))]
                    if network {
                        if let Some(entry) = saved
                            .iter_mut()
                            .find(|entry| entry.status.repository == key)
                        {
                            entry.status = status.clone();
                        }
                        // Kept inside the persistent job, so actor messages cannot
                        // cancel it and start a newer writer ahead of this one.
                        let _ =
                            tokio::task::spawn_blocking(move || save(&cache_path(), &saved)).await;
                    }
                    (key, generation, status)
                }));
            }
            // Keep the future across cancellation by incoming actor commands.
            let (key, generation, status) = self.job.as_mut().unwrap().await;
            self.job = None;
            if let Some(entry) = self.entries.get_mut(&key) {
                if entry.generation != generation {
                    continue;
                }
                entry.next = super::now()
                    + if status.error.is_some() {
                        RETRY
                    } else if status.pull_request.is_some() {
                        LOCAL_TTL
                    } else {
                        REMOTE_TTL
                    };
                entry.status = status;
            }

            return self.state();
        }
    }
}
#[cfg(not(test))]
fn cache_path() -> std::path::PathBuf {
    crate::app::core::state_home().join("pull-request-cache.json")
}
fn load(path: &Path, now: u64) -> Option<HashMap<Repository, Entry>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(4 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 4 * 1024 * 1024 {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let legacy = value.as_array()?.iter().any(|entry| {
        let pr = &entry["status"]["pull_request"];
        pr.is_object() && pr.get("ci").is_none()
    });
    let entries: Vec<Entry> = serde_json::from_value(value).ok()?;
    if entries.len() > 256 {
        return None;
    }
    let mut result = HashMap::new();
    for mut entry in entries {
        let s = &mut entry.status;
        if s.checked_at > now.saturating_add(60)
            || !s.repository.directory.is_absolute()
            || s.repository.branch.len() > 1024
        {
            continue;
        }
        if let Some(pr) = &s.pull_request {
            let Ok(url) = url::Url::parse(&pr.url) else {
                continue;
            };
            if url.scheme() != "https"
                || url.host_str() != Some("github.com")
                || pr.title.len() > 4096
            {
                continue;
            }
        }
        s.loading = false;
        if legacy { s.checked_at = 0; }
        // A restart updates local state promptly but retains the remote TTL.
        entry.next = 0;
        result.insert(s.repository.clone(), entry);
    }
    Some(result)
}
fn save(path: &Path, entries: &[Entry]) -> anyhow::Result<()> {
    use std::{io::Write, os::unix::fs::PermissionsExt};
    let directory = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("PR cache directory"))?;
    std::fs::create_dir_all(directory)?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.as_file()
        .set_permissions(std::fs::Permissions::from_mode(0o600))?;
    file.write_all(&serde_json::to_vec(entries)?)?;
    file.persist(path)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn operation_updates_local_changes_without_a_pull_request() {
        use crate::domain::pull_request::LocalDiff;
        let mut checker = Checker::new().await;
        let repository = Repository {directory:"/work".into(), branch:"feature".into()};
        let mut status = Status::loading(repository.clone());
        status.loading = false;
        checker.entries.insert(repository.clone(), Entry {status:status.clone(), next:0, generation:1});
        status.local_changes = Some(true);
        status.local_diff = Some(LocalDiff {added:4, removed:1, ..Default::default()});
        checker.apply_operation(status.clone());
        let current = &checker.entries[&repository];
        assert!(current.status.pull_request.is_none());
        assert_eq!(current.status.local_changes, Some(true));
        assert_eq!(current.status.local_diff, status.local_diff);
        assert!(current.next > super::super::now());
    }

    #[tokio::test]
    async fn fresh_discussion_metadata_updates_review_without_erasing_local_changes() {
        use crate::domain::pull_request::{LocalDiff, PullRequest, Review};
        let mut checker = Checker::new().await;
        let repository = Repository { directory: "/work".into(), branch: "feature".into() };
        let request = PullRequest { number: 3287, url: "https://github.com/example/demo/pull/3287".into(),
            head: "current".into(), review: Some(Review::Changes), local_changes: Some(true),
            local_diff: Some(LocalDiff { added: 10, removed: 2, ..Default::default() }), ..Default::default() };
        let mut status = Status::loading(repository.clone());
        status.loading = false;status.checked_at = 10;status.pull_request = Some(request.clone());
        checker.entries.insert(repository.clone(), Entry { status, next: 100, generation: 1 });
        let fresh = PullRequest { review: Some(Review::Waiting), local_changes: None, local_diff: None, ..request.clone() };
        checker.apply_details(&fresh, 20);
        let entry = &checker.entries[&repository];
        let current = entry.status.pull_request.as_ref().unwrap();
        assert_eq!(current.review, Some(Review::Waiting));
        assert_eq!(current.local_diff, request.local_diff);
        assert_eq!(current.local_changes, Some(true));
        assert!(entry.generation > 1);
        checker.apply_details(&request, 19);
        assert_eq!(checker.entries[&repository].status.pull_request.as_ref().unwrap().review, Some(Review::Waiting));
    }

    #[test]
    fn cache_roundtrip_is_private_and_restart_keeps_remote_data() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("cache.json");
        let repo = Repository {
            directory: "/work".into(),
            branch: "feature".into(),
        };
        let mut status = Status::loading(repo.clone());
        status.checked_at = 50;
        status.loading = true;
        save(
            &path,
            &[Entry {
                status,
                next: 100,
                generation: 2,
            }],
        )
        .unwrap();
        let loaded = load(&path, 60).unwrap();
        assert!(!loaded[&repo].status.loading);
        assert_eq!(loaded[&repo].status.checked_at, 50);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    #[tokio::test]
    async fn operation_local_update_preserves_newer_remote_review_and_rejects_an_old_scan() {
        use crate::domain::pull_request::{LocalDiff, PullRequest, Review};
        let mut checker = Checker::new().await;
        checker.enabled = true;
        let repository = Repository {
            directory: "/work".into(),
            branch: "feature".into(),
        };
        let mut status = Status::loading(repository.clone());
        status.loading = false;
        status.pull_request = Some(PullRequest {
            state: Some("open".into()),
            ci: None,
            draft: false,
            number: 1,
            title: "Task".into(),
            url: "https://github.com/example/demo/pull/1".into(),
            head: "abc".into(),
            base: Some("main".into()),
            last_push_at: None,
            last_comment_at: None,
            review: Some(Review::Approved),
            new_comments: Some(false),
            local_changes: Some(true),
            local_diff: Some(LocalDiff {
                added: 5,
                ..Default::default()
            }),
        });
        checker.entries.insert(
            repository.clone(),
            Entry {
                status: status.clone(),
                next: 100,
                generation: 1,
            },
        );
        checker.wanted.insert("session".into(), repository.clone());
        let mut updated = status.clone();
        let pr = updated.pull_request.as_mut().unwrap();
        pr.review = Some(Review::Waiting);
        pr.local_changes = Some(false);
        pr.local_diff = Some(LocalDiff::default());
        checker.apply_operation(updated);
        checker.job = Some(Box::pin(async move { (repository, 1, status) }));
        assert!(
            tokio::time::timeout(Duration::from_millis(20), checker.next())
                .await
                .is_err()
        );
        let current = checker.state();
        let pr = current["session"].pull_request.as_ref().unwrap();
        assert_eq!(pr.review, Some(Review::Approved));
        assert_eq!(pr.local_changes, Some(false));
        assert_eq!(pr.local_diff, Some(LocalDiff::default()));
    }

    #[test]
    fn legacy_rest_cache_refreshes_ci_immediately_but_preserves_the_pr() {
        let temporary = tempfile::tempdir().unwrap();
        let path = temporary.path().join("cache.json");
        let mut value = serde_json::json!([{"status":{
            "repository":{"directory":"/work","branch":"feature"},
            "pull_request":{"number":42,"title":"Feature","url":"https://github.com/example/demo/pull/42","head":"abc"},
            "checked_at":50,"loading":false},"next":100,"generation":1}]);
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        let legacy = load(&path, 60).unwrap().into_values().next().unwrap();
        assert_eq!(legacy.status.checked_at, 0);
        assert_eq!(legacy.status.pull_request.unwrap().number, 42);
        value[0]["status"]["pull_request"]["ci"] = serde_json::Value::Null;
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(load(&path, 60).unwrap().into_values().next().unwrap().status.checked_at, 50);
    }

    #[tokio::test]
    async fn ready_updates_shared_scopes_and_invalidates_old_remote_results() {
        let mut checker = Checker::new().await;
        let url = "https://github.com/example/demo/pull/42";
        for (branch, number) in [("feature", 42), ("other", 99)] {
            let repository = Repository { directory: "/work".into(), branch: branch.into() };
            let mut status = Status::loading(repository.clone());
            status.loading = false;
            status.pull_request = Some(crate::domain::pull_request::PullRequest {
                state: Some("open".into()),
                ci: None,
                draft: true, number, title: "Feature".into(),
                url: format!("https://github.com/example/demo/pull/{number}"),
                head: "abc".into(), base: None, last_push_at: None, last_comment_at: None,
                review: None, new_comments: None, local_changes: None, local_diff: None,
            });
            checker.entries.insert(repository, Entry { status, next: 100, generation: 1 });
        }
        checker.mark_ready(url);
        for entry in checker.entries.values() {
            let pr = entry.status.pull_request.as_ref().unwrap();
            if pr.number == 42 {
                assert!(!pr.draft);
                assert!(entry.status.loading);
                assert_eq!(entry.next, 0);
                assert_eq!(entry.generation, 2);
            } else {
                assert!(pr.draft);
                assert_eq!(entry.generation, 1);
            }
        }
    }

    #[tokio::test]
    async fn refresh_coalesces_for_a_shared_repository_and_branch() {
        let mut cache = Checker::new().await;
        let repo = Repository {
            directory: "/work".into(),
            branch: "feature".into(),
        };
        let mut status = Status::loading(repo.clone());
        status.loading = false;
        status.checked_at = 50;
        cache.entries.insert(
            repo.clone(),
            Entry {
                status,
                next: 100,
                generation: 0,
            },
        );
        cache.wanted.insert("one".into(), repo.clone());
        cache.wanted.insert("two".into(), repo.clone());
        cache.refresh("one");
        cache.refresh("two");
        assert_eq!(cache.entries[&repo].generation, 1);
        assert!(cache.state()["two"].loading);
        cache.refresh("missing");
        assert_eq!(cache.entries.len(), 1);
    }
}
