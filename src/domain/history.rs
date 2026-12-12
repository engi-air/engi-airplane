#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub cursor: String,
    pub started_at: Option<chrono::DateTime<chrono::Utc>>,
    pub question_replies: Vec<QuestionReply>,
    pub role: crate::domain::session_activity::MessageRole,
    pub text: String,
    pub images: Vec<crate::domain::media::Image>,
}

impl Message {
    /// Storage position without the content hash, which changes while streaming.
    pub fn storage_key(&self) -> String {
        Self::cursor_key(&self.cursor)
    }

    pub fn cursor_key(cursor: &str) -> String {
        if let Some(cursor) = cursor.strip_prefix("codex-db:")
            && let Ok(mut value) = serde_json::from_str::<serde_json::Value>(cursor)
        {
            if let Some(object) = value.as_object_mut() {
                object.remove("fingerprint");
            }
            return format!("codex-db:{value}");
        }
        let parts: Vec<_> = cursor.split(':').collect();
        if parts.len() == 5 && parts.iter().all(|part| part.parse::<u64>().is_ok()) {
            return parts[..4].join(":");
        }
        cursor.to_owned()
    }

    pub fn source_id(&self) -> Option<String> {
        let value: serde_json::Value =
            serde_json::from_str(self.cursor.strip_prefix("codex-db:")?).ok()?;
        value["item"].as_str().map(str::to_owned)
    }
}

/// Shared saved conversation. Consumers publish only their requested slices.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackedChat {
    pub messages: Vec<Message>,
    pub has_older: bool,
    pub loading: bool,
    pub error: Option<String>,
}

impl Default for TrackedChat {
    fn default() -> Self {
        Self {
            messages: Vec::new(),
            has_older: true,
            loading: false,
            error: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub message_id: Option<String>,
    pub images: Vec<String>,
    pub text: String,
    pub role: crate::domain::session_activity::MessageRole,
}

/// A chronological page of earlier messages. A partial page may carry a retryable error.
#[derive(Default)]
pub struct Page {
    pub messages: Vec<Message>,
    pub exhausted: bool,
    pub error: Option<String>,
}

/// Explicit question/answer boundaries; ordinary chat messages have no replies.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct QuestionReply {
    pub question: String,
    pub answer: String,
}

/// Newest-first, read-only composer history, independent of chat pagination.
#[derive(Default, Debug, serde::Serialize)]
pub struct InputPage {
    pub items: Vec<String>,
    pub cursor: Option<String>,
    pub exhausted: bool,
}
