use super::*;
use crate::domain::{
    interaction::Interaction,
    session::{Activity, Approval, Client, ConnectionState},
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
struct Http {
    status: u16,
    headers: String,
    body: Vec<u8>,
}
async fn http(
    address: SocketAddr,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    origin: Option<&str>,
    host: Option<&str>,
    body: Option<Value>,
) -> Http {
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let body = body.map(|v| v.to_string()).unwrap_or_default();
    let mut request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        host.map(str::to_owned)
            .unwrap_or_else(|| address.to_string()),
        body.len()
    );
    if let Some(cookie) = cookie {
        request.push_str(&format!("Cookie: {cookie}\r\n"));
    }
    if let Some(origin) = origin {
        request.push_str(&format!("Origin: {origin}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(&body);
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut bytes = Vec::new();
    tokio::time::timeout(Duration::from_secs(3), stream.read_to_end(&mut bytes))
        .await
        .unwrap()
        .unwrap();
    let split = bytes.windows(4).position(|s| s == b"\r\n\r\n").unwrap();
    let headers = String::from_utf8_lossy(&bytes[..split]).to_string();
    let status = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
    Http {
        status,
        headers,
        body: bytes[split + 4..].to_vec(),
    }
}
fn fixture() -> Session {
    let mut s = Session {
        agent: "codex",
        id: "web-test".into(),
        title: "Phone test".into(),
        cwd: "/demo/project".into(),
        workspace: None,
        git_branch: Some("demo".into()),
        model: None,
        model_display_name: None,
        reasoning_effort: None,
        updated_at: 0,
        client: Client::Terminal,
        activity: Activity::Confirmation,
        target: None,
        connection: ConnectionState::live(true),
        activities: Default::default(),
    };
    s.seed_snapshot(
        "**Ready**".into(),
        vec![],
        None,
        Some(Approval {
            id: "request-one".into(),
            body: "Run checks?".into(),
            expires: monitor::now() + 60,
            can_allow: true,
        }),
        Interaction::allow(),
    );
    s
}
async fn setup() -> (
    Controller,
    SocketAddr,
    String,
    String,
    tokio::sync::mpsc::Receiver<Command>,
    tokio::sync::watch::Sender<Arc<monitor::State>>,
) {
    let (tx, rx) = tokio::sync::mpsc::channel(64);
    let state = monitor::State {
        sessions: vec![fixture()],
        ..Default::default()
    };
    let (published, state) = tokio::sync::watch::channel(Arc::new(state));
    let monitor = monitor::Handle {
        updates: None,
        tx,
        state,
    };
    let controller = Controller::new(monitor);
    let report = controller
        .control(Control::Start {
            listen: "127.0.0.1:0".parse().unwrap(),
        })
        .await
        .unwrap();
    let address = report["listen"].as_str().unwrap().parse().unwrap();
    let token = report["pairingLinks"][0]
        .as_str()
        .unwrap()
        .split("#pair=")
        .nth(1)
        .unwrap()
        .to_owned();
    let origin = format!("http://{address}");
    let paired = http(
        address,
        "POST",
        "/api/pair",
        None,
        Some(&origin),
        None,
        Some(json!({"token":token,"name":"Test browser"})),
    )
    .await;
    assert_eq!(paired.status, 200);
    let cookie = paired
        .headers
        .lines()
        .find_map(|line| {
            line.to_lowercase().starts_with("set-cookie:").then(|| {
                line.split_once(": ")
                    .unwrap()
                    .1
                    .split(';')
                    .next()
                    .unwrap()
                    .to_owned()
            })
        })
        .unwrap();
    (controller, address, cookie, token, rx, published)
}
#[tokio::test]
async fn reset_inventory_read_is_explicit_authenticated_and_snapshot_driven() {
    let (controller, address, cookie, _, mut rx, published) = setup().await;
    let origin = format!("http://{address}");
    assert_eq!(
        http(
            address,
            "GET",
            "/api/snapshot",
            Some(&cookie),
            None,
            None,
            None
        )
        .await
        .status,
        200
    );
    assert!(rx.try_recv().is_err());
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            None,
            Some(&origin),
            None,
            Some(json!({"type":"reset-credits"}))
        )
        .await
        .status,
        401
    );
    assert!(rx.try_recv().is_err());
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some(&origin),
            None,
            Some(json!({"type":"reset-credits"}))
        )
        .await
        .status,
        200
    );
    assert!(matches!(rx.try_recv(), Ok(Command::ReadUsageResets)));
    let mut next = (**published.borrow()).clone();
    next.revision += 1;
    next.usage_resets = crate::domain::usage::Resets {
        generation: 1,
        phase: crate::domain::usage::ResetPhase::Ready,
        available_count: Some(3),
        credits: Some(vec![crate::domain::usage::ResetCredit {
            title: "Full reset".into(),
            expires_at: Some(2000),
        }]),
        error: None,
    };
    published.send_replace(Arc::new(next));
    let response = http(
        address,
        "GET",
        "/api/snapshot",
        Some(&cookie),
        None,
        None,
        None,
    )
    .await;
    let value: Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(value["usageResets"]["availableCount"], 3);
    assert_eq!(value["usageResets"]["credits"][0]["expiresAt"], 2000);
    assert!(rx.try_recv().is_err());
    controller.control(Control::Stop).await.unwrap();
}
#[tokio::test]
async fn saved_browser_cookie_authenticates_after_server_restart_and_logout_stays_revoked() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("devices.json");
    let (controller, address, _, _, _rx, _published) = setup().await;
    let monitor = {
        let server = controller.server.lock().await;
        let context = &server.as_ref().unwrap().context;
        *context.auth.lock().unwrap() = Auth::load(path.clone()).unwrap();
        context.monitor.clone()
    };
    let report = controller.control(Control::Pair).await.unwrap();
    let link = report["pairingLinks"][0].as_str().unwrap();
    let token = link.split("#pair=").nth(1).unwrap();
    let response = http(
        address,
        "POST",
        "/api/pair",
        None,
        Some(&format!("http://{address}")),
        None,
        Some(json!({"token":token,"name":"Restart fixture"})),
    )
    .await;
    assert_eq!(response.status, 200);
    let cookie = response
        .headers
        .lines()
        .find_map(|line| {
            line.to_ascii_lowercase()
                .starts_with("set-cookie: ")
                .then(|| line[12..].split(';').next().unwrap().to_owned())
        })
        .unwrap();
    controller.control(Control::Stop).await.unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (context, task) = start_server(listener, monitor);
    *context.auth.lock().unwrap() = Auth::load(path.clone()).unwrap();
    assert_eq!(
        http(
            address,
            "GET",
            "/api/snapshot",
            Some(&cookie),
            None,
            None,
            None
        )
        .await
        .status,
        200
    );
    assert_eq!(
        http(
            address,
            "POST",
            "/api/logout",
            Some(&cookie),
            Some(&format!("http://{address}")),
            None,
            Some(json!({}))
        )
        .await
        .status,
        200
    );
    *context.auth.lock().unwrap() = Auth::load(path).unwrap();
    assert_eq!(
        http(
            address,
            "GET",
            "/api/snapshot",
            Some(&cookie),
            None,
            None,
            None
        )
        .await
        .status,
        401
    );
    task.abort();
}
#[tokio::test]
async fn http_pairing_is_required_one_use_and_revocable() {
    let (controller, address, cookie, token, _rx, _published) = setup().await;
    let origin = format!("http://{address}");
    assert_eq!(
        http(address, "GET", "/api/snapshot", None, None, None, None)
            .await
            .status,
        401
    );
    let replay = http(
        address,
        "POST",
        "/api/pair",
        None,
        Some(&origin),
        None,
        Some(json!({"token":token,"name":"Other"})),
    )
    .await;
    assert_eq!(replay.status, 401);
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some("http://evil.invalid"),
            None,
            Some(json!({"type":"open","session":"codex:web-test"}))
        )
        .await
        .status,
        403
    );
    assert_eq!(
        http(
            address,
            "GET",
            "/api/snapshot",
            Some(&cookie),
            None,
            Some("evil.invalid"),
            None
        )
        .await
        .status,
        403
    );
    let response = http(
        address,
        "GET",
        "/api/snapshot",
        Some(&cookie),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(response.status, 200);
    let value: Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(value["sessions"][0]["title"], "Phone test");
    assert!(
        !response
            .body
            .windows(token.len())
            .any(|w| w == token.as_bytes())
    );
    let page = http(address, "GET", "/", None, None, None, None).await;
    assert_eq!(page.status, 200);
    assert!(String::from_utf8_lossy(&page.body).contains("remote.js"));
    assert!(!String::from_utf8_lossy(&page.body).contains("postMessage"));
    assert!(page.headers.to_lowercase().contains("no-store"));
    assert_eq!(
        http(address, "GET", "/../../Cargo.toml", None, None, None, None)
            .await
            .status,
        404
    );
    let status = controller.control(Control::Status).await.unwrap();
    assert!(status["pairingLinks"].as_array().unwrap().is_empty());
    let id = status["devices"][0]["id"].as_u64().unwrap();
    controller.control(Control::Revoke { id }).await.unwrap();
    assert_eq!(
        http(
            address,
            "GET",
            "/api/snapshot",
            Some(&cookie),
            None,
            None,
            None
        )
        .await
        .status,
        401
    );
    controller.control(Control::Stop).await.unwrap();
}
#[tokio::test]
async fn questions_without_allow_action_are_enabled_and_submit_only_valid_answers() {
    use crate::domain::interaction::{Choice, Question};
    let (controller, address, cookie, _token, mut rx, published) = setup().await;
    let mut next = (**published.borrow()).clone();
    let session = &mut next.sessions[0];
    session.approval_mut().unwrap().can_allow = false;
    session.set_interaction(Interaction {
        questions: vec![Question {
            id: "question-one".into(),
            title: "Choose checks".into(),
            choices: vec![Choice {
                label: "Changed".into(),
                description: String::new(),
            }],
            freeform: false,
            secret: false,
        }],
        ..Default::default()
    });
    let key = session.key();
    let ticket = projection::request_context(session).unwrap();
    let projected = projection::snapshot(&next, 1);
    let enabled = projected["sessions"][0]["activities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["type"] == "request")
        .unwrap()["request"]["enabled"]
        .clone();
    published.send_replace(Arc::new(next));
    let origin = format!("http://{address}");
    for (answer, expected) in [("Invented", 409), ("Changed", 200)] {
        let response = http(address,"POST","/api/command",Some(&cookie),Some(&origin),None,
            Some(json!({"type":"submit","session":key,"context":ticket,"answers":{"question-one":[answer]}}))).await;
        assert_eq!(response.status, expected);
        if expected == 409 {
            assert!(rx.try_recv().is_err());
        }
    }
    assert!(
        matches!(rx.recv().await,Some(Command::Submit { response:Answer::Answers(a),.. }) if a["question-one"] == ["Changed"])
    );
    assert_eq!(enabled, true);
    for unavailable in ["disconnected", "expired", "no controls"] {
        let mut state = (**published.borrow()).clone();
        let session = &mut state.sessions[0];
        match unavailable {
            "disconnected" => session.set_authoritative(false),
            "expired" => session.approval_mut().unwrap().expires = 0,
            _ => session.set_interaction(Interaction::default()),
        }
        let ticket = projection::request_context(session).unwrap();
        let snapshot = projection::snapshot(&state, 1);
        let request = snapshot["sessions"][0]["activities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["type"] == "request")
            .unwrap();
        assert_eq!(request["request"]["enabled"], false, "{unavailable}");
        published.send_replace(Arc::new(state));
        let response = http(address,"POST","/api/command",Some(&cookie),Some(&origin),None,
            Some(json!({"type":"submit","session":key,"context":ticket,"answers":{"question-one":["Changed"]}}))).await;
        assert_eq!(response.status, 409, "{unavailable}");
        assert!(rx.try_recv().is_err());
    }
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn stale_and_invalid_approvals_never_reach_monitor() {
    let (controller, address, cookie, _token, mut rx, _published) = setup().await;
    let origin = format!("http://{address}");
    let key = fixture().key();
    let context = projection::request_context(&controller.monitor.snapshot().sessions[0]).unwrap();
    for (context, action) in [("old", "allow"), (context.as_str(), "invented")] {
        let response = http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some(&origin),
            None,
            Some(json!({"type":"submit","session":key,"context":context,"action":action})),
        )
        .await;
        assert_eq!(response.status, 409);
        assert!(rx.try_recv().is_err());
    }
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some(&origin),
            None,
            Some(json!({"type":"submit","session":key,"context":context,"action":"allow"}))
        )
        .await
        .status,
        200
    );
    assert!(
        matches!(rx.recv().await,Some(Command::Submit{response:Answer::Action(id),..}) if id=="allow")
    );
    let mut changed = fixture();
    changed.approval_mut().unwrap().body = "Different command".into();
    let next = monitor::State {
        sessions: vec![changed],
        ..Default::default()
    };
    _published.send_replace(Arc::new(next));
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some(&origin),
            None,
            Some(json!({"type":"submit","session":key,"context":context,"action":"allow"}))
        )
        .await
        .status,
        409
    );
    assert!(rx.try_recv().is_err());
    controller.control(Control::Stop).await.unwrap();
}
#[tokio::test]
async fn websocket_delivers_initial_state_and_later_revisions() {
    let (controller, address, cookie, _token, _rx, published) = setup().await;
    let (ready, wait) = tokio::sync::oneshot::channel();
    let task = tokio::task::spawn_blocking(move || {
        use tungstenite::client::IntoClientRequest;
        let mut request = format!("ws://{address}/api/events")
            .into_client_request()
            .unwrap();
        request
            .headers_mut()
            .insert("Origin", format!("http://{address}").parse().unwrap());
        request
            .headers_mut()
            .insert("Cookie", cookie.parse().unwrap());
        let (mut ws, _) = tungstenite::connect(request).unwrap();
        if let tungstenite::stream::MaybeTlsStream::Plain(stream) = ws.get_mut() {
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
        }
        let first: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(first["type"], "snapshot");
        assert_eq!(
            first["state"]["sessions"]["codex:web-test"]["title"],
            "Phone test"
        );
        ready.send(()).unwrap();
        loop {
            let message = ws.read().unwrap();
            if message.is_text() {
                let value: Value = serde_json::from_str(message.to_text().unwrap()).unwrap();
                if value["type"] == "patch" {
                    assert_eq!(value["baseRevision"], 1);
                    assert_eq!(value["revision"], 2);
                    assert_eq!(
                        value["changes"],
                        json!([{"op":"set","path":["sessions","codex:web-test","title"],"value":"Updated"}])
                    );
                    break;
                }
            }
        }
        let _ = ws.close(None);
    });
    wait.await.unwrap();
    let mut next = (**published.borrow()).clone();
    next.revision = 42;
    next.sessions[0].title = "Updated".into();
    published.send_replace(Arc::new(next));
    task.await.unwrap();
    controller.control(Control::Stop).await.unwrap();
}

#[cfg(target_os = "macos")]
#[tokio::test]
#[ignore = "Runs the hidden AppKit/WebKit browser check; invoke explicitly on macOS"]
async fn real_browser_pairs_and_submits_over_http() {
    let (controller, _address, _cookie, _token, mut rx, published) = setup().await;
    let mut initial = (**published.borrow()).clone();
    initial.revision += 1;
    initial.sessions[0]
        .interaction_mut()
        .actions
        .push(crate::domain::interaction::Action {
            id: "similar".into(),
            label: "Allow similar".into(),
            detail: "cargo test".into(),
        });
    published.send_replace(Arc::new(initial));
    let report = controller.control(Control::Pair).await.unwrap();
    let link = report["pairingLinks"][0].as_str().unwrap().to_owned();
    let mut browser = tokio::task::spawn_blocking(move || {
        let output = std::process::Command::new("/usr/bin/swift")
            .arg(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/scripts/check-web-frontend.swift"
            ))
            .env("ENGI_AIRPLANE_WEB_TEST_URL", link)
            .env("ENGI_AIRPLANE_WEB_TEST_DIAGNOSTICS", "1")
            .output()
            .unwrap();
        if !output.status.success() {
            eprintln!(
                "WebKit check failed: {}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        output
    });
    let command = tokio::time::timeout(Duration::from_secs(15), rx.recv())
        .await
        .unwrap();
    assert!(matches!(command,Some(Command::ActivateApplication(id)) if id=="codex:web-test"));
    let command = tokio::time::timeout(Duration::from_secs(15), rx.recv())
        .await
        .unwrap();
    assert!(matches!(command,Some(Command::Open(id)) if id=="codex:web-test"));
    let mut next = (**published.borrow()).clone();
    next.revision += 1;
    next.sessions[0].title = "Updated over diff".into();
    published.send_replace(Arc::new(next));
    for reset_generation in 1..=2 {
        let command = tokio::time::timeout(Duration::from_secs(10), rx.recv())
            .await
            .unwrap();
        assert!(matches!(command, Some(Command::ReadUsageResets)));
        if reset_generation == 2 {
            let mut stale = (**published.borrow()).clone();
            stale.revision += 1;
            published.send_replace(Arc::new(stale));
            tokio::time::sleep(Duration::from_millis(450)).await;
        }
        let mut next = (**published.borrow()).clone();
        next.revision += 1;
        next.usage_resets = crate::domain::usage::Resets {
            generation: reset_generation,
            phase: crate::domain::usage::ResetPhase::Loading,
            ..Default::default()
        };
        published.send_replace(Arc::new(next));
        tokio::time::sleep(Duration::from_millis(350)).await;
        let mut next = (**published.borrow()).clone();
        next.revision += 1;
        next.usage_resets = crate::domain::usage::Resets {
            generation: reset_generation,
            phase: crate::domain::usage::ResetPhase::Ready,
            available_count: Some(3),
            credits: Some(vec![crate::domain::usage::ResetCredit {
                title: "Full reset".into(),
                expires_at: Some(2_000_000_000),
            }]),
            error: None,
        };
        published.send_replace(Arc::new(next));
    }
    let command = tokio::time::timeout(Duration::from_secs(10), rx.recv())
        .await
        .unwrap();
    let Some(Command::ConversationHistory {
        key,
        anchor,
        count,
        generation,
    }) = command
    else {
        panic!("expected WebSocket history request");
    };
    assert!(anchor.is_some());
    assert_eq!(count, 5);
    assert!(matches!(key.client, HistoryClient::Web(_)));
    let mut next = (**published.borrow()).clone();
    next.revision += 1;
    next.history.insert(
        key,
        Arc::new(monitor::History {
            messages: vec![crate::domain::history::Message {
                started_at: None,
                question_replies: vec![],
                role: crate::domain::session_activity::MessageRole::Agent,
                cursor: "earlier".into(),
                text: "Earlier over WebSocket".into(),
                images: vec![],
            }],
            cursor: Some("earlier".into()),
            generation,
            ..Default::default()
        }),
    );
    published.send_replace(Arc::new(next));
    let command = tokio::time::timeout(Duration::from_secs(10), rx.recv())
        .await
        .unwrap();
    assert!(matches!(command,Some(Command::Submit{response:Answer::Action(id),..})if id=="allow"));
    let mut next = (**published.borrow()).clone();
    next.revision += 1;
    next.sessions[0].activity = Activity::Idle;
    next.sessions[0].set_approval(None);
    next.sessions[0].set_interaction(Interaction::default());
    published.send_replace(Arc::new(next));
    for sent in [false, true] {
        let command = tokio::select! {
            result = tokio::time::timeout(Duration::from_secs(10), rx.recv()) => result.unwrap(),
            output = &mut browser => {
                let output = output.unwrap();
                panic!("Browser exited before sending its message: {} {}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
            }
        };
        let Some(Command::SendMessage {
            id, session, text, ..
        }) = command
        else {
            panic!("expected real browser message delivery");
        };
        assert_eq!(session, "codex:web-test");
        assert_eq!(text, "Please continue.\nInclude all checks.");
        let mut next = (**published.borrow()).clone();
        next.revision += 1;
        next.message_sends.insert(
            id,
            monitor::MessageSend {
                session,
                status: if sent {
                    monitor::MessageStatus::Sent
                } else {
                    monitor::MessageStatus::Failed("Test delivery failure".into())
                },
            },
        );
        published.send_replace(Arc::new(next));
    }
    let output = browser.await.unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        matches!(rx.try_recv(), Ok(Command::ResetHistory { key }) if key.session == "codex:web-test" && matches!(key.client, HistoryClient::Web(_)))
    );
    assert!(
        rx.try_recv().is_err(),
        "message sends must not be duplicated"
    );
    controller.control(Control::Stop).await.unwrap();
}

async fn raw_websocket(
    address: SocketAddr,
    cookie: &str,
    compress: bool,
) -> (tokio::net::TcpStream, String) {
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let extension = if compress {
        "Sec-WebSocket-Extensions: permessage-deflate; client_max_window_bits\r\n"
    } else {
        ""
    };
    stream.write_all(format!("GET /api/events HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\nCookie: {cookie}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n{extension}\r\n").as_bytes()).await.unwrap();
    let mut header = Vec::new();
    while !header.ends_with(b"\r\n\r\n") {
        header.push(stream.read_u8().await.unwrap());
        assert!(header.len() < 16384);
    }
    let header = String::from_utf8(header).unwrap();
    assert!(header.starts_with("HTTP/1.1 101"), "{header}");
    (stream, header)
}

async fn read_raw_frame(stream: &mut tokio::net::TcpStream) -> (u8, bool, Vec<u8>) {
    let first = stream.read_u8().await.unwrap();
    let second = stream.read_u8().await.unwrap();
    assert_eq!(second & 128, 0);
    let length = match second & 127 {
        126 => stream.read_u16().await.unwrap() as usize,
        127 => stream.read_u64().await.unwrap() as usize,
        n => n as usize,
    };
    assert!(length < 2 * 1024 * 1024);
    let mut payload = vec![0; length];
    stream.read_exact(&mut payload).await.unwrap();
    (first & 15, first & 64 != 0, payload)
}

fn inflate(payload: &[u8]) -> Vec<u8> {
    let mut input = payload.to_vec();
    input.extend([0, 0, 255, 255]);
    let mut output = vec![0; 2 * 1024 * 1024];
    let mut decoder = flate2::Decompress::new(false);
    decoder
        .decompress(&input, &mut output, flate2::FlushDecompress::Sync)
        .unwrap();
    assert_eq!(decoder.total_in(), input.len() as u64);
    output.truncate(decoder.total_out() as usize);
    output
}

async fn send_raw_text(stream: &mut tokio::net::TcpStream, text: &str, compress: bool) {
    let payload = if compress {
        let mut encoder = flate2::Compress::new(flate2::Compression::fast(), false);
        let mut bytes = vec![0; text.len() + 1024];
        encoder
            .compress(text.as_bytes(), &mut bytes, flate2::FlushCompress::Sync)
            .unwrap();
        bytes.truncate(encoder.total_out() as usize);
        assert!(bytes.ends_with(&[0, 0, 255, 255]));
        bytes.truncate(bytes.len() - 4);
        bytes
    } else {
        text.as_bytes().to_vec()
    };
    let mut frame = vec![if compress { 0xc1 } else { 0x81 }];
    if payload.len() < 126 {
        frame.push(0x80 | payload.len() as u8);
    } else {
        frame.push(0xfe);
        frame.extend((payload.len() as u16).to_be_bytes());
    }
    let mask = [3, 1, 4, 1];
    frame.extend(mask);
    frame.extend(payload.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    stream.write_all(&frame).await.unwrap();
}

#[tokio::test]
async fn compressed_stream_skips_repeats_sends_small_diffs_resyncs_and_revokes() {
    let (controller, address, cookie, _token, _rx, published) = setup().await;
    let (mut socket, header) = raw_websocket(address, &cookie, true).await;
    assert!(header.contains("permessage-deflate"));
    assert!(header.contains("server_no_context_takeover"));
    let (op, compressed, payload) = read_raw_frame(&mut socket).await;
    assert_eq!(op, 1);
    assert!(compressed);
    let decoded = inflate(&payload);
    assert!(payload.len() < decoded.len());
    let first: Value = serde_json::from_slice(&decoded).unwrap();
    assert_eq!(first["type"], "snapshot");
    let mut next = (**published.borrow()).clone();
    next.revision += 1;
    published.send_replace(Arc::new(next.clone()));
    assert!(
        tokio::time::timeout(Duration::from_millis(350), read_raw_frame(&mut socket))
            .await
            .is_err(),
        "revision-only updates must not send data"
    );
    next.sessions[0].title = "Updated".into();
    published.send_replace(Arc::new(next));
    let (op, compressed, payload) =
        tokio::time::timeout(Duration::from_secs(2), read_raw_frame(&mut socket))
            .await
            .unwrap();
    assert_eq!(op, 1);
    let patch: Value = serde_json::from_slice(&if compressed {
        inflate(&payload)
    } else {
        payload
    })
    .unwrap();
    assert_eq!(patch["type"], "patch");
    assert_eq!(patch["baseRevision"], 1);
    assert_eq!(patch["revision"], 2);
    assert_eq!(
        patch["changes"],
        json!([{"op":"set","path":["sessions","codex:web-test","title"],"value":"Updated"}])
    );
    send_raw_text(&mut socket, r#"{"type":"resync","protocol":1}"#, false).await;
    let (_, compressed, payload) = read_raw_frame(&mut socket).await;
    let reset: Value = serde_json::from_slice(&if compressed {
        inflate(&payload)
    } else {
        payload
    })
    .unwrap();
    assert_eq!(reset["type"], "snapshot");
    assert_eq!(reset["revision"], 3);
    assert_eq!(
        reset["state"]["sessions"]["codex:web-test"]["title"],
        "Updated"
    );
    let id = controller.control(Control::Status).await.unwrap()["devices"][0]["id"]
        .as_u64()
        .unwrap();
    controller.control(Control::Revoke { id }).await.unwrap();
    let (op, _, _) = tokio::time::timeout(Duration::from_secs(2), read_raw_frame(&mut socket))
        .await
        .unwrap();
    assert_eq!(op, 8);
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn compression_is_negotiated_and_oversized_inflated_input_is_rejected() {
    let (controller, address, cookie, _token, mut rx, _published) = setup().await;
    let (mut plain, header) = raw_websocket(address, &cookie, false).await;
    assert!(!header.to_lowercase().contains("sec-websocket-extensions"));
    let (_, compressed, payload) = read_raw_frame(&mut plain).await;
    assert!(!compressed);
    assert_eq!(
        serde_json::from_slice::<Value>(&payload).unwrap()["type"],
        "snapshot"
    );
    let (mut compressed, _) = raw_websocket(address, &cookie, true).await;
    read_raw_frame(&mut compressed).await;
    // Highly compressible input must still respect the decompressed 64 KiB cap.
    send_raw_text(&mut compressed, &"x".repeat(70 * 1024), true).await;
    let closed = tokio::time::timeout(Duration::from_secs(2), compressed.read_u8())
        .await
        .unwrap();
    assert!(closed.is_err() || closed.is_ok_and(|first| first & 15 == 8));
    assert!(rx.try_recv().is_err());
    controller.control(Control::Stop).await.unwrap();
}

fn response_header<'a>(response: &'a Http, name: &str) -> Option<&'a str> {
    response
        .headers
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim())
}
async fn conditional_asset(address: SocketAddr, path: &str, etag: &str, encoding: &str) -> Http {
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nIf-None-Match: {etag}\r\nAccept-Encoding: {encoding}\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut bytes = Vec::new();
    tokio::time::timeout(Duration::from_secs(3), stream.read_to_end(&mut bytes))
        .await
        .unwrap()
        .unwrap();
    let split = bytes
        .windows(4)
        .position(|bytes| bytes == b"\r\n\r\n")
        .unwrap();
    let headers = String::from_utf8_lossy(&bytes[..split]).to_string();
    Http {
        status: headers.split_whitespace().nth(1).unwrap().parse().unwrap(),
        headers,
        body: bytes[split + 4..].to_vec(),
    }
}
#[tokio::test]
async fn static_assets_revalidate_without_retransmitting_unchanged_content() {
    let (controller, address, cookie, _token, _rx, _published) = setup().await;
    for path in [
        "/monitor.js",
        "/monitor.css",
        "/remote.js",
        "/remote.css",
        "/settings.js",
        "/stream.js",
        "/components/chat.js",
        "/components/diff-dialog.js",
        "/vendor/pierre-diffs.js",
        "/vendor/pierre-diffs.LICENSE",
        "/vendor/xterm.js",
        "/vendor/xterm.css",
    ] {
        let first = http(address, "GET", path, None, None, None, None).await;
        assert_eq!(first.status, 200, "{path}");
        assert!(!first.body.is_empty());
        let etag = response_header(&first, "etag").unwrap();
        assert!(etag.starts_with("W/\""));
        assert_eq!(
            response_header(&first, "cache-control"),
            Some("private, no-cache")
        );
        assert!(
            response_header(&first, "vary")
                .unwrap()
                .contains("Accept-Encoding")
        );
        for condition in [
            etag.to_owned(),
            etag.strip_prefix("W/").unwrap().to_owned(),
            format!("\"different\", {etag}"),
            "*".to_owned(),
        ] {
            let cached = conditional_asset(address, path, &condition, "gzip").await;
            assert_eq!(cached.status, 304, "{path}: {condition}");
            assert!(cached.body.is_empty(), "304 retransmitted content: {path}");
            assert_eq!(response_header(&cached, "etag"), Some(etag));
            assert_eq!(
                response_header(&cached, "cache-control"),
                Some("private, no-cache")
            );
        }
        let different = conditional_asset(address, path, "\"different\"", "identity").await;
        assert_eq!(different.status, 200);
        assert_eq!(different.body, first.body);
        let quoted_wildcard = conditional_asset(address, path, "\",*,\"", "identity").await;
        assert_eq!(quoted_wildcard.status, 200);
    }
    for path in ["/", "/api/snapshot"] {
        let response = http(address, "GET", path, Some(&cookie), None, None, None).await;
        assert_eq!(response.status, 200);
        assert_eq!(
            response_header(&response, "cache-control"),
            Some("no-store")
        );
        assert_eq!(response_header(&response, "etag"), None);
    }
    controller.control(Control::Stop).await.unwrap();
}
#[tokio::test]
async fn asset_etags_change_only_when_that_files_content_changes() {
    let (controller, address, _cookie, _token, _rx, _published) = setup().await;
    let css = http(address, "GET", "/monitor.css", None, None, None, None).await;
    let js = http(
        address,
        "GET",
        "/components/chat.js",
        None,
        None,
        None,
        None,
    )
    .await;
    let css_tag = response_header(&css, "etag").unwrap();
    let js_tag = response_header(&js, "etag").unwrap();
    let root = tempfile::tempdir().unwrap();
    assets::write_fixture(root.path());
    controller
        .control(Control::Dev {
            directory: Some(root.path().into()),
            off: false,
        })
        .await
        .unwrap();
    assert_eq!(
        conditional_asset(address, "/monitor.css", css_tag, "identity")
            .await
            .status,
        304
    );
    std::fs::write(root.path().join("monitor.css"), "/* updated CSS */").unwrap();
    controller
        .control(Control::Dev {
            directory: Some(root.path().into()),
            off: false,
        })
        .await
        .unwrap();
    let changed = conditional_asset(address, "/monitor.css?v=old", css_tag, "identity").await;
    assert_eq!(changed.status, 200);
    assert_eq!(changed.body, b"/* updated CSS */");
    let changed_tag = response_header(&changed, "etag").unwrap();
    assert_ne!(changed_tag, css_tag);
    assert_eq!(
        conditional_asset(address, "/monitor.css", changed_tag, "gzip")
            .await
            .status,
        304
    );
    assert_eq!(
        conditional_asset(address, "/components/chat.js", js_tag, "identity")
            .await
            .status,
        304
    );
    std::fs::write(root.path().join("monitor.css"), "/* updated CSS */").unwrap();
    controller
        .control(Control::Dev {
            directory: Some(root.path().into()),
            off: false,
        })
        .await
        .unwrap();
    assert_eq!(
        conditional_asset(address, "/monitor.css", changed_tag, "identity")
            .await
            .status,
        304
    );
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn static_http_assets_negotiate_gzip() {
    use std::io::Read;
    let (controller, address, _cookie, _token, _rx, _published) = setup().await;
    let mut socket = tokio::net::TcpStream::connect(address).await.unwrap();
    socket.write_all(format!("GET /monitor.js HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nAccept-Encoding: gzip\r\n\r\n").as_bytes()).await.unwrap();
    let mut bytes = Vec::new();
    socket.read_to_end(&mut bytes).await.unwrap();
    let split = bytes.windows(4).position(|b| b == b"\r\n\r\n").unwrap();
    let header = String::from_utf8_lossy(&bytes[..split]).to_lowercase();
    assert!(header.contains("content-encoding: gzip"));
    let mut body = &bytes[split + 4..];
    let mut data = Vec::new();
    if header.contains("transfer-encoding: chunked") {
        loop {
            let n = body.windows(2).position(|b| b == b"\r\n").unwrap();
            let length =
                usize::from_str_radix(std::str::from_utf8(&body[..n]).unwrap(), 16).unwrap();
            body = &body[n + 2..];
            if length == 0 {
                break;
            }
            data.extend_from_slice(&body[..length]);
            body = &body[length + 2..];
        }
    } else {
        data.extend_from_slice(body);
    }
    let mut decoded = String::new();
    flate2::read::GzDecoder::new(&data[..])
        .read_to_string(&mut decoded)
        .unwrap();
    assert_eq!(decoded, include_str!("../monitor.js"));
    assert!(data.len() < decoded.len() / 2);
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn tunnel_ingress_requires_exact_https_origin_and_separates_device_authority() {
    for (hostname, provider) in [
        ("fixture.trycloudflare.com", "cloudflare"),
        ("fixture.ngrok-free.app", "ngrok"),
        ("fixture.a.2na.am", "tuna"),
        ("fixture.a.tuna.free", "tuna"),
        ("fixture.ru.tuna.am", "tuna"),
    ] {
        verify_tunnel_ingress(hostname, provider).await;
    }
}

async fn verify_tunnel_ingress(hostname: &str, provider: &'static str) {
    let (controller, local, local_cookie, _token, _rx, _published) = setup().await;
    let context = controller
        .server
        .lock()
        .await
        .as_ref()
        .unwrap()
        .context
        .clone();
    let origin = format!("https://{hostname}");
    *context.tunnel_status(provider).lock().unwrap() = tunnel::Status {
        provider,
        generation: 9,
        phase: "connected",
        origin: Some(origin.clone()),
        error: None,
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = ingress_router(
        context.clone(),
        if provider == "ngrok" {
            Ingress::Ngrok
        } else if provider == "tuna" {
            Ingress::Tuna
        } else {
            Ingress::Tunnel
        },
    );
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    assert_eq!(
        http(local, "GET", "/", None, None, Some(hostname), None)
            .await
            .status,
        403
    );
    assert_eq!(
        http(address, "GET", "/", None, None, None, None)
            .await
            .status,
        403
    );
    assert_eq!(
        http(
            address,
            "GET",
            "/api/snapshot",
            Some(&local_cookie),
            Some(&origin),
            Some(hostname),
            None
        )
        .await
        .status,
        401
    );
    let report = controller.control(Control::Pair).await.unwrap();
    assert_eq!(report["urls"][0], format!("{origin}/"));
    let token = report["pairingLinks"][0]
        .as_str()
        .unwrap()
        .split("#pair=")
        .nth(1)
        .unwrap();
    assert_eq!(
        http(
            address,
            "POST",
            "/api/pair",
            None,
            Some(&format!("http://{hostname}")),
            Some(hostname),
            Some(json!({"token":token}))
        )
        .await
        .status,
        403
    );
    let paired = http(
        address,
        "POST",
        "/api/pair",
        None,
        Some(&origin),
        Some(hostname),
        Some(json!({"token":token,"name":"Remote phone"})),
    )
    .await;
    assert_eq!(paired.status, 200);
    assert!(paired.headers.contains("; Secure"));
    let remote_cookie = paired
        .headers
        .lines()
        .find_map(|line| {
            line.strip_prefix("set-cookie: ")
                .or_else(|| line.strip_prefix("Set-Cookie: "))
        })
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    assert_eq!(
        http(
            address,
            "GET",
            "/api/snapshot",
            Some(remote_cookie),
            Some(&origin),
            Some(hostname),
            None
        )
        .await
        .status,
        200
    );
    assert_eq!(
        http(
            local,
            "GET",
            "/api/snapshot",
            Some(remote_cookie),
            None,
            None,
            None
        )
        .await
        .status,
        401
    );
    let page = http(address, "GET", "/", None, None, Some(hostname), None).await;
    assert!(page.headers.contains(&format!("wss://{hostname}")));
    assert!(String::from_utf8_lossy(&page.body).contains(&format!("wss://{hostname}")));
    // Untrusted forwarded headers cannot grant tunnel ingress on the LAN socket.
    let spoofed = format!("{local}\r\nX-Forwarded-Host: {hostname}\r\nX-Forwarded-Proto: https");
    assert_eq!(
        http(
            local,
            "GET",
            "/api/snapshot",
            Some(remote_cookie),
            Some(&origin),
            Some(&spoofed),
            None
        )
        .await
        .status,
        403
    );
    controller.control(Control::TunnelStop).await.unwrap();
    assert_eq!(
        http(
            address,
            "GET",
            "/api/snapshot",
            Some(remote_cookie),
            Some(&origin),
            Some(hostname),
            None
        )
        .await
        .status,
        403
    );
    assert_eq!(
        http(
            local,
            "GET",
            "/api/snapshot",
            Some(&local_cookie),
            None,
            None,
            None
        )
        .await
        .status,
        200
    );
    assert!(
        context
            .auth
            .lock()
            .unwrap()
            .devices
            .values()
            .any(|d| d.remote)
    );
    assert!(device(&context, &HeaderMap::new(), Ingress::Tunnel).is_none());
    task.abort();
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn websocket_history_uses_the_device_cursor_and_replies_without_advancing_state_revisions() {
    let (controller, address, cookie, _token, mut rx, published) = setup().await;
    let (mut socket, _) = raw_websocket(address, &cookie, false).await;
    read_raw_frame(&mut socket).await;
    let request = json!({"type":"history","protocol":1,"id":"11111111111111111111111111111111","session":"codex:web-test"});
    send_raw_text(&mut socket, &request.to_string(), false).await;
    let (_, _, body) = read_raw_frame(&mut socket).await;
    let reply: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(reply["type"], "command_result");
    assert_eq!(reply["id"], request["id"]);
    assert_eq!(reply["accepted"], true);
    assert!(reply.get("revision").is_none());
    let Some(Command::ConversationHistory {
        key, anchor, count, ..
    }) = rx.recv().await
    else {
        panic!("history command missing");
    };
    assert_eq!(key.session, "codex:web-test");
    assert!(matches!(key.client, HistoryClient::Web(_)));
    assert!(anchor.is_none());
    assert_eq!(count, 5);
    send_raw_text(&mut socket, &request.to_string(), false).await;
    let (_, _, body) = read_raw_frame(&mut socket).await;
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), reply);
    assert!(
        rx.try_recv().is_err(),
        "same request ID must not dispatch twice"
    );
    let mut next = (**published.borrow()).clone();
    next.history.insert(
        key.clone(),
        Arc::new(monitor::History {
            cursor: Some("older-cursor".into()),
            ..Default::default()
        }),
    );
    published.send_replace(Arc::new(next));
    read_raw_frame(&mut socket).await; // history state diff
    let mut older = request.clone();
    older["id"] = "22222222222222222222222222222222".into();
    send_raw_text(&mut socket, &older.to_string(), false).await;
    read_raw_frame(&mut socket).await;
    let Some(Command::ConversationHistory {
        key: received,
        count,
        ..
    }) = rx.recv().await
    else {
        panic!("second history command missing");
    };
    assert_eq!(received, key);
    assert_eq!(count, 5);
    let mut unavailable = older;
    unavailable["id"] = "33333333333333333333333333333333".into();
    unavailable["session"] = "codex:missing".into();
    send_raw_text(&mut socket, &unavailable.to_string(), false).await;
    let (_, _, body) = read_raw_frame(&mut socket).await;
    let error: Value = serde_json::from_slice(&body).unwrap();
    assert!(
        error["error"]
            .as_str()
            .unwrap()
            .contains("no longer visible")
    );
    assert!(rx.try_recv().is_err());
    let mut next = (**published.borrow()).clone();
    Arc::make_mut(next.history.get_mut(&key).unwrap()).exhausted = true;
    published.send_replace(Arc::new(next));
    read_raw_frame(&mut socket).await;
    let mut exhausted = request;
    exhausted["id"] = "44444444444444444444444444444444".into();
    send_raw_text(&mut socket, &exhausted.to_string(), false).await;
    let (_, _, body) = read_raw_frame(&mut socket).await;
    assert!(
        serde_json::from_slice::<Value>(&body).unwrap()["error"]
            .as_str()
            .unwrap()
            .contains("No history page")
    );
    assert!(rx.try_recv().is_err());
    let response = http(
        address,
        "POST",
        "/api/command",
        Some(&cookie),
        Some(&format!("http://{address}")),
        None,
        Some(json!({"type":"latest","session":"codex:web-test"})),
    )
    .await;
    assert_eq!(response.status, 200);
    assert!(
        matches!(rx.recv().await, Some(Command::ResetHistory { key: received }) if received == key)
    );
    let response = http(
        address,
        "POST",
        "/api/command",
        Some(&cookie),
        Some(&format!("http://{address}")),
        None,
        Some(json!({"type":"latest","session":"codex:missing"})),
    )
    .await;
    assert_ne!(response.status, 200);
    assert!(rx.try_recv().is_err());
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn simultaneous_tunnels_have_separate_authority_and_provider_restart_preserves_other_devices()
{
    let (controller, _local, local_cookie, _, _rx, _published) = setup().await;
    let context = controller
        .server
        .lock()
        .await
        .as_ref()
        .unwrap()
        .context
        .clone();
    for provider in ["cloudflare", "ngrok", "tuna"] {
        *context.tunnel_status(provider).lock().unwrap() = tunnel::Status {
            provider,
            generation: 99,
            phase: "connected",
            origin: Some(format!(
                "https://fixture.{}",
                if provider == "ngrok" {
                    "ngrok-free.app"
                } else if provider == "tuna" {
                    "ru.tuna.am"
                } else {
                    "trycloudflare.com"
                }
            )),
            error: None,
        };
    }
    let report = controller.control(Control::Status).await.unwrap();
    let urls = report["urls"].as_array().unwrap();
    assert!(
        urls.iter()
            .any(|url| url == "https://fixture.trycloudflare.com/")
    );
    assert!(
        urls.iter()
            .any(|url| url == "https://fixture.ngrok-free.app/")
    );
    assert!(
        urls.iter()
            .any(|url| url.as_str().unwrap().starts_with("http://"))
    );
    assert!(urls.iter().any(|url| url == "https://fixture.ru.tuna.am/"));
    let (cloudflare_cookie, ngrok_cookie, tuna_cookie) = {
        let mut auth = context.auth.lock().unwrap();
        let token = auth.pair_token();
        let (cf, _) = auth
            .pair(&token, "cloudflare phone", Ingress::Tunnel)
            .unwrap();
        let token = auth.pair_token();
        let (ng, _) = auth.pair(&token, "ngrok phone", Ingress::Ngrok).unwrap();
        let token = auth.pair_token();
        let (tuna, _) = auth.pair(&token, "Tuna phone", Ingress::Tuna).unwrap();
        (cf, ng, tuna)
    };
    let headers = |cookie: &str| {
        let mut h = HeaderMap::new();
        h.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("engi_session={cookie}")).unwrap(),
        );
        h
    };
    assert!(device(&context, &headers(&cloudflare_cookie), Ingress::Tunnel).is_some());
    assert!(device(&context, &headers(&cloudflare_cookie), Ingress::Ngrok).is_none());
    assert!(device(&context, &headers(&ngrok_cookie), Ingress::Ngrok).is_some());
    assert!(device(&context, &headers(&ngrok_cookie), Ingress::Tunnel).is_none());
    assert!(device(&context, &headers(&tuna_cookie), Ingress::Tuna).is_some());
    assert!(device(&context, &headers(&tuna_cookie), Ingress::Ngrok).is_none());
    assert!(device(&context, &headers(&ngrok_cookie), Ingress::Tuna).is_none());
    context.retire_remote(
        Some(98),
        tunnel::Status {
            provider: "tuna",
            phase: "failed",
            ..Default::default()
        },
    );
    assert_eq!(context.tuna.lock().unwrap().phase, "connected");
    context.close_provider("tuna");
    // Disconnecting a provider hides its ingress but retains trusted devices.
    assert!(context.auth.lock().unwrap().device(&tuna_cookie).is_some());
    assert!(device(&context, &headers(&tuna_cookie), Ingress::Tuna).is_none());
    assert!(device(&context, &headers(&ngrok_cookie), Ingress::Ngrok).is_some());
    assert!(device(&context, &headers(&cloudflare_cookie), Ingress::Tunnel).is_some());
    context.close_provider("ngrok");
    assert!(device(&context, &headers(&ngrok_cookie), Ingress::Ngrok).is_none());
    assert!(device(&context, &headers(&cloudflare_cookie), Ingress::Tunnel).is_some());
    assert!(
        device(
            &context,
            &headers(local_cookie.strip_prefix("engi_session=").unwrap()),
            Ingress::Local
        )
        .is_some()
    );
    assert_eq!(context.tunnel.lock().unwrap().phase, "connected");
    context.close_provider("cloudflare");
    assert!(device(&context, &headers(&cloudflare_cookie), Ingress::Tunnel).is_none());
    assert!(
        device(
            &context,
            &headers(local_cookie.strip_prefix("engi_session=").unwrap()),
            Ingress::Local
        )
        .is_some()
    );
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn unconfigured_ngrok_discovery_does_not_rotate_an_existing_local_pairing_link() {
    let (tx, _rx) = tokio::sync::mpsc::channel(16);
    let (_published, state) = tokio::sync::watch::channel(Arc::new(monitor::State::default()));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (context, server) = start_server(
        listener,
        monitor::Handle {
            updates: None,
            tx,
            state,
        },
    );
    let token = context.auth.lock().unwrap().pair_token();
    context.retire_remote(
        None,
        tunnel::Status {
            provider: "ngrok",
            phase: "not_configured",
            ..Default::default()
        },
    );
    assert!(
        context
            .auth
            .lock()
            .unwrap()
            .pair(&token, "phone", Ingress::Local)
            .is_ok()
    );
    server.abort();
}

#[tokio::test]
async fn dev_assets_reload_versions_over_the_existing_authenticated_websocket() {
    let (controller, address, cookie, _token, _commands, _published) = setup().await;
    let (mut socket, _) = raw_websocket(address, &cookie, false).await;
    let (_, _, frame) = read_raw_frame(&mut socket).await;
    let first: Value = serde_json::from_slice(&frame).unwrap();
    let bundled_version = first["assetsVersion"].as_str().unwrap().to_owned();
    let root = tempfile::tempdir().unwrap();
    assets::write_fixture(root.path());
    let configured = controller
        .control(Control::Dev {
            directory: Some(root.path().into()),
            off: false,
        })
        .await
        .unwrap();
    assert_eq!(configured["assets"]["mode"], "repository");
    assert_eq!(configured["devices"].as_array().unwrap().len(), 1);
    let (_, _, frame) = tokio::time::timeout(Duration::from_secs(3), read_raw_frame(&mut socket))
        .await
        .unwrap();
    let version: Value = serde_json::from_slice(&frame).unwrap();
    assert_eq!(version["type"], "assets");
    assert_ne!(version["version"], bundled_version);
    assert_eq!(version["version"], configured["assets"]["version"]);
    let page = http(address, "GET", "/", None, None, None, None).await;
    let page = String::from_utf8(page.body).unwrap();
    assert!(page.contains(configured["assets"]["version"].as_str().unwrap()));
    assert!(!page.contains(&root.path().to_string_lossy().to_string()));
    std::fs::write(root.path().join("monitor.css"), "/* hot reload fixture */").unwrap();
    assert_ne!(
        http(address, "GET", "/monitor.css", None, None, None, None).await.body,
        b"/* hot reload fixture */"
    );
    controller.control(Control::Reload).await.unwrap();
    let (_, _, frame) = tokio::time::timeout(Duration::from_secs(3), read_raw_frame(&mut socket))
        .await
        .unwrap();
    let changed: Value = serde_json::from_slice(&frame).unwrap();
    assert_eq!(changed["type"], "assets");
    assert_ne!(changed["version"], version["version"]);
    let css = http(address, "GET", "/monitor.css?v=old", None, None, None, None).await;
    assert_eq!(css.body, b"/* hot reload fixture */");
    assert!(css.headers.to_lowercase().contains("private, no-cache"));
    assert_ne!(
        http(address, "GET", "/server/auth.rs", None, None, None, None)
            .await
            .status,
        200
    );
    let (mut second, _) = raw_websocket(address, &cookie, false).await;
    let (_, _, frame) = read_raw_frame(&mut second).await;
    assert_eq!(
        serde_json::from_slice::<Value>(&frame).unwrap()["assetsVersion"],
        changed["version"]
    );
    let report = controller
        .control(Control::Dev {
            directory: None,
            off: true,
        })
        .await
        .unwrap();
    assert_eq!(report["assets"]["mode"], "bundled");
    let (_, _, frame) = read_raw_frame(&mut socket).await;
    assert_eq!(
        serde_json::from_slice::<Value>(&frame).unwrap()["version"],
        bundled_version
    );
    assert_eq!(
        http(
            address,
            "GET",
            "/api/snapshot",
            Some(&cookie),
            None,
            None,
            None
        )
        .await
        .status,
        200
    );
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
#[ignore = "requires the local macOS WebKit runtime"]
async fn real_browser_dev_assets_refresh_without_losing_pairing() {
    let (controller, _address, _cookie, _token, _commands, _published) = setup().await;
    let root = tempfile::tempdir().unwrap();
    let web = root.path().join("frontend");
    assets::write_fixture(&web);
    controller
        .control(Control::Dev {
            directory: Some(web.clone()),
            off: false,
        })
        .await
        .unwrap();
    let report = controller.control(Control::Pair).await.unwrap();
    let link = report["pairingLinks"][0].as_str().unwrap().to_owned();
    let ready = root.path().join("ready");
    let mut browser = tokio::task::spawn_blocking({
        let ready = ready.clone();
        move || {
            std::process::Command::new("/usr/bin/swift")
                .arg(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/scripts/check-web-dev-reload.swift"
                ))
                .env("ENGI_AIRPLANE_WEB_TEST_URL", link)
                .env("ENGI_AIRPLANE_WEB_READY_FILE", ready)
                .output()
                .unwrap()
        }
    });
    tokio::time::timeout(Duration::from_secs(20), async {
        while !ready.is_file() {
            tokio::select! {
                result = &mut browser => { let output = result.unwrap(); panic!("Browser exited: {} {}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)); },
                _ = tokio::time::sleep(Duration::from_millis(100)) => {},
            }
        }
    }).await.unwrap();
    let devices = controller.control(Control::Status).await.unwrap()["devices"]
        .as_array()
        .unwrap()
        .len();
    let path = web.join("monitor.css");
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("\nbody { --engi-dev-reload-test: refreshed; }\n");
    std::fs::write(path, text).unwrap();
    controller.control(Control::Reload).await.unwrap();
    let output = browser.await.unwrap();
    assert!(
        output.status.success(),
        "{} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        controller.control(Control::Status).await.unwrap()["devices"]
            .as_array()
            .unwrap()
            .len(),
        devices
    );
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn interrupt_is_authenticated_and_revalidates_the_current_session() {
    let (controller, address, cookie, _token, mut commands, published) = setup().await;
    let origin = format!("http://{address}");
    let request = json!({"type":"interrupt","session":"codex:web-test"});
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            None,
            Some(&origin),
            None,
            Some(request.clone())
        )
        .await
        .status,
        401
    );
    // A waiting request is not a working turn that this control can interrupt.
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some(&origin),
            None,
            Some(request.clone())
        )
        .await
        .status,
        409
    );
    assert!(commands.try_recv().is_err());
    let mut state = (**published.borrow()).clone();
    state.sessions[0].set_approval(None);
    state.sessions[0].set_interaction(Interaction::default());
    state.sessions[0].activity = Activity::Working;
    published.send_replace(Arc::new(state));
    let snapshot = http(
        address,
        "GET",
        "/api/snapshot",
        Some(&cookie),
        None,
        None,
        None,
    )
    .await;
    assert_eq!(
        serde_json::from_slice::<Value>(&snapshot.body).unwrap()["sessions"][0]["canInterrupt"],
        true
    );
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some(&origin),
            None,
            Some(request.clone())
        )
        .await
        .status,
        200
    );
    assert!(
        matches!(commands.recv().await,Some(Command::Interrupt {session}) if session=="codex:web-test")
    );
    let mut state = (**published.borrow()).clone();
    state.sessions[0].connection = ConnectionState::Disconnected;
    published.send_replace(Arc::new(state));
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some(&origin),
            None,
            Some(request)
        )
        .await
        .status,
        409
    );
    assert!(commands.try_recv().is_err());
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn auto_allow_consent_and_removal_keep_authenticated_request_validation() {
    let (controller, address, cookie, _token, mut rx, published) = setup().await;
    let origin = format!("http://{address}");
    let session = published.borrow().sessions[0].clone();
    let key = session.key();
    let context = projection::request_context(&session).unwrap();
    for ticket in ["stale", context.as_str()] {
        let response=http(address,"POST","/api/command",Some(&cookie),Some(&origin),None,Some(json!({"type":"submit","session":key,"context":ticket,"action":"allow","autoAllow":true}))).await;
        if ticket == "stale" {
            assert_eq!(response.status, 409);
            assert!(rx.try_recv().is_err());
        } else {
            assert_eq!(response.status, 200);
            assert!(
                matches!(rx.recv().await,Some(Command::RememberAutoAllow{session}) if session.key()==key)
            );
        }
    }
    let response = http(
        address,
        "POST",
        "/api/command",
        Some(&cookie),
        Some(&origin),
        None,
        Some(json!({"type":"remove_auto_allow","session":key,"rule":"allow?"})),
    )
    .await;
    assert_eq!(response.status, 200);
    assert!(
        matches!(rx.recv().await,Some(Command::RemoveAutoAllow{session,rule}) if session==key&&rule=="allow?")
    );
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn browser_settings_require_pairing_and_route_only_validated_commands() {
    let (controller, address, cookie, _, mut commands, published) = setup().await;
    let origin = format!("http://{address}");
    let request = json!({"type":"settings","setting":{"action":"animation","enabled":false}});
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            None,
            Some(&origin),
            None,
            Some(request.clone())
        )
        .await
        .status,
        401
    );
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some("https://other.invalid"),
            None,
            Some(request.clone())
        )
        .await
        .status,
        403
    );
    assert!(commands.try_recv().is_err());
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some(&origin),
            None,
            Some(request)
        )
        .await
        .status,
        200
    );
    #[cfg(target_os = "macos")]
    assert!(matches!(
        commands.recv().await,
        Some(Command::Platform(
            crate::macos::bridge::PlatformCommand::Animation(false)
        ))
    ));
    #[cfg(target_os = "linux")]
    assert!(matches!(
        commands.recv().await,
        Some(Command::SetAnimation(false))
    ));
    let invalid = json!({"type":"settings","setting":{"action":"application","id":"unknown","enabled":false}});
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some(&origin),
            None,
            Some(invalid)
        )
        .await
        .status,
        409
    );
    assert!(commands.try_recv().is_err());
    let mut state = (**published.borrow()).clone();
    state
        .preferences
        .applications
        .observe(state.sessions.iter().map(|session| session.client));
    let app = state.preferences.applications.list()[0].id.clone();
    published.send_replace(Arc::new(state));
    let snapshot = http(
        address,
        "GET",
        "/api/snapshot",
        Some(&cookie),
        None,
        None,
        None,
    )
    .await;
    let data: Value = serde_json::from_slice(&snapshot.body).unwrap();
    assert!(data["settings"]["applications"].as_array().is_some());
    assert!(data["settings"]["telegram"].get("token").is_none());
    let request =
        json!({"type":"settings","setting":{"action":"application","id":app,"enabled":false}});
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some(&origin),
            None,
            Some(request)
        )
        .await
        .status,
        200
    );
    assert!(
        matches!(commands.recv().await,Some(Command::SetApplicationEnabled{id,enabled:false}) if id==app)
    );
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn worktree_operations_require_pairing_exact_origin_and_typed_confirmation() {
    let (controller, address, cookie, _, mut commands, _) = setup().await;
    let origin = format!("http://{address}");
    let request = json!({"type":"repository-action","request":{"action":"confirm","id":"untrusted","option":"branch","message":""}});
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            None,
            Some(&origin),
            None,
            Some(request.clone())
        )
        .await
        .status,
        401
    );
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some("https://other.invalid"),
            None,
            Some(request.clone())
        )
        .await
        .status,
        403
    );
    assert!(commands.try_recv().is_err());
    assert_eq!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some(&origin),
            None,
            Some(request)
        )
        .await
        .status,
        200
    );
    assert!(
        matches!(commands.recv().await,Some(Command::RepositoryAction(crate::domain::repository_action::Request::Confirm{id,..})) if id=="untrusted")
    );
    let forged = json!({"type":"repository-action","request":{"action":"confirm","id":"untrusted","option":"branch","path":"/"}});
    assert_ne!(
        http(
            address,
            "POST",
            "/api/command",
            Some(&cookie),
            Some(&origin),
            None,
            Some(forged)
        )
        .await
        .status,
        200
    );
    assert!(commands.try_recv().is_err());
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn explicit_reload_reaches_browsers_even_when_asset_bytes_are_unchanged() {
    let (controller, address, cookie, _token, mut commands, published) = setup().await;
    let (mut socket, _) = raw_websocket(address, &cookie, false).await;
    let (_, _, initial) = read_raw_frame(&mut socket).await;
    let version = serde_json::from_slice::<Value>(&initial).unwrap()["assetsVersion"].clone();
    assert_eq!(
        controller.control(Control::Reload).await.unwrap()["accepted"],
        true
    );
    let command = commands.recv().await.unwrap();
    assert!(matches!(
        command,
        Command::FrontendAssetsChanged { force: true, .. }
    ));
    // Isolated server fixtures have no monitor actor. Simulate its publication;
    // the monitor's generation semantics are tested separately.
    let mut state = (**published.borrow()).clone();
    state.frontend_reload += 1;
    state.revision += 1;
    published.send_replace(Arc::new(state));
    // Re-validating unchanged assets can notify the asset watch before the
    // monitor publishes the forced reload. Browsers ignore that equal hash.
    let packet = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let (_, _, frame) = read_raw_frame(&mut socket).await;
            let packet: Value = serde_json::from_slice(&frame).unwrap();
            if packet["type"] == "assets" {
                assert_eq!(packet["version"], version);
                continue;
            }
            break packet;
        }
    })
    .await
    .unwrap();
    assert_eq!(packet["type"], "reload");
    assert_eq!(packet["protocol"], 1);
    assert_eq!(packet["generation"], 1);
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn explicit_reload_does_not_need_web_access_enabled() {
    let (tx, mut commands) = tokio::sync::mpsc::channel(4);
    let (_published, state) = tokio::sync::watch::channel(Arc::new(monitor::State::default()));
    let controller = Controller::new(monitor::Handle {
        tx,
        state,
        updates: None,
    });
    assert_eq!(
        controller.control(Control::Reload).await.unwrap()["accepted"],
        true
    );
    assert!(matches!(
        commands.recv().await,
        Some(Command::ReloadFrontend)
    ));
    assert_eq!(
        controller.control(Control::Status).await.unwrap()["running"],
        false
    );
}

#[tokio::test]
async fn pasted_images_over_the_old_text_body_limit_reach_the_monitor() {
    use base64::Engine;
    let (controller, address, cookie, _token, mut commands, published) = setup().await;
    let mut state = (**published.borrow()).clone();
    state.sessions[0].activity = Activity::Idle;
    state.sessions[0].set_approval(None);
    published.send_replace(Arc::new(state));
    let mut bytes = vec![0u8; 70 * 1024];
    bytes[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
    let image = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    );
    let expected = image.clone();
    let origin = format!("http://{address}");
    let request = tokio::spawn(async move {
        http(address,"POST","/api/command",Some(&cookie),Some(&origin),None,Some(json!({"type":"message","id":"0123456789abcdef0123456789abcdef","session":"codex:web-test","text":"","images":[image]}))).await
    });
    let command = tokio::time::timeout(Duration::from_secs(2), commands.recv())
        .await
        .unwrap()
        .unwrap();
    let Command::SendMessage {
        id,
        session,
        text,
        images,
    } = command
    else {
        panic!("Expected image input");
    };
    assert!(text.is_empty());
    assert_eq!(images, vec![expected]);
    let mut state = (**published.borrow()).clone();
    state.revision += 1;
    state.message_sends.insert(
        id,
        monitor::MessageSend {
            session,
            status: monitor::MessageStatus::Sent,
        },
    );
    published.send_replace(Arc::new(state));
    assert_eq!(request.await.unwrap().status, 200);
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn xterm_assets_are_bundled_and_served_with_explicit_routes() {
    let (controller, address, _cookie, _token, _commands, _published) = setup().await;
    for (path, mime) in [
        ("/vendor/xterm.js", "application/javascript"),
        ("/vendor/addon-fit.js", "application/javascript"),
        ("/vendor/xterm.css", "text/css"),
        ("/vendor/xterm.LICENSE", "text/plain"),
        ("/vendor/addon-fit.LICENSE", "text/plain"),
        ("/components/terminal.js", "application/javascript"),
    ] {
        let response = http(address, "GET", path, None, None, None, None).await;
        assert_eq!(response.status, 200, "{path}");
        assert!(response.headers.contains(mime), "{path}");
        assert!(!response.body.is_empty());
    }
    assert_eq!(http(address, "GET", "/vendor/not-public.js", None, None, None, None).await.status, 404);
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn github_credentials_are_routed_to_the_monitor_and_only_status_is_returned() {
    let (controller,address,cookie,_,mut commands,_) = setup().await;
    let origin=format!("http://{address}");
    let task=tokio::spawn(async move {
        http(address,"POST","/api/command",Some(&cookie),Some(&origin),None,
            Some(json!({"type":"settings","setting":{"action":"github","operation":"connect","token":"test-secret"}}))).await
    });
    let Some(Command::GitHub { operation,token,reply })=commands.recv().await else { panic!("GitHub action bypassed monitor"); };
    assert_eq!(operation,"connect");
    assert_eq!(token.as_deref(),Some("test-secret"));
    reply.send(Ok(crate::app::github_auth::Status { connected:true,login:Some("tester".into()),error:None })).ok().unwrap();
    let response=task.await.unwrap();
    assert_eq!(response.status,200);
    assert!(!String::from_utf8_lossy(&response.body).contains("test-secret"));
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn full_diff_context_requires_a_known_session_and_matching_revision() {
    let directory = tempfile::tempdir().unwrap();
    git2::Repository::init(directory.path()).unwrap();
    std::fs::write(directory.path().join("file.txt"), "full context\n").unwrap();
    let (controller, address, cookie, _token, _rx, published) = setup().await;
    let mut state = (**published.borrow()).clone();
    state.sessions[0].cwd = directory.path().into();
    let session = state.sessions[0].key();
    published.send_replace(Arc::new(state));
    let origin = format!("http://{address}");
    let patch = http(address,"POST","/api/command",Some(&cookie),Some(&origin),None,
        Some(json!({"type":"local_diff","session":session,"file":"file.txt"}))).await;
    assert_eq!(patch.status, 200);
    let listing: Value = serde_json::from_slice(&patch.body).unwrap();
    let revision = listing["selected"]["revision"].as_str().unwrap();
    let command = json!({"type":"local_diff_contents","session":session,"file":"file.txt","revision":revision});
    let context = http(address,"POST","/api/command",Some(&cookie),Some(&origin),None,Some(command.clone())).await;
    assert_eq!(context.status, 200);
    let files: Value = serde_json::from_slice(&context.body).unwrap();
    assert_eq!(files["newFile"]["contents"], "full context\n");
    assert!(files["oldFile"].is_null());
    let unauthorized = http(address,"POST","/api/command",None,Some(&origin),None,Some(command.clone())).await;
    assert!(unauthorized.status >= 400);
    std::fs::write(directory.path().join("file.txt"), "changed\n").unwrap();
    let stale = http(address,"POST","/api/command",Some(&cookie),Some(&origin),None,Some(command)).await;
    assert!(stale.status >= 400);
    assert!(!String::from_utf8_lossy(&stale.body).contains("full context"));
    controller.control(Control::Stop).await.unwrap();
}

#[tokio::test]
async fn linear_credentials_are_routed_to_monitor_without_echoing_secrets() {
    let (controller, address, cookie, _, mut commands, _) = setup().await;
    let origin = format!("http://{address}");
    let task = tokio::spawn(async move {
        http(address, "POST", "/api/command", Some(&cookie), Some(&origin), None,
            Some(json!({"type":"settings","setting":{"action":"linear","operation":"connect","token":"lin_api_fixture"}}))).await
    });
    let Some(Command::LinearConnection { operation, token, reply }) = commands.recv().await else { panic!("Linear bypassed monitor"); };
    assert_eq!(operation, "connect");
    assert_eq!(token.as_deref(), Some("lin_api_fixture"));
    reply.send(Ok(crate::app::linear::Connection { connected:true, name:Some("Tester".into()), error:None, ..Default::default() })).ok().unwrap();
    let response = task.await.unwrap();
    assert_eq!(response.status, 200);
    assert!(!String::from_utf8_lossy(&response.body).contains("lin_api_fixture"));
    controller.control(Control::Stop).await.unwrap();
}


#[tokio::test]
async fn linear_oauth_is_started_by_monitor_without_client_secrets_in_the_frontend() {
    let (controller,address,cookie,_,mut commands,_) = setup().await;
    let origin=format!("http://{address}");
    let task=tokio::spawn(async move {
        http(address,"POST","/api/command",Some(&cookie),Some(&origin),None,
            Some(json!({"type":"settings","setting":{"action":"linear_oauth","client_id":"public-client"}}))).await
    });
    let Some(Command::LinearOAuth {client_id,reply})=commands.recv().await else { panic!("OAuth bypassed the monitor"); };
    assert_eq!(client_id.as_deref(),Some("public-client"));
    reply.send(Ok(crate::app::linear::Connection {authorizing:true,client_id, ..Default::default()})).ok().unwrap();
    let response=task.await.unwrap();
    assert_eq!(response.status,200);
    let body=String::from_utf8_lossy(&response.body);
    assert!(!body.contains("code_verifier"));
    assert!(!body.contains("refresh_token"));
    assert!(!body.contains("client_secret"));
    controller.control(Control::Stop).await.unwrap();
}
