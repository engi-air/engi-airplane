//! On-demand tool journals. Ordinary session snapshots never carry tool output.
use super::*;
use anyhow::{Context, ensure};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs::File,
    io::BufRead,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

const WINDOW: u64 = 4 * 1024 * 1024;
const RECORD_LIMIT: usize = 2 * 1024 * 1024;
const TEXT_LIMIT: usize = 512 * 1024;
const ITEMS: usize = 256;
const JOURNALS: usize = 8;
const CHUNK: usize = 64 * 1024;
static GENERATION: AtomicU64 = AtomicU64::new(1);
static CACHE: OnceLock<Mutex<HashMap<String, Arc<Mutex<Journal>>>>> = OnceLock::new();

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Item {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub status: String,
    pub started_at: String,
    pub updated_at: String,
    pub command: Option<String>,
    pub cwd: Option<String>,
    pub tool: Option<String>,
    pub files: Vec<String>,
    pub exit_code: Option<i64>,
    pub duration_ms: Option<f64>,
    pub input_bytes: usize,
    pub output_bytes: usize,
    pub truncated: bool,
    pub revision: u64,
    pub input_epoch: u64,
    pub output_epoch: u64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Reply {
    cursor: String,
    reset: bool,
    items: Vec<Item>,
    retained: Vec<String>,
    has_older: bool,
    skipped_records: usize,
    catching_up: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Detail {
    text: String,
    offset: usize,
    next_offset: usize,
    total: usize,
    reset: bool,
    truncated: bool,
    version: u64,
    epoch: u64,
}
#[derive(Clone)]
struct Text {
    value: String,
    base: usize,
    total: usize,
    record: Option<(u64, u64)>,
    epoch: u64,
}
impl Default for Text {
    fn default() -> Self {
        Self {
            value: String::new(),
            base: 0,
            total: 0,
            record: None,
            epoch: 0,
        }
    }
}
impl Text {
    fn replace(&mut self, value: &str, record: Option<(u64, u64)>) {
        let prefix_unchanged = value.len() >= self.total
            && value.get(self.base..self.total) == Some(self.value.as_str());
        if !prefix_unchanged {
            self.epoch += 1;
        }
        self.total = value.len();
        let mut start = value.len().saturating_sub(TEXT_LIMIT);
        while !value.is_char_boundary(start) {
            start += 1;
        }
        self.value = value[start..].to_owned();
        self.base = start;
        self.record = record;
    }
    fn append(&mut self, value: &str) {
        self.total += value.len();
        self.value.push_str(value);
        self.record = None;
        let mut cut = self.value.len().saturating_sub(TEXT_LIMIT);
        while !self.value.is_char_boundary(cut) {
            cut += 1;
        }
        if cut > 0 {
            self.value.drain(..cut);
            self.base += cut;
        }
    }
}
struct Entry {
    item: Item,
    input: Text,
    output: Text,
}
struct Journal {
    path: PathBuf,
    generation: u64,
    revision: u64,
    cursor: u64,
    older: u64,
    pending: Vec<u8>,
    record_start: u64,
    skipping: bool,
    initialized: bool,
    loading_older: bool,
    entries: HashMap<String, Entry>,
    order: VecDeque<String>,
    skipped: usize,
    accessed: Instant,
    fingerprint: Option<(u64, u64)>,
}
fn cache() -> &'static Mutex<HashMap<String, Arc<Mutex<Journal>>>> {
    CACHE.get_or_init(Default::default)
}
fn watched(id: &str) -> Option<Arc<Mutex<Journal>>> {
    cache().lock().ok()?.get(id).cloned()
}
pub(super) fn any_watched() -> bool {
    cache().lock().is_ok_and(|cache| {
        cache.values().any(|journal| {
            journal
                .lock()
                .is_ok_and(|j| j.accessed.elapsed() < Duration::from_secs(90))
        })
    })
}
fn public_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(value) => value.clone(),
        _ => serde_json::to_string_pretty(value).unwrap_or_default(),
    }
}
fn output_text(value: &Value) -> String {
    // Tool wrappers commonly return MCP content blocks or JSON-encoded blocks.
    if let Some(text) = value.as_str() {
        if let Ok(decoded) = serde_json::from_str::<Value>(text) {
            if decoded.is_array()
                || decoded.get("content").is_some()
                || decoded.get("output").is_some()
            {
                return output_text(&decoded);
            }
        }
        return text.to_owned();
    }
    if let Some(blocks) = value.as_array().or_else(|| value["content"].as_array()) {
        return blocks
            .iter()
            .map(|block| {
                if let Some(text) = block.get("text") {
                    output_text(text)
                } else if block["type"] == "image" || block["type"] == "image_url" {
                    "[Image result]".into()
                } else {
                    public_text(block)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    if value.get("output").is_some() {
        return public_text(&value["output"]);
    }
    public_text(value)
}
fn result_metadata(value: &Value, depth: usize) -> (Option<i64>, Option<f64>) {
    if depth > 12 {
        return (None, None);
    }
    if let Some(text) = value.as_str() {
        return serde_json::from_str::<Value>(text)
            .ok()
            .map_or((None, None), |value| result_metadata(&value, depth + 1));
    }
    let mut exit = value.get("exit_code").and_then(Value::as_i64);
    let mut duration = value
        .get("wall_time_seconds")
        .and_then(Value::as_f64)
        .map(|seconds| seconds * 1000.0);
    if let Some(children) = value.as_array() {
        for child in children {
            let (code, time) = result_metadata(child, depth + 1);
            exit = exit.or(code);
            duration = duration.or(time);
        }
    } else {
        for key in ["content", "text", "output"] {
            if let Some(child) = value.get(key) {
                let (code, time) = result_metadata(child, depth + 1);
                exit = exit.or(code);
                duration = duration.or(time);
            }
        }
    }
    (exit, duration)
}
fn time(value: &Value) -> String {
    crate::domain::session_activity::timestamp(value)
        .unwrap_or_else(crate::domain::session_activity::now)
        .to_rfc3339()
}
fn brief(text: &str) -> String {
    text.lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .chars()
        .take(180)
        .collect()
}
fn item_id(value: &Value) -> Option<&str> {
    value["call_id"].as_str().or_else(|| value["id"].as_str())
}
impl Journal {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            generation: GENERATION.fetch_add(1, Ordering::Relaxed),
            revision: 0,
            cursor: 0,
            older: 0,
            pending: vec![],
            record_start: 0,
            skipping: false,
            initialized: false,
            loading_older: false,
            entries: HashMap::new(),
            order: VecDeque::new(),
            skipped: 0,
            accessed: Instant::now(),
            fingerprint: None,
        }
    }
    fn entry(&mut self, id: &str, kind: &str, at: &str) -> &mut Entry {
        if !self.entries.contains_key(id) {
            if self.loading_older {
                self.order.push_front(id.to_owned());
            } else {
                self.order.push_back(id.to_owned());
            }
            self.entries.insert(
                id.to_owned(),
                Entry {
                    item: Item {
                        id: id.into(),
                        kind: kind.into(),
                        started_at: at.into(),
                        updated_at: at.into(),
                        status: "running".into(),
                        ..Default::default()
                    },
                    input: Text::default(),
                    output: Text::default(),
                },
            );
        }
        let entry = self.entries.get_mut(id).unwrap();
        if at < entry.item.started_at.as_str() {
            entry.item.started_at = at.into();
        }
        entry
    }
    fn changed(&mut self, id: &str) {
        self.revision += 1;
        if let Some(entry) = self.entries.get_mut(id) {
            entry.item.revision = self.revision;
            entry.item.input_bytes = entry.input.total;
            entry.item.output_bytes = entry.output.total;
            entry.item.input_epoch = entry.input.epoch;
            entry.item.output_epoch = entry.output.epoch;
            entry.item.truncated = entry.input.base > 0 || entry.output.base > 0;
        }
        while self.order.len() > ITEMS {
            let index = if self.loading_older {
                self.order.iter().rposition(|key| {
                    key != id
                        && self
                            .entries
                            .get(key)
                            .is_some_and(|entry| entry.item.status != "running")
                })
            } else {
                self.order.iter().position(|key| {
                    key != id
                        && self
                            .entries
                            .get(key)
                            .is_some_and(|entry| entry.item.status != "running")
                })
            }
            .unwrap_or(0);
            if let Some(key) = self.order.remove(index) {
                self.entries.remove(&key);
            }
        }
        // Keep metadata and disk offsets, but bound cached text across this chat.
        let mut bytes = self
            .entries
            .values()
            .map(|e| e.input.value.len() + e.output.value.len())
            .sum::<usize>();
        if bytes > WINDOW as usize {
            for id in &self.order {
                let Some(entry) = self.entries.get_mut(id) else {
                    continue;
                };

                for text in [&mut entry.output, &mut entry.input] {
                    if bytes > WINDOW as usize {
                        bytes = bytes.saturating_sub(text.value.len());
                        text.value.clear();
                        text.base = text.total;
                    }
                }
            }
        }
    }
    fn standard(&mut self, item: &Value, at: &str, completed: bool) {
        let Some(id) = item_id(item) else { return };
        let kind = item["type"].as_str().unwrap_or("tool");
        if matches!(
            kind,
            "agentMessage" | "userMessage" | "steeringUserMessage" | "reasoning"
        ) {
            return;
        }
        let entry = self.entry(id, kind, at);
        let before = entry.item.clone();
        entry.item.kind = kind.into();
        entry.item.status = match item["status"].as_str() {
            Some("failed" | "declined" | "denied" | "aborted" | "cancelled") => "failed",
            Some("completed" | "succeeded") => "completed",
            _ if completed => {
                if item["error"].is_null() {
                    "completed"
                } else {
                    "failed"
                }
            }
            _ => "running",
        }
        .into();
        if let Some(command) = item["command"].as_str() {
            entry.item.command = Some(command.chars().take(16384).collect());
        }
        if let Some(cwd) = item["cwd"].as_str() {
            entry.item.cwd = Some(cwd.into());
        }
        if let Some(tool) = item["tool"].as_str() {
            entry.item.tool = Some(tool.into());
        }
        entry.item.title = entry
            .item
            .command
            .as_deref()
            .map(brief)
            .or_else(|| entry.item.tool.clone())
            .unwrap_or_else(|| {
                match kind {
                    "fileChange" => "File changes",
                    "webSearch" => "Web search",
                    "contextCompaction" => "Compacting context",
                    "plan" => "Plan",
                    _ => kind,
                }
                .into()
            });
        let input = match kind {
            "commandExecution" => item["command"].clone(),
            "fileChange" => item["changes"].clone(),
            "webSearch" => item["action"].clone(),
            _ => item["arguments"].clone(),
        };
        let mut input_changed = false;
        if !input.is_null() && entry.input.record.is_none() {
            let value = public_text(&input);
            input_changed = entry.input.value != value || entry.input.base > 0;
            if input_changed {
                entry.input.replace(&value, None);
            }
        }
        if let Some(changes) = item["changes"].as_array() {
            entry.item.files = changes
                .iter()
                .filter_map(|file| file["path"].as_str().map(str::to_owned))
                .collect();
        }
        let output = [
            "aggregatedOutput",
            "result",
            "contentItems",
            "output",
            "error",
        ]
        .iter()
        .find_map(|key| item.get(*key).filter(|value| !value.is_null()));
        let mut output_changed = false;
        if let Some(output) =
            output.filter(|value| !value.is_null() && (entry.output.record.is_none() || completed))
        {
            let value = output_text(output);
            output_changed = entry.output.value != value || entry.output.base > 0;
            entry.output.replace(&value, None);
        }
        entry.item.exit_code = item["exitCode"].as_i64().or(entry.item.exit_code);
        entry.item.duration_ms = item["durationMs"].as_f64().or(entry.item.duration_ms);
        if entry.item.exit_code.is_some_and(|code| code != 0) {
            entry.item.status = "failed".into();
        }
        if before != entry.item || input_changed || output_changed {
            entry.item.updated_at = at.into();
            self.changed(id);
        }
    }
    fn sync_active(&mut self, state: &Value) {
        let at = crate::domain::session_activity::now().to_rfc3339();
        let turns = state["turnHistory"]["history"]["entitiesByKey"]
            .as_object()
            .into_iter()
            .flat_map(|turns| turns.values())
            .chain(state["turns"].as_array().into_iter().flatten());
        for turn in turns {
            for item in turn["items"].as_array().into_iter().flatten() {
                let Some(id) = item_id(item) else { continue };
                let running = matches!(
                    item["status"].as_str(),
                    Some("inProgress" | "in_progress" | "running")
                );
                // Seed already-running items when the tab is opened, and also
                // handle owner patches that replace a whole turn/items array.
                // Never pull completed history into the active journal.
                if running || self.entries.contains_key(id) {
                    self.standard(item, &at, !running);
                }
            }
        }
    }

    fn event(&mut self, message: &Value) {
        let p = &message["params"];
        let at = time(&p["startedAtMs"]);
        match message["method"].as_str() {
            Some("item/started") => self.standard(&p["item"], &at, false),
            Some("item/completed") => self.standard(&p["item"], &at, true),
            Some(
                "item/commandExecution/outputDelta"
                | "item/fileChange/outputDelta"
                | "item/mcpToolCall/progress",
            ) => {
                if let Some(id) = p["itemId"].as_str() {
                    let entry = self.entry(id, "commandExecution", &at);
                    entry.output.append(
                        p["delta"]
                            .as_str()
                            .or_else(|| p["message"].as_str())
                            .unwrap_or(""),
                    );
                    entry.item.updated_at = at;
                    self.changed(id);
                }
            }
            Some("turn/completed") => {
                let failed = !p["turn"]["error"].is_null();
                let ids = self
                    .entries
                    .iter()
                    .filter(|(_, e)| e.item.status == "running" && e.item.started_at <= at)
                    .map(|(id, _)| id.clone())
                    .collect::<Vec<_>>();
                for id in ids {
                    self.entries.get_mut(&id).unwrap().item.status =
                        if failed { "failed" } else { "completed" }.into();
                    self.changed(&id);
                }
                if failed {
                    let id = format!("turn-error:{}", p["turn"]["id"]);
                    let e = self.entry(&id, "error", &at);
                    e.item.title = "Turn failed".into();
                    e.item.status = "failed".into();
                    e.output.replace(&output_text(&p["turn"]["error"]), None);
                    self.changed(&id);
                }
            }
            _ => {}
        }
    }
    fn record(&mut self, value: &Value, start: u64, length: u64) {
        let p = &value["payload"];
        let at = time(&value["timestamp"]);
        if value["type"] == "response_item" {
            let kind = p["type"].as_str().unwrap_or("");
            if matches!(kind, "function_call" | "custom_tool_call") {
                let Some(id) = item_id(p) else { return };
                let name = p["name"].as_str().unwrap_or("Tool");
                let arguments = p
                    .get("arguments")
                    .or_else(|| p.get("input"))
                    .cloned()
                    .unwrap_or(Value::Null);
                let decoded = arguments
                    .as_str()
                    .and_then(|text| serde_json::from_str::<Value>(text).ok())
                    .unwrap_or(arguments.clone());
                let command = decoded["cmd"]
                    .as_str()
                    .or_else(|| decoded["command"].as_str())
                    .map(str::to_owned);
                let entry = self.entry(
                    id,
                    if command.is_some() {
                        "commandExecution"
                    } else {
                        "tool"
                    },
                    &at,
                );
                entry.item.tool = Some(name.into());
                if command.is_some() {
                    entry.item.command = command.clone();
                }
                entry.item.title = command.as_deref().map(brief).unwrap_or_else(|| name.into());
                entry.item.cwd = decoded["workdir"]
                    .as_str()
                    .or_else(|| decoded["cwd"].as_str())
                    .map(str::to_owned);
                entry
                    .input
                    .replace(&public_text(&decoded), Some((start, length)));
                self.changed(id);
            } else if matches!(kind, "function_call_output" | "custom_tool_call_output") {
                let Some(id) = item_id(p) else { return };
                let result = p.get("output").unwrap_or(&Value::Null);
                let output = output_text(result);
                let e = self.entry(id, "tool", &at);
                e.output.replace(&output, Some((start, length)));
                e.item.updated_at = at;
                e.item.status = "completed".into();
                if e.item.title.is_empty() {
                    e.item.title = "Tool result".into();
                }
                let (exit, duration) = result_metadata(result, 0);
                e.item.exit_code = exit.or(e.item.exit_code);
                e.item.duration_ms = duration.or(e.item.duration_ms);
                if e.item.exit_code.is_some_and(|code| code != 0) {
                    e.item.status = "failed".into();
                }
                self.changed(id);
            } else if kind == "compaction" {
                let id = format!("compaction:{start}");
                let e = self.entry(&id, "contextCompaction", &at);
                e.item.title = "Context compacted".into();
                e.item.status = "completed".into();
                self.changed(&id);
            }
        } else if value["type"] == "event_msg" {
            match p["type"].as_str() {
                Some("task_complete"|"turn_complete"|"turn_aborted")=>self.event(&json!({"method":"turn/completed","params":{"turn":{"id":p["turn_id"],"error":p["error"]},"startedAtMs":value["timestamp"]}})),
                Some("context_compacted")=>{let id=format!("compaction:{start}");let e=self.entry(&id,"contextCompaction",&at);e.item.title="Context compacted".into();e.item.status="completed".into();self.changed(&id);},
                _=>{}
            }
        }
    }
    fn refresh(&mut self, older: bool) -> Result<bool> {
        use std::os::unix::fs::MetadataExt;
        let mut file = File::open(&self.path)?;
        let metadata = file.metadata()?;
        let fingerprint = (metadata.dev(), metadata.ino());
        if self.fingerprint.is_some_and(|old| old != fingerprint) || metadata.len() < self.cursor {
            *self = Self::new(self.path.clone());
        }
        self.fingerprint = Some(fingerprint);
        if !self.initialized {
            let start = metadata.len().saturating_sub(WINDOW);
            self.cursor = start;
            self.record_start = start;
            self.older = start;
            self.skipping = start > 0;
            self.initialized = true;
        }
        if older && self.older > 0 {
            let end = self.older;
            let start = end.saturating_sub(WINDOW);
            file.seek(SeekFrom::Start(start))?;
            let mut reader = BufReader::new(file.take(end - start));
            let mut offset = start;
            let mut first = start > 0;
            let mut boundary = start;
            self.loading_older = true;
            loop {
                let mut bytes = Vec::new();
                let read = reader
                    .by_ref()
                    .take((RECORD_LIMIT + 1) as u64)
                    .read_until(b'\n', &mut bytes)?;
                if read == 0 {
                    break;
                }
                let begin = offset;
                offset += read as u64;
                if first {
                    first = !bytes.ends_with(b"\n");
                    if !first {
                        boundary = offset;
                    }
                    continue;
                }
                if bytes.ends_with(b"\n") && bytes.len() <= RECORD_LIMIT {
                    if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
                        self.record(&value, begin, read as u64);
                    }
                } else {
                    first = true;
                    self.skipped += 1;
                }
            }
            self.older = boundary;
            self.loading_older = false;
            return Ok(false);
        }
        file.seek(SeekFrom::Start(self.cursor))?;
        let limit = (metadata.len() - self.cursor).min(WINDOW);
        let mut reader = BufReader::new(file.take(limit));
        loop {
            let bytes = reader.fill_buf()?;
            if bytes.is_empty() {
                break;
            }
            let length = bytes
                .iter()
                .position(|byte| *byte == b'\n')
                .map_or(bytes.len(), |i| i + 1);
            let part = &bytes[..length];
            let ended = part.ends_with(b"\n");
            if !self.skipping {
                if self.pending.len() + part.len() > RECORD_LIMIT {
                    self.pending.clear();
                    self.skipping = true;
                    self.skipped += 1;
                } else {
                    self.pending.extend_from_slice(part);
                }
            }
            self.cursor += length as u64;
            reader.consume(length);
            if ended {
                if self.skipping && self.record_start == self.older && self.older > 0 {
                    self.older = self.cursor;
                }
                if !self.skipping {
                    let pending = std::mem::take(&mut self.pending);
                    if let Ok(value) = serde_json::from_slice::<Value>(&pending) {
                        self.record(&value, self.record_start, self.cursor - self.record_start);
                    }
                }
                self.pending.clear();
                self.skipping = false;
                self.record_start = self.cursor;
            }
        }
        Ok(self.cursor < metadata.len())
    }
}
fn get(source: &Session) -> Result<Arc<Mutex<Journal>>> {
    ensure!(
        source.agent == "codex",
        "Detailed tool activity is only available for Codex sessions"
    );
    let mut cache = cache()
        .lock()
        .map_err(|_| anyhow::anyhow!("Tool journal cache is unavailable"))?;
    cache.retain(|_, journal| {
        journal
            .lock()
            .is_ok_and(|j| j.accessed.elapsed() < Duration::from_secs(120))
    });
    if let Some(journal) = cache.get(&source.id) {
        return Ok(journal.clone());
    }
    let path = super::history_path(&crate::app::core::codex_home(), &source.id)?;
    if cache.len() >= JOURNALS {
        let oldest = cache
            .iter()
            .filter_map(|(id, journal)| journal.lock().ok().map(|j| (id.clone(), j.accessed)))
            .min_by_key(|(_, at)| *at)
            .map(|(id, _)| id);
        if let Some(id) = oldest {
            cache.remove(&id);
        }
    }
    let journal = Arc::new(Mutex::new(Journal::new(path)));
    cache.insert(source.id.clone(), journal.clone());
    Ok(journal)
}
pub(crate) fn read(source: &Session, cursor: Option<&str>, _older: bool) -> Result<Reply> {
    let journal = get(source)?;
    let mut j = journal
        .lock()
        .map_err(|_| anyhow::anyhow!("Tool journal is unavailable"))?;
    j.accessed = Instant::now();
    let catching_up = j.refresh(false)?;
    let active = matches!(source.activity, Activity::Working | Activity::Confirmation);
    let previous = cursor
        .and_then(|cursor| cursor.split_once('/'))
        .and_then(|(g, r)| Some((g.parse::<u64>().ok()?, r.parse::<u64>().ok()?)));
    let reset = previous.is_none_or(|(g, r)| g != j.generation || r > j.revision);
    let revision = if reset { 0 } else { previous.unwrap().1 };
    Ok(Reply {
        cursor: format!("{}/{}", j.generation, j.revision),
        reset,
        items: j
            .entries
            .values()
            .filter(|e| {
                active && e.item.status == "running" && (reset || e.item.revision > revision)
            })
            .map(|e| e.item.clone())
            .collect(),
        retained: j
            .order
            .iter()
            .filter(|id| {
                active
                    && j.entries
                        .get(*id)
                        .is_some_and(|entry| entry.item.status == "running")
            })
            .cloned()
            .collect(),
        has_older: false,
        skipped_records: j.skipped,
        catching_up,
    })
}
pub(crate) fn detail(source: &Session, id: &str, section: &str, offset: usize) -> Result<Detail> {
    ensure!(
        matches!(section, "input" | "output"),
        "Invalid tool detail section"
    );
    let journal = get(source)?;
    let mut j = journal
        .lock()
        .map_err(|_| anyhow::anyhow!("Tool journal is unavailable"))?;
    j.accessed = Instant::now();
    let e = j
        .entries
        .get(id)
        .context("This activity is no longer cached. Refresh the journal.")?;
    let text = if section == "input" {
        &e.input
    } else {
        &e.output
    };
    let mut full = None;
    if text.base > 0
        && let Some((start, length)) = text.record
    {
        ensure!(
            length <= RECORD_LIMIT as u64,
            "This tool result exceeds the preview limit"
        );
        let mut file = File::open(&j.path)?;
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        file.take(length).read_to_end(&mut bytes)?;
        if let Ok(value) = serde_json::from_slice::<Value>(&bytes) {
            let p = &value["payload"];
            ensure!(
                item_id(p) == Some(id),
                "The transcript changed. Refresh the journal."
            );
            full = Some(if section == "input" {
                let value = p
                    .get("arguments")
                    .or_else(|| p.get("input"))
                    .unwrap_or(&Value::Null);
                let parsed = value
                    .as_str()
                    .and_then(|text| serde_json::from_str::<Value>(text).ok());
                public_text(parsed.as_ref().unwrap_or(value))
            } else {
                output_text(&p["output"])
            });
        }
    }
    let (value, base, total) = if let Some(full) = &full {
        (full.as_str(), 0, full.len())
    } else {
        (text.value.as_str(), text.base, text.total)
    };
    let mut start = offset.saturating_sub(base).min(value.len());
    while !value.is_char_boundary(start) {
        start += 1;
    }
    let mut end = (start + CHUNK).min(value.len());
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    Ok(Detail {
        text: value[start..end].into(),
        offset: base + start,
        next_offset: base + end,
        total,
        reset: offset < base || offset > total,
        truncated: base > 0,
        version: e.item.revision,
        epoch: text.epoch,
    })
}
pub(super) fn observe_event(message: &Value) {
    let Some(id) = message["params"]["threadId"].as_str() else {
        return;
    };
    let Some(journal) = watched(id) else { return };
    if let Ok(mut j) = journal.lock()
        && j.accessed.elapsed() < Duration::from_secs(90)
    {
        j.event(message);
    }
}

pub(super) fn observe_current(id: &str, state: &Value) {
    let Some(journal) = watched(id) else { return };
    if let Ok(mut journal) = journal.lock()
        && journal.accessed.elapsed() < Duration::from_secs(90)
    {
        journal.sync_active(state);
    }
}

/// The desktop owner publishes state patches rather than App Server item events.
/// Keep its detailed patches out of the ordinary lightweight session state.
pub(super) fn observe_owner(id: &str, change: &Value, state: &Value) {
    let Some(journal) = watched(id) else { return };
    let Ok(mut j) = journal.lock() else { return };
    if j.accessed.elapsed() >= Duration::from_secs(90) {
        return;
    }
    j.sync_active(state);
    let at = crate::domain::session_activity::now().to_rfc3339();
    if change["type"] == "snapshot" {
        j.sync_active(&change["conversationState"]);
        return;
    }
    let mut changed = HashMap::<String, Value>::new();
    for patch in change["patches"].as_array().into_iter().flatten() {
        let Some(path) = patch["path"].as_array() else {
            continue;
        };
        let Some(index) = path.iter().position(|key| key == "items") else {
            continue;
        };
        if path.len() < index + 2 {
            continue;
        }
        let prefix = &path[..index + 2];
        let mut current = state;
        for key in prefix {
            current = if let Some(index) = key.as_u64() {
                &current[index as usize]
            } else {
                &current[key.as_str().unwrap_or("")]
            };
        }
        let item = if path.len() == prefix.len() {
            &patch["value"]
        } else {
            current
        };
        let Some(item_id) = item["id"].as_str() else {
            continue;
        };
        let target = changed
            .entry(item_id.into())
            .or_insert_with(|| item.clone());
        if path.len() == prefix.len() + 1
            && let Some(field) = path.last().and_then(Value::as_str)
        {
            if patch["op"] == "remove" {
                if let Some(object) = target.as_object_mut() {
                    object.remove(field);
                }
            } else {
                target[field] = patch["value"].clone();
            }
        } else if path.len() > prefix.len() + 1 {
            // Some providers patch a nested MCP result rather than replacing it.
            let field = path[prefix.len()].as_str().unwrap_or("");
            if matches!(field, "result" | "aggregatedOutput") {
                let e = j.entry(item_id, item["type"].as_str().unwrap_or("tool"), &at);
                e.output.append(&output_text(&patch["value"]));
                j.changed(item_id);
            }
        }
    }
    for item in changed.values() {
        j.standard(item, &at, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn journal() -> (tempfile::TempDir, Journal) {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("rollout.jsonl");
        fs::write(&path, "").unwrap();
        (directory, Journal::new(path))
    }
    #[test]
    fn current_owner_state_seeds_active_items_and_handles_whole_turn_replacements() {
        let (_directory, mut journal) = journal();
        let mut state = json!({"turnHistory":{"history":{"entitiesByKey":{"turn:new":{"items":[
            {"id":"done","type":"commandExecution","command":"old command","status":"completed"},
            {"id":"live","type":"commandExecution","command":"sleep 30","status":"inProgress"}
        ]}}}}});
        journal.sync_active(&state);
        let revision = journal.revision;
        journal.sync_active(&state);
        assert_eq!(journal.revision, revision, "Unchanged active state must not advance the journal");
        assert!(!journal.entries.contains_key("done"));
        assert_eq!(journal.entries["live"].item.status, "running");
        assert_eq!(
            journal.entries["live"].item.command.as_deref(),
            Some("sleep 30")
        );
        state["turnHistory"]["history"]["entitiesByKey"]["turn:new"]["items"][1]["status"] =
            json!("completed");
        journal.sync_active(&state);
        assert_eq!(journal.entries["live"].item.status, "completed");
    }

    #[test]
    fn historic_turn_completion_does_not_finish_a_newer_live_command() {
        let (_directory, mut journal) = journal();
        journal.standard(
            &json!({"id":"live","type":"commandExecution","command":"build","status":"inProgress"}),
            "2026-12-06T12:00:00+00:00",
            false,
        );
        journal.record(&json!({"timestamp":"2026-12-06T11:00:00Z","type":"event_msg","payload":{"type":"task_complete"}}),0,100);
        assert_eq!(journal.entries["live"].item.status, "running");
    }

    #[test]
    fn text_cache_is_bounded_even_for_many_live_commands() {
        let (_directory, mut journal) = journal();
        for index in 0..20 {
            let id = index.to_string();
            journal
                .entry(&id, "commandExecution", "2026-12-06T12:00:00+00:00")
                .output
                .append(&"x".repeat(TEXT_LIMIT));
            journal.changed(&id);
        }
        let bytes: usize = journal
            .entries
            .values()
            .map(|entry| entry.input.value.len() + entry.output.value.len())
            .sum();
        assert!(bytes <= WINDOW as usize);
    }

    #[test]
    fn nested_results_report_failures_and_text_versions_only_change_on_replacement() {
        let (_directory, mut j) = journal();
        j.record(&json!({"type":"response_item","payload":{"type":"function_call_output","call_id":"nested","output":[{"type":"text","text":"{\"output\":\"failed\",\"exit_code\":3,\"wall_time_seconds\":0.5}"}]}}),0,100);
        assert_eq!(j.entries["nested"].item.exit_code, Some(3));
        assert_eq!(j.entries["nested"].item.duration_ms, Some(500.0));
        assert_eq!(j.entries["nested"].item.status, "failed");
        let mut text = Text::default();
        text.append("one");
        let epoch = text.epoch;
        text.replace("one two", None);
        assert_eq!(text.epoch, epoch);
        text.replace("replacement", None);
        assert!(text.epoch > epoch);
    }

    #[test]
    fn call_output_identity_and_incremental_reads_preserve_full_arguments() {
        let (_directory, mut j) = journal();
        let records = [
            json!({"timestamp":"2026-12-06T10:00:00Z","type":"response_item","payload":{"type":"function_call","call_id":"call-1","name":"exec_command","arguments":"{\"cmd\":\"printf hello\",\"workdir\":\"/repo\"}"}}),
            json!({"timestamp":"2026-12-06T10:00:01Z","type":"response_item","payload":{"type":"function_call_output","call_id":"call-1","output":"{\"output\":\"hello\\n\",\"exit_code\":0,\"wall_time_seconds\":1.0}"}}),
        ];
        fs::write(&j.path, format!("{}\n{}\n", records[0], records[1])).unwrap();
        j.refresh(false).unwrap();
        assert_eq!(j.entries.len(), 1);
        let e = &j.entries["call-1"];
        assert_eq!(e.item.command.as_deref(), Some("printf hello"));
        assert_eq!(e.item.cwd.as_deref(), Some("/repo"));
        assert_eq!(e.item.status, "completed");
        assert_eq!(e.output.value, "hello\n");
        assert_eq!(e.item.exit_code, Some(0));
        let revision = j.revision;
        j.refresh(false).unwrap();
        assert_eq!(j.revision, revision);
    }
    #[test]
    fn incomplete_records_are_not_lost_and_replaced_logs_reset_the_cache() {
        let (_directory, mut j) = journal();
        fs::write(&j.path, "{\"type\":\"response_item\",\"payload\":").unwrap();
        j.refresh(false).unwrap();
        assert!(j.entries.is_empty());
        use std::io::Write;
        writeln!(fs::OpenOptions::new().append(true).open(&j.path).unwrap(),"{{\"type\":\"custom_tool_call\",\"call_id\":\"one\",\"name\":\"exec\",\"input\":\"full JS code\"}}}}").unwrap();
        j.refresh(false).unwrap();
        assert_eq!(j.entries["one"].input.value, "full JS code");
        let old = j.generation;
        fs::write(&j.path, "").unwrap();
        j.refresh(false).unwrap();
        assert!(j.entries.is_empty());
        assert_ne!(old, j.generation);
    }
    #[test]
    fn live_stdout_deltas_and_final_result_do_not_duplicate_output() {
        let (_directory, mut j) = journal();
        j.event(&json!({"method":"item/started","params":{"item":{"id":"cmd","type":"commandExecution","command":"cargo test","cwd":"/repo","status":"inProgress"}}}));
        for delta in ["hello ", "world\n"] {
            j.event(&json!({"method":"item/commandExecution/outputDelta","params":{"itemId":"cmd","delta":delta}}));
        }
        assert_eq!(j.entries["cmd"].output.value, "hello world\n");
        j.event(&json!({"method":"item/completed","params":{"item":{"id":"cmd","type":"commandExecution","command":"cargo test","status":"failed","aggregatedOutput":"hello world\n","exitCode":1,"durationMs":300}}}));
        assert_eq!(j.entries["cmd"].output.value, "hello world\n");
        assert_eq!(j.entries["cmd"].item.status, "failed");
        assert_eq!(j.entries["cmd"].item.duration_ms, Some(300.0));
    }
    #[test]
    fn bounded_unicode_tail_and_wrapper_output_are_readable() {
        let mut text = Text::default();
        let value = "Привет\n".repeat(100_000);
        text.replace(&value, None);
        assert!(text.value.len() <= TEXT_LIMIT);
        assert_eq!(text.total, value.len());
        text.append("ещё");
        assert!(text.value.ends_with("ещё"));
        assert_eq!(text.base + text.value.len(), text.total);
        assert_eq!(
            output_text(
                &json!([{"type":"input_text","text":"{\"output\":\"test result\",\"exit_code\":0}"}])
            ),
            "test result"
        );
    }
}
