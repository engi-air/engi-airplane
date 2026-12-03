//! Confirmed human input belongs to the same bounded activity timeline as agent output.
use super::*;
use crate::domain::session_activity::{MessageRole, SessionActivity, SessionMessage};

#[derive(Default)]
pub(super) struct PendingInputs {
    messages: HashMap<String, (String, SessionMessage)>,
    answers: HashMap<String, (String, Approval, SessionMessage)>,
}
impl PendingInputs {
    pub fn message(&mut self, id: &str, session: &str, text: String) {
        self.messages.insert(
            id.into(),
            (session.into(), entry(format!("monitor-input:{id}"), text)),
        );
    }
    pub fn message_with_images(
        &mut self,
        id: &str,
        session: &str,
        text: String,
        images: Vec<crate::domain::media::Image>,
    ) {
        self.message(id, session, text);
        if let Some((_, message)) = self.messages.get_mut(id) {
            message.images = images;
        }
    }
    pub fn message_result(
        &mut self,
        id: &str,
        session: &str,
        succeeded: bool,
    ) -> Option<SessionMessage> {
        let (key, message) = self.messages.remove(id)?;
        (succeeded && key == session).then_some(message)
    }
    pub fn automatic(&mut self, session: &Session) {
        let message = super::auto_allow::answer(session);
        self.answers.insert(
            message.id.clone(),
            (session.key(), session.approval().unwrap().clone(), message),
        );
    }
    pub fn answer(&mut self, session: &Session, response: &Response) {
        // Permission decisions are controls, not conversation messages.
        let Response::Answers(answers) = response else {
            return;
        };
        let Some(key) = session.approval_key() else {
            return;
        };
        let Some(approval) = session.approval() else {
            return;
        };
        let question_replies: Vec<_> = session
            .interaction()
            .questions
            .iter()
            .map(|question| {
                let answer = if question.secret {
                    "[Private answer]".to_owned()
                } else {
                    answers
                        .get(&question.id)
                        .map(|values| values.join(", "))
                        .unwrap_or_default()
                };
                crate::domain::history::QuestionReply {
                    question: question.title.clone(),
                    answer,
                }
            })
            .collect();
        let text = question_replies
            .iter()
            .map(|reply| format!("{}\n{}", reply.question, reply.answer))
            .collect::<Vec<_>>()
            .join("\n\n");
        if !text.is_empty() {
            let mut message = entry(format!("monitor-answer:{key}"), text);
            message.question_replies = question_replies;
            self.answers
                .insert(key.clone(), (session.key(), approval.clone(), message));
        }
    }
    pub fn answer_result(
        &mut self,
        session: &str,
        approval: &Approval,
        delivery: &crate::agents::interaction::Delivery,
    ) -> Option<SessionMessage> {
        let key = self
            .answers
            .iter()
            .find(|(_, (key, ticket, _))| key == session && ticket == approval)
            .map(|(key, _)| key.clone())?;
        if *delivery == crate::agents::interaction::Delivery::Uncertain {
            return None;
        }
        let (_, _, message) = self.answers.remove(&key)?;
        (*delivery == crate::agents::interaction::Delivery::Confirmed).then_some(message)
    }
    pub fn retain(&mut self, state: &State) {
        self.messages.retain(|id, _| {
            state
                .message_sends
                .get(id)
                .is_some_and(|send| send.status == MessageStatus::Sending)
        });
        // Bound unresolved delivery tickets; losing a ticket never invents a successful reply.
        self.answers
            .retain(|_, (key, _, _)| state.sessions.iter().any(|session| session.key() == *key));
        if self.answers.len() > 256 {
            self.answers.clear();
        }
    }
}
fn entry(id: String, text: String) -> SessionMessage {
    let time = crate::domain::session_activity::now();
    SessionMessage {
        question_replies: vec![],
        id,
        started_at: time,
        updated_at: time,
        role: MessageRole::User,
        text,
        images: vec![],
    }
}

pub(super) fn record(
    discovered: &mut [Session],
    sources: &mut HashMap<&'static str, Vec<Session>>,
    key: &str,
    message: SessionMessage,
) {
    if message.id.starts_with("monitor-auto-allow:") {
        return;
    }
    for session in discovered
        .iter_mut()
        .chain(sources.values_mut().flatten())
        .filter(|session| session.key() == key)
    {
        let echoed = session
            .activities
            .iter_mut()
            .find_map(|activity| match activity {
                SessionActivity::Message(existing) if is_echo(existing, &message) => Some(existing),
                _ => None,
            });
        if let Some(existing) = echoed {
            if existing.images.is_empty() {
                existing.images = message.images.clone();
            }
        } else {
            session.upsert_activity(SessionActivity::Message(message.clone()));
        }
    }
}

fn is_echo(existing: &SessionMessage, local: &SessionMessage) -> bool {
    existing.role == MessageRole::User
        && !existing.id.starts_with("monitor-")
        && existing.started_at >= local.started_at
        && existing.text.trim_end() == local.text.trim_end()
        && (existing.images.is_empty() || existing.images == local.images)
}

/// Pair local acknowledgements with provider echoes one-to-one, preserving repeated inputs.
pub(super) fn reconcile_echoes(previous: &Session, incoming: &mut Session) -> Session {
    incoming.activities.retain(is_conversation_activity);
    if incoming.agent == "codex" {
        incoming.activities = crate::agents::codex::message_identity::align(
            previous,
            std::mem::take(&mut incoming.activities),
        );
    }
    let mut previous = previous.clone();
    let mut used = HashSet::new();
    previous.activities.retain(|activity| {
        if !is_conversation_activity(activity) {
            return false;
        }
        let SessionActivity::Message(local) = activity else {
            return true;
        };
        if local.role != MessageRole::User || !local.id.starts_with("monitor-") {
            return true;
        }
        let echoed = incoming
            .activities
            .iter_mut()
            .find_map(|activity| match activity {
                SessionActivity::Message(message)
                    if !used.contains(&message.id) && is_echo(message, local) =>
                {
                    if message.images.is_empty() {
                        message.images = local.images.clone();
                    }
                    Some(message.id.clone())
                }
                _ => None,
            });
        if let Some(id) = echoed {
            used.insert(id);
            false
        } else {
            true
        }
    });
    previous
}

fn is_conversation_activity(activity: &SessionActivity) -> bool {
    !matches!(activity, SessionActivity::Message(message) if message.id.starts_with("monitor-auto-allow:"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_automatic_permission_messages_are_not_carried_forward() {
        let mut previous = super::super::tests::session("one", "ticket");
        previous.upsert_activity(SessionActivity::Message(entry(
            "monitor-auto-allow:old".into(),
            "Allowed once automatically.".into(),
        )));
        let mut literal = entry("provider-user".into(), "Allowed once automatically.".into());
        literal.started_at = crate::domain::session_activity::millis(1);
        previous.upsert_activity(SessionActivity::Message(literal.clone()));
        for index in 0..3 {
            let mut incoming = super::super::tests::session("one", "ticket");
            // Old in-memory state may contain the legacy record on either side.
            incoming.upsert_activity(SessionActivity::Message(entry(
                "monitor-auto-allow:old".into(),
                "Allowed once automatically.".into(),
            )));
            let mut message = entry(format!("provider-agent-{index}"), "New reply".into());
            message.role = MessageRole::Agent;
            incoming.upsert_activity(SessionActivity::Message(message));
            let retained = reconcile_echoes(&previous, &mut incoming);
            incoming.merge_previous(&retained);
            assert!(incoming.activities.iter().all(is_conversation_activity));
            assert!(incoming.activities.iter().any(|a| a.id() == literal.id));
            previous = incoming;
        }
        let mut sources = HashMap::new();
        let mut discovered = vec![previous];
        record(
            &mut discovered,
            &mut sources,
            "codex:one",
            entry(
                "monitor-auto-allow:new".into(),
                "Allowed once automatically.".into(),
            ),
        );
        assert!(
            discovered[0]
                .activities
                .iter()
                .all(is_conversation_activity)
        );
    }
}
