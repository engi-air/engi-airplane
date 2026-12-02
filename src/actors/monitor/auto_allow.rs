//! Session-scoped, exact question matching. Commands never participate in a rule.
use super::*;
use crate::domain::session_activity::{MessageRole, SessionActivity, SessionMessage};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoAllowRule {
    pub id: String,
    pub question: String,
}
#[derive(Clone, Serialize, Deserialize)]
struct Fact {
    session: String,
    id: String,
    question: String,
    time: i64,
}
#[derive(Clone, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    rules: BTreeMap<String, Vec<AutoAllowRule>>,
    #[serde(default)]
    facts: Vec<Fact>,
}
pub(super) struct Store {
    saved: Saved,
    path: Option<PathBuf>,
    attempted: HashSet<String>,
    pub error: Option<String>,
}

// Legacy records remain readable for historical messages; automatic approval is disabled.
pub const ENABLED: bool = false;

pub fn canonical(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
pub fn context(session: &Session) -> Option<String> {
    use sha2::{Digest, Sha256};
    let approval = session.approval()?;
    let bytes = serde_json::to_vec(&(
        session.key(),
        &approval.id,
        &approval.body,
        approval.expires,
        approval.can_allow,
        session.interaction(),
    ))
    .ok()?;
    Some(format!("{:x}", Sha256::digest(bytes)))
}
pub fn eligible(session: &Session) -> bool {
    session
        .approval()
        .is_some_and(|a| !canonical(&a.body).is_empty() && a.body.len() <= 16_000)
        && session.interaction().questions.is_empty()
        && session
            .interaction()
            .actions
            .iter()
            .any(|a| a.id == "allow" && a.detail.is_empty())
}
impl Store {
    pub async fn load() -> Self {
        #[cfg(test)]
        let path: Option<PathBuf> = None;
        #[cfg(not(test))]
        let path = Some(core::state_home().join("auto-allow.json"));
        let source = path.clone();
        let result = tokio::task::spawn_blocking(move || -> anyhow::Result<Saved> {
            let Some(path) = source else {
                return Ok(Saved::default());
            };
            if !path.exists() {
                return Ok(Saved::default());
            }
            use std::io::Read;
            let mut bytes = Vec::new();
            std::fs::File::open(path)?
                .take(4 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)?;
            anyhow::ensure!(
                bytes.len() <= 4 * 1024 * 1024,
                "Auto allow settings are too large"
            );
            let mut saved: Saved = serde_json::from_slice(&bytes)?;
            for rules in saved.rules.values_mut() {
                for rule in rules.iter_mut() {
                    rule.id = canonical(&rule.question);
                }
                rules.retain(|rule| !rule.id.is_empty());
                rules.sort_by(|a, b| a.id.cmp(&b.id));
                rules.dedup_by(|a, b| a.id == b.id);
            }
            Ok(saved)
        })
        .await;
        let (saved, error) = match result {
            Ok(Ok(saved)) => (saved, None),
            _ => (
                Saved::default(),
                Some(
                    "Could not load auto allow settings. Automatic approvals are disabled.".into(),
                ),
            ),
        };
        Self {
            saved,
            path,
            attempted: HashSet::new(),
            error,
        }
    }
    pub fn rules(&self) -> BTreeMap<String, Vec<AutoAllowRule>> {
        if ENABLED {
            self.saved.rules.clone()
        } else {
            BTreeMap::new()
        }
    }
    async fn commit(&mut self, next: Saved) -> bool {
        let path = self.path.clone();
        let bytes = serde_json::to_vec(&next);
        let result = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
            let Some(path) = path else { return Ok(()) };
            let bytes = bytes?;
            anyhow::ensure!(
                bytes.len() <= 4 * 1024 * 1024,
                "Auto allow settings are too large"
            );
            let parent = path.parent().unwrap();
            std::fs::create_dir_all(parent)?;
            use std::{io::Write, os::unix::fs::PermissionsExt};
            let mut file = tempfile::NamedTempFile::new_in(parent)?;
            file.as_file()
                .set_permissions(std::fs::Permissions::from_mode(0o600))?;
            file.write_all(&bytes)?;
            file.as_file().sync_all()?;
            file.persist(path)?;
            Ok(())
        })
        .await;
        if matches!(result, Ok(Ok(()))) {
            self.saved = next;
            self.error = None;
            true
        } else {
            self.error = Some("Could not save auto allow settings. Try again.".into());
            false
        }
    }
    pub async fn remember(&mut self, session: &Session) -> bool {
        if !eligible(session) {
            return false;
        }
        self.attempted.remove(&context(session).unwrap());
        let question = session.approval().unwrap().body.clone();
        let id = canonical(&question);
        let mut next = self.saved.clone();
        let rules = next.rules.entry(session.key()).or_default();
        if rules.iter().any(|r| r.id == id) {
            return if self.error.is_some() {
                self.commit(next).await
            } else {
                true
            };
        }
        if rules.len() >= 128 {
            self.error = Some("This session already has 128 auto allow rules.".into());
            return false;
        }
        rules.push(AutoAllowRule { id, question });
        self.commit(next).await
    }
    pub async fn remove(&mut self, session: &str, id: &str) {
        let mut next = self.saved.clone();
        if let Some(rules) = next.rules.get_mut(session) {
            rules.retain(|r| r.id != id);
        }
        next.rules.retain(|_, rules| !rules.is_empty());
        self.commit(next).await;
    }
    pub fn matches(&self, session: &Session) -> bool {
        eligible(session)
            && self.saved.rules.get(&session.key()).is_some_and(|rules| {
                rules
                    .iter()
                    .any(|r| r.id == canonical(&session.approval().unwrap().body))
            })
    }
    pub fn dispatch(
        &mut self,
        state: &mut State,
        agents: &HashMap<&'static str, mpsc::Sender<AgentCommand>>,
        inputs: &mut input_history::PendingInputs,
    ) {
        if !ENABLED || self.error.is_some() {
            return;
        }
        for session in &state.sessions {
            if !session.authoritative()
                || !state.preferences.applications.enabled(session.client)
                || !session.approval().is_some_and(|a| a.expires > now())
                || !self.matches(session)
            {
                continue;
            }
            let key = session.approval_key().unwrap();
            let identity = context(session).unwrap();
            if self.attempted.contains(&identity)
                || state.submissions.contains_key(&key)
                || self
                    .saved
                    .facts
                    .iter()
                    .any(|f| f.id == format!("monitor-auto-allow:{identity}"))
            {
                continue;
            }
            self.attempted.insert(identity);
            let response = Response::Action("allow".into());
            if let Some(hook) = state.hooks.get_mut(&session.approval().unwrap().id) {
                if hook.decision.is_none() {
                    inputs.automatic(session);
                    hook.decision = Some(response);
                    state.submissions.insert(key, Submission::Sending);
                }
            } else if let Some(agent) = agents.get(session.agent) {
                match agent.try_reserve() {
                    Ok(permit) => {
                        inputs.automatic(session);
                        state.submissions.insert(key, Submission::Sending);
                        permit.send(AgentCommand::Respond {
                            session: Box::new(session.clone()),
                            response,
                        });
                    }
                    Err(_) => {
                        state.submissions.insert(
                            key,
                            Submission::Failed(
                                "Agent queue is busy. Answer manually or try again.".into(),
                            ),
                        );
                    }
                }
            }
        }
    }
    pub async fn confirmed(&mut self, session: &str, message: &SessionMessage) {
        if !message.id.starts_with("monitor-auto-allow:") {
            return;
        }
        if self.saved.facts.iter().any(|fact| fact.id == message.id) {
            return;
        }
        let mut next = self.saved.clone();
        next.facts.push(Fact {
            session: session.into(),
            id: message.id.clone(),
            question: message
                .question_replies
                .first()
                .map(|r| r.question.clone())
                .unwrap_or_default(),
            time: message.started_at.timestamp_millis(),
        });
        if next.facts.len() > 2048 {
            next.facts.drain(..next.facts.len() - 2048);
        }
        self.commit(next).await;
    }
    pub fn restore(&self, session: &mut Session) {
        // A confirmed ticket must not reappear as actionable after a monitor restart.
        if let Some(identity) = context(session)
            && self.saved.facts.iter().any(|f| {
                f.session == session.key() && f.id == format!("monitor-auto-allow:{identity}")
            })
            && let Some(approval) = session.approval().cloned()
        {
            session.settle_request(
                &approval,
                crate::domain::session_activity::RequestStatus::Answered,
            );
            if session.activity == Activity::Confirmation {
                session.activity = Activity::Working;
            }
        }
        for fact in self
            .saved
            .facts
            .iter()
            .filter(|f| f.session == session.key())
            .rev()
            .take(30)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
        {
            session.upsert_activity(SessionActivity::Message(automatic_message(
                fact.id.clone(),
                fact.question.clone(),
                fact.time,
            )));
        }
    }
}
fn automatic_message(id: String, question: String, time: i64) -> SessionMessage {
    SessionMessage {
        id,
        started_at: crate::domain::session_activity::millis(time),
        updated_at: crate::domain::session_activity::millis(time),
        role: MessageRole::User,
        text: format!("{question}\nAllowed once automatically."),
        images: vec![],
        question_replies: vec![crate::domain::history::QuestionReply {
            question,
            answer: "Allowed once automatically.".into(),
        }],
    }
}
pub(super) fn answer(session: &Session) -> SessionMessage {
    automatic_message(
        format!("monitor-auto-allow:{}", context(session).unwrap()),
        session.approval().unwrap().body.clone(),
        crate::domain::session_activity::now().timestamp_millis(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonicalization_is_exact_except_case_and_unicode_whitespace() {
        assert_eq!(
            canonical("  Allow\n THIS\u{a0}question?  "),
            "allow this question?"
        );
        assert_ne!(canonical("Allow 12 files?"), canonical("Allow 13 files?"));
        assert_ne!(canonical("Allow /dev/a?"), canonical("Allow /dev/b?"));
        assert_ne!(canonical("Allow?"), canonical("Allow!"));
    }
    #[tokio::test]
    async fn saved_rules_cannot_dispatch_after_auto_allow_removal() {
        let mut store = Store::load().await;
        let session = super::super::tests::session("saved-rule", "ticket");
        assert!(store.remember(&session).await);
        assert!(store.matches(&session));
        assert!(store.rules().is_empty());
        let (sender, mut receiver) = mpsc::channel(1);
        let agents = HashMap::from([(session.agent, sender)]);
        let mut state = State::default();
        state.sessions.push(session);
        store.dispatch(
            &mut state,
            &agents,
            &mut input_history::PendingInputs::default(),
        );
        assert!(receiver.try_recv().is_err());
        assert!(state.submissions.is_empty());
        assert!(state.sessions[0].approval().is_some());
    }
    #[tokio::test]
    async fn failed_rule_persistence_never_enables_automation() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("not-a-directory");
        std::fs::write(&file, b"test").unwrap();
        let mut store = Store::load().await;
        store.path = Some(file.join("auto.json"));
        let s = super::super::tests::session("one", "ticket");
        assert!(!store.remember(&s).await);
        assert!(!store.matches(&s));
        assert!(store.error.is_some());
    }
    #[tokio::test]
    async fn rules_and_confirmed_facts_survive_save_reload_and_removal() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("auto.json");
        let mut store = Store::load().await;
        store.path = Some(path.clone());
        let s = super::super::tests::session("one", "ticket");
        assert!(store.remember(&s).await);
        assert!(store.matches(&s));
        assert!(!store.matches(&super::super::tests::session("other", "ticket")));
        let msg = answer(&s);
        store.confirmed(&s.key(), &msg).await;
        let saved: Saved = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.facts.len(), 1);
        assert_eq!(saved.rules[&s.key()].len(), 1);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let loaded = Store {
            saved,
            path: Some(path),
            attempted: HashSet::new(),
            error: None,
        };
        let mut session = s.clone();
        loaded.restore(&mut session);
        assert!(session.approval().is_none());
        assert!(
            session
                .activities
                .iter()
                .any(|a| matches!(a,SessionActivity::Message(m) if m.id==msg.id))
        );
        store
            .remove(&s.key(), &canonical(&s.approval().unwrap().body))
            .await;
        assert!(!store.matches(&s));
    }
}
