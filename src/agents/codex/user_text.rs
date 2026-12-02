//! Human-readable Codex user text without generated environment or companion-page context.
use serde_json::Value;

pub(super) fn display(text: &str) -> String {
    let text = strip_generated_context(text);
    let replies = question_replies(&text);
    if replies.is_empty() {
        text
    } else {
        replies
            .iter()
            .map(|reply| format!("{}\n{}", reply.question, reply.answer))
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}

pub(super) fn question_replies(text: &str) -> Vec<crate::domain::history::QuestionReply> {
    let text = strip_generated_context(text);
    let Some(content) = text
        .trim()
        .strip_prefix("<send_user_message_question_reply>")
        .and_then(|s| s.strip_suffix("</send_user_message_question_reply>"))
    else {
        return vec![];
    };
    let Ok(value) = serde_json::from_str::<Value>(content) else {
        return vec![];
    };
    let rows = match value {
        Value::Array(rows) => rows,
        Value::Object(_) => vec![value],
        _ => return vec![],
    };
    rows.iter()
        .map(|reply| {
            Some(crate::domain::history::QuestionReply {
                question: reply["question"].as_str()?.to_owned(),
                answer: reply["answer"].as_str()?.to_owned(),
            })
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

fn page_payload(tag: &str, content: &str) -> bool {
    if tag == "environment_context" {
        return true;
    }
    let payload = if tag == "external_codex_apps_open_page" {
        content.trim()
    } else if let Some(parts) = tag.strip_prefix("external_codex_apps_selected_page_part_") {
        let Some((part, total)) = parts.split_once("_of_") else {
            return false;
        };
        let (Ok(part), Ok(total)) = (part.parse::<usize>(), total.parse::<usize>()) else {
            return false;
        };
        if part == 0 || part > total {
            return false;
        }
        let header = format!("Companion Page snapshot part {part} of {total}:");
        let Some(payload) = content.trim().strip_prefix(&header) else {
            return false;
        };
        payload.trim()
    } else {
        return false;
    };
    // Validate without allocating a Value tree for a potentially large page snapshot.
    payload.starts_with('{') && serde_json::from_str::<serde::de::IgnoredAny>(payload).is_ok()
}

fn strip_generated_context(text: &str) -> String {
    let mut remaining = text;
    let mut result = String::new();
    let mut stripped = false;
    while let Some(start) = remaining
        .find("<external_codex_apps_")
        .into_iter()
        .chain(remaining.find("<environment_context>"))
        .min()
    {
        let before = &remaining[..start];
        let candidate = &remaining[start..];
        let boundary = before.rsplit('\n').next().unwrap_or("").trim().is_empty();
        let fenced = (result.matches("```").count() + before.matches("```").count()) % 2 != 0
            || (result.matches("~~~").count() + before.matches("~~~").count()) % 2 != 0;
        if boundary
            && !fenced
            && let Some(open_end) = candidate.find('>')
        {
            let tag = &candidate[1..open_end];
            let close = format!("</{tag}>");
            if let Some(end) = candidate[open_end + 1..].find(&close) {
                let end = open_end + 1 + end;
                if page_payload(tag, &candidate[open_end + 1..end]) {
                    result.push_str(before);
                    remaining = &candidate[end + close.len()..];
                    stripped = true;
                    continue;
                }
            }
        }
        // Keep unknown/malformed or explicitly quoted markup as literal user prose.
        result.push_str(&remaining[..start + 1]);
        remaining = &remaining[start + 1..];
    }
    result.push_str(remaining);
    if stripped {
        result.trim().to_owned()
    } else {
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OPEN: &str =
        "<external_codex_apps_open_page>{\"page_id\":null}</external_codex_apps_open_page>";
    const PAGE: &str = "<external_codex_apps_selected_page_part_1_of_1>Companion Page snapshot part 1 of 1:\n{\"page_id\":null,\"document_view\":null}</external_codex_apps_selected_page_part_1_of_1>";
    #[test]
    fn replies_preserve_multiline_question_answer_boundaries_without_guessing_from_chat() {
        let raw = r#"<send_user_message_question_reply>[{"question":"Question line 1\nQuestion line 2","answer":"Answer line 1\nAnswer line 2"}]</send_user_message_question_reply>"#;
        let parts = question_replies(raw);
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].question, "Question line 1\nQuestion line 2");
        assert_eq!(parts[0].answer, "Answer line 1\nAnswer line 2");
        assert!(question_replies("Ordinary question?\nOrdinary message").is_empty());
        assert!(
            question_replies(
                "<send_user_message_question_reply>[{}]</send_user_message_question_reply>"
            )
            .is_empty()
        );
    }
    #[test]
    fn generated_context_is_hidden_without_removing_the_actual_prompt() {
        assert_eq!(display(OPEN), "");
        assert_eq!(display(PAGE), "");
        assert_eq!(
            display(&format!("{OPEN}\n{PAGE}\nPlease implement it.")),
            "Please implement it."
        );
        assert_eq!(
            display(&format!("My prompt\n{PAGE}\nKeep this too.")),
            "My prompt\n\nKeep this too."
        );
    }
    #[test]
    fn environment_updates_are_hidden_but_adjacent_human_text_survives() {
        let context = "<environment_context>\n<current_date>2026-11-21</current_date>\n<cwd>/example/project</cwd>\n</environment_context>";
        assert_eq!(display(context), "");
        assert_eq!(
            display(&format!("{context}\n{context} actual message")),
            "actual message"
        );
        assert_eq!(
            display(&format!("Before\n{context}\nAfter")),
            "Before\n\nAfter"
        );
        assert_eq!(
            display(&format!("{OPEN}\n{context}\n{PAGE}\nKeep this")),
            "Keep this"
        );
        let reply = "<send_user_message_question_reply>[{\"question\":\"Which?\",\"answer\":\"Second\"}]</send_user_message_question_reply>";
        assert_eq!(
            question_replies(&format!("{context}\n{reply}"))[0].answer,
            "Second"
        );
        for example in [
            format!("Example: {context}"),
            format!("```xml\n{context}\n```"),
            format!("~~~xml\n{context}\n~~~"),
            "<environment_context>Unclosed example".to_owned(),
        ] {
            assert_eq!(display(&example), example);
        }
    }

    #[test]
    fn numbered_snapshots_with_real_content_are_context_too() {
        let page = "<external_codex_apps_selected_page_part_2_of_3>Companion Page snapshot part 2 of 3:\n{\"page_id\":\"example\",\"document_view\":{\"text\":\"Page content\"}}</external_codex_apps_selected_page_part_2_of_3>";
        assert_eq!(display(page), "");
    }
    #[test]
    fn unknown_malformed_inline_and_code_examples_are_preserved() {
        for text in [
            "<external_codex_apps_unknown>{}</external_codex_apps_unknown>",
            "<external_codex_apps_open_page>not JSON</external_codex_apps_open_page>",
            "<external_codex_apps_open_page>{\"page_id\":null}",
            "  ordinary text  ",
        ] {
            assert_eq!(display(text), text);
        }
        for text in [
            format!("Example: {OPEN}"),
            format!("```xml\n{OPEN}\n```"),
            format!("~~~xml\n{PAGE}\n~~~"),
        ] {
            assert_eq!(display(&text), text);
        }
    }
    #[test]
    fn context_and_answer_envelopes_can_share_a_message() {
        let reply = "<send_user_message_question_reply>[{\"question\":\"Which option?\",\"answer\":\"Second\"}]</send_user_message_question_reply>";
        assert_eq!(
            display(&format!("{OPEN}\n{reply}")),
            "Which option?\nSecond"
        );
    }
}
