//! Shared settings snapshot. Never projects stored credentials.
use serde_json::{Value, json};
#[cfg(target_os = "macos")]
fn shortcut_label(shortcut: Option<&crate::domain::shortcut::Shortcut>) -> Option<String> {
    shortcut.map(|shortcut| shortcut.label())
}
#[cfg(not(target_os = "macos"))]
fn shortcut_label(shortcut: Option<&crate::domain::shortcut::Shortcut>) -> Option<String> {
    shortcut.map(|shortcut| shortcut.key_name.clone())
}
pub(crate) fn project(state: &crate::actors::monitor::State) -> Value {
    let preferences = &state.preferences;
    let telegram = &state.telegram;
    let agents: Vec<_> = state
        .integrations
        .iter()
        .map(|row| {
            json!({
                "id": row.agent.id(),
                "name": row.agent.name(),
                "status": row.status(),
                "detail": row.detail,
                "directory": row.directory,
                "next": row.agent.next_step(),
                "failed": row.phase == crate::domain::integrations::Phase::Failed,
            })
        })
        .collect();

    json!({
        "repositories": state.repositories.iter().map(|repository| {
            let inventory=state.repository_inventory.iter().find(|i|i.repository==repository.path);
            json!({"name":repository.name,"path":repository.path,
                "worktreesCount":inventory.map(|i|i.worktrees.len()),
                "pullRequestsCount":inventory.filter(|i|i.remote_checked_at>0).map(|i|i.pull_requests.len()),
                "lastScannedAt":inventory.map(|i|i.local_checked_at),
                "inventoryError":inventory.and_then(|i|i.local_error.as_deref().or(i.remote_error.as_deref()).or(i.sessions_error.as_deref()).or(i.cache_error.as_deref()))})
        }).collect::<Vec<_>>(),
        "repositoriesError": state.repositories_error,
        "github": state.github,
        "linear": state.linear.connection,
        "applications": preferences.applications.list(),
        "login": format!("{:?}", preferences.login),
        "animation": preferences.animation,
        "shortcut": preferences.shortcut,
        "shortcutLabel": shortcut_label(preferences.shortcut.as_ref()),
        "error": preferences.error,
        "agents": agents,
        "agentBusy": state.integration_busy,
        "agentNote": state.integration_note,
        "telegram": {
            "connected": telegram.connected,
            "username": telegram.bot_username,
            "settingUp": telegram.setting_up,
            "paired": telegram.paired,
            "text": telegram.text,
            "link": telegram.link,
        },
    })
}
