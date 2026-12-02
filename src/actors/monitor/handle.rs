use super::*;
#[derive(Clone)]
pub struct Handle {
    pub(crate) tx: mpsc::Sender<Command>,
    pub(crate) updates: Option<tokio::sync::broadcast::WeakSender<Arc<StateDiff>>>,
    pub(crate) state: watch::Receiver<Arc<State>>,
}
impl Handle {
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
