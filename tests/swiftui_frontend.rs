//! Isolated fixture adapter -> production monitor actor -> SwiftUI human actor.
//! No live adapters, IPC server, notifications, credentials, or network startup.
#![allow(dead_code, unused_imports)]
#[cfg(target_os = "macos")]
#[path = "../src/actors/mod.rs"]
mod actors;
#[cfg(target_os = "macos")]
#[path = "../src/agents/mod.rs"]
mod agents;
#[cfg(target_os = "macos")]
#[path = "../src/app/mod.rs"]
mod app;
#[cfg(target_os = "macos")]
#[path = "../src/domain/mod.rs"]
mod domain;
#[cfg(target_os = "macos")]
#[path = "../src/macos/mod.rs"]
mod macos;
#[cfg(target_os = "macos")]
#[path = "../src/platform.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "../src/robot_motion.rs"]
mod robot_motion;
#[cfg(target_os = "macos")]
#[path = "../src/web/server/mod.rs"]
mod web;

#[cfg(target_os = "macos")]
fn fixtures() -> Vec<domain::session::Session> {
    use domain::session::*;
    [
        "Engi AIR plane",
        "Build approval",
        "Demo questions",
        "Focus Timer",
        "Quick Notes",
        "Expense Tracker",
    ]
    .into_iter()
    .enumerate()
    .map(|(index, title)| {
        let activity = match index {
            0 => Activity::Working,
            1 | 2 => Activity::Confirmation,
            _ => Activity::Idle,
        };
        let mut session = Session {
            agent: "codex",
            id: format!("swiftui-demo-{index}"),
            title: title.into(),
            cwd: format!("/demo/project-{index}").into(),
            workspace: None,
            git_branch: Some("feature/demo".into()),
            model: Some("gpt-demo".into()),
            model_display_name: Some("Demo model".into()),
            reasoning_effort: Some("medium".into()),
            updated_at: 0,
            client: if index < 4 {
                Client::VSCode
            } else {
                Client::Terminal
            },
            activity,
            target: None,
            connection: ConnectionState::live(true),
            activities: Default::default(),
        };
        let approval = (index == 1 || index == 2).then(|| Approval {
            id: format!("demo-request-{index}"),
            body: if index == 1 {
                "Allow running the full validation suite before publishing the changes?"
            } else {
                "Choose the next step for the demo project."
            }
            .into(),
            expires: u64::MAX,
            can_allow: index == 1,
        });
        session.seed_snapshot(
            fixture_message(index).into(),
            vec![],
            (index == 0).then(|| "Running cargo test --offline --all-targets".into()),
            approval,
            fixture_interaction(index),
        );
        if index == 0 {
            use domain::session_activity::{MessageRole, SessionActivity, SessionMessage};
            let time = domain::session_activity::now() - chrono::Duration::seconds(1);
            session.upsert_activity(SessionActivity::Message(SessionMessage {
                question_replies: vec![],
                id: "fixture-user-input".into(),
                started_at: time,
                updated_at: time,
                role: MessageRole::User,
                text: "Please review the session navigation and preserve my answers.".into(),
                images: vec![],
            }));
        }
        session
    })
    .collect()
}

#[cfg(target_os = "macos")]
fn fixture_interaction(index: usize) -> domain::interaction::Interaction {
    use domain::interaction::*;
    match index {
        1 => Interaction {
            command: Some(
                concat!(
                    "cargo test --locked --offline --workspace --all-targets -- --test-threads=1",
                    " && cargo clippy --locked --offline --all-targets -- -D warnings",
                )
                .into(),
            ),
            actions: vec![
                Action {
                    id: "allow".into(),
                    label: "Allow once".into(),
                    detail: String::new(),
                },
                Action {
                    id: "similar".into(),
                    label: "Allow similar".into(),
                    detail: "cargo test".into(),
                },
                Action {
                    id: "deny".into(),
                    label: "Deny".into(),
                    detail: String::new(),
                },
            ],
            questions: vec![],
        },
        2 => Interaction {
            command: None,
            actions: vec![],
            questions: vec![Question {
                id: "next".into(),
                title: "What should the agent implement next?".into(),
                choices: vec![
                    Choice {
                        label: "Add keyboard shortcuts".into(),
                        description: String::new(),
                    },
                    Choice {
                        label: "Improve the settings screen".into(),
                        description: String::new(),
                    },
                ],
                freeform: true,
                secret: false,
            }],
        },
        _ => Interaction::default(),
    }
}

#[cfg(target_os = "macos")]
fn fixture_message(index: usize) -> &'static str {
    if index == 0 {
        concat!(
            "# Validation report\n",
            "\n",
            "Local checks passed. **Stable session identities** preserve drafts and selections. See the [documentation](https://example.com/monitor).\n",
            "\n",
            "| Process | Memory | Result |\n",
            "| --- | ---: | :---: |\n",
            "| Monitor | 42 MB | **Passed** |\n",
            "| An intentionally long worker description to verify independent horizontal table scrolling | 128 MB | Ready |\n",
            "\n",
            "```rust\n",
            "let state = monitor.snapshot();\n",
            "assert!(!state.stopping);\n",
            "```\n",
        )
    } else {
        concat!(
            "Local checks passed. **Stable session identities** preserve drafts and expanded state while another session receives frequent updates.\n",
            "\n",
            "The next phase validates layout, scrolling, and interaction latency.",
        )
    }
}

#[cfg(target_os = "macos")]
fn main() -> anyhow::Result<()> {
    use actors::monitor::{self, AgentCommand, Command, Handle, State};
    use domain::session::Activity;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use objc2_foundation::{NSDate, NSRunLoop};
    use std::{
        collections::HashMap,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        time::{Duration, Instant},
    };
    use tokio::sync::{mpsc, watch};
    let show = std::env::args().any(|a| a == "--show");
    if !show {
        unsafe {
            std::env::set_var("ENGI_AIRPLANE_SWIFTUI_TEST", "1");
        }
    }

    let rate = std::env::var("ENGI_AIRPLANE_SWIFTUI_HZ")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(10)
        .clamp(1, 60);
    let mtm = MainThreadMarker::new().unwrap();
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(if show {
        NSApplicationActivationPolicy::Regular
    } else {
        NSApplicationActivationPolicy::Prohibited
    });
    macos::menu::visual_test::verify_navigation(mtm);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let (tx, rx) = mpsc::channel(256);
    let (published, state, updates) = monitor::Publisher::channel(State::default());
    let handle = Handle { updates: Some(updates), tx, state };
    let (agent, mut commands) = mpsc::channel(64);
    let (telegram, mut telegram_rx) = mpsc::channel(128);
    let (ui, mut ui_rx) = mpsc::channel(128);
    runtime.spawn(async move { while telegram_rx.recv().await.is_some() {} });
    runtime.spawn(async move { while ui_rx.recv().await.is_some() {} });
    runtime.spawn(monitor::run(
        rx,
        published,
        HashMap::from([("codex", agent)]),
        telegram,
        ui,
    ));
    let mut apps = domain::preferences::Applications::default();
    apps.observe(fixtures().iter().map(|s| s.client));
    handle
        .send(Command::PreferencesObserved(
            domain::preferences::Preferences {
                applications: apps,
                ..Default::default()
            },
        ))
        .map_err(anyhow::Error::msg)?;
    handle
        .send(Command::IntegrationsObserved {
            rows: vec![
                domain::integrations::Row {
                    agent: domain::agent::Agent::Codex,
                    phase: domain::integrations::Phase::Installed,
                    detail: "Direct local connection.".into(),
                    directory: "/demo/agents/codex".into(),
                },
                domain::integrations::Row {
                    agent: domain::agent::Agent::Claude,
                    phase: domain::integrations::Phase::Installed,
                    detail: "Restart Claude Code to activate.".into(),
                    directory: "/demo/agents/claude".into(),
                },
            ],
            busy: false,
            note: String::new(),
        })
        .map_err(anyhow::Error::msg)?;
    let replies = Arc::new(AtomicUsize::new(0));
    let replies_task = replies.clone();
    let observer = handle.clone();
    runtime.spawn(async move {
        let mut sessions = fixtures();
        let mut timer = tokio::time::interval(Duration::from_secs_f64(1.0 / rate as f64));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut tick = 0u64;
        loop {
            tokio::select! {
                _ = timer.tick() => {
                    tick += 1;
                    if sessions[0].activity == Activity::Working {
                        sessions[0].seed_snapshot(
                            String::new(), vec![],
                            Some(format!("Running validation phase {} · update {tick}", (tick / 20) % 4 + 1)),
                            None, Default::default(),
                        );
                    }
                }
                command = commands.recv() => match command {
                    Some(AgentCommand::Respond { session, response: _ }) => {
                        replies_task.fetch_add(1, Ordering::Relaxed);
                        if let Some(current) = sessions.iter_mut().find(|current| current.key() == session.key()) {
                            current.set_approval(None);
                            current.activity = Activity::Idle;
                        }
                        if let Some(approval) = session.approval() {
                            let _ = observer.enqueue(Command::Delivery {
                                key: session.key(), approval: approval.clone(),
                                delivery: domain::interaction::Delivery::Confirmed,
                            }).await;
                        }
                    }
                    Some(AgentCommand::SendMessage { id, session, text }) => {
                        if let Some(current) = sessions.iter_mut().find(|current| current.key() == session.key()) {
                            current.seed_snapshot(format!("Message received: {text}"), vec![], None, None, Default::default());
                        }
                        let _ = observer.enqueue(Command::MessageSent { id, session: session.key(), result: Ok(()) }).await;
                    }
                    Some(AgentCommand::Interrupt { session }) => {
                        if let Some(current) = sessions.iter_mut().find(|current| current.key() == session.key()) {
                            current.activity = Activity::Idle;
                        }
                        let _ = observer.enqueue(Command::Interrupted { session: session.key(), result: Ok(()) }).await;
                    }
                    Some(_) => {},
                    None => break,
                }
            }
            let usage = domain::usage::Usage {
                observed_at: "fixture".into(), windows: vec![
                    domain::usage::Window { minutes: 300, used_percent: 28.0, resets_at: Some(monitor::now() as i64 + 3600) },
                    domain::usage::Window { minutes: 10080, used_percent: 64.0, resets_at: Some(monitor::now() as i64 + 259200) },
                ],
            };
            if observer.enqueue(Command::Observe { source: "codex", sessions: Ok(sessions.clone()), usage: Some(usage) }).await.is_err() {
                break;
            }
        }
    });
    // Publish the fixture before constructing the host, without pumping the
    // AppKit run loop. This makes the first-frame assertion deterministic.
    let mut initial = handle.state.clone();
    runtime.block_on(async {
        tokio::time::timeout(
            Duration::from_secs(2),
            initial.wait_for(|state| !state.sessions.is_empty()),
        )
        .await??;
        Ok::<_, anyhow::Error>(())
    })?;
    let path = std::env::var_os("ENGI_AIRPLANE_SWIFTUI_LIBRARY")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(macos::swiftui::library);
    let frontend =
        macos::swiftui::Frontend::attach(mtm, runtime.handle(), handle.clone(), &path, show, true)?;
    // Verify the populated first tree before any main-thread queued updates.
    frontend.verify()?;
    if show {
        println!(
            "SwiftUI fixture experiment: {rate} updates/second. Close its window to exit. No live agent connections."
        );
        app.run();
    } else {
        let until = Instant::now() + Duration::from_secs(2);
        while Instant::now() < until {
            NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.04));
        }
        frontend.verify()?;
        let until = Instant::now() + Duration::from_millis(550);
        while Instant::now() < until {
            NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.04));
        }
        frontend.verify()?;
        let until = Instant::now() + Duration::from_secs(2);
        while replies.load(Ordering::Relaxed) == 0 && Instant::now() < until {
            NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.04));
        }
        anyhow::ensure!(
            replies.load(Ordering::Relaxed) == 1,
            "SwiftUI approval did not reach the monitor/fixture adapter"
        );
        macos::menu::visual_test::verify_swiftui(mtm, handle.clone(), runtime.handle().clone())?;
        println!(
            "PASS: production monitor watch -> SwiftUI stable models -> approval callback -> monitor -> fixture adapter; no decode failures"
        );
    }
    drop(frontend);
    let _ = handle.send(Command::Shutdown);
    runtime.shutdown_timeout(Duration::from_secs(2));
    Ok(())
}
#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The SwiftUI experiment requires macOS.");
}
