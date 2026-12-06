//! Retain terminal failures after an external Codex client unloads its thread.
//! Discovery is bounded; unchanged transcripts are never reread.
use super::*;
use crate::domain::session_activity::{ActionKind, ActionStatus, SessionAction, SessionActivity, seconds};
use std::{collections::VecDeque, fs::File, time::{Instant, SystemTime}};

const LIMIT: usize = 128;
const TAIL: u64 = 64 * 1024;
const FAILURE_ID: &str = "session:failure";

pub(super) fn activity(error: Option<&str>, time: crate::domain::session_activity::ActivityTime) -> SessionActivity {
    SessionActivity::Action(SessionAction {
        id: FAILURE_ID.into(), started_at: time, updated_at: time,
        kind: ActionKind::Other, current: false, text: error.unwrap_or_default().into(),
        status: if error.is_some() { ActionStatus::Failed } else { ActionStatus::Completed },
    })
}

fn error_text(value: &serde_json::Value) -> Option<String> {
    if value.is_null() { return None; }
    let message = value.as_str().or_else(|| value["message"].as_str())?;
    if message.trim().is_empty() { return None; }
    let code = value["codex_error_info"].as_str().or_else(|| value["code"].as_str());
    let text = match code { Some(code) => format!("{code}: {message}"), None => message.to_owned() };
    Some(text.chars().take(4096).collect())
}

fn terminal_error(path: &Path) -> Result<Option<String>> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let start = length.saturating_sub(TAIL);
    file.seek(SeekFrom::Start(start))?;
    let mut tail = Vec::new();
    file.take(TAIL).read_to_end(&mut tail)?;
    for line in tail.split(|byte| *byte == b'\n').rev() {
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(line) else { continue };
        if value["type"] != "event_msg" { continue; }
        let payload = &value["payload"];
        match payload["type"].as_str() {
            Some("task_started" | "turn_started") => return Ok(None),
            Some("task_complete" | "turn_complete" | "turn_aborted") => return Ok(error_text(&payload["error"])),
            _ => {}
        }
    }
    Ok(None)
}

struct Record {
    session: Session,
    path: PathBuf,
    stamp: Option<(u64, Option<SystemTime>)>,
    error: Option<String>,
    had_failure: bool,
}
#[derive(Default)]
pub(super) struct Cache {
    records: HashMap<String, Record>,
    discovered: Option<Instant>,
    rollouts: rollout_cache::Cache,
}
impl Cache {
    pub(super) fn include(&mut self, home: &Path, sessions: &mut Vec<Session>) {
        // Refresh the recent index at most once a minute, also restoring failures
        // that happened before this monitor process started.
        if self.discovered.is_none_or(|last| last.elapsed() >= Duration::from_secs(60)) {
            if let Ok(rows) = recent(home) {
                let recent = rows.iter().map(|(session, _)| session.id.as_str()).collect::<HashSet<_>>();
                self.records.retain(|id, _| recent.contains(id.as_str()) || sessions.iter().any(|session| &session.id == id));
                for (session, path) in rows {
                    if let Some(record) = self.records.get_mut(&session.id) {
                        record.session.title = session.title;
                        record.session.git_branch = session.git_branch;
                    } else {
                        self.records.insert(session.id.clone(), Record {session, path, stamp: None, error: None, had_failure: false});
                    }
                }
            }
            self.discovered = Some(Instant::now());
        }
        let active = sessions.iter().map(|session| session.id.clone()).collect::<HashSet<_>>();
        for session in sessions.iter() {
            if let Some(record) = self.records.get_mut(&session.id) {
                record.session = session.clone();
            } else if let Ok(path) = super::history_path(home, &session.id) {
                self.records.insert(session.id.clone(), Record {session: session.clone(), path, stamp: None, error: None, had_failure: false});
            }
        }
        let mut errors = HashMap::new();
        let mut cleared = HashSet::new();
        for (id, record) in &mut self.records {
            let Ok(metadata) = fs::metadata(&record.path) else { record.error = None; continue };
            let stamp = (metadata.len(), metadata.modified().ok());
            if record.stamp.as_ref() != Some(&stamp) {
                match terminal_error(&record.path) {
                    Ok(error) => { record.error = error; record.stamp = Some(stamp); }
                    Err(_) => continue,
                }
            }
            if let Some(error) = &record.error {
                record.had_failure = true;
                errors.insert(id.clone(), error.clone());
                if !active.contains(id) {
                    let mut session = record.session.clone();
                    let _ = self.rollouts.enrich(&mut session, &record.path);
                    session.connection = Default::default();
                    session.activity = Activity::Idle;
                    session.clear_current_action();
                    session.upsert_activity(activity(Some(error), seconds(session.updated_at)));
                    sessions.push(session);
                }
            } else if record.had_failure {
                cleared.insert(id.clone());
            }
        }
        for session in sessions {
            // An explicit successful/started turn supersedes the stable error
            // activity, including when monitor snapshots merge previous content.
            if let Some(error) = errors.get(&session.id) {
                session.clear_current_action();
                session.upsert_activity(activity(Some(error), seconds(session.updated_at)));
            } else if cleared.contains(&session.id) || session.failure().is_some() {
                session.upsert_activity(activity(None, seconds(session.updated_at)));
            }
        }
        if self.records.len() > LIMIT * 2 {
            let mut ids = self.records.values().filter(|record| !active.contains(&record.session.id))
                .map(|record| (record.session.updated_at, record.session.id.clone())).collect::<Vec<_>>();
            ids.sort();
            for (_, id) in ids.into_iter().take(self.records.len() - LIMIT * 2) { self.records.remove(&id); }
        }
        self.rollouts.retain(self.records.values().filter(|record| record.error.is_some()).map(|record| &record.path));
    }
}

fn recent(home: &Path) -> Result<Vec<(Session, PathBuf)>> {
    let mut databases = fs::read_dir(home)?.flatten().filter_map(|entry| {
        let path = entry.path();
        let version = path.file_name()?.to_str()?.strip_prefix("state_")?.strip_suffix(".sqlite")?.parse::<u32>().ok()?;
        Some((version, path))
    }).collect::<Vec<_>>();
    databases.sort_by_key(|(version, _)| std::cmp::Reverse(*version));
    for (_, path) in databases {
        if let Ok(rows) = recent_from(&path, home) { return Ok(rows); }
    }
    Ok(Vec::new())
}
fn recent_from(database: &Path, home: &Path) -> Result<Vec<(Session, PathBuf)>> {
    let db = Connection::open_with_flags(database, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    db.busy_timeout(Duration::from_millis(150))?;
    let columns = db.prepare("PRAGMA table_info(threads)")?.query_map([], |row| row.get::<_, String>(1))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let has = |name: &str| columns.iter().any(|column| column == name);
    anyhow::ensure!(has("id") && has("rollout_path"), "Unsupported Codex session index");
    let updated = if has("updated_at_ms") { "updated_at_ms" } else { "updated_at" };
    let archived = if has("archived") { "WHERE archived = 0" } else { "" };
    let branch = if has("git_branch") { "git_branch" } else { "NULL" };
    let sql = format!("SELECT id,rollout_path,{branch} FROM threads {archived} ORDER BY {updated} DESC LIMIT {LIMIT}");
    let rows = db.prepare(&sql)?.query_map([], |row| Ok((row.get::<_, String>(0)?, PathBuf::from(row.get::<_, String>(1)?), row.get::<_, Option<String>>(2)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let home = home.canonicalize()?;
    let rows = rows.into_iter().filter(|(_, path, _)| path.canonicalize().is_ok_and(|path| path.starts_with(&home))).collect::<Vec<_>>();
    let ids = rows.iter().map(|(id, _, _)| id.clone()).collect();
    if rows.is_empty() { return Ok(Vec::new()); }
    let sessions = super::read(database, &ids)?;
    Ok(rows.into_iter().filter_map(|(id, path, branch)| {
        let mut session = sessions.iter().find(|session| session.id == id)?.clone();
        session.git_branch = branch;
        session.activities = VecDeque::new();
        Some((session, path))
    }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn errors_survive_unload_and_restart_and_clear_after_a_new_turn() {
        let home = tempfile::tempdir().unwrap();
        let log = home.path().join("rollout.jsonl");
        fs::write(&log, "{\"type\":\"event_msg\",\"payload\":{\"type\":\"task_complete\",\"error\":{\"message\":\"Rejected\",\"codex_error_info\":\"cyber_policy\"}}}\n").unwrap();
        let db = Connection::open(home.path().join("state_1.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE threads(id TEXT,title TEXT,cwd TEXT,rollout_path TEXT,updated_at INT,archived INT,git_branch TEXT)").unwrap();
        db.execute("INSERT INTO threads VALUES('failed','Failed task',?1,?2,100,0,'feature')", [home.path().to_str().unwrap(),log.to_str().unwrap()]).unwrap();
        let mut cache = Cache::default();
        let mut sessions = vec![];
        cache.include(home.path(), &mut sessions);
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].failure(), Some("cyber_policy: Rejected"));
        assert!(!sessions[0].authoritative());
        assert_eq!(sessions[0].git_branch.as_deref(), Some("feature"));
        sessions.clear();
        cache.include(home.path(), &mut sessions);
        assert_eq!(sessions.len(), 1);
        let mut restarted = vec![];
        Cache::default().include(home.path(), &mut restarted);
        assert_eq!(restarted.len(), 1);
        db.execute("UPDATE threads SET archived = 1", []).unwrap();
        let mut archived = vec![];
        Cache::default().include(home.path(), &mut archived);
        assert!(archived.is_empty());
        db.execute("UPDATE threads SET archived = 0", []).unwrap();
        use std::io::Write;
        writeln!(fs::OpenOptions::new().append(true).open(&log).unwrap(), "{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"task_started\"}}}}").unwrap();
        let previous = sessions[0].clone();
        cache.include(home.path(), &mut sessions);
        assert!(sessions[0].failure().is_none());
        sessions[0].merge_previous(&previous);
        assert!(sessions[0].failure().is_none());
        sessions.clear(); cache.include(home.path(), &mut sessions);
        assert!(sessions.is_empty());
    }
    #[test]
    fn successful_sessions_are_not_restored() {
        let directory = tempfile::tempdir().unwrap();
        let log = directory.path().join("rollout.jsonl");
        fs::write(&log, "{\"type\":\"event_msg\",\"payload\":{\"type\":\"task_complete\",\"error\":null}}\n").unwrap();
        assert!(terminal_error(&log).unwrap().is_none());
    }
}
