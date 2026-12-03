//! Cached, platform-neutral pull request footer data. No Git or network I/O.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Repository {
    pub directory: PathBuf,
    pub branch: String,
}
impl Repository {
    pub fn session(session: &super::session::Session) -> Option<Self> {
        let branch = session.git_branch.as_ref()?;
        if branch.is_empty() || branch.starts_with("HEAD · ") {
            return None;
        }
        Some(Self {
            directory: session.working_directory().to_owned(),
            branch: branch.clone(),
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Review {
    Waiting,
    Missing,
    Approved,
    Changes,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalDiff {
    pub ahead: u64,
    pub added: u64,
    pub removed: u64,
}
/// GitHub-rendered Markdown is sanitized by the web renderer before display.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub author: String,
    pub created_at: String,
    pub updated_at: String,
    pub html: String,
    pub additions: u64,
    pub deletions: u64,
    pub changed_files: u64,
    pub comments: Vec<Comment>,
    #[serde(default)]
    pub requested_reviewers: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    pub id: String,
    pub kind: String,
    pub author: String,
    pub created_at: String,
    pub url: String,
    pub html: String,
    pub state: Option<String>,
    pub path: Option<String>,
    pub line: Option<u64>,
    pub diff: Option<String>,
    pub resolved: Option<bool>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullRequest {
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub ci: Option<String>,
    #[serde(default)]
    pub draft: bool,
    pub number: u64,
    pub title: String,
    pub url: String,
    pub head: String,
    /// Target branch. Older cache records may not contain it.
    #[serde(default)]
    pub base: Option<String>,
    /// Server push and newest non-author comment times, milliseconds since epoch.
    /// Retained so a local rebase can update the independent comment indicator.
    #[serde(default)]
    pub last_push_at: Option<i64>,
    #[serde(default)]
    pub last_comment_at: Option<i64>,
    pub review: Option<Review>,
    pub new_comments: Option<bool>,
    pub local_changes: Option<bool>,
    #[serde(default)]
    pub local_diff: Option<LocalDiff>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub repository: Repository,
    pub pull_request: Option<PullRequest>,
    pub checked_at: u64,
    pub loading: bool,
    pub error: Option<String>,
    pub local_error: Option<String>,
    #[serde(default)]
    pub local_changes: Option<bool>,
    #[serde(default)]
    pub local_diff: Option<LocalDiff>,
}
impl Status {
    pub fn loading(repository: Repository) -> Self {
        Self {
            repository,
            pull_request: None,
            checked_at: 0,
            loading: true,
            error: None,
            local_error: None,
            local_changes: None,
            local_diff: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConversationStatus {
    pub pull_request: Option<PullRequest>,
    pub data: Option<std::sync::Arc<Conversation>>,
    pub checked_at: u64,
    pub loading: bool,
    pub error: Option<String>,
}
