//! Persistent, cancellation-safe background repository inventory scheduler.
use std::sync::Arc;
use crate::domain::{repository::Repository, repository_inventory::Inventory};
use std::{collections::BTreeMap, future::Future, path::Path, pin::Pin, time::Duration};
const LOCAL_TTL: u64 = 30;
const REMOTE_TTL: u64 = 300;
const RETRY: u64 = 60;
struct Entry {
    value: Inventory,
    local_due: u64,
    remote_due: u64,
    generation: u64,
}
type Job = Pin<Box<dyn Future<Output = (String, Inventory, bool, u64)> + Send>>;
pub(super) struct Checker {
    github: Option<crate::app::github_auth::GitHub>,
    cache: Arc<crate::app::local_git::Cache>,
    entries: BTreeMap<String, Entry>,
    wanted: BTreeMap<String, Repository>,
    job: Option<Job>,
    enabled: bool,
    sequence: u64,
}
impl Checker {
    pub async fn new() -> Self {
        #[cfg(not(test))]
        let cached = tokio::task::spawn_blocking(|| load(&cache_path()))
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        #[cfg(test)]
        let cached: Vec<Inventory> = Vec::new();
        let entries = cached
            .into_iter()
            .map(|value| {
                let remote_due = if value
                    .pull_requests
                    .iter()
                    .any(|request| request.authored_by_viewer.is_none())
                {
                    0
                } else {
                    value.remote_checked_at.saturating_add(REMOTE_TTL)
                };
                (
                    value.repository.clone(),
                    Entry {
                        value,
                        local_due: 0,
                        remote_due,
                        generation: 0,
                    },
                )
            })
            .collect();
        Self {
            github: None,
            cache: Arc::new(Default::default()),
            entries,
            wanted: BTreeMap::new(),
            job: None,
            enabled: !cfg!(test),
            sequence: 0,
        }
    }
    pub fn configure(&mut self, github: crate::app::github_auth::GitHub, cache: Arc<crate::app::local_git::Cache>) {
        self.github = Some(github);
        self.cache = cache;
    }
    pub fn observe(&mut self, repositories: &[Repository]) {
        self.wanted = repositories
            .iter()
            .map(|r| (r.path.clone(), r.clone()))
            .collect();
        self.entries
            .retain(|path, _| self.wanted.contains_key(path));
        for repository in repositories {
            self.sequence = self.sequence.saturating_add(1);
            let generation = self.sequence;
            self.entries
                .entry(repository.path.clone())
                .or_insert_with(|| Entry {
                    value: Inventory {
                        repository: repository.path.clone(),
                        name: repository.name.clone(),
                        ..Default::default()
                    },
                    local_due: 0,
                    remote_due: 0,
                    generation,
                });
        }
    }
    pub fn refresh(&mut self, repository: &str, network: bool) {
        self.cache.invalidate_repository(Path::new(repository));
        if let Some(entry) = self.entries.get_mut(repository) {
            self.sequence = self.sequence.saturating_add(1);
            entry.generation = self.sequence;
            entry.local_due = 0;
            if network {
                entry.remote_due = 0;
            }
        }
    }
    pub fn apply_operation(&mut self, mut value: Inventory) {
        let Some(entry) = self.entries.get_mut(&value.repository) else {
            return;
        };
        // A remote check may finish while the operation worker reads local Git.
        // Keep its newer GitHub data, and invalidate any still-running older scan.
        if entry.value.remote_checked_at > value.remote_checked_at {
            value.github = entry.value.github.clone();
            value.pull_requests = entry.value.pull_requests.clone();
            value.branch_checked_at = entry.value.branch_checked_at.clone();
            value.remote_checked_at = entry.value.remote_checked_at;
            value.remote_error = entry.value.remote_error.clone();
        }
        self.sequence = self.sequence.saturating_add(1);
        entry.generation = self.sequence;
        entry.local_due = super::now()
            + if value.local_error.is_some() {
                RETRY
            } else {
                LOCAL_TTL
            };
        entry.value = value;
    }

    pub fn apply_details(&mut self, request: &crate::domain::pull_request::PullRequest, checked_at: u64) {
        use crate::domain::pull_request::Review;
        for entry in self.entries.values_mut() {
            if entry.value.remote_checked_at > checked_at { continue; }
            let Some(current) = entry.value.pull_requests.iter_mut().find(|pr| pr.url == request.url) else { continue; };
            if current.details.as_ref().is_some_and(|details| details.checked_at > checked_at) { continue; }
            let mut fresh = current.clone();
            fresh.title = request.title.clone();
            fresh.head = request.head.clone();
            fresh.state = request.state.clone().unwrap_or_else(|| "open".into());
            fresh.draft = request.draft;
            fresh.ci = request.ci.clone();
            if let Some(base) = &request.base { fresh.base = base.clone(); }
            let details = fresh.details.get_or_insert_with(Default::default);
            details.review = request.review.map(|review| match review {
                Review::Waiting => "waiting", Review::Approved => "approved",
                Review::Changes => "changes", Review::Missing => "missing",
            }.into());
            details.new_comments = request.new_comments;
            details.last_push_at = request.last_push_at;
            details.last_comment_at = request.last_comment_at;
            details.checked_at = checked_at;
            details.error = None;
            if *current == fresh { continue; }
            *current = fresh;
            self.sequence = self.sequence.saturating_add(1);
            entry.generation = self.sequence;
        }
    }

    pub fn state(&self) -> Vec<Inventory> {
        self.entries.values().map(|e| e.value.clone()).collect()
    }
    pub async fn next(&mut self) -> Vec<Inventory> {
        if !self.enabled {
            return std::future::pending().await;
        }
        loop {
            if self.job.is_none() {
                let Some((path, entry)) = self
                    .entries
                    .iter()
                    .min_by_key(|(_, e)| e.local_due.min(e.remote_due))
                else {
                    std::future::pending::<()>().await;
                    unreachable!()
                };
                let due = entry.local_due.min(entry.remote_due);
                tokio::time::sleep(Duration::from_secs(due.saturating_sub(super::now()))).await;
                let path = path.clone();
                let repository = self.wanted[&path].clone();
                let previous = entry.value.clone();
                let network = entry.local_due != 0 && entry.remote_due <= super::now();
                let generation = entry.generation;
                let cached = self.state();
                let github = self.github.clone();
                let cache = self.cache.clone();
                self.job = Some(Box::pin(async move {
                    let input = repository.clone();
                    let fallback = previous.clone();
                    let mut value = tokio::task::spawn_blocking(move || {
                        crate::app::repository_inventory::inspect_background(
                            github.as_ref(), &cache,
                            &input,
                            previous,
                            network,
                            super::now(),
                        )
                    })
                    .await
                    .unwrap_or_else(|_| {
                        let mut value = fallback;
                        value.local_error =
                            Some("Repository worker stopped. Retrying in the background.".into());
                        value
                    });
                    value.cache_error = None;
                    #[cfg(not(test))]
                    {
                        let mut cached = cached;
                        cached.retain(|v| v.repository != path);
                        cached.push(value.clone());
                        if !matches!(
                            tokio::task::spawn_blocking(move || save(&cache_path(), &cached)).await,
                            Ok(Ok(()))
                        ) {
                            value.cache_error =
                                Some("Could not save repository inventory cache.".into());
                        }
                    }
                    #[cfg(test)]
                    let _ = cached;
                    (path, value, network, generation)
                }));
            }
            let (path, value, network, generation) = self.job.as_mut().unwrap().await;
            self.job = None;
            if let Some(entry) = self.entries.get_mut(&path) {
                if entry.generation != generation {
                    continue;
                }
                entry.local_due = super::now()
                    + if value.local_error.is_some() {
                        RETRY
                    } else {
                        LOCAL_TTL
                    };
                if network || value.local_error.is_some() {
                    entry.remote_due =
                        if value.remote_error.is_some() || value.local_error.is_some() {
                            super::now() + RETRY
                        } else {
                            value.remote_checked_at.saturating_add(REMOTE_TTL)
                        };
                }
                entry.value = value;
                return self.state();
            }
        }
    }
}
#[cfg(not(test))]
fn cache_path() -> std::path::PathBuf {
    crate::app::core::state_home().join("repository-inventory-cache.json")
}
fn load(path: &Path) -> Option<Vec<Inventory>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 16 * 1024 * 1024 {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let legacy = value.as_array()?.iter().any(|inventory| {
        inventory["pullRequests"].as_array().is_some_and(|prs| prs.iter().any(|pr| pr.get("ci").is_none()))
    });
    let mut rows: Vec<Inventory> = serde_json::from_value(value).ok()?;
    if legacy {
        for row in &mut rows { row.remote_checked_at = 0; }
    }
    if rows.len() > 256
        || rows.iter().any(|r| {
            !Path::new(&r.repository).is_absolute()
                || r.worktrees.len() > 1024
                || r.pull_requests.len() > 4096
                || r.saved_sessions.len() > 20480
        })
    {
        return None;
    }
    if rows.iter().any(|row| {
        row.worktrees
            .iter()
            .any(|tree| !Path::new(&tree.path).is_absolute() || tree.path.len() > 4096)
            || row.pull_requests.iter().any(|pr| {
                pr.number == 0
                    || pr.title.len() > 4096
                    || row.github.as_ref().is_none_or(|repo| {
                        pr.url != format!("https://github.com/{repo}/pull/{}", pr.number)
                    })
            })
    }) {
        return None;
    }
    Some(rows)
}
fn save(path: &Path, values: &[Inventory]) -> anyhow::Result<()> {
    use std::{io::Write, os::unix::fs::PermissionsExt};
    let bytes = serde_json::to_vec(values)?;
    anyhow::ensure!(
        bytes.len() <= 16 * 1024 * 1024,
        "Repository inventory cache is too large"
    );
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Invalid inventory cache path"))?;
    std::fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.as_file()
        .set_permissions(std::fs::Permissions::from_mode(0o600))?;
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn selected_pull_request_details_update_only_that_cached_request() {
        use crate::domain::pull_request::{PullRequest, Review};
        let mut checker = Checker::new().await;
        checker.observe(&[Repository { name: "demo".into(), path: "/work".into() }]);
        let cached = serde_json::from_value(serde_json::json!({"number":3287,"title":"Old title",
            "url":"https://github.com/example/demo/pull/3287","branch":"feature","headRepository":"example/demo",
            "head":"current","base":"main","draft":false,"state":"open","details":{"review":"changes","checkedAt":10}})).unwrap();
        checker.entries.get_mut("/work").unwrap().value.pull_requests.push(cached);
        let fresh = PullRequest { number:3287,url:"https://github.com/example/demo/pull/3287".into(),
            title:"New title".into(),head:"current".into(),review:Some(Review::Waiting),..Default::default() };
        checker.apply_details(&fresh,20);
        let value = &checker.entries["/work"].value;
        assert_eq!(value.pull_requests[0].details.as_ref().unwrap().review.as_deref(),Some("waiting"));
        assert_eq!(value.pull_requests[0].title,"New title");
        assert_eq!(value.remote_checked_at,0);
        let old = PullRequest { review:Some(Review::Changes),..fresh };
        checker.apply_details(&old,19);
        assert_eq!(checker.entries["/work"].value.pull_requests[0].details.as_ref().unwrap().review.as_deref(),Some("waiting"));
    }

    #[tokio::test]
    async fn operation_update_rejects_an_older_running_inventory_scan() {
        let mut checker = Checker::new().await;
        checker.enabled = true;
        checker.observe(&[Repository {
            name: "Demo".into(),
            path: "/work".into(),
        }]);
        // Only the stale completion is under test; a due remote refresh is a
        // different job and can finish immediately with the native reader.
        checker.entries.get_mut("/work").unwrap().remote_due = super::super::now() + 300;
        let old_generation = checker.entries["/work"].generation;
        let old = checker.entries["/work"].value.clone();
        let mut updated = old.clone();
        updated.branches = vec!["new-branch".into()];
        checker.apply_operation(updated.clone());
        let generation = checker.entries["/work"].generation;
        assert_ne!(old_generation, generation);
        assert!(checker.entries["/work"].local_due > super::super::now());
        checker.job = Some(Box::pin(async move {
            ("/work".into(), old, false, old_generation)
        }));
        assert!(
            tokio::time::timeout(Duration::from_millis(20), checker.next())
                .await
                .is_err()
        );
        assert_eq!(checker.state(), vec![updated]);
    }

    #[tokio::test]
    async fn local_refresh_does_not_postpone_a_failed_remote_retry() {
        let mut checker = Checker::new().await;
        checker.enabled = true;
        checker.observe(&[Repository {
            name: "demo".into(),
            path: "/work".into(),
        }]);
        let deadline = super::super::now() + 60;
        checker.entries.get_mut("/work").unwrap().remote_due = deadline;
        let value = Inventory {
            repository: "/work".into(),
            name: "demo".into(),
            remote_error: Some("Offline".into()),
            ..Default::default()
        };
        checker.job = Some(Box::pin(async move { ("/work".into(), value, false, 1) }));
        checker.next().await;
        assert_eq!(checker.entries["/work"].remote_due, deadline);
        assert!(checker.entries["/work"].local_due > super::super::now());
    }
    #[tokio::test]
    async fn cache_roundtrip_and_removal_are_scoped_to_registered_repositories() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("cache.json");
        let item = Inventory {
            repository: "/work".into(),
            name: "demo".into(),
            remote_checked_at: 42,
            ..Default::default()
        };
        save(&path, std::slice::from_ref(&item)).unwrap();
        assert_eq!(load(&path).unwrap(), vec![item.clone()]);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let mut checker = Checker::new().await;
        checker.observe(&[Repository {
            name: "demo".into(),
            path: "/work".into(),
        }]);
        assert_eq!(checker.state().len(), 1);
        checker.observe(&[]);
        assert!(checker.state().is_empty());
    }
}
