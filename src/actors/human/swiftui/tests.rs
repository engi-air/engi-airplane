use super::*;
use crate::actors::monitor::{self, Command, State};
#[test]
fn settings_commands_are_validated_without_executing_platform_services() {
    let state = State::default();
    let command_from =
        |value: Value| command(&state, serde_json::from_value::<Input>(value).unwrap());
    assert!(matches!(
        command_from(json!({"type":"repository","path":"/host/repo","add":true})),
        Ok(Command::Repository { add: true, .. })
    ));
    assert!(command_from(json!({"type":"repository","path":"","add":true})).is_err());
    assert!(matches!(
        command_from(json!({"type":"preference","name":"animation","enabled":false})),
        Ok(Command::Platform(
            crate::macos::bridge::PlatformCommand::Animation(false)
        ))
    ));
    assert!(command_from(json!({"type":"preference","name":"application","application":"unknown","enabled":false})).is_err());
    assert!(command_from(json!({"type":"preference","name":"shortcut","key_code":0,"modifiers":0,"characters":"a"})).is_err());
    assert!(command_from(json!({"type":"telegram","action":"connect","token":" "})).is_err());
    assert!(matches!(
        command_from(json!({"type":"telegram","action":"cancel"})),
        Ok(Command::Telegram(
            crate::actors::human::telegram::Event::CancelSetup
        ))
    ));
}
#[test]
fn progress_delta_never_retransmits_static_markdown_and_preserves_nulls() {
    let before = json!({"sessions":[{"id":"a","message":"x".repeat(400_000),"progress":"one","request":{"context":"old"}}],"usage":[],"resets":{},"error":null,"versions":{},"version":"1"});
    let mut after = before.clone();
    after["sessions"][0]["progress"] = json!("two");
    after["sessions"][0]["request"] = Value::Null;
    let patch = delta(&before, &after, 3);
    let bytes = serde_json::to_vec(&patch).unwrap();
    assert!(bytes.len() < 256);
    assert!(patch["sessions"][0]["fields"].get("message").is_none());
    assert!(patch["sessions"][0]["fields"]["request"].is_null());
    assert!(patch.get("order").is_none());
    after["sessions"] = json!([]);
    assert_eq!(delta(&before, &after, 4)["order"], json!([]));
}
#[test]
fn native_deltas_deliver_loaded_pull_request_details_and_clear_old_selections() {
    let before = json!({"sessions":[],"pullRequestDetails":{}});
    let mut after = before.clone();
    after["pullRequestDetails"] = json!({"https://github.com/example/demo/pull/42":{
        "loading":false,"checkedAt":100,"error":null,"data":{"html":"<p>Description</p>","comments":[]}
    }});
    let patch = delta(&before, &after, 2);
    assert_eq!(patch["pullRequestDetails"], after["pullRequestDetails"]);
    let unchanged = delta(&after, &after, 3);
    assert!(unchanged.get("pullRequestDetails").is_none());
    let cleared = delta(&after, &before, 4);
    assert_eq!(cleared["pullRequestDetails"], json!({}));
}

#[test]
fn malformed_or_stale_ui_actions_do_not_become_monitor_commands() {
    assert!(
        serde_json::from_value::<Input>(
            json!({"type":"respond","session":"x","context":"old","action":"allow","extra":true})
        )
        .is_err()
    );
    assert!(
        command(
            &State::default(),
            Input::Respond {
                session: "gone".into(),
                context: "old".into(),
                action: "allow".into()
            }
        )
        .is_err()
    );
}

#[test]
fn auto_allow_native_consent_is_bound_to_question_and_command_context() {
    let mut session = monitor::hook_session(
        &crate::app::core::Notification {
            title: "Test".into(),
            body: "Allow?".into(),
            target: String::new(),
        },
        &json!({}),
        None,
        "auto-test",
    );
    let context = monitor::auto_allow::context(&session).unwrap();
    let key = session.key();
    let state = State {
        sessions: vec![session.clone()],
        ..Default::default()
    };
    assert!(matches!(
        command(
            &state,
            Input::RememberAutoAllow {
                session: key.clone(),
                context: context.clone()
            }
        ),
        Ok(Command::RememberAutoAllow { .. })
    ));
    session.approval_mut().unwrap().body = "Different question".into();
    let changed = State {
        sessions: vec![session],
        ..Default::default()
    };
    assert!(
        command(
            &changed,
            Input::RememberAutoAllow {
                session: key,
                context
            }
        )
        .is_err()
    );
}

#[tokio::test]
async fn webkit_sent_messages_reply_contains_a_page_instead_of_a_chat_update() {
    let (tx, mut commands) = tokio::sync::mpsc::channel(8);
    let (_, state) = tokio::sync::watch::channel(std::sync::Arc::new(State::default()));
    let handle = monitor::Handle { tx, state, updates: None };
    let task = tokio::spawn(async move {
        web_events::execute(&handle, None, json!({"type":"sent_messages","session":"codex:thread","before":"cursor"}), "input-test").await
    });
    let Command::ReadSentMessages { session, before, reply, .. } = commands.recv().await.unwrap() else {
        panic!("Expected a read-only input-history command");
    };
    assert_eq!(session, "codex:thread");
    assert_eq!(before.as_deref(), Some("cursor"));
    let _ = reply.send(Ok(crate::domain::history::InputPage { items: vec!["**Raw prompt**".into()], cursor: Some("next".into()), exhausted: false }));
    let page = task.await.unwrap().unwrap();
    assert_eq!(page["items"], json!(["**Raw prompt**"]));
    assert_eq!(page["cursor"], "next");
    assert_eq!(page["exhausted"], false);
}
