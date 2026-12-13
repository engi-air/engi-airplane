use super::*;
pub struct NewConversationResult {
    pub id: String,
    pub color_error: Option<String>,
}
pub enum Command {
    CheckForUpdates { reply: tokio::sync::oneshot::Sender<Result<crate::domain::versions::Versions, String>> },
    LinearOAuth { client_id: Option<String>, reply: linear::Reply },
    LinearConnection { operation: String, token: Option<String>, reply: linear::Reply },
    LinearIssue { client: HistoryClient, session: String, identifier: Option<String>, force: bool, reply: tokio::sync::oneshot::Sender<Result<(), String>> },
    PinSession {
        session: String,
        pinned: bool,
        reply: tokio::sync::oneshot::Sender<Result<(), String>>,
    },
    ConfigureAgent { session: String, model: String, effort: Option<String>, reply: tokio::sync::oneshot::Sender<Result<(), String>> },
    ColorAgent { session: String, color: String, only_if_unset: bool, reply: tokio::sync::oneshot::Sender<Result<(), String>> },
    NameAgent { session: String, name: String, reply: tokio::sync::oneshot::Sender<Result<(), String>> },
    NewConversation {
        directory: String,
        name: Option<String>,
        color: Option<String>,
        model: Option<String>,
        reasoning: Option<String>,
        reply: tokio::sync::oneshot::Sender<Result<NewConversationResult, String>>,
    },
    Script {
        client: HistoryClient,
        request: crate::app::script_runner::Request,
        reply: tokio::sync::oneshot::Sender<Result<crate::app::script_runner::Reply, String>>,
    },
    ReloadFrontend,
    GitHub {
        operation: String,
        token: Option<String>,
        reply: tokio::sync::oneshot::Sender<Result<crate::app::github_auth::Status, String>>,
    },
    FrontendAssetsChanged {
        version: String,
        force: bool,
    },
    RepositoryAction(crate::domain::repository_action::Request),
    Repository {
        path: String,
        add: bool,
    },
    RefreshPullRequest {
        session: String,
    },
    ReadPullRequestDetails { session: String, force: bool, client: HistoryClient },
    ReadSentMessages {
        session: String,
        client: HistoryClient,
        before: Option<String>,
        reply: tokio::sync::oneshot::Sender<Result<crate::domain::history::InputPage, String>>,
    },
    ChatPageObserved {
        source: String,
        token: u64,
        page: crate::domain::history::Page,
    },
    ReadUsageResets,
    ObserveChats {
        client: HistoryClient,
        sessions: Vec<String>,
        selected: Option<String>,
    },
    ConversationHistory {
        key: HistoryKey,
        generation: u64,
        anchor: Option<String>,
        count: usize,
    },
    ResetHistory {
        key: HistoryKey,
    },
    ForgetHistory {
        client: HistoryClient,
    },
    FinishedSeen {
        completions: HashMap<String, u64>,
    },
    Observe {
        source: &'static str,
        sessions: Result<Vec<Session>, String>,
        usage: Option<crate::agents::codex::usage::Usage>,
    },
    AgentStopped {
        source: &'static str,
        error: String,
    },
    #[cfg(target_os = "linux")]
    SetAnimation(bool),
    SetApplicationEnabled {
        id: String,
        enabled: bool,
    },
    Submit {
        session: Box<Session>,
        response: Response,
    },
    RememberAutoAllow {
        session: Box<Session>,
    },
    RemoveAutoAllow {
        session: String,
        rule: String,
    },
    Interrupt {
        session: String,
    },
    Interrupted {
        session: String,
        result: Result<(), String>,
    },
    SendMessage {
        images: Vec<String>,
        id: String,
        session: String,
        text: String,
    },
    MessageSent {
        id: String,
        session: String,
        result: Result<(), String>,
    },
    Delivery {
        key: String,
        approval: Approval,
        delivery: crate::agents::interaction::Delivery,
    },
    Hook {
        key: String,
        session: Box<Session>,
        target: String,
    },
    HookGone(String),
    CancelSession {
        agent: String,
        id: String,
    },
    Passive(core::Notification),
    Refresh,
    ShowWindow,
    Open(String),
    ActivateApplication(String),
    History {
        key: HistoryKey,
        cursor: Option<String>,
        generation: u64,
    },
    HistoryObserved {
        key: HistoryKey,
        generation: u64,
        result: Result<Option<crate::agents::history::Message>, String>,
    },
    HistoryPageObserved {
        key: HistoryKey,
        generation: u64,
        page: crate::domain::history::Page,
    },
    Telegram(crate::actors::human::telegram::Event),
    TelegramObserved(crate::actors::human::telegram::Status),
    #[cfg(target_os = "macos")]
    Platform(crate::macos::bridge::PlatformCommand),
    IntegrationsObserved {
        rows: Vec<crate::domain::integrations::Row>,
        busy: bool,
        note: String,
    },
    PreferencesObserved(crate::domain::preferences::Preferences),
    Shutdown,
}
pub(crate) enum AgentCommand {
    ChatPage {
        session: Box<Session>,
        source: String,
        token: u64,
        cursor: Option<String>,
        stop_at: Option<String>,
    },
    Interrupt {
        session: Box<Session>,
    },
    Refresh,
    LiveRefresh,
    SendMessage {
        images: Vec<String>,
        id: String,
        session: Box<Session>,
        text: String,
    },
    Respond {
        session: Box<Session>,
        response: Response,
    },

}
