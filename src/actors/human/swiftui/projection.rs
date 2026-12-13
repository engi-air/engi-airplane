//! Snapshot projection and sparse deltas for the SwiftUI wire protocol.
use crate::{
    actors::monitor::{self, State},
    domain::session::Session,
};
use serde_json::{Value, json};
use std::collections::HashMap;

pub(crate) fn project(state: &State, error: Option<&str>) -> Value {
    let mut sessions: Vec<_> = state
        .sessions
        .iter()
        .filter(|session| state.preferences.applications.enabled(session.client))
        .collect();
    sessions.sort_by(|a, b| crate::platform::session_order(a, b));

    let usage: Vec<_> = state
        .usage
        .iter()
        .flat_map(|usage| &usage.windows)
        .map(|window| {
            let remaining = window.remaining(crate::actors::monitor::now() as i64);
            json!({
                "name": format!("Codex {}", window.label()),
                "remaining": remaining,
                "resetsAt": window.resets_at,
                "minutes": window.minutes,
                "rgb": crate::domain::layout::quota_rgb(f64::from(remaining.unwrap_or(100))),
            })
        })
        .collect();

    json!({
        "repositoryEntries": repository_entries(state),
        "pinnedSessions": state.pinned_sessions,
        "agentNames": state.agent_names,
        "agentColors": state.agent_colors,
        "linear": crate::web::linear_snapshot(state, crate::actors::monitor::HistoryClient::Window),
        "repositoryAction": state.repository_action,
        "revision": state.revision,
        "version": state.versions.current,
        "versions": state.versions,
        "error": error.or(state.discovery_error.as_deref()),
        "usage": usage,
        "resets": state.usage_resets,
        "settings": crate::actors::human::settings::project(state),
        "sessions": sessions.into_iter().map(|session| project_session(state, session)).collect::<Vec<_>>(),
    })
}

fn repository_entries(state: &State) -> Vec<Value> {
    state.repository_candidates().into_iter().map(|entry| {
        let mut row = serde_json::to_value(&entry).expect("candidate serialization");
        row["history"] = state.history.get(&monitor::HistoryKey::window(entry.id.clone())).filter(|history| !history.messages.is_empty() || history.loading || history.exhausted || history.error.is_some()).map(|history| {
            json!({"messages":history.messages.iter().map(|message| json!({
                "id":message.cursor,"role":if message.role==crate::domain::session_activity::MessageRole::User {"user"}else{"agent"},
                "text":message.text,"startedAt":message.started_at,"questionReplies":message.question_replies,
                "images":message.images.iter().map(|image|project_image(&entry.id,image)).collect::<Vec<_>>()
            })).collect::<Vec<_>>(),"loading":history.loading,"exhausted":history.exhausted,"error":history.error})
        }).unwrap_or(Value::Null);
        row
    }).collect()
}

fn project_image(session_key: &str, image: &crate::domain::media::Image) -> Value {
    let dimensions = image.dimensions();
    json!({
        "id": json!({"session": session_key, "image": image.id}).to_string(),
        "width": dimensions.map(|size| size.0),
        "height": dimensions.map(|size| size.1),
    })
}

fn project_session(state: &State, session: &Session) -> Value {
    use crate::domain::session::{Activity, Client};

    let key = session.key();
    let context = session.approval_key();
    let submission = context
        .as_ref()
        .and_then(|context| state.submissions.get(context));
    let busy = matches!(
        submission,
        Some(monitor::Submission::Sending | monitor::Submission::Reconciling)
    );
    let interrupt = state.interrupts.get(&key);
    let stopping = matches!(
        interrupt,
        Some(monitor::MessageStatus::Sending | monitor::MessageStatus::Sent)
    );

    let sends: HashMap<_, _> = state
        .message_sends
        .iter()
        .filter(|(_, send)| send.session == key)
        .map(|(id, send)| {
            let status = match &send.status {
                monitor::MessageStatus::Sending => json!({"phase": "sending", "error": null}),
                monitor::MessageStatus::Sent => json!({"phase": "sent", "error": null}),
                monitor::MessageStatus::Failed(error) => json!({"phase": "failed", "error": error}),
            };
            (id.clone(), status)
        })
        .collect();

    let history = state.history.get(&monitor::HistoryKey::window(key.clone())).map(|history| {
        let messages: Vec<_> = history.messages.iter().map(|message| {
            json!({
                "id": message.cursor,
                "role": match message.role { crate::domain::session_activity::MessageRole::User => "user", _ => "agent" },
                "text": message.text, "startedAt":message.started_at, "questionReplies": message.question_replies,
                "images": message.images.iter().map(|image| project_image(&key, image)).collect::<Vec<_>>(),
            })
        }).collect();
        json!({
            "messages": messages,
            "loading": history.loading,
            "exhausted": history.exhausted,
            "error": history.error,
        })
    });

    let icon = match session.client {
        Client::VSCode => Some("/Applications/Visual Studio Code.app"),
        Client::Terminal => Some("/System/Applications/Utilities/Terminal.app"),
        Client::Desktop { app_path, .. } => Some(app_path),
        _ => None,
    };
    let status = if session.approval().is_some() || session.activity == Activity::Confirmation {
        "waiting"
    } else if session.activity == Activity::Working {
        "working"
    } else {
        "idle"
    };
    let request = session.approval().map(|approval| {
        let error = match submission {
            Some(monitor::Submission::Failed(error)) => Some(error.as_str()),
            _ => None,
        };
        json!({
            "context": context,
            "autoAllowContext": monitor::auto_allow::context(session),
            "body": approval.body,
            "interaction": session.interaction(),
            "busy": busy,
            "error": error,
        })
    });
    let stop_error = match interrupt {
        Some(monitor::MessageStatus::Failed(error)) => Some(error.as_str()),
        _ => None,
    };

    json!({
        "id": key,
        "autoAllow": state.auto_allow.get(&key).cloned().unwrap_or_default(),
        "autoAllowError": state.auto_allow_error,
        "canAutoAllow": false,
        "title": session.title,
        "application": session.client.label(),
        "iconPath": icon,
        "images": session.images().iter().map(|image| project_image(&key, image)).collect::<Vec<_>>(),
        "history": history,
        "recentMessages": session.activities.iter().filter_map(|activity| match activity {
            crate::domain::session_activity::SessionActivity::Message(message) => Some(json!({
                "id": message.id, "text": message.text, "startedAt": message.started_at, "questionReplies": message.question_replies,
                "role": match message.role { crate::domain::session_activity::MessageRole::User => "user", _ => "agent" },
                "images": message.images.iter().map(|image| project_image(&key,image)).collect::<Vec<_>>(),
            })), _ => None,
        }).collect::<Vec<_>>(),
        "canStop": session.agent == "codex" && session.authoritative()
            && session.activity == Activity::Working && session.approval().is_none(),
        "status": status,
        "message": session.last_message(),
        "progress": session.work_caption(),
        "directory": session.working_directory().to_string_lossy(),
        "branch": session.git_branch,
        "pullRequest": state.pull_request(session),
        "model": session.model_label(),
        "modelId": session.model,
        "reasoningEffort": session.reasoning_effort,
        "canConfigureAgent": session.agent == "codex" && session.client == Client::Monitor,
        "live": session.authoritative(),
        "canSend": session.can_send_message(),
        "finished": state.unseen_finished.get(&key),
        "request": request,
        "stopping": stopping,
        "stopError": stop_error,
        "sends": sends,
    })
}

/// Sparse field changes keep static Markdown/image identities out of progress updates.
pub(super) fn delta(previous: &Value, current: &Value, revision: u64) -> Value {
    let old: HashMap<_, _> = previous["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| Some((row["id"].as_str()?, row)))
        .collect();
    let order: Vec<_> = current["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| row["id"].clone())
        .collect();
    let old_order: Vec<_> = previous["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| row["id"].clone())
        .collect();
    let rows: Vec<_> = current["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|row| {
            let id = row["id"].as_str()?;
            let fields: serde_json::Map<String, Value> = row
                .as_object()?
                .iter()
                .filter(|(key, value)| old.get(id).is_none_or(|old| old.get(*key) != Some(*value)))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            (!fields.is_empty()).then(|| json!({"id":id,"fields":fields}))
        })
        .collect();
    let mut result = json!({"delta":true,"revision":revision,"sessions":rows});
    if order != old_order {
        result["order"] = json!(order);
    }
    for key in [
        "frontendReload",
        "frontendAssets",
        "messageDeliveries",
        "usageResets",
        "animate",
        "remote",
        "native",
        "version",
        "versions",
        "error",
        "usage",
        "resets",
        "settings",
        "web",
        "webBusy",
        "pullRequestDetails",
        "repositoryEntries",
        "pinnedSessions",
        "agentNames",
        "agentColors",
        "linear",
        "repositoryAction",
    ] {
        if previous[key] != current[key] {
            result[key] = current[key].clone();
        }
    }
    result
}
