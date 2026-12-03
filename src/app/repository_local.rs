//! Read-only local state for all worktrees, including those without a PR.
use crate::domain::repository_inventory::LocalState;
use std::path::Path;
pub(crate) fn inspect(path: &Path) -> LocalState {
    inspect_impl(path, None)
}
pub(crate) fn inspect_cached(path: &Path, cache: &super::local_git::Cache) -> LocalState {
    inspect_impl(path, Some(cache))
}
fn inspect_impl(path: &Path, cache: Option<&super::local_git::Cache>) -> LocalState {
    match if let Some(cache) = cache {
        cache.snapshot(path)
    } else {
        super::local_git::snapshot(path).map(std::sync::Arc::new)
    } {
        Ok(snapshot) => snapshot.local_state(),
        Err(_) => LocalState {
            error: Some("Local changes could not be checked.".into()),
            ..Default::default()
        },
    }
}
