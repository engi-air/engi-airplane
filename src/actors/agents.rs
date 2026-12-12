//! One resource-owning adapter actor for each agent provider.
use super::monitor::{AgentCommand, Command, Handle};
use crate::app::core;
use std::time::Duration;
use tokio::sync::mpsc;

struct HistoryWorker {
    sender: mpsc::Sender<AgentCommand>,
    task: tokio::task::JoinHandle<()>,
}

impl HistoryWorker {
    fn new(reader: crate::agents::sessions::ConversationReader, monitor: Handle) -> Self {
        let (sender, mut input) = mpsc::channel(64);
        let task = tokio::spawn(async move {
            while let Some(AgentCommand::ChatPage { session, source, token, cursor, stop_at }) = input.recv().await {
                if monitor.snapshot().stopping { break; }
                let reader = reader.clone();
                let page = tokio::task::spawn_blocking(move || {
                    reader(&session, cursor.as_deref(), 20, stop_at.as_deref())
                }).await.unwrap_or_else(|_| crate::domain::history::Page {
                    error: Some("Conversation history reader stopped. Try again.".into()),
                    ..Default::default()
                });
                if monitor.enqueue(Command::ChatPageObserved { source, token, page }).await.is_err() { break; }
            }
        });
        Self { sender, task }
    }
}

impl Drop for HistoryWorker {
    fn drop(&mut self) {
        self.task.abort();
    }
}
pub(crate) async fn supervise(
    provider: Box<dyn crate::agents::sessions::SessionProvider>,
    rx: mpsc::Receiver<AgentCommand>,
    monitor: Handle,
) {
    let source = provider.id();
    let result = tokio::spawn(run(provider, rx, monitor.clone())).await;
    if !monitor.snapshot().stopping {
        let error = match result {
            Ok(()) => format!("{source} adapter stopped. Restart the monitor to reconnect."),
            Err(error) => format!("{source} adapter failed: {error}"),
        };
        let _ = monitor
            .enqueue(Command::AgentStopped { source, error })
            .await;
    }
}
pub(crate) async fn run(
    mut provider: Box<dyn crate::agents::sessions::SessionProvider>,
    mut rx: mpsc::Receiver<AgentCommand>,
    monitor: Handle,
) {
    let source = provider.id();
    let live_updates = provider.live_updates();
    let history = provider.conversation_reader().map(|reader| HistoryWorker::new(reader, monitor.clone()));
    let mut cached: Option<Vec<crate::agents::sessions::Session>> = None;
    let mut cached_usage = None;
    let mut usage_reader = crate::agents::codex::usage::Reader::default();
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    loop {
        let cmd = tokio::select! {
            cmd=rx.recv()=>match cmd{Some(c)=>c,None=>break},
            _=tick.tick()=>AgentCommand::Refresh,
            _=async { match &live_updates { Some(updates)=>updates.notified().await, None=>std::future::pending::<()>().await } }=>AgentCommand::LiveRefresh,
        };
        if matches!(&cmd, AgentCommand::ChatPage { .. }) && let Some(worker) = &history {
            if let Err(error) = worker.sender.try_send(cmd)
                && let AgentCommand::ChatPage { source, token, .. } = error.into_inner()
            {
                let page = crate::domain::history::Page {
                    error: Some("Conversation history queue is busy. Try again.".into()),
                    ..Default::default()
                };
                let _ = monitor.enqueue(Command::ChatPageObserved { source, token, page }).await;
            }
            continue;
        }
        let handle = monitor.clone();
        let task = tokio::task::spawn_blocking(move || {
            match cmd {
                AgentCommand::Refresh => {
                    let sessions =
                        crate::agents::sessions::observe(&*provider).map_err(|e| e.to_string());
                    let usage = if source == "codex" {
                        usage_reader.latest(&core::codex_home())
                    } else {
                        None
                    };
                    cached = sessions.as_ref().ok().cloned();
                    cached_usage = usage.clone();
                    let _ = handle.publish_from_worker(Command::Observe {
                        source,
                        sessions,
                        usage,
                    });
                }
                AgentCommand::LiveRefresh => {
                    publish_live(&*provider, &mut cached, &cached_usage, &handle);
                }
                AgentCommand::Respond { session, response } => {
                    if let Some(approval) = session.approval().cloned() {
                        let delivery = provider.deliver(&session, &response);
                        let _ = handle.publish_from_worker(Command::Delivery {
                            key: session.key(),
                            approval,
                            delivery,
                        });
                        publish_live(&*provider, &mut cached, &cached_usage, &handle);
                    }
                }
                AgentCommand::Interrupt { session } => {
                    let result = provider
                        .interrupt(&session)
                        .map_err(|error| error.to_string());
                    let _ = handle.publish_from_worker(Command::Interrupted {
                        session: session.key(),
                        result,
                    });
                    publish_live(&*provider, &mut cached, &cached_usage, &handle);
                }
                AgentCommand::SendMessage {
                    id,
                    session,
                    text,
                    images,
                } => {
                    let result = provider
                        .send_message_with_images(&session, &text, &images)
                        .map_err(|error| error.to_string());
                    let _ = handle.publish_from_worker(Command::MessageSent {
                        id,
                        session: session.key(),
                        result,
                    });
                }
                AgentCommand::ChatPage { session, source, token, cursor, stop_at } => {
                    let page = provider.conversation_page(&session, cursor.as_deref(), 20, stop_at.as_deref());
                    let _ = handle.publish_from_worker(Command::ChatPageObserved { source, token, page });
                }

            }
            (provider, usage_reader, cached, cached_usage)
        });
        match task.await {
            Ok((new_provider, new_usage, new_cached, new_cached_usage)) => {
                provider = new_provider;
                usage_reader = new_usage;
                cached = new_cached;
                cached_usage = new_cached_usage;
            }
            Err(_) => break,
        }
        if monitor.snapshot().stopping {
            break;
        }
    }
}

fn publish_live(
    provider: &dyn crate::agents::sessions::SessionProvider,
    cached: &mut Option<Vec<crate::agents::sessions::Session>>,
    usage: &Option<crate::agents::codex::usage::Usage>,
    handle: &Handle,
) {
    if let Some(sessions) = cached {
        let previous = sessions.clone();
        provider.refresh_live(sessions);
        if *sessions != previous {
            let _ = handle.publish_from_worker(Command::Observe {
                source: provider.id(),
                sessions: Ok(sessions.clone()),
                usage: usage.clone(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::sessions::{Session, SessionProvider};
    #[tokio::test]
    async fn sending_does_not_wait_for_a_blocked_history_read() {
        use std::sync::{Arc, Condvar, Mutex};
        struct Release(Arc<(Mutex<bool>, Condvar)>);
        impl Drop for Release {
            fn drop(&mut self) {
                let (ready, wake) = &*self.0;
                *ready.lock().unwrap() = true;
                wake.notify_all();
            }
        }
        struct SlowHistory(crate::agents::sessions::ConversationReader);
        impl SessionProvider for SlowHistory {
            fn id(&self) -> &'static str { "history-test" }
            fn sessions(&self) -> anyhow::Result<Vec<Session>> { Ok(vec![]) }
            fn pending_count(&self) -> usize { 0 }
            fn open_target(&self, _: &Session) -> String { String::new() }
            fn allow(&self, _: &Session) -> bool { false }
            fn conversation_reader(&self) -> Option<crate::agents::sessions::ConversationReader> { Some(self.0.clone()) }
            fn send_message(&self, _: &Session, _: &str) -> anyhow::Result<()> { Ok(()) }
        }
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let release = Release(gate.clone());
        let (entered, waiting) = tokio::sync::oneshot::channel();
        let entered = Mutex::new(Some(entered));
        let reader = Arc::new(move |_: &Session, _: Option<&str>, _: usize, _: Option<&str>| {
            if let Some(entered) = entered.lock().unwrap().take() { let _ = entered.send(()); }
            let (ready, wake) = &*gate;
            let _guard = wake.wait_while(ready.lock().unwrap(), |ready| !*ready).unwrap();
            crate::domain::history::Page { exhausted: true, ..Default::default() }
        });
        let session = Session {
            agent: "history-test", id: "chat".into(), title: "Chat".into(), cwd: "/tmp".into(),
            workspace: None, git_branch: None, model: None, model_display_name: None,
            reasoning_effort: None, updated_at: 0, client: crate::domain::session::Client::Terminal,
            activity: crate::domain::session::Activity::Idle, target: None,
            connection: crate::domain::session::ConnectionState::live(true), activities: Default::default(),
        };
        let (tx, mut events) = mpsc::channel(16);
        let monitor = Handle { updates: None, tx,
            state: tokio::sync::watch::channel(Arc::new(crate::actors::monitor::State::default())).1 };
        let (commands, input) = mpsc::channel(16);
        let task = tokio::spawn(run(Box::new(SlowHistory(reader)), input, monitor));
        commands.send(AgentCommand::ChatPage { session: Box::new(session.clone()), source: "chat".into(),
            token: 1, cursor: None, stop_at: None }).await.unwrap();
        tokio::time::timeout(Duration::from_secs(1), waiting).await.unwrap().unwrap();
        let started = std::time::Instant::now();
        commands.send(AgentCommand::SendMessage { session: Box::new(session), id: "send".into(),
            text: "Synthetic test".into(), images: vec![] }).await.unwrap();
        tokio::time::timeout(Duration::from_millis(500), async {
            loop {
                if let Some(Command::MessageSent { id, result, .. }) = events.recv().await {
                    assert_eq!(id, "send");
                    assert!(result.is_ok());
                    break;
                }
            }
        }).await.expect("Sending must complete while the history read remains blocked");
        println!("Synthetic message delivered in {:?} while history was blocked", started.elapsed());
        drop(release);
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                if let Some(Command::ChatPageObserved { token, .. }) = events.recv().await {
                    assert_eq!(token, 1);
                    break;
                }
            }
        }).await.unwrap();
        drop(commands);
        tokio::time::timeout(Duration::from_secs(1), task).await.unwrap().unwrap();
    }

    struct Broken;
    impl SessionProvider for Broken {
        fn id(&self) -> &'static str {
            "broken"
        }
        fn sessions(&self) -> anyhow::Result<Vec<Session>> {
            panic!("test adapter failure")
        }
        fn pending_count(&self) -> usize {
            0
        }
        fn open_target(&self, _: &Session) -> String {
            String::new()
        }
        fn allow(&self, _: &Session) -> bool {
            false
        }
    }
    #[tokio::test]
    async fn adapter_panic_is_reported_to_monitor() {
        let (tx, mut events) = mpsc::channel(8);
        let handle = Handle {
            updates: None,
            tx,
            state: tokio::sync::watch::channel(std::sync::Arc::new(
                crate::actors::monitor::State::default(),
            ))
            .1,
        };
        let (_port, rx) = mpsc::channel(8);
        tokio::time::timeout(
            Duration::from_secs(2),
            supervise(Box::new(Broken), rx, handle),
        )
        .await
        .unwrap();
        assert!(matches!(
            events.recv().await,
            Some(Command::AgentStopped {
                source: "broken",
                ..
            })
        ));
    }
    #[tokio::test]
    async fn live_requests_and_confirmed_status_publish_without_another_discovery_scan() {
        use crate::domain::{
            interaction::{Delivery, Interaction, Response},
            session::{Activity, Approval, Client},
        };
        use std::sync::{
            Arc, Mutex,
            atomic::{AtomicUsize, Ordering},
        };
        struct LiveFake {
            state: Arc<Mutex<Session>>,
            updates: Arc<tokio::sync::Notify>,
            scans: Arc<AtomicUsize>,
        }
        impl SessionProvider for LiveFake {
            fn id(&self) -> &'static str {
                "live-test"
            }
            fn sessions(&self) -> anyhow::Result<Vec<Session>> {
                self.scans.fetch_add(1, Ordering::SeqCst);
                Ok(vec![self.state.lock().unwrap().clone()])
            }
            fn pending_count(&self) -> usize {
                0
            }
            fn open_target(&self, _: &Session) -> String {
                String::new()
            }
            fn allow(&self, _: &Session) -> bool {
                false
            }
            fn live_updates(&self) -> Option<Arc<tokio::sync::Notify>> {
                Some(self.updates.clone())
            }
            fn refresh_live(&self, sessions: &mut [Session]) {
                sessions[0] = self.state.lock().unwrap().clone();
            }
            fn deliver(&self, _: &Session, _: &Response) -> Delivery {
                let mut s = self.state.lock().unwrap();
                s.set_approval(None);
                s.set_interaction(Interaction::default());
                s.activity = Activity::Working;
                self.updates.notify_one();
                Delivery::Confirmed
            }
        }
        async fn observed(events: &mut mpsc::Receiver<Command>) -> Vec<Session> {
            tokio::time::timeout(Duration::from_secs(1), async {
                loop {
                    if let Some(Command::Observe {
                        sessions: Ok(sessions),
                        ..
                    }) = events.recv().await
                    {
                        return sessions;
                    }
                }
            })
            .await
            .expect("live update must not wait for the two-second scan")
        }
        let state = Arc::new(Mutex::new({
            let mut __session = Session {
                agent: "live-test",
                id: "terminal".into(),
                title: "Test".into(),
                cwd: "/tmp".into(),
                workspace: None,
                git_branch: None,
                model: None,
                model_display_name: None,
                reasoning_effort: None,
                updated_at: 0,
                client: Client::Terminal,
                activity: Activity::Working,
                target: None,
                connection: if true {
                    crate::domain::session::ConnectionState::live(true)
                } else {
                    Default::default()
                },
                activities: Default::default(),
            };
            __session.seed_snapshot(String::new(), vec![], None, None, Interaction::default());
            __session
        }));
        let scans = Arc::new(AtomicUsize::new(0));
        let updates = Arc::new(tokio::sync::Notify::new());
        let (tx, mut events) = mpsc::channel(32);
        let handle = Handle {
            updates: None,
            tx,
            state: tokio::sync::watch::channel(Arc::new(crate::actors::monitor::State::default()))
                .1,
        };
        let (commands, rx) = mpsc::channel(8);
        let task = tokio::spawn(run(
            Box::new(LiveFake {
                state: state.clone(),
                updates: updates.clone(),
                scans: scans.clone(),
            }),
            rx,
            handle,
        ));
        assert!(observed(&mut events).await[0].approval().is_none());
        {
            let mut s = state.lock().unwrap();
            s.activity = Activity::Confirmation;
            s.set_approval(Some(Approval {
                id: "request".into(),
                body: "Confirm".into(),
                expires: u64::MAX,
                can_allow: true,
            }));
            s.set_interaction(Interaction::allow());
        }
        updates.notify_one();
        let pending = observed(&mut events).await.remove(0);
        assert_eq!(pending.activity, Activity::Confirmation);
        assert!(pending.approval().is_some());
        assert_eq!(scans.load(Ordering::SeqCst), 1);
        commands
            .send(AgentCommand::Respond {
                session: Box::new(pending),
                response: Response::Action("allow".into()),
            })
            .await
            .unwrap();
        let cleared = observed(&mut events).await.remove(0);
        assert!(cleared.approval().is_none());
        assert_eq!(cleared.activity, Activity::Working);
        assert_eq!(scans.load(Ordering::SeqCst), 1);
        // An unchanged wake must not republish the same request/state.
        updates.notify_one();
        assert!(
            tokio::time::timeout(Duration::from_millis(100), events.recv())
                .await
                .is_err()
        );
        drop(commands);
        task.await.unwrap();
    }
}

/// Fetch a bounded page on the adapter worker, publishing one coherent result.
#[cfg(test)]
fn history_page(
    mut cursor: Option<String>,
    count: usize,
    mut previous: impl FnMut(Option<&str>) -> anyhow::Result<Option<crate::domain::history::Message>>,
) -> crate::domain::history::Page {
    let mut page = crate::domain::history::Page::default();
    for _ in 0..count.clamp(1, 5) {
        match previous(cursor.as_deref()) {
            Ok(Some(message)) => {
                if cursor.as_deref() == Some(message.cursor.as_str()) {
                    page.error = Some("History cursor did not advance. Try again.".into());
                    break;
                }
                cursor = Some(message.cursor.clone());
                page.messages.push(message);
            }
            Ok(None) => {
                page.exhausted = true;
                break;
            }
            Err(error) => {
                page.error = Some(error.to_string());
                break;
            }
        }
    }
    page.messages.reverse();
    page
}

#[cfg(test)]
mod history_page_tests {
    use super::history_page;
    use crate::domain::{history::Message, session_activity::MessageRole};

    fn message(number: usize) -> Message {
        Message {
            started_at: None,
            question_replies: vec![],
            cursor: number.to_string(),
            role: if number % 2 == 0 {
                MessageRole::User
            } else {
                MessageRole::Agent
            },
            text: format!("Message {number}"),
            images: vec![],
        }
    }
    #[test]
    fn pages_preserve_chronology_authors_and_cursor_across_five_message_boundaries() {
        let mut cursor = None;
        let mut sizes = Vec::new();
        let mut combined = Vec::new();
        for _ in 0..3 {
            let page = history_page(cursor, 5, |before| {
                let number = before.map(|s| s.parse::<usize>().unwrap()).unwrap_or(12);
                Ok(number.checked_sub(1).map(message))
            });
            sizes.push(page.messages.len());
            cursor = page.messages.first().map(|m| m.cursor.clone());
            if sizes.len() < 3 {
                assert!(!page.exhausted);
            } else {
                assert!(page.exhausted);
            }
            combined.splice(0..0, page.messages);
        }
        assert_eq!(sizes, [5, 5, 2]);
        assert_eq!(combined, (0..12).map(message).collect::<Vec<_>>());
    }
    #[test]
    fn partial_failure_preserves_loaded_messages_and_allows_retry() {
        let page = history_page(None, 5, |before| match before {
            None => Ok(Some(message(4))),
            Some("4") => Ok(Some(message(3))),
            _ => anyhow::bail!("Read failed"),
        });
        assert_eq!(page.messages, [message(3), message(4)]);
        assert!(!page.exhausted);
        assert_eq!(page.error.as_deref(), Some("Read failed"));
        let stuck = history_page(Some("4".into()), 5, |_| Ok(Some(message(4))));
        assert!(stuck.messages.is_empty());
        assert!(stuck.error.is_some());
    }
}
