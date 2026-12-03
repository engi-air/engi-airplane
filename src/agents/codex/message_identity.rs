//! Codex assigns different IDs to a user input in the rollout and live transport.
use crate::domain::{session::Session, session_activity::*};
use std::collections::{HashSet, VecDeque};

fn mirrored_user_message(left: &SessionMessage, right: &SessionMessage) -> bool {
    let canonical = |id: &str| id.starts_with("rollout-message:msg_");
    let live = |id: &str| {
        id.strip_prefix("rollout-message:").is_some_and(|id| {
            id.len() == 36
                && id.bytes().enumerate().all(|(index, byte)| {
                    if matches!(index, 8 | 13 | 18 | 23) {
                        byte == b'-'
                    } else {
                        byte.is_ascii_hexdigit()
                    }
                })
        })
    };
    left.role == MessageRole::User
        && right.role == MessageRole::User
        && ((canonical(&left.id) && live(&right.id)) || (live(&left.id) && canonical(&right.id)))
        && left.text.trim_end() == right.text.trim_end()
        && (left.images.is_empty() || right.images.is_empty() || left.images == right.images)
        && (left.started_at - right.started_at)
            .num_milliseconds()
            .abs()
            <= 1000
}

/// Keep the first visible identity. Reserve exact matches before pairing aliases
/// one-to-one, so repeated identical inputs remain separate messages.
pub(crate) fn align(
    previous: &Session,
    incoming: impl IntoIterator<Item = SessionActivity>,
) -> VecDeque<SessionActivity> {
    let mut incoming: VecDeque<_> = incoming.into_iter().collect();
    let mut used: HashSet<_> = incoming.iter().map(|a| a.id().to_owned()).collect();
    for activity in &mut incoming {
        let SessionActivity::Message(message) = activity else {
            continue;
        };
        if previous.activities.iter().any(|a| a.id() == message.id) {
            continue;
        }
        let candidate = previous
            .activities
            .iter()
            .filter_map(|activity| match activity {
                SessionActivity::Message(old)
                    if !used.contains(&old.id) && mirrored_user_message(old, message) =>
                {
                    Some(old)
                }
                _ => None,
            })
            .min_by_key(|old| {
                (old.started_at - message.started_at)
                    .num_milliseconds()
                    .abs()
            });
        if let Some(old) = candidate {
            used.insert(old.id.clone());
            message.id = old.id.clone();
            message.started_at = old.started_at;
            if message.images.is_empty() {
                message.images = old.images.clone();
            }
        }
    }
    incoming
}

#[cfg(test)]
mod tests {
    use super::*;
    const LIVE: &str = "rollout-message:01a22bb7-7a90-7401-89b6-14c7b205f9c9";
    const CANONICAL: &str = "rollout-message:msg_01a22bb7-7a90-7401-89b6-14dbd132bcea";
    fn message(id: &str, time: i64) -> SessionActivity {
        SessionActivity::Message(SessionMessage {
            id: id.into(),
            started_at: millis(time),
            updated_at: millis(time),
            role: MessageRole::User,
            text: "Same question".into(),
            images: vec![],
            question_replies: vec![],
        })
    }
    fn session() -> Session {
        Session {
            agent: "codex",
            id: "identity".into(),
            title: "Identity".into(),
            cwd: Default::default(),
            workspace: None,
            git_branch: None,
            model: None,
            model_display_name: None,
            reasoning_effort: None,
            updated_at: 0,
            client: Default::default(),
            activity: Default::default(),
            target: None,
            connection: Default::default(),
            activities: Default::default(),
        }
    }
    #[test]
    fn input_mirrors_preserve_attachments_when_one_transport_omits_them() {
        let url = crate::agents::codex::images::fixture()["payload"]["output"][0]["image_url"].clone();
        let images = crate::agents::codex::images::input_images(&serde_json::json!([url]));
        for (first, second) in [(CANONICAL, LIVE), (LIVE, CANONICAL)] {
            let mut session = session();
            let mut original = message(first, 1000);
            if let SessionActivity::Message(input) = &mut original {
                input.text.push('\n');
                input.images = images.clone();
            }
            session.upsert_activity(original);
            session.observe_activities(align(&session, [message(second, 1002)]));
            assert_eq!(session.activities.len(), 1);
            let SessionActivity::Message(input) = &session.activities[0] else { panic!("expected user input") };
            assert_eq!(input.images, images);
            let mut distinct = message(second, 1003);
            if let SessionActivity::Message(input) = &mut distinct {
                input.images = images.clone();
                input.images[0].id.push_str("-different");
            }
            assert_eq!(align(&session, [distinct])[0].id(), second);
        }
    }

    #[test]
    fn rollout_and_live_input_keep_one_identity_in_either_arrival_order() {
        for (first, second) in [(CANONICAL, LIVE), (LIVE, CANONICAL)] {
            let mut session = session();
            session.upsert_activity(message(first, 1000));
            let incoming = align(&session, [message(second, 1002)]);
            session.observe_activities(incoming);
            assert_eq!(session.activities.len(), 1);
            assert_eq!(session.activities[0].id(), first);
            assert_eq!(session.activities[0].started_at(), millis(1000));
        }
    }
    #[test]
    fn exact_matches_are_reserved_and_repeated_inputs_pair_one_to_one() {
        let mut session = session();
        session.upsert_activity(message(CANONICAL, 1000));
        let other = "rollout-message:msg_second";
        session.upsert_activity(message(other, 1010));
        let incoming = align(&session, [message(LIVE, 1012), message(CANONICAL, 1000)]);
        assert_eq!(incoming[0].id(), other);
        assert_eq!(incoming[1].id(), CANONICAL);
        let second_live = "rollout-message:01a22bb7-7a90-7401-89b6-14c7b205f9c8";
        let incoming = align(&session, [message(LIVE, 1002), message(second_live, 1012)]);
        assert_eq!(incoming[0].id(), CANONICAL);
        assert_eq!(incoming[1].id(), other);
    }
    #[test]
    fn distant_and_same_source_messages_remain_distinct() {
        let mut session = session();
        session.upsert_activity(message(CANONICAL, 1000));
        for next in [
            message(LIVE, 3000),
            message("rollout-message:msg_other", 1002),
        ] {
            let id = next.id().to_owned();
            assert_eq!(align(&session, [next])[0].id(), id);
        }
    }

    #[test]
    fn source_changes_do_not_resurrect_the_previous_identity() {
        let mut previous = session();
        previous.upsert_activity(message(LIVE, 1002));
        let mut incoming = session();
        incoming.activities = align(&previous, [message(CANONICAL, 1000)]);
        incoming.merge_previous(&previous);
        assert_eq!(incoming.activities.len(), 1);
        assert_eq!(incoming.activities[0].id(), LIVE);
        let activities = align(&incoming, [message(LIVE, 1002)]);
        incoming.observe_activities(activities);
        assert_eq!(incoming.activities.len(), 1);
    }
}
