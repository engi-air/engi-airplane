//! Reviewable worktree operation state. Execution inputs never contain a plan body.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct File {
    pub path: String,
    pub status: String,
    pub old_path: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub id: String,
    pub title: String,
    pub destructive: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub id: String,
    pub candidate: String,
    pub operation: String,
    pub title: String,
    pub path: String,
    pub branch: Option<String>,
    pub head: String,
    pub remote_branch: Option<String>,
    pub origin_head: Option<String>,
    pub warnings: Vec<String>,
    pub files: Vec<File>,
    pub choices: Vec<Choice>,
    pub message_required: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operation_id: Option<String>,
    pub phase: String,
    pub plan: Option<Preview>,
    pub message: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    ReadyPullRequest {
        id: String,
        url: String,
    },
    Leave {
        session: String,
    },
    Rename {
        id: String,
        session: String,
        name: String,
    },
    Start {
        #[serde(default)]
        images: Vec<String>,
        candidate: String,
        message: String,
    },
    Plan {
        candidate: String,
        operation: String,
    },
    Confirm {
        id: String,
        option: String,
        #[serde(default)]
        message: String,
    },
    Cancel,
    Refresh {
        candidate: String,
    },
    ResumeSession {
        session: String,
        #[serde(default)]
        message: Option<String>,
        #[serde(default)]
        images: Vec<String>,
    },
    OpenSession {
        session: String,
        target: String,
    },
    Open {
        candidate: String,
        target: String,
    },
}
