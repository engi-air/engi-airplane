//! Read earlier conversation messages on demand, with append-stable transcript cursors.
use anyhow::{Context, Result};
use serde_json::Value;
use std::{
    collections::hash_map::DefaultHasher,
    fs::File,
    hash::{Hash, Hasher},
    io::{BufRead, BufReader, Read, Seek, SeekFrom},
    os::unix::fs::MetadataExt,
    path::Path,
};

pub use crate::domain::history::Message;
use crate::domain::{history::Anchor, session_activity::MessageRole};
pub struct Record {
    pub question_replies: Vec<crate::domain::history::QuestionReply>,
    pub text: String,
    pub kind: u8,
    pub role: MessageRole,
    pub images: Vec<crate::domain::media::Image>,
}
fn hash(text: &str) -> u64 {
    let mut hash = DefaultHasher::new();
    text.hash(&mut hash);
    hash.finish()
}
pub(crate) fn record_hash(record: &Record) -> u64 {
    let text = if record.role == MessageRole::User {
        record.text.trim_end()
    } else {
        &record.text
    };
    if record.images.is_empty() {
        return hash(text);
    }
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    for image in &record.images {
        image.id.hash(&mut hasher);
    }
    hasher.finish()
}
pub(crate) fn matches_anchor(text: &str, anchor: &str) -> bool {
    text.trim_end() == anchor.trim_end()
        || crate::agents::tracking::text(text).trim_end() == anchor.trim_end()
}
pub(crate) fn matches_record_anchor(record: &Record, anchor: &Anchor) -> bool {
    record.role == anchor.role
        && matches_anchor(&record.text, &anchor.text)
        && (anchor.images.is_empty()
            || record
                .images
                .iter()
                .map(|image| &image.id)
                .eq(anchor.images.iter()))
}
fn cursor(metadata: &std::fs::Metadata, offset: u64, record: &Record) -> String {
    format!(
        "{}:{}:{}:{}:{}",
        metadata.dev(),
        metadata.ino(),
        offset,
        record.kind,
        record_hash(record)
    )
}
fn decode(cursor: &str, metadata: &std::fs::Metadata) -> Result<(u64, u8, u64)> {
    let parts = cursor
        .split(':')
        .map(str::parse::<u64>)
        .collect::<std::result::Result<Vec<_>, _>>()?;
    anyhow::ensure!(
        parts.len() == 5 && parts[0] == metadata.dev() && parts[1] == metadata.ino(),
        "Transcript changed; reopen the session to reload history"
    );
    Ok((parts[2], parts[3] as u8, parts[4]))
}

/// Reads backward in chunks; large tool records are skipped without loading them.
pub fn jsonl(
    path: &Path,
    before: Option<&str>,
    anchor: Option<&str>,
    parse: fn(&Value) -> Option<Record>,
) -> Result<Option<Message>> {
    let anchor = anchor.map(|text| Anchor {
        message_id: None,
        images: vec![],
        text: text.to_owned(),
        role: MessageRole::Agent,
    });
    jsonl_from(path, before, anchor.as_ref(), parse)
}

pub fn jsonl_from(
    path: &Path,
    before: Option<&str>,
    anchor: Option<&Anchor>,
    parse: fn(&Value) -> Option<Record>,
) -> Result<Option<Message>> {
    let mut file = File::open(path).context("No session transcript available")?;
    let metadata = file.metadata()?;
    let mut position = metadata.len();
    let mut previous = None;
    let mut found_anchor = anchor.is_none_or(|a| a.text.is_empty() && a.images.is_empty());
    if let Some(before) = before {
        let (offset, kind, hash) = decode(before, &metadata)?;
        anyhow::ensure!(offset < metadata.len(), "Transcript was truncated");
        file.seek(SeekFrom::Start(offset))?;
        let mut line = Vec::new();
        BufReader::new((&mut file).take(crate::agents::codex::images::MAX_RECORD as u64 + 1))
            .read_until(b'\n', &mut line)?;
        let record = serde_json::from_slice::<Value>(&line)
            .ok()
            .and_then(|value| parse(&value));
        anyhow::ensure!(
            record
                .as_ref()
                .is_some_and(|record| record.kind == kind && self::record_hash(record) == hash),
            "Transcript changed; reopen the session to reload history"
        );
        position = offset;
        previous = Some((kind, hash));
        found_anchor = true;
    }
    let mut end = position;
    while position > 0 {
        let start = position.saturating_sub(65536);
        file.seek(SeekFrom::Start(start))?;
        let mut chunk = vec![0; (position - start) as usize];
        file.read_exact(&mut chunk)?;
        for index in (0..chunk.len()).rev() {
            if chunk[index] != b'\n' {
                continue;
            }
            let line_start = start + index as u64 + 1;
            if let Some((message, started_at)) = read_record(&mut file, line_start, end, parse)?
                && let Some(result) = select(
                    &metadata,
                    line_start,
                    message,
                    started_at,
                    &mut previous,
                    &mut found_anchor,
                    anchor,
                )
            {
                return Ok(Some(result));
            }
            end = line_start - 1;
        }
        position = start;
    }
    if let Some((message, started_at)) = read_record(&mut file, 0, end, parse)?
        && let Some(result) = select(
            &metadata,
            0,
            message,
            started_at,
            &mut previous,
            &mut found_anchor,
            anchor,
        )
    {
        return Ok(Some(result));
    }
    anyhow::ensure!(
        found_anchor,
        "Current message is not available in the transcript yet"
    );
    Ok(None)
}
fn read_record(
    file: &mut File,
    start: u64,
    end: u64,
    parse: fn(&Value) -> Option<Record>,
) -> Result<Option<(Record, Option<chrono::DateTime<chrono::Utc>>)>> {
    if end <= start || end - start > crate::agents::codex::images::MAX_RECORD as u64 {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(start))?;
    let mut line = vec![0; (end - start) as usize];
    file.read_exact(&mut line)?;
    Ok(serde_json::from_slice::<Value>(&line)
        .ok()
        .and_then(|value| {
            let started_at = crate::domain::session_activity::timestamp(&value["timestamp"]);
            parse(&value).map(|record| (record, started_at))
        })
        .filter(|(record, _)| !record.text.trim().is_empty() || !record.images.is_empty()))
}
fn select(
    metadata: &std::fs::Metadata,
    offset: u64,
    record: Record,
    started_at: Option<chrono::DateTime<chrono::Utc>>,
    previous: &mut Option<(u8, u64)>,
    found: &mut bool,
    anchor: Option<&Anchor>,
) -> Option<Message> {
    let fingerprint = record_hash(&record);
    if previous.is_some_and(|(kind, hash)| {
        ((kind == 0 && record.kind == 1)
            || (kind == 1 && record.kind == 0)
            || (kind == 5 && record.kind == 6)
            || (kind == 6 && record.kind == 5))
            && hash == fingerprint
    }) {
        return None;
    }
    *previous = Some((record.kind, fingerprint));
    if !*found {
        if anchor.is_some_and(|anchor| matches_record_anchor(&record, anchor)) {
            *found = true;
        }
        return None;
    }
    Some(Message {
        started_at,
        question_replies: record.question_replies.clone(),
        cursor: cursor(metadata, offset, &record),
        role: record.role,
        text: record.text.trim_end().to_owned(),
        images: record.images,
    })
}

pub fn codex(value: &Value) -> Option<Record> {
    codex_conversation(value).filter(|record| record.role == MessageRole::Agent)
}
pub fn codex_conversation(value: &Value) -> Option<Record> {
    let images = crate::agents::codex::images::output_images(value);
    if !images.is_empty() {
        return Some(Record {
            question_replies: vec![],
            text: "[Image]".into(),
            kind: 4,
            role: MessageRole::Agent,
            images,
        });
    }
    let payload = &value["payload"];
    if payload["channel"] == "analysis" || payload["phase"] == "analysis" {
        return None;
    }
    if value["type"] == "event_msg" && payload["type"] == "user_message" {
        return Some(Record {
            question_replies: crate::agents::codex::async_questions::user_question_replies(
                payload["message"].as_str()?,
            ),
            text: crate::agents::codex::async_questions::display_user_text(
                payload["message"].as_str()?,
            ),
            kind: 5,
            role: MessageRole::User,
            images: crate::agents::codex::images::input_images(&payload["images"]),
        });
    }
    if value["type"] == "response_item" && payload["type"] == "message" && payload["role"] == "user"
    {
        let text = payload["content"]
            .as_array()?
            .iter()
            .filter_map(|part| part["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        return Some(Record {
            question_replies: crate::agents::codex::async_questions::user_question_replies(&text),
            text: crate::agents::codex::async_questions::display_user_text(&text),
            kind: 6,
            role: MessageRole::User,
            images: crate::agents::codex::images::input_images(&payload["content"]),
        });
    }
    if value["type"] == "event_msg" && payload["type"] == "agent_message" {
        return Some(Record {
            question_replies: vec![],
            text: payload["message"].as_str()?.to_owned(),
            kind: 0,
            role: MessageRole::Agent,
            images: vec![],
        });
    }
    if value["type"] == "response_item"
        && payload["type"] == "message"
        && payload["role"] == "assistant"
    {
        return Some(Record {
            question_replies: vec![],
            text: payload["content"]
                .as_array()?
                .iter()
                .filter_map(|part| part["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            kind: 1,
            role: MessageRole::Agent,
            images: vec![],
        });
    }
    None
}
pub fn claude(value: &Value) -> Option<Record> {
    claude_conversation(value).filter(|record| record.role == MessageRole::Agent)
}
pub fn claude_conversation(value: &Value) -> Option<Record> {
    if value["isSidechain"] != true && value["type"] == "user" {
        let text = value["message"]["content"]
            .as_str()
            .map(str::to_owned)
            .or_else(|| {
                Some(
                    value["message"]["content"]
                        .as_array()?
                        .iter()
                        .filter(|p| p["type"] == "text")
                        .filter_map(|p| p["text"].as_str())
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            })?;
        return Some(Record {
            question_replies: vec![],
            text,
            kind: 7,
            role: MessageRole::User,
            images: vec![],
        });
    }

    if value["isSidechain"] == true || value["type"] != "assistant" {
        return None;
    }
    Some(Record {
        question_replies: vec![],
        text: value["message"]["content"]
            .as_array()?
            .iter()
            .filter(|part| part["type"] == "text")
            .filter_map(|part| part["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        kind: 2,
        role: MessageRole::Agent,
        images: vec![],
    })
}
pub fn cline(path: &Path, before: Option<&str>, anchor: Option<&str>) -> Result<Option<Message>> {
    let metadata = std::fs::metadata(path)?;
    anyhow::ensure!(
        metadata.len() <= 8 * 1024 * 1024,
        "Cline task transcript is too large"
    );
    let messages: Value = serde_json::from_reader(File::open(path)?)?;
    let messages = messages
        .as_array()
        .context("Invalid Cline task transcript")?;
    let parse = |value: &Value| -> Option<Record> {
        (value["type"] == "say"
            && matches!(value["say"].as_str(), Some("text" | "completion_result")))
        .then(|| Record {
            question_replies: vec![],
            text: value["text"].as_str().unwrap_or("").to_owned(),
            kind: 3,
            role: MessageRole::Agent,
            images: vec![],
        })
    };
    let mut end = messages.len();
    let mut found = anchor.is_none_or(str::is_empty);
    if let Some(before) = before {
        let (index, _, fingerprint) = decode(before, &metadata)?;
        let record = messages.get(index as usize).and_then(parse);
        anyhow::ensure!(
            record.is_some_and(|record| record_hash(&record) == fingerprint),
            "Cline task history changed"
        );
        end = index as usize;
        found = true;
    }
    for index in (0..end).rev() {
        let Some(record) = parse(&messages[index]).filter(|record| !record.text.trim().is_empty())
        else {
            continue;
        };
        if !found {
            if anchor.is_some_and(|anchor| matches_anchor(&record.text, anchor)) {
                found = true;
            }
            continue;
        }
        return Ok(Some(Message {
            started_at: crate::domain::session_activity::timestamp(&messages[index]["timestamp"])
                .or_else(|| crate::domain::session_activity::timestamp(&messages[index]["ts"])),
            question_replies: record.question_replies.clone(),
            cursor: cursor(&metadata, index as u64, &record),
            role: record.role,
            text: record.text.trim_end().into(),
            images: record.images,
        }));
    }
    anyhow::ensure!(
        found,
        "Current message is not available in the transcript yet"
    );
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{fs, io::Write};
    fn pair(text: &str) -> String {
        format!(
            "{}\n{}\n",
            json!({"type":"event_msg","payload":{"type":"agent_message","message":text}}),
            json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"text":text}]}})
        )
    }
    #[test]
    fn transcript_history_preserves_record_time() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("rollout.jsonl");
        let record = json!({"timestamp":"2026-01-02T03:04:05Z","type":"event_msg","payload":{"type":"agent_message","message":"Hello"}});
        fs::write(&path, format!("{record}\n")).unwrap();
        let message = jsonl(&path, None, None, codex).unwrap().unwrap();
        assert_eq!(message.started_at.unwrap().to_rfc3339(), "2026-01-02T03:04:05+00:00");
    }
    #[test]
    fn previous_messages_are_paginated_without_mirrors_and_survive_appends() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("rollout.jsonl");
        fs::write(
            &path,
            pair("Old") + &pair("Same") + &pair("Same") + &pair("Latest"),
        )
        .unwrap();
        let first = jsonl(&path, None, Some("Latest"), codex).unwrap().unwrap();
        assert_eq!(first.text, "Same");
        fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(pair("New arrival").as_bytes())
            .unwrap();
        let second = jsonl(&path, Some(&first.cursor), None, codex)
            .unwrap()
            .unwrap();
        assert_eq!(second.text, "Same");
        let third = jsonl(&path, Some(&second.cursor), None, codex)
            .unwrap()
            .unwrap();
        assert_eq!(third.text, "Old");
        assert!(
            jsonl(&path, Some(&third.cursor), None, codex)
                .unwrap()
                .is_none()
        );
        fs::write(&path, pair("Replacement")).unwrap();
        assert!(jsonl(&path, Some(&first.cursor), None, codex).is_err());
    }
    #[test]
    fn large_tool_records_partial_lines_and_unicode_do_not_hide_agent_messages() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("rollout.jsonl");
        let tool = json!({"type":"response_item","payload":{"type":"function_call_output","output":"x".repeat(2*1024*1024+10)}}).to_string();
        fs::write(
            &path,
            pair("Earlier 🌍") + &tool + "\n" + &pair("Latest") + "{partial",
        )
        .unwrap();
        assert_eq!(
            jsonl(&path, None, Some("Latest"), codex)
                .unwrap()
                .unwrap()
                .text,
            "Earlier 🌍"
        );
        assert!(jsonl(&path, None, Some("Not flushed yet"), codex).is_err());
        assert!(codex(&json!({"type":"response_item","payload":{"type":"message","role":"assistant","channel":"analysis","content":[{"text":"internal"}]}})).is_none());
    }
    #[test]
    fn claude_and_cline_history_only_include_agent_text() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("claude.jsonl");
        let message = |text| {
            json!({"type":"assistant","message":{"content":[{"type":"text","text":text},{"type":"tool_use","text":"not a message"}]}}).to_string()+"\n"
        };
        fs::write(&path, message("Earlier") + &json!({"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"side task"}]}}).to_string()+"\n"+&message("Latest")).unwrap();
        assert_eq!(
            jsonl(&path, None, Some("Latest"), claude)
                .unwrap()
                .unwrap()
                .text,
            "Earlier"
        );
        let path = temp.path().join("ui_messages.json");
        fs::write(&path,json!([{"type":"say","say":"text","text":"Earlier"},{"type":"say","say":"api_req_started","text":"hidden"},{"type":"say","say":"completion_result","text":"Latest"}]).to_string()).unwrap();
        let previous = cline(&path, None, Some("Latest")).unwrap().unwrap();
        assert_eq!(previous.text, "Earlier");
        assert!(
            cline(&path, Some(&previous.cursor), None)
                .unwrap()
                .is_none()
        );
    }
}

#[cfg(test)]
mod image_tests {
    use super::*;
    #[test]
    fn previous_image_pages_survive_large_tool_records_and_keep_text_cursor_order() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("rollout.jsonl");
        let mut image = crate::agents::codex::images::fixture();
        image["payload"]["output"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"type":"input_text","text":"x".repeat(2 * 1024 * 1024)}));
        let text = |s| {
            serde_json::json!({"type":"event_msg","payload":{"type":"agent_message","message":s}})
                .to_string()
        };
        std::fs::write(
            &path,
            format!("{}\n{}\n{}\n", text("Old"), image, text("Latest")),
        )
        .unwrap();
        let image_page = jsonl(&path, None, Some("Latest"), codex).unwrap().unwrap();
        assert_eq!(image_page.text, "[Image]");
        assert_eq!(image_page.images.len(), 1);
        let old = jsonl(&path, Some(&image_page.cursor), None, codex)
            .unwrap()
            .unwrap();
        assert_eq!(old.text, "Old");
        assert!(old.images.is_empty());
        assert!(
            jsonl(&path, Some(&old.cursor), None, codex)
                .unwrap()
                .is_none()
        );
    }
}

#[cfg(test)]
mod conversation_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn input_image_mirrors_with_trailing_newlines_are_paged_once_and_repeats_survive() {
        let image = crate::agents::codex::images::fixture()["payload"]["output"][0]["image_url"].clone();
        let canonical = json!({"type":"response_item","payload":{"type":"message","role":"user",
            "content":[{"type":"input_text","text":"Same question\n"},{"type":"input_image","image_url":image}]}});
        let event = json!({"type":"event_msg","payload":{"type":"user_message","message":"Same question","images":[image]}});
        let canonical_record = codex_conversation(&canonical).unwrap();
        let event_record = codex_conversation(&event).unwrap();
        assert_eq!(event_record.images.len(), 1);
        assert_eq!(record_hash(&canonical_record), record_hash(&event_record));
        for (first, second) in [(&canonical, &event), (&event, &canonical)] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("rollout.jsonl");
            std::fs::write(&path, format!("{first}\n{second}\n{first}\n{second}\n")).unwrap();
            let newest = jsonl_from(&path, None, None, codex_conversation).unwrap().unwrap();
            assert_eq!(newest.text, "Same question");
            assert_eq!(newest.images.len(), 1);
            let older = jsonl_from(&path, Some(&newest.cursor), None, codex_conversation).unwrap().unwrap();
            assert_eq!(older.text, newest.text);
            assert_eq!(older.images, newest.images);
            assert_ne!(older.cursor, newest.cursor);
            assert!(jsonl_from(&path, Some(&older.cursor), None, codex_conversation).unwrap().is_none());
        }
    }

    #[test]
    fn conversation_pages_preserve_authors_repeated_inputs_and_role_specific_anchors() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("conversation.jsonl");
        let row = |role: &str, text: &str| {
            json!({"type":"response_item","payload":{"type":"message","role":role,"content":[{"type":"text","text":text}]}}).to_string()
        };
        std::fs::write(
            &path,
            [
                row("user", "Same"),
                row("user", "Same"),
                row("assistant", "Same"),
                row("user", "Next"),
                row("assistant", "Latest"),
            ]
            .join("\n"),
        )
        .unwrap();
        let anchor = Anchor {
            message_id: None,
            images: vec![],
            text: "Latest".into(),
            role: MessageRole::Agent,
        };
        let first = jsonl_from(&path, None, Some(&anchor), codex_conversation)
            .unwrap()
            .unwrap();
        assert_eq!(
            (first.role, first.text.as_str()),
            (MessageRole::User, "Next")
        );
        let second = jsonl_from(&path, Some(&first.cursor), None, codex_conversation)
            .unwrap()
            .unwrap();
        assert_eq!(
            (second.role, second.text.as_str()),
            (MessageRole::Agent, "Same")
        );
        let third = jsonl_from(&path, Some(&second.cursor), None, codex_conversation)
            .unwrap()
            .unwrap();
        let fourth = jsonl_from(&path, Some(&third.cursor), None, codex_conversation)
            .unwrap()
            .unwrap();
        assert_eq!(third.role, MessageRole::User);
        assert_eq!(fourth.role, MessageRole::User);
        assert_ne!(third.cursor, fourth.cursor);
        let user_anchor = Anchor {
            message_id: None,
            images: vec![],
            text: "Same".into(),
            role: MessageRole::User,
        };
        let older = jsonl_from(&path, None, Some(&user_anchor), codex_conversation)
            .unwrap()
            .unwrap();
        assert_eq!(older.role, MessageRole::User);
        assert_eq!(
            jsonl(&path, None, Some("Latest"), codex)
                .unwrap()
                .unwrap()
                .role,
            MessageRole::Agent
        );
    }
    #[test]
    fn public_reply_envelopes_render_as_answers_instead_of_protocol_text() {
        let reply = format!(
            "<send_user_message_question_reply>\n{}\n</send_user_message_question_reply>",
            json!([{"question":"Which scope?","answer":"The changed modules"}])
        );
        let record = codex_conversation(&json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"text":reply}]}})).unwrap();
        assert_eq!(record.text, "Which scope?\nThe changed modules");
        assert_eq!(record.role, MessageRole::User);
    }
}

/// Read input only; tool output and answers to structured questions are not drafts.
/// A bounded read on one provider worker; the stop position makes head checks cheap.
pub(crate) fn conversation_page(
    mut cursor: Option<String>,
    count: usize,
    stop_at: Option<&str>,
    mut previous: impl FnMut(Option<&str>) -> Result<Option<Message>>,
) -> crate::domain::history::Page {
    let mut page = crate::domain::history::Page::default();
    for _ in 0..count.clamp(1, 20) {
        match previous(cursor.as_deref()) {
            Ok(Some(message)) => {
                if cursor.as_deref() == Some(&message.cursor) {
                    page.error = Some("Conversation cursor did not advance".into());
                    break;
                }
                cursor = Some(message.cursor.clone());
                let reached_head = stop_at.is_some_and(|key| key == message.storage_key());
                page.messages.push(message);
                if reached_head { break; }
            }
            Ok(None) => { page.exhausted = true; break; }
            Err(error) => { page.error = Some(error.to_string()); break; }
        }
    }
    page.messages.reverse();
    page
}
