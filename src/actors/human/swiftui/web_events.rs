//! WKWebView is another view of the window human actor, never an HTTP client
//! and never an agent owner. All commands retain monitor validation.
use super::{
    WindowAction,
    commands::{Input, command},
};
use crate::actors::monitor::Handle;
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Envelope {
    pub id: String,
    pub event: Value,
}
pub(super) async fn execute(
    handle: &Handle,
    ui: Option<&crate::macos::bridge::Sender>,
    event: Value,
    id: &str,
) -> Result<Value, String> {
    let kind = event["type"].as_str().ok_or("Missing window action")?;
    if id.len() > 128 {
        return Err("Invalid command ID".into());
    }
    if kind == "check_updates" {
        let (reply, result) = tokio::sync::oneshot::channel();
        handle.enqueue(crate::actors::monitor::Command::CheckForUpdates { reply }).await?;
        let versions = result.await.map_err(|_| "Update checker stopped")??;
        return serde_json::to_value(versions).map_err(|error| error.to_string());
    }
    if kind == "observe_chats" {
        let sessions: Vec<String> = serde_json::from_value(event["sessions"].clone())
            .map_err(|_| "Invalid chat observer list")?;
        if sessions.len() > 32 || sessions.iter().any(|session| session.len() > 8192) {
            return Err("Invalid chat observer list".into());
        }
        handle.enqueue(crate::actors::monitor::Command::ObserveChats {
            client: crate::actors::monitor::HistoryClient::Window, sessions,
            selected: event["selected"].as_str().filter(|id| id.len() <= 8192).map(str::to_owned),
        }).await?;
        return Ok(json!({"accepted": true}));
    }
    if kind == "script" {
        let request = serde_json::from_value(event["request"].clone()).map_err(|error| error.to_string())?;
        return handle.script(crate::actors::monitor::HistoryClient::Window, request).await
            .and_then(|reply| serde_json::to_value(reply).map_err(|error| error.to_string()));
    }
    if kind == "agent_activity" {
        let session=event["session"].as_str().ok_or("Missing session")?;
        return handle.agent_activity(session,event["cursor"].as_str().map(str::to_owned),event["older"].as_bool().unwrap_or(false)).await
            .and_then(|reply|serde_json::to_value(reply).map_err(|error|error.to_string()));
    }
    if kind == "agent_activity_detail" {
        let session=event["session"].as_str().ok_or("Missing session")?;
        let item=event["item"].as_str().ok_or("Missing tool item")?.to_owned();
        let section=event["section"].as_str().unwrap_or("output").to_owned();
        return handle.agent_activity_detail(session,item,section,event["offset"].as_u64().unwrap_or(0) as usize).await
            .and_then(|reply|serde_json::to_value(reply).map_err(|error|error.to_string()));
    }
    if kind == "local_diff_contents" {
        let session = event["session"].as_str().ok_or("Missing session")?;
        let file = event["file"].as_str().ok_or("Missing diff file")?.to_owned();
        let revision = event["revision"].as_str().ok_or("Missing diff revision")?.to_owned();
        let source = event.get("source").cloned().map(serde_json::from_value)
            .transpose().map_err(|error| error.to_string())?.unwrap_or_default();
        return handle.comparison_diff_contents(session, file, source, event["base"].as_str().map(str::to_owned), revision).await
            .and_then(|files| serde_json::to_value(files).map_err(|error| error.to_string()));
    }
    if kind == "local_diff" {
        let session = event["session"].as_str().ok_or("Missing session")?;
        let file = match event.get("file") {
            None | Some(Value::Null) => None,
            Some(Value::String(file)) => Some(file.clone()),
            _ => return Err("Invalid diff file".into()),
        };
        let source = event.get("source").cloned().map(serde_json::from_value)
            .transpose().map_err(|error| error.to_string())?.unwrap_or_default();
        return handle.comparison_diff(session, file, source, event["base"].as_str().map(str::to_owned)).await
            .and_then(|listing| serde_json::to_value(listing).map_err(|error| error.to_string()));
    }
    if kind == "linear_issue" {
        let session = event["session"].as_str().ok_or("Missing session")?.to_owned();
        let identifier = event["identifier"].as_str().map(str::to_owned);
        handle.linear_issue(crate::actors::monitor::HistoryClient::Window, session, identifier, event["force"].as_bool().unwrap_or(false)).await?;
        return Ok(json!({"accepted":true}));
    }
    if kind == "scripts" {
        let session = event["session"].as_str().ok_or("Missing session")?;
        return handle.scripts(session).await
            .and_then(|listing| serde_json::to_value(listing).map_err(|error| error.to_string()));
    }
    if kind == "sent_messages" {
        let session = event["session"].as_str().ok_or("Missing session")?.to_owned();
        let before = match event.get("before") {
            None | Some(Value::Null) => None,
            Some(Value::String(cursor)) => Some(cursor.clone()),
            _ => return Err("Invalid history cursor".into()),
        };
        return handle.sent_messages(session, before).await
            .and_then(|page| serde_json::to_value(page).map_err(|error| error.to_string()));
    }
    if kind == "configure_agent" {
        let session = event["session"].as_str().ok_or("Missing session")?;
        let model = event["model"].as_str().ok_or("Missing model")?;
        let effort = event["effort"].as_str().map(str::to_owned);
        handle.configure_agent(session.into(), model.into(), effort).await?;
        return Ok(json!({"accepted":true}));
    }
    if kind == "color_agent" {
        let session = event["session"].as_str().ok_or("Missing session")?;
        let color = event["color"].as_str().ok_or("Missing agent color")?;
        handle.color_agent(session.into(), color.into(), event["only_if_unset"].as_bool().unwrap_or(false)).await?;
        return Ok(json!({"accepted":true}));
    }
    if kind == "name_agent" {
        let session = event["session"].as_str().ok_or("Missing session")?;
        let name = event["name"].as_str().ok_or("Missing agent name")?;
        handle.name_agent(session.into(), name.into()).await?;
        return Ok(json!({"accepted":true}));
    }
    if kind == "pin_session" {
        let session = event["session"].as_str().ok_or("Missing session")?;
        let pinned = event["pinned"].as_bool().ok_or("Missing pinned state")?;
        handle.pin_session(session.into(), pinned).await?;
        return Ok(json!({"accepted":true}));
    }
    if kind == "settings" {
        return crate::web::native_settings(handle, event["setting"].clone())
            .await
            .map_err(|e| format!("{e:#}"));
    }
    let ui_action = match kind {
        "pin" => Some(WindowAction::Pin),
        "close" => Some(WindowAction::Close),
        "size" => event["height"]
            .as_f64()
            .filter(|v| v.is_finite() && (50.0..=1_000_000.0).contains(v))
            .map(WindowAction::Resize),
        "link" => url::Url::parse(event["url"].as_str().unwrap_or(""))
            .ok()
            .filter(|url| matches!(url.scheme(), "https" | "http" | "tg" | "mailto"))
            .map(|url| WindowAction::OpenLink(url.to_string())),
        _ => None,
    };
    if let Some(action) = ui_action {
        ui.ok_or("Window is unavailable")?
            .try_send(crate::macos::bridge::Event::SwiftUI(action))
            .map_err(|_| "Window queue is unavailable")?;
        return Ok(json!(true));
    }
    if matches!(kind, "ready" | "expansion") {
        return Ok(json!(true));
    }
    let mut input = event.clone();
    match kind {
        "submit" => {
            let state = handle.snapshot();
            let session = state
                .sessions
                .iter()
                .find(|s| s.key() == event["session"].as_str().unwrap_or(""))
                .ok_or("Session no longer available")?;
            if crate::web::native_request_context(session).as_deref() != event["context"].as_str() {
                return Err("The request has changed".into());
            }
            let context = session
                .approval_key()
                .ok_or("Request no longer available")?;
            input = if event["autoAllow"] == true {
                json!({"type":"rememberAutoAllow","session":session.key(),"context":crate::actors::monitor::auto_allow::context(session).ok_or("Auto allow is unavailable")?})
            } else if event.get("answers").is_some() {
                json!({"type":"answers","session":session.key(),"context":context,"answers":event["answers"]})
            } else {
                json!({"type":"respond","session":session.key(),"context":context,"action":event["action"]})
            };
        }
        "message" => {
            input = json!({"type":"message","session":event["session"],"id":id,"text":event["text"],"images":event.get("images").cloned().unwrap_or_else(||json!([]))})
        }
        "repository-action" => {
            input = json!({"type":"repositoryAction","request":event["request"]})
        }
        "activate-application" => {
            input = json!({"type":"activateApplication","session":event["session"]})
        }
        "remove_auto_allow" => {
            input =
                json!({"type":"removeAutoAllow","session":event["session"],"rule":event["rule"]})
        }
        "pull_request_details" => input = json!({"type":"pullRequestDetails","session":event["session"],"force":event["force"].as_bool().unwrap_or(false)}),
        "reset-credits" => input = json!({"type":"readUsageResets"}),
        _ => {}
    }
    let input: Input = serde_json::from_value(input).map_err(|_| "Invalid window command")?;
    let command = command(&handle.snapshot(), input)?;
    handle.enqueue(command).await?;
    Ok(json!(true))
}
