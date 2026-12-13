//! Read paginated Codex conversations without resuming a thread or writing its data.
use crate::{
    agents::history::{self, Message, Record},
    domain::{history::Anchor, session_activity::MessageRole},
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OpenFlags, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::MetadataExt, path::Path, time::Duration};

pub(super) struct Database {
    connection: Connection,
    thread: String,
    device: u64,
    inode: u64,
}

#[derive(Serialize, Deserialize)]
struct Cursor {
    device: u64,
    inode: u64,
    thread: String,
    ordinal: i64,
    item: String,
    kind: u8,
    fingerprint: u64,
}

fn unavailable(error: &anyhow::Error) -> bool {
    matches!(error.downcast_ref::<rusqlite::Error>(),
        Some(rusqlite::Error::SqliteFailure(code, _))
            if code.code == rusqlite::ErrorCode::CannotOpen)
}

pub(super) fn open_for_page(
    home: &Path,
    thread: &str,
    before: Option<&str>,
) -> Result<Option<Database>> {
    // Keep paging in the original source if the first page used the transcript.
    if before.is_some_and(|cursor| !cursor.starts_with("codex-db:")) {
        return Ok(None);
    }
    match open(home, thread) {
        // Initial reads can use the existing transcript while SQLite is unavailable.
        // A database cursor must never silently switch to a different source.
        Err(error) if before.is_none() && unavailable(&error) => Ok(None),
        result => result,
    }
}

pub(super) fn open(home: &Path, thread: &str) -> Result<Option<Database>> {
    let mut paths: Vec<_> = fs::read_dir(home)?
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let version = path
                .file_name()?
                .to_str()?
                .strip_prefix("thread_history_")?
                .strip_suffix(".sqlite")?
                .parse::<u32>()
                .ok()?;
            Some((version, path))
        })
        .collect();
    paths.sort_by_key(|(version, _)| std::cmp::Reverse(*version));
    for (_, path) in paths {
        for attempt in 0..3 {
            match open_path(&path, thread) {
                Ok(Some(database)) => return Ok(Some(database)),
                Ok(None) => break,
                Err(error) => {
                    if !unavailable(&error) || attempt == 2 {
                        return Err(error);
                    }
                    // Retry transient access failures with a fresh read-only connection,
                    // including failures during the first WAL-backed query.
                    std::thread::sleep(Duration::from_millis(100 * (attempt + 1)));
                }
            }
        }
    }
    Ok(None)
}

fn open_path(path: &Path, thread: &str) -> Result<Option<Database>> {
    // SQLite reports a directory as CANTOPEN on some platforms and IOERR_READ
    // on others. Treat it consistently as an unavailable database without
    // masking genuine I/O failures from ordinary database files.
    if path.is_dir() {
        return Err(anyhow::Error::new(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
            None,
        ))
        .context(format!("Could not open the saved Codex conversation database ({})", path.display())));
    }
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|error| {
        let message = format!(
            "Could not open the saved Codex conversation database ({}): {error}",
            path.display()
        );
        anyhow::Error::new(error).context(message)
    })?;
    connection.busy_timeout(Duration::from_secs(2))?;
    let present: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM thread_items WHERE thread_id = ?1)",
            [thread],
            |row| row.get(0),
        )
        .map_err(|error| {
            let message = format!(
                "Could not read the saved Codex conversation index ({}): {error}",
                path.display()
            );
            anyhow::Error::new(error).context(message)
        })?;
    if !present {
        return Ok(None);
    }
    let metadata = fs::metadata(path)?;
    Ok(Some(Database {
        connection,
        thread: thread.to_owned(),
        device: metadata.dev(),
        inode: metadata.ino(),
    }))
}

pub(super) fn generated_image(
    home: &Path,
    thread: &str,
    item: &str,
) -> Result<Option<crate::domain::media::Image>> {
    let Some(database) = open(home, thread)? else {
        return Ok(None);
    };
    let mut statement = database.connection.prepare(
        "SELECT item_json FROM thread_items WHERE thread_id = ?1 AND item_id = ?2
         AND item_type = 'imageGeneration' AND length(CAST(item_json AS BLOB)) <= ?3",
    )?;
    let mut rows = statement.query(params![thread, item, super::images::MAX_RECORD as i64])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let value: Value = serde_json::from_str(&row.get::<_, String>(0)?)?;
    Ok(super::images::generated_images(&value).into_iter().next())
}

fn record(text: &str) -> Option<Record> {
    let item: Value = serde_json::from_str(text).ok()?;
    if item["type"] == "imageGeneration" {
        let images = super::images::generated_images(&item);
        return (!images.is_empty()).then_some(Record {
            text: "[Image]".into(), kind:4, role:MessageRole::Agent,
            images, question_replies:vec![],
        });
    }
    let payload = match item["type"].as_str()? {
        "agentMessage" => json!({
            "type": "message", "role": "assistant", "phase": item["phase"],
            "content": [{"text": item["text"].as_str()?}],
        }),
        "userMessage" => json!({
            "type": "message", "role": "user", "content": item["content"],
        }),
        _ => return None,
    };
    history::codex_conversation(&json!({"type": "response_item", "payload": payload}))
        .filter(|record| !record.text.trim().is_empty() || !record.images.is_empty())
}

impl Database {
    fn decode_cursor(&self, before: &str) -> Result<Cursor> {
        let cursor: Cursor = serde_json::from_str(
            before
                .strip_prefix("codex-db:")
                .context("Conversation storage changed; reopen the session")?,
        )
        .context("Invalid saved-conversation cursor")?;
        ensure!(
            cursor.device == self.device
                && cursor.inode == self.inode
                && cursor.thread == self.thread,
            "Conversation storage changed; reopen the session"
        );
        let current = self.connection.query_row(
            "SELECT item_json FROM thread_items WHERE thread_id = ?1 AND item_id = ?2 AND rollout_ordinal = ?3 AND length(CAST(item_json AS BLOB)) <= ?4",
            params![self.thread, cursor.item, cursor.ordinal, super::images::MAX_RECORD as i64],
            |row| row.get::<_, String>(0),
        ).context("Saved conversation changed; reopen the session")?;
        ensure!(
            record(&current).is_some_and(|item| item.kind == cursor.kind
                && history::record_hash(&item) == cursor.fingerprint),
            "Saved conversation changed; reopen the session"
        );
        Ok(cursor)
    }

    pub(super) fn previous(
        &self,
        before: Option<&str>,
        anchor: Option<&Anchor>,
        conversation: bool,
    ) -> Result<Option<Message>> {
        self.previous_filtered(before, anchor, (!conversation).then_some(MessageRole::Agent))
    }

    fn previous_filtered(&self, before: Option<&str>, anchor: Option<&Anchor>, role: Option<MessageRole>) -> Result<Option<Message>> {
        let cursor = before.map(|value| self.decode_cursor(value)).transpose()?;
        let mut found_anchor = cursor.is_some()
            || anchor.is_none_or(|value| value.text.is_empty() && value.images.is_empty());
        let columns = self.connection.prepare("PRAGMA table_info(thread_items)")?
            .query_map([], |row| row.get::<_, String>(1))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let time_column = if columns.iter().any(|name| name == "started_at_ms") && columns.iter().any(|name| name == "created_at_ms") {
            "COALESCE(started_at_ms, created_at_ms)"
        } else if columns.iter().any(|name| name == "created_at_ms") { "created_at_ms" } else { "NULL" };
        let query = format!(
            "SELECT item_id, rollout_ordinal, item_json, {time_column} FROM thread_items
             WHERE thread_id = ?1 AND item_type IN ('agentMessage', 'userMessage', 'imageGeneration')
               AND (?2 IS NULL OR rollout_ordinal < ?2 OR (rollout_ordinal = ?2 AND item_id < ?3))
               AND length(CAST(item_json AS BLOB)) <= ?4
               AND (?5 IS NULL OR item_type = ?5 OR (?5 = 'agentMessage' AND item_type = 'imageGeneration'))
             ORDER BY rollout_ordinal DESC, item_id DESC");
        let mut statement = self.connection.prepare(&query)?;
        let mut rows = statement.query(params![
            self.thread,
            cursor.as_ref().map(|value| value.ordinal),
            cursor.as_ref().map(|value| value.item.as_str()),
            super::images::MAX_RECORD as i64,
            role.map(|role| if role == MessageRole::User { "userMessage" } else { "agentMessage" }),
        ])?;
        while let Some(row) = rows.next()? {
            let text: String = row.get(2)?;
            let Some(item) = record(&text) else {
                continue;
            };
            if role.is_some_and(|role| item.role != role) {
                continue;
            }
            if !found_anchor {
                if anchor.is_some_and(|anchor| history::matches_record_anchor(&item, anchor)) {
                    found_anchor = true;
                }
                continue;
            }
            let cursor = Cursor {
                device: self.device,
                inode: self.inode,
                thread: self.thread.clone(),
                ordinal: row.get(1)?,
                item: row.get(0)?,
                kind: item.kind,
                fingerprint: history::record_hash(&item),
            };
            return Ok(Some(Message {
                started_at: row.get::<_, Option<i64>>(3)?.and_then(chrono::DateTime::from_timestamp_millis),
                cursor: format!("codex-db:{}", serde_json::to_string(&cursor)?),
                role: item.role,
                text: item.text.trim_end().to_owned(),
                images: item.images,
                question_replies: item.question_replies,
            }));
        }
        ensure!(
            found_anchor,
            "Current message is not available in the saved conversation yet"
        );
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (tempfile::TempDir, Connection) {
        let home = tempfile::tempdir().unwrap();
        let connection = Connection::open(home.path().join("thread_history_1.sqlite")).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE thread_items (
                thread_id TEXT NOT NULL, item_id TEXT NOT NULL, rollout_ordinal INTEGER NOT NULL,
                item_type TEXT NOT NULL, item_json TEXT NOT NULL, PRIMARY KEY(thread_id, item_id));
             CREATE INDEX timeline ON thread_items(thread_id, rollout_ordinal, item_id);",
            )
            .unwrap();
        (home, connection)
    }

    fn insert(connection: &Connection, thread: &str, ordinal: i64, value: Value) {
        connection
            .execute(
                "INSERT INTO thread_items VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    thread,
                    format!("item-{ordinal}"),
                    ordinal,
                    value["type"].as_str().unwrap(),
                    value.to_string()
                ],
            )
            .unwrap();
    }

    #[test]
    fn history_uses_message_start_time_with_created_time_fallback() {
        let (home, connection) = fixture();
        insert(&connection, "saved", 1, json!({"type":"agentMessage","text":"One"}));
        connection.execute_batch("ALTER TABLE thread_items ADD COLUMN created_at_ms INTEGER; ALTER TABLE thread_items ADD COLUMN started_at_ms INTEGER; UPDATE thread_items SET created_at_ms=1000, started_at_ms=2000;").unwrap();
        let db = open(home.path(), "saved").unwrap().unwrap();
        assert_eq!(db.previous(None, None, true).unwrap().unwrap().started_at.unwrap().timestamp_millis(), 2000);
        connection.execute("UPDATE thread_items SET started_at_ms=NULL", []).unwrap();
        assert_eq!(db.previous(None, None, true).unwrap().unwrap().started_at.unwrap().timestamp_millis(), 1000);
    }

    #[test]
    fn transient_database_open_failure_reopens_without_modifying_history() {
        let (home, connection) = fixture();
        insert(
            &connection,
            "saved",
            1,
            json!({"type":"agentMessage","text":"Saved response"}),
        );
        drop(connection);
        let path = home.path().join("thread_history_1.sqlite");
        let backup = home.path().join("unavailable.sqlite");
        fs::rename(&path, &backup).unwrap();
        fs::create_dir(&path).unwrap();
        let restore = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            fs::remove_dir(&path).unwrap();
            fs::rename(backup, path).unwrap();
        });
        let result = open(home.path(), "saved");
        restore.join().unwrap();
        let database = result.unwrap().unwrap();
        assert_eq!(
            database.previous(None, None, true).unwrap().unwrap().text,
            "Saved response"
        );
    }

    #[test]
    fn unavailable_database_falls_back_only_for_initial_or_transcript_pages() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir(home.path().join("thread_history_1.sqlite")).unwrap();
        assert!(open_for_page(home.path(), "saved", None).unwrap().is_none());
        assert!(
            open_for_page(home.path(), "saved", Some("1:2:3:4:5"))
                .unwrap()
                .is_none()
        );
        assert!(open_for_page(home.path(), "saved", Some("codex-db:cursor")).is_err());
    }

    #[test]
    fn invalid_history_database_reports_its_path_and_original_sqlite_error() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("thread_history_1.sqlite");
        fs::write(&path, "invalid SQLite database").unwrap();
        let error = match open(home.path(), "saved") {
            Err(error) => error,
            Ok(_) => panic!("Invalid database was accepted"),
        };
        assert!(error.to_string().contains(path.to_str().unwrap()));
        assert!(error.downcast_ref::<rusqlite::Error>().is_some());
    }

    #[test]
    #[ignore = "reads a locally specified chat without printing its contents"]
    fn inspect_local_generated_images() {
        let thread = std::env::var("ENGI_AIRPLANE_HISTORY_THREAD_ID").expect("Set ENGI_AIRPLANE_HISTORY_THREAD_ID");
        let database = open(&crate::app::core::codex_home(), &thread).unwrap().unwrap();
        let mut cursor = None;
        let mut images = 0;
        for _ in 0..30 {
            let Some(message) = database.previous(cursor.as_deref(), None, true).unwrap() else { break };
            images += message.images.len();
            if let Some(item) = message.source_id().filter(|item| item.starts_with("exec-")) {
                let alias = format!("codex-generated:{thread}:{item}");
                let linked = super::super::generated_image_at(&crate::app::core::codex_home(), &thread, &alias).unwrap();
                assert_eq!(linked.id, message.images[0].id);
            }
            cursor = Some(message.cursor);
        }
        assert!(images > 0, "No images in the latest thirty saved messages");
    }

    #[test]
    fn generated_image_links_are_scoped_to_their_thread() {
        let (home, connection) = fixture();
        let fixture = super::super::images::fixture();
        let url = fixture["payload"]["output"][0]["image_url"].as_str().unwrap();
        insert(&connection, "generated", 1, json!({"type":"imageGeneration","status":"completed","result":url}));
        connection.execute("UPDATE thread_items SET item_id = 'exec-picture'", []).unwrap();
        let image = super::super::generated_image_at(home.path(), "generated", "codex-generated:generated:exec-picture").unwrap();
        assert_eq!(image.dimensions(), Some((1, 1)));
        assert!(super::super::generated_image_at(home.path(), "another-thread", "codex-generated:generated:exec-picture").is_none());
        assert!(super::super::generated_image_at(home.path(), "generated", "codex-generated:generated:exec-missing").is_none());
        assert!(super::super::generated_image_at(home.path(), "generated", "codex-generated:generated:exec-../../secret").is_none());
    }

    #[test]
    fn generated_images_keep_timeline_order_and_survive_reopening() {
        let (home, connection) = fixture();
        let fixture = super::super::images::fixture();
        let url = fixture["payload"]["output"][0]["image_url"].as_str().unwrap();
        insert(&connection, "generated", 1, json!({"type":"agentMessage","text":"Before"}));
        insert(&connection, "generated", 2, json!({"type":"imageGeneration","status":"completed","result":url.split_once(',').unwrap().1}));
        insert(&connection, "generated", 3, json!({"type":"imageGeneration","status":"inProgress","result":url}));
        insert(&connection, "generated", 4, json!({"type":"agentMessage","text":"After"}));
        let database = open(home.path(), "generated").unwrap().unwrap();
        let latest = database.previous(None, None, true).unwrap().unwrap();
        assert_eq!(latest.text, "After");
        let image = database.previous(Some(&latest.cursor), None, true).unwrap().unwrap();
        assert_eq!(image.role, MessageRole::Agent);
        assert_eq!(image.images.len(), 1);
        assert_eq!(image.images[0].dimensions(), Some((1, 1)));
        assert_eq!(image.source_id().as_deref(), Some("item-2"));
        drop(database);
        let database = open(home.path(), "generated").unwrap().unwrap();
        let earlier = database.previous(Some(&image.cursor), None, true).unwrap().unwrap();
        assert_eq!(earlier.text, "Before");
        assert!(database.previous(Some(&earlier.cursor), None, true).unwrap().is_none());
        assert!(database.previous_filtered(None, None, Some(MessageRole::User)).unwrap().is_none());
        // savedPath must not turn a missing inline result into local file access.
        assert!(record(&json!({"type":"imageGeneration","status":"completed","savedPath":"/etc/passwd"}).to_string()).is_none());
        assert!(record(&json!({"type":"imageGeneration","status":"completed","result":"invalid"}).to_string()).is_none());
    }

    #[test]
    fn saved_image_only_messages_remain_available_after_reopening() {
        let (home, connection) = fixture();
        let image = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jf0kAAAAASUVORK5CYII=";
        insert(
            &connection,
            "images",
            1,
            json!({"type":"userMessage","content":[{"type":"image","url":image}]}),
        );
        let database = open(home.path(), "images").unwrap().unwrap();
        let message = database.previous(None, None, true).unwrap().unwrap();
        assert!(message.text.is_empty());
        assert_eq!(message.images[0].dimensions(), Some((1, 1)));
        let anchor = Anchor {
            message_id: None,
            text: String::new(),
            role: MessageRole::User,
            images: message
                .images
                .iter()
                .map(|image| image.id.clone())
                .collect(),
        };
        assert!(
            database
                .previous(None, Some(&anchor), true)
                .unwrap()
                .is_none()
        );
        let transcript = home.path().join("image.jsonl");
        std::fs::write(&transcript, json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"image","url":image}]}}).to_string()+"\n").unwrap();
        let message = history::jsonl_from(&transcript, None, None, history::codex_conversation)
            .unwrap()
            .unwrap();
        assert_eq!(message.images[0].dimensions(), Some((1, 1)));
        assert!(
            history::jsonl_from(
                &transcript,
                None,
                Some(&anchor),
                history::codex_conversation
            )
            .unwrap()
            .is_none()
        );
    }

    #[test]
    fn paginated_history_reads_users_and_agents_in_order_without_jsonl() {
        let (home, connection) = fixture();
        insert(
            &connection,
            "saved",
            1,
            json!({"type":"userMessage","content":[{"type":"text","text":"First request"}]}),
        );
        insert(
            &connection,
            "saved",
            2,
            json!({"type":"agentMessage","text":"First response","phase":"final_answer"}),
        );
        insert(
            &connection,
            "saved",
            3,
            json!({"type":"reasoning","text":"Private reasoning"}),
        );
        insert(
            &connection,
            "saved",
            4,
            json!({"type":"userMessage","content":[{"type":"text","text":"Second request"}]}),
        );
        insert(
            &connection,
            "saved",
            5,
            json!({"type":"agentMessage","text":"Final response","phase":"final_answer"}),
        );
        insert(
            &connection,
            "another",
            100,
            json!({"type":"agentMessage","text":"Another conversation"}),
        );
        let database = open(home.path(), "saved").unwrap().unwrap();
        let latest = database.previous(None, None, true).unwrap().unwrap();
        assert_eq!(latest.text, "Final response");
        let user = database
            .previous(Some(&latest.cursor), None, true)
            .unwrap()
            .unwrap();
        assert_eq!(user.role, MessageRole::User);
        assert_eq!(user.text, "Second request");
        let first_response = database
            .previous(Some(&user.cursor), None, true)
            .unwrap()
            .unwrap();
        assert_eq!(first_response.text, "First response");
        let first_request = database
            .previous(Some(&first_response.cursor), None, true)
            .unwrap()
            .unwrap();
        assert_eq!(first_request.text, "First request");
        assert!(
            database
                .previous(Some(&first_request.cursor), None, true)
                .unwrap()
                .is_none()
        );
        let anchor = Anchor {
            message_id: None,
            images: vec![],
            text: "Final response".into(),
            role: MessageRole::Agent,
        };
        assert_eq!(
            database
                .previous(None, Some(&anchor), true)
                .unwrap()
                .unwrap()
                .text,
            "Second request"
        );
        assert_eq!(
            database
                .previous(Some(&latest.cursor), None, false)
                .unwrap()
                .unwrap()
                .text,
            "First response"
        );
        assert!(open(home.path(), "missing").unwrap().is_none());
    }

    #[test]
    fn cursors_survive_appends_and_reject_changed_messages_and_other_threads() {
        let (home, connection) = fixture();
        insert(
            &connection,
            "saved",
            1,
            json!({"type":"agentMessage","text":"Older"}),
        );
        insert(
            &connection,
            "saved",
            2,
            json!({"type":"agentMessage","text":"Latest"}),
        );
        insert(
            &connection,
            "another",
            1,
            json!({"type":"agentMessage","text":"Other"}),
        );
        let database = open(home.path(), "saved").unwrap().unwrap();
        let cursor = database.previous(None, None, true).unwrap().unwrap().cursor;
        insert(
            &connection,
            "saved",
            3,
            json!({"type":"agentMessage","text":"Appended"}),
        );
        assert_eq!(
            database
                .previous(Some(&cursor), None, true)
                .unwrap()
                .unwrap()
                .text,
            "Older"
        );
        let other = open(home.path(), "another").unwrap().unwrap();
        assert!(other.previous(Some(&cursor), None, true).is_err());
        connection.execute("UPDATE thread_items SET item_json = ?1 WHERE thread_id = 'saved' AND item_id = 'item-2'",
            [json!({"type":"agentMessage","text":"Changed"}).to_string()]).unwrap();
        assert!(database.previous(Some(&cursor), None, true).is_err());
    }

    #[test]
    fn short_writer_lock_does_not_hide_saved_history() {
        let (home, connection) = fixture();
        insert(
            &connection,
            "saved",
            1,
            json!({"type":"agentMessage","text":"Saved response"}),
        );
        connection.execute_batch("BEGIN EXCLUSIVE").unwrap();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(350));
            connection.execute_batch("COMMIT").unwrap();
        });
        let result = open(home.path(), "saved");
        writer.join().unwrap();
        let database = result
            .expect("A short Codex write must not fail history loading")
            .unwrap();
        assert_eq!(
            database.previous(None, None, true).unwrap().unwrap().text,
            "Saved response"
        );
    }

    #[test]
    fn analysis_and_empty_items_are_not_conversation_messages() {
        let (home, connection) = fixture();
        insert(
            &connection,
            "saved",
            1,
            json!({"type":"agentMessage","text":"Visible"}),
        );
        insert(
            &connection,
            "saved",
            2,
            json!({"type":"agentMessage","text":"Private","phase":"analysis"}),
        );
        insert(
            &connection,
            "saved",
            3,
            json!({"type":"agentMessage","text":"   "}),
        );
        let database = open(home.path(), "saved").unwrap().unwrap();
        assert_eq!(
            database.previous(None, None, true).unwrap().unwrap().text,
            "Visible"
        );
        let anchor = Anchor {
            message_id: None,
            images: vec![],
            text: "Missing".into(),
            role: MessageRole::Agent,
        };
        assert!(database.previous(None, Some(&anchor), true).is_err());
    }

    #[test]
    #[ignore = "reads a locally specified conversation without printing its contents"]
    fn inspect_local_saved_history() {
        let thread =
            std::env::var("ENGI_AIRPLANE_HISTORY_THREAD_ID").expect("Set ENGI_AIRPLANE_HISTORY_THREAD_ID explicitly");
        let database = open(&crate::app::core::codex_home(), &thread)
            .unwrap()
            .expect("Thread is not in SQLite history");
        let latest = database
            .previous(None, None, true)
            .unwrap()
            .expect("Saved conversation is empty");
        let previous = database
            .previous(Some(&latest.cursor), None, true)
            .unwrap()
            .expect("Previous message is missing");
        println!(
            "Read latest {:?} message ({} bytes) and previous {:?} message ({} bytes)",
            latest.role,
            latest.text.len(),
            previous.role,
            previous.text.len()
        );
    }
}
