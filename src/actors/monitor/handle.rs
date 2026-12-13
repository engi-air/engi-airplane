use super::*;
#[derive(Clone)]
pub struct Handle {
    pub(crate) tx: mpsc::Sender<Command>,
    pub(crate) updates: Option<tokio::sync::broadcast::WeakSender<Arc<StateDiff>>>,
    pub(crate) state: watch::Receiver<Arc<State>>,
}
impl Handle {
    pub async fn configure_agent(&self, session: String, model: String, effort: Option<String>) -> Result<(), String> {
        let (reply, result) = tokio::sync::oneshot::channel();
        self.enqueue(Command::ConfigureAgent { session, model, effort, reply }).await?;
        result.await.map_err(|_| "Monitor stopped while saving agent settings".to_owned())?
    }
    pub async fn color_agent(&self, session: String, color: String, only_if_unset: bool) -> Result<(), String> {
        let (reply, result) = tokio::sync::oneshot::channel();
        self.enqueue(Command::ColorAgent { session, color, only_if_unset, reply }).await?;
        result.await.map_err(|_| "Monitor stopped while saving the agent color".to_owned())?
    }
    pub async fn name_agent(&self, session: String, name: String) -> Result<(), String> {
        let (reply, result) = tokio::sync::oneshot::channel();
        self.enqueue(Command::NameAgent { session, name, reply }).await?;
        result.await.map_err(|_| "Monitor stopped while saving the agent name".to_owned())?
    }
    pub async fn linear_issue(&self, client: HistoryClient, session: String, identifier: Option<String>, force: bool) -> Result<(), String> {
        if session.len() > 8192 || identifier.as_ref().is_some_and(|value| value.len() > 2048) { return Err("Invalid Linear task request".into()); }
        let (reply, result) = tokio::sync::oneshot::channel();
        self.enqueue(Command::LinearIssue { client, session, identifier, force, reply }).await?;
        result.await.map_err(|_| "Linear task worker stopped".to_owned())?
    }

    pub async fn pin_session(&self, session: String, pinned: bool) -> Result<(), String> {
        if session.is_empty() || session.len() > 8192 || session.contains('\0') {
            return Err("Invalid session".into());
        }
        let (reply, result) = tokio::sync::oneshot::channel();
        self.enqueue(Command::PinSession { session, pinned, reply }).await?;
        result.await.map_err(|_| "Monitor stopped while saving pinned sessions".to_owned())?
    }

    #[cfg(test)]
    pub fn testing() -> Self {
        Self {
            tx: mpsc::channel(256).0,
            updates: None,
            state: watch::channel(Arc::new(State::default())).1,
        }
    }
    pub async fn sent_messages(&self, session: String, before: Option<String>) -> Result<crate::domain::history::InputPage, String> {
        self.sent_messages_for(HistoryClient::Window, session, before).await
    }
    pub async fn sent_messages_for(&self, client: HistoryClient, session: String, before: Option<String>) -> Result<crate::domain::history::InputPage, String> {
        if session.len() > 8192 || before.as_ref().is_some_and(|cursor| cursor.len() > 8192) {
            return Err("Invalid sent-message history request".into());
        }
        let (reply, result) = tokio::sync::oneshot::channel();
        self.enqueue(Command::ReadSentMessages { session, client, before, reply }).await?;
        tokio::time::timeout(std::time::Duration::from_secs(15), result).await
            .map_err(|_| "Sent-message history timed out. Try again.".to_owned())?
            .map_err(|_| "Monitor stopped while reading sent messages".to_owned())?
    }
    pub async fn local_diff(&self, session: &str, file: Option<String>, source: crate::app::local_diff::Source) -> Result<crate::app::local_diff::Listing, String> {
        self.comparison_diff(session, file, source, None).await
    }
    pub async fn comparison_diff(&self, session: &str, file: Option<String>, source: crate::app::local_diff::Source, base: Option<String>) -> Result<crate::app::local_diff::Listing, String> {
        let directory = self.snapshot().script_directory(session).ok_or("Session directory is unavailable")?;
        let permit = diff_reader_permit()?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            crate::app::local_diff::read_comparison(&directory, file.as_deref(), source, base.as_deref()).map_err(|error| error.to_string())
        }).await.map_err(|error| format!("Diff reader stopped: {error}"))?
    }
    pub async fn local_diff_contents(&self, session: &str, file: String, source: crate::app::local_diff::Source, revision: String) -> Result<crate::app::local_diff::FullFiles, String> {
        self.comparison_diff_contents(session, file, source, None, revision).await
    }
    pub async fn comparison_diff_contents(&self, session: &str, file: String, source: crate::app::local_diff::Source, base: Option<String>, revision: String) -> Result<crate::app::local_diff::FullFiles, String> {
        let directory = self.snapshot().script_directory(session).ok_or("Session directory is unavailable")?;
        let permit = diff_reader_permit()?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            crate::app::local_diff::contents_comparison(&directory, &file, source, base.as_deref(), &revision).map_err(|error| error.to_string())
        }).await.map_err(|error| format!("Diff reader stopped: {error}"))?
    }
    pub async fn agent_activity(
        &self,
        session: &str,
        cursor: Option<String>,
        older: bool,
    ) -> Result<crate::agents::codex::tooling::Reply, String> {
        let state = self.snapshot();
        let source = state
            .history_source(session)
            .ok_or("Session history is unavailable")?;
        if !state.preferences.applications.enabled(source.client) {
            return Err("This application is hidden in settings".into());
        }
        let permit = tool_reader_permit()?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            crate::agents::codex::tooling::read(&source, cursor.as_deref(), older)
                .map_err(|error| format!("{error:#}"))
        })
        .await
        .map_err(|error| format!("Tool journal reader stopped: {error}"))?
    }
    pub async fn agent_activity_detail(
        &self,
        session: &str,
        item: String,
        section: String,
        offset: usize,
    ) -> Result<crate::agents::codex::tooling::Detail, String> {
        let state = self.snapshot();
        let source = state
            .history_source(session)
            .ok_or("Session history is unavailable")?;
        if !state.preferences.applications.enabled(source.client) {
            return Err("This application is hidden in settings".into());
        }
        let permit = tool_reader_permit()?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            crate::agents::codex::tooling::detail(&source, &item, &section, offset)
                .map_err(|error| format!("{error:#}"))
        })
        .await
        .map_err(|error| format!("Tool detail reader stopped: {error}"))?
    }
    pub async fn scripts(&self, session: &str) -> Result<crate::app::session_scripts::Listing, String> {
        let state = self.snapshot();
        let directory = state.script_directory(session).ok_or("Session directory is unavailable")?;
        tokio::task::spawn_blocking(move || crate::app::session_scripts::read(&directory)).await
            .map_err(|error| format!("Script discovery failed: {error}"))?
    }
    pub async fn script(&self, client: HistoryClient, request: crate::app::script_runner::Request) -> Result<crate::app::script_runner::Reply, String> {
        let (reply, result) = tokio::sync::oneshot::channel();
        self.enqueue(Command::Script { client, request, reply }).await?;
        tokio::time::timeout(std::time::Duration::from_secs(15), result).await
            .map_err(|_| "Script command timed out".to_owned())?
            .map_err(|_| "Monitor stopped".to_owned())?
    }
    pub fn snapshot(&self) -> Arc<State> {
        self.state.borrow().clone()
    }
    pub fn subscribe_updates(&self) -> Updates {
        Updates::new(self)
    }
    pub fn subscribe(&self) -> super::updates::Replica {
        super::updates::Replica::new(self)
    }
    pub fn send(&self, command: Command) -> Result<(), String> {
        self.tx
            .try_send(command)
            .map_err(|e| format!("Monitor queue unavailable: {e}"))
    }
    pub fn publish_from_worker(&self, command: Command) -> Result<(), String> {
        self.tx
            .blocking_send(command)
            .map_err(|_| "Monitor stopped".into())
    }
    pub async fn enqueue(&self, command: Command) -> Result<(), String> {
        self.tx
            .send(command)
            .await
            .map_err(|_| "Monitor stopped".into())
    }
    pub fn submit(&self, session: &Session, response: Response) -> Result<(), String> {
        self.send(Command::Submit {
            session: Box::new(session.clone()),
            response,
        })
    }
    pub fn open(&self, session: &Session) {
        let _ = self.send(Command::Open(session.key()));
    }
}

fn diff_reader_permit() -> Result<tokio::sync::OwnedSemaphorePermit, String> {
    static READERS: std::sync::OnceLock<std::sync::Arc<tokio::sync::Semaphore>> = std::sync::OnceLock::new();
    READERS.get_or_init(|| std::sync::Arc::new(tokio::sync::Semaphore::new(2)))
        .clone().try_acquire_owned().map_err(|_| "Diff reader is busy. Try again.".into())
}

fn tool_reader_permit() -> Result<tokio::sync::OwnedSemaphorePermit, String> {
    static READERS: std::sync::OnceLock<std::sync::Arc<tokio::sync::Semaphore>> = std::sync::OnceLock::new();
    READERS.get_or_init(|| std::sync::Arc::new(tokio::sync::Semaphore::new(4)))
        .clone().try_acquire_owned().map_err(|_| "Activity reader is busy. Try refreshing.".into())
}
