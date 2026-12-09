//! macOS human channel: monitor snapshots in, typed UI commands out.
//! Owns subscription, delivery and queued settings work, never agent authority.
use crate::actors::monitor::Handle;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::mpsc;

mod commands;
mod projection;
#[cfg(test)]
mod tests;
mod web_events;
use commands::{Input, command};
use projection::delta;
pub(crate) use projection::project;
pub(crate) fn project_window(state: &crate::actors::monitor::State, error: Option<&str>) -> Value {
    if crate::macos::swiftui::using_webkit() {
        crate::web::native_snapshot(state, error)
    } else {
        project(state, error)
    }
}

pub(crate) enum WindowAction {
    Settings,
    Pin,
    Close,
    Resize(f64),
    OpenLink(String),
}

fn web_job(control: crate::web::Control, result: mpsc::Sender<Result<Value, String>>) {
    tokio::task::spawn_blocking(move || {
        let response = crate::app::ipc::request(&crate::app::ipc::Request::Web { action: control })
            .map(|mut v| {
                v.as_object_mut().map(|o| o.remove("qr"));
                v
            })
            .map_err(|e| format!("{e:#}"));
        let _ = result.blocking_send(response);
    });
}
pub(crate) async fn run(
    handle: Handle,
    input: mpsc::Receiver<Vec<u8>>,
    deliver: Arc<dyn Fn(Vec<u8>) + Send + Sync>,
    ui: Option<crate::macos::bridge::Sender>,
    initial: Value,
) {
    run_projected(handle, input, deliver, ui, initial, project_window).await;
}

async fn run_projected(
    handle: Handle,
    mut input: mpsc::Receiver<Vec<u8>>,
    deliver: Arc<dyn Fn(Vec<u8>) + Send + Sync>,
    ui: Option<crate::macos::bridge::Sender>,
    initial: Value,
    mut project: impl FnMut(&crate::actors::monitor::State, Option<&str>) -> Value + Send,
) {
    let mut updates = handle.subscribe_updates();
    let mut replica = (*handle.snapshot()).clone();
    let mut error = None;
    let mut web = Value::Null;
    let mut web_busy = false;
    let mut web_queue = std::collections::VecDeque::new();
    let mut closing = false;
    let (jobs, mut completed) = mpsc::channel::<Result<Value, String>>(8);
    let mut repository_query = String::new();
    let mut repository_suggestions = Value::Null;
    let mut bridge_jobs = tokio::task::JoinSet::new();
    let mut repository_jobs = tokio::task::JoinSet::new();
    let mut previous_revision = initial["revision"].as_u64().unwrap_or(0);
    let mut previous = initial;
    let mut projection_dirty = true;
    previous.as_object_mut().unwrap().remove("revision");
    loop {
        if !web_busy && let Some(control) = web_queue.pop_front() {
            web_busy = true;
            projection_dirty = true;
            web_job(control, jobs.clone());
        }
        if closing && !web_busy && web_queue.is_empty() && bridge_jobs.is_empty() {
            break;
        }
        if projection_dirty {
            projection_dirty = false;
            let state = &replica;
            let mut value = project(&state, error.as_deref());
            value["settings"]["repositorySuggestions"] = repository_suggestions.clone();
            value["web"] = web.clone();
            value["webBusy"] = json!(web_busy);
            // Heartbeats that do not change visible state do not cross the FFI boundary.
            value.as_object_mut().unwrap().remove("revision");
            if value != previous {
                let mut payload = delta(&previous, &value, state.revision);
                payload["baseRevision"] = json!(previous_revision);
                previous_revision = state.revision;
                previous = value;
                if let Ok(bytes) = serde_json::to_vec(&payload) {
                    deliver(bytes);
                }
            }
        }
        tokio::select! {
            Some(result) = bridge_jobs.join_next(), if !bridge_jobs.is_empty() => {
                if let Ok((id,result)) = result {
                    let response = match result { Ok(value)=>json!({"reply":id,"value":value}), Err(error)=>json!({"reply":id,"error":error}) };
                    if let Ok(bytes)=serde_json::to_vec(&response) { deliver(bytes); }
                }
            }
            Some(result) = repository_jobs.join_next(), if !repository_jobs.is_empty() => {
                if let Ok((query, result)) = result {
                    if query == repository_query {
                        projection_dirty = true;
                        repository_suggestions = match result {
                            Ok(paths) => json!({"query":query,"paths":paths}),
                            Err(message) => json!({"query":query,"paths":[],"error":message}),
                        };
                    }
                }
            }
            Some(result) = completed.recv() => {
                projection_dirty = true;
                web_busy = false;
                match result {
                    Ok(value) => {
                        web = value;
                        error = None;
                    }
                    Err(message) => error = Some(message),
                }
            }
            update = updates.recv() => {
                let revision = replica.revision;
                match update {
                    Ok(crate::actors::monitor::StateUpdate::Checkpoint(state)) => replica = (*state).clone(),
                    Ok(crate::actors::monitor::StateUpdate::Diff(diff)) => {
                        if diff.apply(&mut replica).is_err() {
                            if let crate::actors::monitor::StateUpdate::Checkpoint(state) = updates.checkpoint() { replica = (*state).clone(); }
                        }
                    }
                    Err(_) => break,
                }
                projection_dirty |= replica.revision != revision;
            }
            message = input.recv(), if !closing => {
                let Some(bytes) = message else {
                    closing = true;
                    continue;
                };
                if let Ok(envelope)=serde_json::from_slice::<web_events::Envelope>(&bytes) {
                    if envelope.event["type"]=="resync" {
                        let mut full=project(&handle.snapshot(),error.as_deref());
                        full["web"]=web.clone();full["webBusy"]=json!(web_busy);
                        full["settings"]["repositorySuggestions"]=repository_suggestions.clone();
                        previous_revision=full["revision"].as_u64().unwrap_or(0);
                        if let Ok(bytes)=serde_json::to_vec(&full){deliver(bytes);}
                        previous=full;previous.as_object_mut().unwrap().remove("revision");
                        if let Ok(bytes)=serde_json::to_vec(&json!({"reply":envelope.id,"value":true})){deliver(bytes);}
                        continue;
                    }
                    if bridge_jobs.len() >= 32 {
                        if let Ok(bytes)=serde_json::to_vec(&json!({"reply":envelope.id,"error":"Window is busy. Try again."})) { deliver(bytes); }
                    } else {
                        let monitor=handle.clone(); let ui=ui.clone();
                        bridge_jobs.spawn(async move {
                            let result=web_events::execute(&monitor,ui.as_ref(),envelope.event,&envelope.id).await;
                            (envelope.id,result)
                        });
                    }
                    continue;
                }
                let decoded = serde_json::from_slice::<Input>(&bytes)
                    .map_err(|_| "Invalid UI command.".to_string());
                if matches!(decoded, Ok(Input::Closed)) {
                    closing = true;
                    continue;
                }
                if let Ok(Input::RepositorySuggestions { query }) = &decoded {
                    repository_query = query.clone();
                    repository_jobs.abort_all();
                    if query.len() <= 4096 {
                        let query = query.clone();
                        repository_jobs.spawn(async move {
                            let result = crate::app::repositories::suggestions(query.clone()).await.map_err(|e| e.to_string());
                            (query, result)
                        });
                    }
                    continue;
                }
                if let Ok(Input::Web { control }) = &decoded {
                    projection_dirty = true;
                    if !web_busy {
                        web_busy = true;
                        web_job(control.clone(), jobs.clone());
                    } else if !matches!(control, crate::web::Control::Status) {
                        if web_queue.len() < 8 {
                            web_queue.push_back(control.clone());
                        } else {
                            error = Some("Web settings are busy. Try again after the current action finishes.".into());
                        }
                    }
                    continue;
                }
                if matches!(decoded, Ok(Input::Resync)) {
                    let mut full = project(&handle.snapshot(), error.as_deref());
                    full["settings"]["repositorySuggestions"] = repository_suggestions.clone();
                    full["web"] = web.clone();
                    full["webBusy"] = json!(web_busy);
                    if let Ok(bytes) = serde_json::to_vec(&full) { deliver(bytes); }
                    previous_revision = full["revision"].as_u64().unwrap_or(0);
                    previous = full;
                    previous.as_object_mut().unwrap().remove("revision");
                    continue;
                }
                let action = match &decoded {
                    Ok(Input::Settings) => Some(WindowAction::Settings),
                    Ok(Input::OpenUrl { url }) => url::Url::parse(url).ok()
                        .filter(|url| matches!(url.scheme(), "http" | "https" | "mailto" | "tg"))
                        .map(|url| WindowAction::OpenLink(url.to_string())),
                    Ok(Input::Pin) => Some(WindowAction::Pin),
                    Ok(Input::CloseMenu) => Some(WindowAction::Close),
                    Ok(Input::Resize { height })
                        if height.is_finite() && (50.0..=1_000_000.0).contains(height) =>
                    {
                        Some(WindowAction::Resize(*height))
                    }
                    Ok(Input::Project) => Some(WindowAction::OpenLink(
                        "https://github.com/melsomino/engi-airplane".into(),
                    )),
                    Ok(Input::Release) => handle.snapshot().versions.available.as_ref()
                        .map(|release| WindowAction::OpenLink(release.url.clone())),
                    _ => None,
                };
                if let Some(action) = action {
                    projection_dirty = true;
                    error = ui.as_ref().map(|ui| {
                        ui.try_send(crate::macos::bridge::Event::SwiftUI(action))
                            .map_err(|_| "Window queue is unavailable.".to_owned())
                    }).transpose().err();
                    continue;
                }
                projection_dirty = true;
                error = decoded
                    .and_then(|event| command(&handle.snapshot(), event))
                    .and_then(|command| handle.send(command))
                    .err();
            }
        }
    }
    let _ = handle.send(crate::actors::monitor::Command::ObserveChats {
        client: crate::actors::monitor::HistoryClient::Window,
        sessions: Vec::new(),
        selected: None,
    });

}
