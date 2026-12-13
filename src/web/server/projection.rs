//! A provider-neutral, bounded projection for the shared HTML renderer.
use crate::{
    actors::monitor::{self, HistoryClient, HistoryKey, Submission},
    domain::{
        session::{Activity, Client, Session},
        session_activity::{MessageRole, RequestStatus, SessionActivity},
    },
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use serde_json::{Value, json};
pub fn request_context(session: &Session) -> Option<String> {
    use sha2::{Digest, Sha256};
    let request = session.pending_request()?;
    let bytes = serde_json::to_vec(&(
        session.key(),
        &request.approval.id,
        &request.approval.body,
        request.approval.expires,
        request.approval.can_allow,
        &request.interaction,
    ))
    .expect("serializable request");
    Some(format!("{:x}", Sha256::digest(bytes)))
}
fn generated_image_url(destination: &str, session: &str) -> Option<String> {
    let path = if destination.starts_with("file:") {
        url::Url::parse(destination).ok()?.to_file_path().ok()?
    } else {
        std::path::PathBuf::from(destination)
    };
    let directory = crate::app::core::codex_home().join("generated_images");
    let relative = path.strip_prefix(directory).ok()?;
    let parts: Vec<_> = relative.components().collect();
    if parts.len() != 2
        || parts
            .iter()
            .any(|part| !matches!(part, std::path::Component::Normal(_)))
    {
        return None;
    }
    let thread = parts[0].as_os_str().to_str()?;
    let file = std::path::Path::new(parts[1].as_os_str());
    if !matches!(file.extension()?.to_str()?, "png" | "jpg" | "jpeg" | "webp") {
        return None;
    }
    let item = file.file_stem()?.to_str()?;
    if thread.len() > 64
        || !thread
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || !item.starts_with("exec-")
        || item.len() > 128
        || !item.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return None;
    }
    Some(format!(
        "/api/image/{}/{}",
        URL_SAFE_NO_PAD.encode(session),
        URL_SAFE_NO_PAD.encode(format!("codex-generated:{thread}:{item}"))
    ))
}

pub fn html(text: &str, images: &[crate::domain::media::Image], session: &str) -> String {
    use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd, html::push_html};
    let text = if text.trim() == "[Image]" && !images.is_empty() {
        ""
    } else {
        text
    };
    let mut parser = Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH);
    let events = std::iter::from_fn(move || {
        Some(match parser.next()? {
            Event::Start(Tag::CodeBlock(kind)) => {
                let language = match &kind {
                    pulldown_cmark::CodeBlockKind::Fenced(info) => info.as_ref(),
                    _ => "",
                };
                let mut code = String::new();
                for event in parser.by_ref() {
                    match event {
                        Event::End(TagEnd::CodeBlock) => break,
                        Event::Text(text) => code.push_str(&text),
                        _ => {}
                    }
                }
                Event::Html(code_html(language, &code).into())
            }
            Event::Start(Tag::Link { link_type, dest_url, title, id }) => {
                let destination = generated_image_url(&dest_url, session).or_else(|| {
                    crate::app::source_files::target(&dest_url).map(|_| format!("/api/source/{}/{}", URL_SAFE_NO_PAD.encode(session), URL_SAFE_NO_PAD.encode(dest_url.as_bytes())))
                }).map(Into::into).unwrap_or(dest_url);
                Event::Start(Tag::Link { link_type, dest_url:destination, title, id })
            }
            Event::Html(s) | Event::InlineHtml(s) => Event::Text(s),
            other => other,
        })
    });
    let mut out = String::new();
    push_html(&mut out, events);
    for image in images {
        out.push_str(&format!(
            "<p><img src=\"/api/image/{}/{}\" alt=\"Agent image\"></p>",
            URL_SAFE_NO_PAD.encode(session),
            URL_SAFE_NO_PAD.encode(&image.id)
        ));
    }
    out
}
fn code_html(language: &str, code: &str) -> String {
    fn escape(text: &str, out: &mut String) {
        for c in text.chars() {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                _ => out.push(c),
            }
        }
    }
    fn hex(rgb: [u8; 3]) -> String {
        format!("{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
    }
    let spans = crate::domain::syntax::highlight(language, code);
    let mut out = String::from("<pre");
    if let Some(label) = crate::domain::syntax::label(language) {
        out.push_str(" data-code-language=\"");
        escape(&label, &mut out);
        out.push('"');
    }
    out.push_str("><code>");
    if spans.is_empty() {
        escape(code, &mut out);
    } else {
        for span in spans.iter() {
            out.push_str(&format!(
                "<span data-code-dark=\"{}\" data-code-light=\"{}\">",
                hex(span.colors.dark),
                hex(span.colors.light)
            ));
            escape(&span.text, &mut out);
            out.push_str("</span>");
        }
    }
    out.push_str("</code></pre>\n");
    out
}

fn icon(client: Client) -> String {
    let (color, label) = match client {
        Client::VSCode => ("#238cde", "&lt;/&gt;"),
        Client::Terminal => ("#34343e", "&gt;_"),
        _ => ("#7763ac", "AI"),
    };
    format!("data:image/svg+xml;base64,{}",STANDARD.encode(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"32\" height=\"32\"><rect width=\"32\" height=\"32\" rx=\"8\" fill=\"{color}\"/><text x=\"16\" y=\"21\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"13\" fill=\"white\">{label}</text></svg>")))
}
fn session(s: &Session, state: &monitor::State, client: HistoryClient) -> Value {
    let key = s.key();
    let context = request_context(s);
    let submission = s
        .approval_key()
        .as_ref()
        .and_then(|k| state.submissions.get(k));
    let (phase, error) = match submission {
        Some(Submission::Sending) => ("sending", None),
        Some(Submission::Reconciling) => ("reconciling", None),
        Some(Submission::Failed(e)) => ("failed", Some(e)),
        None => ("ready", None),
    };
    let request=s.pending_request().map(|r|json!({"context":context,"body":r.approval.body,"command":r.interaction.command,"actions":r.interaction.actions,"questions":r.interaction.questions,"enabled":s.authoritative()&&(!r.interaction.actions.is_empty()||!r.interaction.questions.is_empty())&&r.approval.expires>monitor::now(),"phase":phase,"error":error}));
    let activities:Vec<_>=s.activities.iter().map(|a| {
        let mut value=match a {
            SessionActivity::Message(m)=>json!({"type":"message","role":if m.role==MessageRole::Agent {"agent"}else{"user"},"text":m.text.as_str(),"questionReplies":m.question_replies,"html":html(&m.text,&m.images,&key)}),
            SessionActivity::Action(a)=>json!({"type":"action","text":a.text,"current":a.current,"status":format!("{:?}",a.status).to_lowercase()}),
            SessionActivity::Request(r)=>json!({"type":"request","status":if r.status==RequestStatus::Pending {"pending"}else{"resolved"},"request":if r.status==RequestStatus::Pending {request.clone()}else{None}}),
        };value["id"]=a.id().into();value["startedAt"]=a.started_at().to_rfc3339().into();value["updatedAt"]=a.updated_at().to_rfc3339().into();value
    }).collect();
    let history = state.history.get(&HistoryKey {
        session: key.clone(),
        client,
    });
    let history=history.map(|h|json!({"messages":h.messages.iter().map(|m|json!({"id":m.cursor,"startedAt":m.started_at,"role":if m.role==MessageRole::Agent {"agent"}else{"user"},"text":m.text.as_str(),"questionReplies":m.question_replies,"html":html(&m.text,&m.images,&key)})).collect::<Vec<_>>(),"loading":h.loading,"exhausted":h.exhausted,"error":h.error}));
    let status = if s.failure().is_some() { "error" } else { match s.activity {
        Activity::Working => "working",
        Activity::Confirmation => "request",
        Activity::Unknown => "unknown",
        Activity::Idle => "idle",
    }};
    let directory = s.cwd.to_string_lossy();
    let home = crate::app::core::home();
    let short = directory
        .strip_prefix(home.to_string_lossy().as_ref())
        .map(|tail| format!("~{tail}"))
        .unwrap_or_else(|| directory.to_string());
    let interrupt = state.interrupts.get(&key);
    let interrupting = matches!(
        interrupt,
        Some(monitor::MessageStatus::Sending | monitor::MessageStatus::Sent)
    );
    let stop_error = match interrupt {
        Some(monitor::MessageStatus::Failed(error)) => Some(error.as_str()),
        _ => None,
    };
    let can_interrupt = s.agent == "codex"
        && s.authoritative()
        && s.activity == Activity::Working
        && s.approval().is_none();
    json!({"id":key,"canRename":s.agent=="codex","autoAllow":state.auto_allow.get(&key).cloned().unwrap_or_default(),"autoAllowError":state.auto_allow_error,"canAutoAllow":false,"title":s.title,"canInterrupt":can_interrupt,"interrupting":interrupting,"stopError":stop_error,"app":s.client.label(),"appId":s.client.application_id(),"icon":icon(s.client),"status":status,"failure":s.failure(),"completion":state.unseen_finished.get(&s.key()),"activities":activities,"history":history,"directory":short,"fullDirectory":directory,"repositoryPath":state.session_repository(s),"branch":s.git_branch,"pullRequest":state.pull_request(s),"model":s.model_label(),"modelId":s.model,"reasoningEffort":s.reasoning_effort,"canConfigureAgent":s.agent=="codex"&&s.client==Client::Monitor,"authoritative":s.authoritative()&&s.can_send_message(),"expanded":status=="working"||status=="request"})
}
fn pull_request_details(state: &monitor::State, client: HistoryClient) -> Value {
    let selected = state.pull_request_selection.get(&client);
    state.pull_request_details.iter().filter(|(url, _)| Some(*url) == selected).map(|(url, status)| (url.clone(), json!({
        "data":status.data.as_deref(), "checkedAt":status.checked_at,
        "loading":status.loading, "error":status.error,
    }))).collect::<serde_json::Map<String, Value>>().into()
}
pub(crate) fn linear_issue_html(issue: &crate::app::linear::Issue) -> Value {
    let mut value = serde_json::to_value(issue).expect("serializable Linear task");
    value["html"] = json!(html(&issue.description, &[], "linear"));
    for (row, comment) in value["comments"].as_array_mut().expect("comments array").iter_mut().zip(&issue.comments) {
        row["html"] = json!(html(&comment.body, &[], "linear"));
    }
    value
}
pub(crate) fn linear_snapshot(state: &monitor::State, client: HistoryClient) -> Value {
    let source = state.linear_selection.get(&client);
    let identifier = source.and_then(|id| state.linear.selections.get(id));
    let issues: serde_json::Map<String, Value> = identifier.into_iter().filter_map(|id| {
        let entry = state.linear.issues.get(id)?;
        let value = serde_json::to_value(entry.as_ref()).ok()?;
        Some((id.clone(), value))
    }).collect();
    let selections: serde_json::Map<String, Value> = source.into_iter().filter_map(|id| {
        state.linear.selections.get(id).map(|key| (id.clone(), json!(key)))
    }).collect();
    json!({"connection":state.linear.connection, "bindings":state.linear.bindings, "selections":selections, "issues":issues})
}
fn snapshot_for(state: &monitor::State, client: HistoryClient) -> Value {
    let mut ordered: Vec<_> = state
        .sessions
        .iter()
        .filter(|s| state.preferences.applications.enabled(s.client))
        .collect();
    ordered.sort_by(|a, b| crate::platform::session_order(a, b));
    let sessions: Vec<_> = ordered
        .into_iter()
        .map(|s| session(s, state, client))
        .collect();
    let usage=state.usage.as_ref().map(|u|u.windows.iter().map(|w|json!({"label":w.label(),"remaining":w.remaining(monitor::now() as i64),"resetsAt":w.resets_at,"reset":w.resets_at.and_then(|t|chrono::DateTime::from_timestamp(t,0)).map(|t|t.format("%b %d").to_string()).unwrap_or_default()})).collect::<Vec<_>>()).unwrap_or_default();
    let mut settings = crate::actors::human::settings::project(state);
    settings["capabilities"] =
        json!({"login":cfg!(target_os="macos"),"setup":cfg!(target_os="macos")});
    if let Some(applications) = settings["applications"].as_array_mut() {
        for app in applications {
            app["icon"] = state
                .sessions
                .iter()
                .find(|session| session.client.application_id() == app["id"].as_str().unwrap_or(""))
                .map(|session| json!(icon(session.client)))
                .unwrap_or(Value::Null);
            app.as_object_mut().unwrap().remove("icon_path");
        }
    }
    json!({"linear":linear_snapshot(state,client),"pinnedSessions":state.pinned_sessions,"agentNames":state.agent_names,"agentColors":state.agent_colors,"pullRequestDetails":pull_request_details(state,client),"repositoryAction":state.repository_action,"repositoryEntries":repository_entries(state,client),"settings":settings,"version":state.versions.current,"versions":state.versions,"revision":state.revision,"sessions":sessions,"usage":usage,"usageResets":state.usage_resets,"animate":state.preferences.animation,"error":state.discovery_error,"remote":true})
}
fn repository_entries(state: &monitor::State, client: HistoryClient) -> Vec<Value> {
    state.repository_candidates().into_iter().map(|entry| {
        let mut row=serde_json::to_value(&entry).expect("candidate serialization");
        row["directoryLabel"]=entry.directory.as_ref().map(|path| {
            let home=crate::app::core::home();
            let relative=std::path::Path::new(path).strip_prefix(&home).ok();
            json!(relative.map(|tail|if tail.as_os_str().is_empty(){"~".to_owned()}else{format!("~/{}",tail.display())}).unwrap_or_else(||path.clone()))
        }).unwrap_or(Value::Null);
        row["history"]=state.history.get(&HistoryKey{session:entry.id.clone(),client}).filter(|history| !history.messages.is_empty() || history.loading || history.exhausted || history.error.is_some()).map(|history|json!({
            "messages":history.messages.iter().map(|message|json!({"id":message.cursor,"startedAt":message.started_at,"role":if message.role==MessageRole::User {"user"}else{"agent"},"text":message.text.as_str(),"questionReplies":message.question_replies,"html":html(&message.text,&message.images,&entry.id)})).collect::<Vec<_>>(),
            "loading":history.loading,"exhausted":history.exhausted,"error":history.error
        })).unwrap_or(Value::Null);
        row
    }).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_frontend_receives_only_its_selected_pull_request_discussion() {
        use crate::domain::pull_request::{Conversation, ConversationStatus};
        use std::sync::Arc;
        let mut state = monitor::State::default();
        for (url, html) in [("https://github.com/example/demo/pull/1", "First"), ("https://github.com/example/demo/pull/2", "Second")] {
            state.pull_request_details.insert(url.into(), Arc::new(ConversationStatus {
                data: Some(Arc::new(Conversation { html: html.into(), ..Default::default() })),
                checked_at: 100, ..Default::default()
            }));
        }
        state.pull_request_selection.insert(HistoryClient::Window, "https://github.com/example/demo/pull/1".into());
        state.pull_request_selection.insert(HistoryClient::Web(7), "https://github.com/example/demo/pull/2".into());
        let native = pull_request_details(&state, HistoryClient::Window);
        let remote = pull_request_details(&state, HistoryClient::Web(7));
        assert_eq!(native.as_object().unwrap().len(), 1);
        assert_eq!(remote.as_object().unwrap().len(), 1);
        assert_eq!(native["https://github.com/example/demo/pull/1"]["data"]["html"], "First");
        assert_eq!(remote["https://github.com/example/demo/pull/2"]["data"]["html"], "Second");
        assert_eq!(pull_request_details(&state, HistoryClient::Web(8)), json!({}));
    }

    #[test]
    fn image_placeholder_is_hidden_only_with_attached_media() {
        let image = crate::domain::media::Image {
            id: "test-image".into(),
            mime: "image/png",
            data: std::sync::Arc::from([]),
        };
        let rendered = html(" [Image]\n", std::slice::from_ref(&image), "s");
        assert!(!rendered.contains("[Image]"));
        assert!(rendered.contains("<img src=\"/api/image/"));
        assert!(html("[Image]", &[], "s").contains("[Image]"));
        assert!(html("Caption [Image]", &[image], "s").contains("Caption [Image]"));
    }
    #[test]
    fn code_colors_use_shared_tokens_and_escape_source() {
        let source = "fn main() { let s = \"<script>& café\"; }\n";
        let spans = crate::domain::syntax::highlight("rust", source);
        let rendered = html(&format!("```rust\n{source}```"), &[], "s");
        assert_eq!(rendered, code_html("rust", source));
        assert!(!spans.is_empty());
        assert!(rendered.contains("data-code-dark="));
        assert!(rendered.contains("data-code-light="));
        assert!(rendered.starts_with("<pre data-code-language=\"Rust\"><code>"));
        assert!(!rendered.contains("<script>"));
        assert!(rendered.contains("&lt;script&gt;&amp; café"));
        for language in ["", "text", "unknown-language"] {
            let code = code_html(language, "<tree>&\n└── leaf");
            assert!(code.ends_with("><code>&lt;tree&gt;&amp;\n└── leaf</code></pre>\n"));
            assert!(!code.contains("data-code-dark"));
        }
        assert!(
            code_html("\"<unsafe>", "code").contains("data-code-language=\"&quot;&lt;unsafe&gt;\"")
        );
        let hostile = html(
            "<span data-code-dark=\"ffffff\" data-code-light=\"000000\">untrusted</span>",
            &[],
            "s",
        );
        assert!(!hostile.contains("<span"));
    }
    #[test]
    fn web_uses_desktop_group_natural_title_and_stable_identity_order() {
        use crate::domain::session::{Client, ConnectionState};
        let make = |id: &str, title: &str, client| Session {
            agent: "codex",
            id: id.into(),
            title: title.into(),
            cwd: "/demo".into(),
            workspace: None,
            git_branch: None,
            model: None,
            model_display_name: None,
            reasoning_effort: None,
            updated_at: 0,
            client,
            activity: Activity::Idle,
            target: None,
            connection: ConnectionState::Disconnected,
            activities: Default::default(),
        };
        let mut state = monitor::State {
            sessions: vec![
                make("terminal", "A", Client::Terminal),
                make("ten", "Task 10", Client::VSCode),
                make("z", "Task 2", Client::VSCode),
                make("other", "A", Client::Unknown),
                make("a", "Task 2", Client::VSCode),
            ],
            ..Default::default()
        };
        let ids = |state: &monitor::State| {
            snapshot(state, 1)["sessions"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s["id"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ids(&state),
            [
                "codex:a",
                "codex:z",
                "codex:ten",
                "codex:terminal",
                "codex:other"
            ]
        );
        state
            .sessions
            .iter_mut()
            .find(|s| s.id == "ten")
            .unwrap()
            .title = "Task 1".into();
        assert_eq!(ids(&state)[0], "codex:ten");
        state.preferences.applications.observe([Client::Terminal]);
        state
            .preferences
            .applications
            .set_enabled(&Client::Terminal.application_id(), false);
        assert!(!ids(&state).contains(&"codex:terminal".into()));
    }
    #[test]
    fn user_messages_retain_original_text_for_composer_history() {
        use crate::domain::session_activity::SessionMessage;
        let text = "**Original Markdown**\nsecond line";
        let time = chrono::DateTime::<chrono::Utc>::from_timestamp(1, 0).unwrap();
        let mut source = Session {
            agent: "codex", id: "input-history".into(), title: "Chat".into(),
            cwd: "/demo".into(), workspace: None, git_branch: None, model: None,
            model_display_name: None, reasoning_effort: None, updated_at: 0,
            client: Client::Terminal, activity: Activity::Idle, target: None,
            connection: Default::default(), activities: Default::default(),
        };
        source.upsert_activity(SessionActivity::Message(SessionMessage {
            id: "user".into(), started_at: time, updated_at: time,
            role: MessageRole::User, text: text.into(), images: vec![], question_replies: vec![],
        }));
        let key = source.key();
        let mut state = monitor::State { sessions: vec![source], ..Default::default() };
        state.history.insert(HistoryKey { session: key, client: HistoryClient::Web(7) }, std::sync::Arc::new(monitor::History {
            messages: vec![crate::domain::history::Message {
                started_at: Some(time),
                text: text.into(), cursor: "saved".into(), role: MessageRole::User,
                images: vec![], question_replies: vec![],
            }], ..Default::default()
        }));
        let data = snapshot(&state, 7);
        assert_eq!(data["sessions"][0]["activities"][0]["text"], text);
        assert_eq!(data["sessions"][0]["history"]["messages"][0]["text"], text);
        assert_eq!(data["sessions"][0]["history"]["messages"][0]["startedAt"], "1970-01-01T00:00:01Z");
        assert!(data["sessions"][0]["activities"][0]["html"].as_str().unwrap().contains("<strong>Original Markdown</strong>"));
        state.sessions[0].upsert_activity(SessionActivity::Message(SessionMessage {
            id: "agent".into(), started_at: time, updated_at: time,
            role: MessageRole::Agent, text: text.into(), images: vec![], question_replies: vec![],
        }));
        std::sync::Arc::make_mut(state.history.values_mut().next().unwrap()).messages.push(crate::domain::history::Message {
            started_at: Some(time), text:text.into(), cursor:"saved-agent".into(), role:MessageRole::Agent,
            images:vec![], question_replies:vec![],
        });
        let data = snapshot(&state, 7);
        assert!(data["sessions"][0]["activities"].as_array().unwrap().iter()
            .any(|message| message["role"] == "agent" && message["text"] == text));
        assert!(data["sessions"][0]["history"]["messages"].as_array().unwrap().iter()
            .any(|message| message["role"] == "agent" && message["text"] == text));
    }

    #[test]
    fn release_metadata_is_projected_from_monitor_state() {
        let state = monitor::State {
            versions: crate::domain::versions::Versions {
                current: "1.2.3+7".into(),
                available: crate::domain::versions::Release::stable("v1.3.0"),
                checked_at: Some(100),
            },
            ..Default::default()
        };
        let json = snapshot(&state, 1);
        assert_eq!(json["version"], "1.2.3+7");
        assert_eq!(json["versions"]["available"]["version"], "v1.3.0");
        assert_eq!(json["versions"]["checked_at"], 100);
    }
    #[test]
    fn local_source_links_preserve_the_file_and_line_in_the_preview_command() {
        let target = "/repo/tests/test_launch_prepared_pin.py:454";
        let rendered = html(&format!("[Example]({target})"), &[], "codex:thread");
        let expected = format!("/api/source/{}/{}", URL_SAFE_NO_PAD.encode("codex:thread"), URL_SAFE_NO_PAD.encode(target));
        assert!(rendered.contains(&format!("href=\"{expected}\"")));
        assert!(rendered.contains("Example</a>"));
        assert!(html("[Website](https://example.com/file.py)", &[], "codex:thread").contains("href=\"https://example.com/file.py\""));
    }

    #[test]
    fn generated_png_links_use_conversation_images_without_host_file_urls() {
        let path = crate::app::core::codex_home().join("generated_images/thread-one/exec-picture.png");
        let rendered = html(&format!("[Open PNG]({})", path.display()), &[], "codex:thread-one");
        let session = URL_SAFE_NO_PAD.encode("codex:thread-one");
        let image = URL_SAFE_NO_PAD.encode("codex-generated:thread-one:exec-picture");
        assert!(rendered.contains(&format!("href=\"/api/image/{session}/{image}\"")));
        assert!(!rendered.contains(&path.to_string_lossy().to_string()));
        assert!(generated_image_url("/etc/secret.png", "codex:thread-one").is_none());
        let escaping = crate::app::core::codex_home().join("generated_images/thread-one/../exec-picture.png");
        assert!(generated_image_url(escaping.to_str().unwrap(), "codex:thread-one").is_none());
    }

    #[test]
    fn messages_escape_raw_html_and_do_not_include_local_paths_for_images() {
        let rendered = html("<script>alert(1)</script>\n\n**Hello**", &[], "s");
        assert!(!rendered.contains("<script>"));
        assert!(rendered.contains("<strong>Hello</strong>"));
    }
}

pub fn snapshot(state: &monitor::State, device: u64) -> Value {
    snapshot_for(state, HistoryClient::Web(device))
}
#[cfg(target_os="macos")]
pub(crate) fn native_snapshot(state: &monitor::State, error: Option<&str>) -> Value {
    let mut value = snapshot_for(state, HistoryClient::Window);
    value["remote"] = false.into();
    value["native"] = true.into();
    value["frontendReload"] = state.frontend_reload.into();
    value["frontendAssets"] = state.frontend_assets.clone().into();
    for session in value["sessions"].as_array_mut().into_iter().flatten() {
        let id=session["appId"].as_str().unwrap_or_default();
        session["icon"]=format!("/api/application/{}",URL_SAFE_NO_PAD.encode(id)).into();
    }
    for app in value["settings"]["applications"].as_array_mut().into_iter().flatten() {
        let id=app["id"].as_str().unwrap_or_default();
        app["icon"]=format!("/api/application/{}",URL_SAFE_NO_PAD.encode(id)).into();
    }
    if let Some(error) = error { value["error"] = error.into(); }
    value["messageDeliveries"] = json!(state.message_sends.iter().map(|(id,send)| {
        let (phase,error) = match &send.status {
            monitor::MessageStatus::Sending => ("sending",None),
            monitor::MessageStatus::Sent => ("sent",None),
            monitor::MessageStatus::Failed(e) => ("failed",Some(e)),
        };
        (id.clone(),json!({"session":send.session,"phase":phase,"error":error}))
    }).collect::<std::collections::BTreeMap<_,_>>());
    value
}

#[cfg(test)]
mod linear_tests {
    use super::*;
    #[test]
    fn cached_task_details_are_projected_only_for_the_requesting_client() {
        let mut state = monitor::State::default();
        state.linear_selection.insert(HistoryClient::Window, "codex:one".into());
        state.linear_selection.insert(HistoryClient::Web(7), "codex:two".into());
        for (session, identifier) in [("codex:one", "ENG-1"), ("codex:two", "ENG-2")] {
            state.linear.selections.insert(session.into(), identifier.into());
            state.linear.issues.insert(identifier.into(), std::sync::Arc::new(monitor::linear::Entry {
                data:Some(json!({"identifier":identifier})), ..Default::default()
            }));
        }
        let native = linear_snapshot(&state, HistoryClient::Window);
        let web = linear_snapshot(&state, HistoryClient::Web(7));
        assert_eq!(native["issues"]["ENG-1"]["data"]["identifier"], "ENG-1");
        assert!(native["issues"].get("ENG-2").is_none());
        assert!(web["issues"].get("ENG-1").is_none());
        assert!(linear_snapshot(&state, HistoryClient::Web(8))["issues"].as_object().unwrap().is_empty());
    }
}
