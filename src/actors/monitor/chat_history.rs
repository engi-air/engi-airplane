//! Shared saved chats, observer cursors and a small read-ahead window.
use super::*;
use crate::domain::history::{Anchor, InputPage, Message, Page, TrackedChat};
use crate::domain::session_activity::MessageRole;
use std::time::{Duration, Instant};

const READ_AHEAD: usize = 100;
const INACTIVE_MESSAGES: usize = 10;
const HEAD_INTERVAL: Duration = Duration::from_secs(5);

type InputReply = tokio::sync::oneshot::Sender<Result<InputPage, String>>;

struct Reader {
    source: String,
    boundary: Option<String>,
    agents_only: bool,
    // Selected readers keep their requested range; previews retain a short tail.
    keep: Option<usize>,
}

struct Chat {
    session: Session,
    token: Option<u64>,
    initialized: bool,
    refreshing: bool,
    refresh_requested: bool,
    head: Vec<Message>,
    checked_at: Instant,
    started_at: Instant,
}

enum Request {
    Conversation {
        key: HistoryKey,
        source: String,
        generation: u64,
        before: Option<String>,
        anchor: Option<Anchor>,
        count: usize,
        agents_only: bool,
        requested_at: Instant,
    },
    Inputs {
        key: HistoryKey,
        source: String,
        before: Option<String>,
        reply: InputReply,
    },
}

impl Request {
    fn key(&self) -> &HistoryKey {
        match self {
            Self::Conversation { key, .. } | Self::Inputs { key, .. } => key,
        }
    }
    fn source(&self) -> &str {
        match self {
            Self::Conversation { source, .. } | Self::Inputs { source, .. } => source,
        }
    }
}

#[derive(Default)]
pub(super) struct Chats {
    chats: HashMap<String, Chat>,
    readers: HashMap<HistoryKey, Reader>,
    pending: Vec<Request>,
    next_token: u64,
    selected: HashMap<HistoryClient, HashSet<String>>,
}

fn compact_history(history: &mut History, keep: usize) {
    if history.messages.len() > keep {
        history.messages.drain(..history.messages.len() - keep);
        history.exhausted = false;
    }
    history.cursor = history.messages.first().map(|message| message.cursor.clone());
}

impl Chats {
    pub fn observe(&mut self, state: &mut State, client: HistoryClient, sessions: Vec<String>) {
        let wanted: HashSet<_> = sessions.into_iter().take(32).collect();
        for (key, history) in &mut state.history {
            if key.client == client && !wanted.contains(&key.session) && history.loading {
                let history = Arc::make_mut(history);
                history.loading = false;
                history.generation = history.generation.saturating_add(1);
            }
        }
        self.pending.retain(|request| {
            request.key().client != client || wanted.contains(&request.key().session)
        });
        self.readers
            .retain(|key, _| key.client != client || wanted.contains(&key.session));
        for session in wanted {
            let hidden = state.sessions.iter().any(|source| {
                source.key() == session && !state.preferences.applications.enabled(source.client)
            });
            if !hidden && let Some(source) = state.history_source(&session) {
                self.track(state, &HistoryKey { session, client }, source);
            }
        }
    }
    pub fn select(&mut self, state: &mut State, client: HistoryClient, selected: Option<String>) {
        let directory = selected.as_ref().and_then(|id| state.history_source(id))
            .map(|session| session.working_directory().to_path_buf())
            .filter(|path| !path.as_os_str().is_empty());
        let mut current = HashSet::new();
        if let Some(id) = selected { current.insert(id); }
        if let Some(directory) = directory {
            for key in self.readers.keys().filter(|key| key.client == client) {
                if state.history_source(&key.session).is_some_and(|session| session.working_directory() == directory) {
                    current.insert(key.session.clone());
                }
            }
        }
        let previous = self.selected.insert(client, current.clone()).unwrap_or_default();
        self.pending.retain(|request| {
            let key = request.key();
            key.client != client
                || current.contains(&key.session)
                || (!previous.contains(&key.session)
                    && state
                        .history
                        .get(key)
                        .is_none_or(|history| history.messages.len() <= INACTIVE_MESSAGES))
        });
        for (key, reader) in &mut self.readers {
            if key.client == client {
                reader.keep =
                    (!current.contains(&key.session)).then_some(INACTIVE_MESSAGES);
            }
        }
        for (key, history) in &mut state.history {
            if key.client != client || current.contains(&key.session) {
                continue;
            }
            let history = Arc::make_mut(history);
            if history.messages.len() > INACTIVE_MESSAGES || previous.contains(&key.session)
            {
                history.generation = history.generation.saturating_add(1);
                history.loading = false;
            }
            compact_history(history, INACTIVE_MESSAGES);
            if let Some(reader) = self.readers.get_mut(key) {
                reader.boundary = history.cursor.clone();
            }
        }
        self.trim_inactive_models(state);
    }

    fn trim_inactive_models(&self, state: &mut State) {
        for (source, model) in &mut state.tracked_chats {
            let readers: Vec<_> = self
                .readers
                .values()
                .filter(|reader| &reader.source == source)
                .collect();
            if !readers.iter().any(|reader| reader.keep.is_some())
                || self
                    .pending
                    .iter()
                    .any(|request| request.source() == source)
                || self.chats.get(source).is_some_and(|chat| chat.refreshing)
            {
                continue;
            }
            let mut first_needed = model.messages.len().saturating_sub(INACTIVE_MESSAGES);
            let mut missing = false;
            for reader in readers {
                if let Some(cursor) = &reader.boundary {
                    if let Some(index) = model
                        .messages
                        .iter()
                        .position(|message| &message.cursor == cursor)
                    {
                        first_needed = first_needed.min(index);
                    } else {
                        missing = true;
                        break;
                    }
                }
            }
            let discard = first_needed.saturating_sub(READ_AHEAD);
            if !missing && discard > 0 {
                let model = Arc::make_mut(model);
                model.messages.drain(..discard);
                model.has_older = true;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.chats.is_empty()
    }
    fn track(&mut self, state: &mut State, key: &HistoryKey, session: Session) -> String {
        let source = session.key();
        if self
            .readers
            .get(key)
            .is_some_and(|reader| reader.source != source)
        {
            self.reset(key);
        }
        self.readers.entry(key.clone()).or_insert_with(|| Reader {
            source: source.clone(),
            boundary: None,
            agents_only: false,
            keep: self.selected.get(&key.client).and_then(|selected| (!selected.contains(&key.session)).then_some(INACTIVE_MESSAGES)),
        });
        self.chats.entry(source.clone()).or_insert_with(|| Chat {
            session,
            token: None,
            initialized: false,
            refreshing: false,
            refresh_requested: false,
            head: Vec::new(),
            checked_at: Instant::now(),
            started_at: Instant::now(),
        });
        let model = Arc::make_mut(state.tracked_chats.entry(source.clone()).or_default());
        model.error = None;
        source
    }

    pub fn conversation(
        &mut self,
        state: &mut State,
        key: HistoryKey,
        session: Session,
        generation: u64,
        before: Option<String>,
        anchor: Option<Anchor>,
        count: usize,
        agents_only: bool,
    ) {
        if state
            .history
            .get(&key)
            .is_some_and(|history| history.generation == generation)
        {
            return;
        }
        let source = self.track(state, &key, session);
        self.readers.get_mut(&key).unwrap().agents_only = agents_only;
        let model = &state.tracked_chats[&source];
        let missing_live_anchor = before.is_none()
            && anchor.as_ref().is_some_and(|anchor| {
                !model
                    .messages
                    .iter()
                    .any(|message| matches_anchor(message, anchor))
            });
        let chat = self.chats.get_mut(&source).unwrap();
        if chat.initialized && missing_live_anchor && !chat.refreshing {
            chat.refresh_requested = true;
        }
        let history = Arc::make_mut(state.history.entry(key.clone()).or_default());
        if before.is_none() {
            *history = History::default();
        }
        history.generation = generation;
        history.loading = true;
        history.error = None;
        history.anchor = anchor.clone();
        self.pending.push(Request::Conversation {
            key,
            source,
            generation,
            before,
            anchor,
            count,
            agents_only,
            requested_at: Instant::now(),
        });
    }

    pub fn inputs(
        &mut self,
        state: &mut State,
        key: HistoryKey,
        session: Session,
        before: Option<String>,
        reply: InputReply,
    ) {
        let source = self.track(state, &key, session);
        self.pending.push(Request::Inputs {
            key,
            source,
            before,
            reply,
        });
    }

    pub fn reset(&mut self, key: &HistoryKey) {
        self.pending.retain(|request| request.key() != key);
        if let Some(reader) = self.readers.get_mut(key) {
            reader.boundary = None;
        }
    }

    pub fn forget(&mut self, client: HistoryClient) {
        self.selected.remove(&client);
        self.pending
            .retain(|request| request.key().client != client);
        self.readers.retain(|key, _| key.client != client);
    }

    /// Inactive worktree aliases can change their saved thread. Drop old work.
    pub fn reconcile(&mut self, state: &mut State) {
        self.readers.retain(|key, reader| {
            if state.sessions.iter().any(|session| {
                session.key() == key.session
                    && !state.preferences.applications.enabled(session.client)
            }) {
                return false;
            }
            state
                .history_source(&key.session)
                .is_some_and(|session| session.key() == reader.source)
        });
        self.pending
            .retain(|request| self.readers.contains_key(request.key()));
        let sources: HashSet<_> = self
            .readers
            .values()
            .map(|reader| reader.source.clone())
            .collect();
        self.chats.retain(|source, _| sources.contains(source));
        state
            .tracked_chats
            .retain(|source, _| sources.contains(source));
        for (source, chat) in &mut self.chats {
            if let Some(session) = state
                .sessions
                .iter()
                .find(|session| session.key() == *source)
            {
                chat.session = session.clone();
            }
        }
    }

    pub fn refresh_heads(&mut self, state: &mut State) {
        for (source, chat) in &mut self.chats {
            if chat.initialized
                && chat.token.is_none()
                && !chat.refreshing
                && !chat.refresh_requested
                && chat.checked_at.elapsed() >= HEAD_INTERVAL
            {
                chat.refreshing = true;
                chat.head.clear();
                Arc::make_mut(state.tracked_chats.get_mut(source).unwrap()).error = None;
            }
        }
    }

    pub fn observed(&mut self, state: &mut State, source: &str, token: u64, page: Page) {
        let Some(chat) = self
            .chats
            .get_mut(source)
            .filter(|chat| chat.token == Some(token))
        else {
            return;
        };
        chat.token = None;
        let model = Arc::make_mut(state.tracked_chats.get_mut(source).unwrap());
        model.loading = false;
        model.error = page.error;
        if model.error.is_some() {
            chat.refreshing = false;
            chat.head.clear();
            chat.checked_at = Instant::now();
            return;
        }
        let refreshing = chat.refreshing;
        if chat.refreshing {
            chat.head.splice(0..0, page.messages);
            let overlap = chat.head.iter().find_map(|message| {
                model
                    .messages
                    .iter()
                    .position(|old| old.storage_key() == message.storage_key())
            });
            if let Some(index) = overlap {
                // The overlap itself may have changed during streaming.
                model.messages.truncate(index);
                model.messages.append(&mut chat.head);
                chat.refreshing = false;
                chat.checked_at = Instant::now();
            } else if page.exhausted {
                model.messages = std::mem::take(&mut chat.head);
                model.has_older = false;
                chat.refreshing = false;
                chat.checked_at = Instant::now();
            }
        } else {
            model.messages.splice(0..0, page.messages);
            model.has_older = !page.exhausted;
            chat.initialized = true;
        }
        let refreshed = refreshing && !chat.refreshing;
        // Bound retained image bytes, keeping the newest attachments readable.
        let mut bytes = 0;
        for message in model.messages.iter_mut().rev() {
            bytes += message
                .images
                .iter()
                .map(|image| image.data.len())
                .sum::<usize>();
            if bytes > 40 * 1024 * 1024 {
                message.images.clear();
            }
        }
        if refreshed {
            self.publish_refreshed_history(state, source);
        }
    }

    fn publish_refreshed_history(&mut self, state: &mut State, source: &str) {
        let messages = &state.tracked_chats[source].messages;
        for (key, reader) in &mut self.readers {
            if reader.source != source {
                continue;
            }
            let Some(history) = state
                .history
                .get_mut(key)
                .filter(|history| !history.loading)
            else {
                continue;
            };
            let Some(oldest) = history.messages.first() else {
                continue;
            };
            let position = oldest.storage_key();
            let Some(start) = messages
                .iter()
                .position(|message| message.storage_key() == position)
            else {
                continue;
            };
            let refreshed: Vec<_> = messages[start..]
                .iter()
                .filter(|message| !reader.agents_only || message.role == MessageRole::Agent)
                .cloned()
                .collect();
            if history.messages != refreshed {
                let history = Arc::make_mut(history);
                history.cursor = refreshed.first().map(|message| message.cursor.clone());
                history.messages = refreshed;
                if let Some(keep) = reader.keep {
                    compact_history(history, keep);
                    reader.boundary = history.cursor.clone();
                }
            }
        }
    }

    /// First satisfy readers from memory, then request at most one bounded page per chat.
    pub fn drive(
        &mut self,
        state: &mut State,
        agents: &HashMap<&'static str, mpsc::Sender<AgentCommand>>,
    ) {
        for (source, chat) in &mut self.chats {
            if chat.token.is_some()
                && (chat.started_at.elapsed() > Duration::from_secs(15)
                    || agents
                        .get(chat.session.agent)
                        .is_none_or(|agent| agent.is_closed()))
            {
                chat.token = None;
                chat.refreshing = false;
                chat.head.clear();
                let model = Arc::make_mut(state.tracked_chats.get_mut(source).unwrap());
                model.loading = false;
                model.error = Some("Conversation history reader is unavailable. Try again.".into());
            }
            if chat.refresh_requested && chat.token.is_none() && chat.initialized {
                chat.refresh_requested = false;
                chat.refreshing = true;
                chat.head.clear();
            }
        }
        let requests = std::mem::take(&mut self.pending);
        for request in requests {
            if matches!(&request, Request::Inputs { reply, .. } if reply.is_closed()) {
                continue;
            }
            let source = request.source().to_owned();
            let Some(chat) = self.chats.get(&source) else {
                continue;
            };
            let model = &state.tracked_chats[&source];
            if matches!(&request, Request::Conversation { requested_at, .. } if requested_at.elapsed() >= Duration::from_secs(15))
            {
                self.complete(state, request, Err("The visible message is not available in saved history yet. Retry loading history.".into()));
                continue;
            }
            if (chat.refreshing || chat.refresh_requested || waiting_for_anchor(model, &request))
                && model.error.is_none()
            {
                self.pending.push(request);
                continue;
            }
            if !chat.initialized && model.error.is_none() {
                self.pending.push(request);
                continue;
            }
            let result = requested_page(model, &request);
            match result {
                None if model.error.is_none() => self.pending.push(request),
                result => {
                    let result = result.unwrap_or_else(|| Err(model.error.clone().unwrap()));
                    self.complete(state, request, result);
                }
            }
        }
        self.trim_inactive_models(state);
        let sources: Vec<_> = self.chats.keys().cloned().collect();
        for source in sources {
            let model = &state.tracked_chats[&source];
            let pending = self
                .pending
                .iter()
                .any(|request| request.source() == source && !waiting_for_anchor(model, request));
            let reserve_needed = self
                .readers
                .values()
                .filter(|reader| reader.source == source)
                .any(|reader| {
                    let available = reader
                        .boundary
                        .as_ref()
                        .and_then(|cursor| {
                            model
                                .messages
                                .iter()
                                .position(|message| &message.cursor == cursor)
                        })
                        .unwrap_or(model.messages.len());
                    available < READ_AHEAD
                });
            let chat = self.chats.get_mut(&source).unwrap();
            if chat.token.is_some() || model.error.is_some() {
                continue;
            }
            if !chat.refreshing && !pending && (!model.has_older || !reserve_needed) {
                continue;
            }
            self.next_token = self.next_token.wrapping_add(1);
            let token = self.next_token;
            let cursor = if chat.refreshing {
                chat.head.first().map(|message| message.cursor.clone())
            } else {
                model.messages.first().map(|message| message.cursor.clone())
            };
            let stop_at = chat
                .refreshing
                .then(|| model.messages.last().map(Message::storage_key))
                .flatten();
            let command = AgentCommand::ChatPage {
                session: Box::new(chat.session.clone()),
                source: source.clone(),
                token,
                cursor,
                stop_at,
            };
            let model = Arc::make_mut(state.tracked_chats.get_mut(&source).unwrap());
            match agents
                .get(chat.session.agent)
                .map(|agent| agent.try_send(command))
            {
                Some(Ok(())) => {
                    chat.token = Some(token);
                    chat.started_at = Instant::now();
                    model.loading = true;
                }
                _ => {
                    model.error =
                        Some("Conversation history queue is unavailable. Try again.".into());
                }
            }
        }
        let requests = std::mem::take(&mut self.pending);
        for request in requests {
            if let Some(error) = state
                .tracked_chats
                .get(request.source())
                .and_then(|chat| chat.error.clone())
            {
                self.complete(state, request, Err(error));
            } else {
                self.pending.push(request);
            }
        }
    }

    fn complete(&mut self, state: &mut State, request: Request, result: Result<Page, String>) {
        if let Ok(page) = &result
            && let Some(reader) = self.readers.get_mut(request.key())
            && let Some(oldest) = page.messages.first()
        {
            let messages = &state.tracked_chats[&reader.source].messages;
            let previous = reader.boundary.as_ref().and_then(|cursor| {
                messages
                    .iter()
                    .position(|message| &message.cursor == cursor)
            });
            let requested = messages
                .iter()
                .position(|message| message.cursor == oldest.cursor);
            if previous.is_none() || requested < previous {
                reader.boundary = Some(oldest.cursor.clone());
            }
        }
        match request {
            Request::Conversation {
                key, generation, ..
            } => {
                let Some(history) = state
                    .history
                    .get_mut(&key)
                    .filter(|history| history.generation == generation && history.loading)
                else {
                    return;
                };
                let history = Arc::make_mut(history);
                history.loading = false;
                match result {
                    Ok(page) => {
                        if let Some(oldest) = page.messages.first() {
                            history.cursor = Some(oldest.cursor.clone());
                        }
                        history.messages.splice(0..0, page.messages);
                        history.exhausted = page.exhausted;
                        history.error = page.error;
                        if let Some(reader) = self.readers.get_mut(&key) {
                            if let Some(keep) = reader.keep {
                                compact_history(history, keep);
                                reader.boundary = history.cursor.clone();
                            }
                        }
                    }
                    Err(error) => history.error = Some(error),
                }
            }
            Request::Inputs { reply, .. } => {
                let result = result.map(|page| InputPage {
                    cursor: page.messages.first().map(|message| message.cursor.clone()),
                    items: page
                        .messages
                        .into_iter()
                        .rev()
                        .map(|message| message.text)
                        .collect(),
                    exhausted: page.exhausted,
                });
                let _ = reply.send(result);
            }
        }
    }
}

fn matches_anchor(message: &Message, anchor: &Anchor) -> bool {
    if message.role != anchor.role {
        return false;
    }
    if let Some(expected) = &anchor.message_id
        && let Some(actual) = message.source_id()
    {
        return *expected == actual;
    }
    crate::agents::history::matches_anchor(&message.text, &anchor.text)
        && (anchor.images.is_empty()
            || message
                .images
                .iter()
                .map(|image| &image.id)
                .eq(anchor.images.iter()))
}

/// A recent live message can precede its durable record. Refresh the head instead
/// of traversing the entire older conversation looking for a not-yet-saved item.
fn waiting_for_anchor(model: &TrackedChat, request: &Request) -> bool {
    let Request::Conversation {
        before: None,
        anchor: Some(anchor),
        ..
    } = request
    else {
        return false;
    };
    anchor.message_id.is_some()
        && (!model.has_older || model.messages.len() >= READ_AHEAD)
        && !model
            .messages
            .iter()
            .any(|message| matches_anchor(message, anchor))
}

/// None means the requested boundary or page still lies beyond the loaded tail.
fn requested_page(model: &TrackedChat, request: &Request) -> Option<Result<Page, String>> {
    let (before, anchor, count, agents_only, inputs) = match request {
        Request::Conversation {
            before,
            anchor,
            count,
            agents_only,
            ..
        } => (before, anchor.as_ref(), *count, *agents_only, false),
        Request::Inputs { before, .. } => (before, None, 20, false, true),
    };
    let boundary = if let Some(cursor) = before {
        let position = Message::cursor_key(cursor);
        model
            .messages
            .iter()
            .position(|message| &message.cursor == cursor || message.storage_key() == position)
    } else if let Some(anchor) =
        anchor.filter(|anchor| !anchor.text.is_empty() || !anchor.images.is_empty())
    {
        model
            .messages
            .iter()
            .rposition(|message| matches_anchor(message, anchor))
    } else {
        Some(model.messages.len())
    };
    let Some(boundary) = boundary else {
        return (!model.has_older).then(|| {
            Err(
                "The saved conversation boundary changed. Return to the latest message and retry."
                    .into(),
            )
        });
    };
    let messages: Vec<_> = model.messages[..boundary]
        .iter()
        .rev()
        .filter(|message| {
            if inputs {
                message.role == MessageRole::User
                    && message.question_replies.is_empty()
                    && !message.text.trim().is_empty()
                    && message.text.chars().count() <= 16000
            } else {
                !agents_only || message.role == MessageRole::Agent
            }
        })
        .take(count)
        .cloned()
        .collect();
    if messages.len() < count && model.has_older {
        return None;
    }
    let exhausted = !model.has_older && messages.len() < count;
    Some(Ok(Page {
        messages: messages.into_iter().rev().collect(),
        exhausted,
        error: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture {
        state: State,
        chats: Chats,
        agents: HashMap<&'static str, mpsc::Sender<AgentCommand>>,
        commands: mpsc::Receiver<AgentCommand>,
        saved: Vec<Message>,
        reads: usize,
    }

    impl Fixture {
        fn new() -> Self {
            let session = super::super::tests::session("one", "");
            let (tx, commands) = mpsc::channel(16);
            let saved = (0..500).map(message).collect();
            Self {
                state: State {
                    sessions: vec![session],
                    ..Default::default()
                },
                chats: Chats::default(),
                agents: HashMap::from([("codex", tx)]),
                commands,
                saved,
                reads: 0,
            }
        }
        fn request(&mut self, client: HistoryClient, generation: u64) {
            let key = HistoryKey {
                session: "codex:one".into(),
                client,
            };
            let before = self
                .state
                .history
                .get(&key)
                .and_then(|history| history.cursor.clone());
            self.chats.conversation(
                &mut self.state,
                key,
                super::super::tests::session("one", ""),
                generation,
                before,
                None,
                5,
                false,
            );
            self.chats.drive(&mut self.state, &self.agents);
        }
        fn service_one(&mut self) -> Option<(String, u64)> {
            let command = self.commands.try_recv().ok()?;
            let AgentCommand::ChatPage {
                source,
                token,
                cursor,
                stop_at,
                ..
            } = command
            else {
                panic!("expected a chat page")
            };
            let mut end = cursor
                .as_ref()
                .map(|cursor| {
                    self.saved
                        .iter()
                        .position(|message| &message.cursor == cursor)
                        .unwrap()
                })
                .unwrap_or(self.saved.len());
            let page =
                crate::agents::history::conversation_page(cursor, 20, stop_at.as_deref(), |_| {
                    if end == 0 {
                        return Ok(None);
                    }
                    end -= 1;
                    Ok(Some(self.saved[end].clone()))
                });
            self.reads += 1;
            self.chats.observed(&mut self.state, &source, token, page);
            self.chats.drive(&mut self.state, &self.agents);
            Some((source, token))
        }
        fn fill(&mut self) {
            for _ in 0..100 {
                if self.service_one().is_none() {
                    return;
                }
            }
            panic!("read-ahead must stop at its bounded reserve");
        }
    }

    fn message(index: usize) -> Message {
        Message {
            started_at: None,
            cursor: index.to_string(),
            text: format!("Message {index}"),
            role: if index % 2 == 0 {
                MessageRole::User
            } else {
                MessageRole::Agent
            },
            question_replies: vec![],
            images: vec![],
        }
    }

    fn database_message(index: usize, text: &str, fingerprint: u64) -> Message {
        Message {
            started_at: None,
            cursor: format!(
                "codex-db:{}",
                serde_json::json!({
                    "device":1,"inode":2,"thread":"one","ordinal":index,
                    "item":format!("msg_{index}"),"kind":2,"fingerprint":fingerprint,
                })
            ),
            text: text.into(),
            role: MessageRole::Agent,
            images: vec![],
            question_replies: vec![],
        }
    }

    #[test]
    fn a_new_live_anchor_refreshes_the_head_and_matches_streamed_text_by_id() {
        let mut f = Fixture::new();
        f.saved = (0..500)
            .map(|index| database_message(index, &format!("Message {index}"), 1))
            .collect();
        f.request(HistoryClient::Window, 1);
        f.fill();
        let reads = f.reads;
        f.saved
            .push(database_message(500, "The complete streamed message", 1));
        let key = HistoryKey::window("codex:one".into());
        f.chats.conversation(
            &mut f.state,
            key.clone(),
            super::super::tests::session("one", ""),
            2,
            None,
            Some(Anchor {
                message_id: Some("msg_500".into()),
                text: "The complete streamed".into(),
                role: MessageRole::Agent,
                images: vec![],
            }),
            5,
            false,
        );
        f.chats.drive(&mut f.state, &f.agents);
        f.fill();
        assert_eq!(
            f.reads,
            reads + 1,
            "A missing new anchor must refresh the head instead of scanning the old tail"
        );
        assert!(f.state.history[&key].error.is_none());
        assert!(!f.state.history[&key].loading);
        assert_eq!(f.state.history[&key].messages.len(), 5);
        assert!(f.state.tracked_chats["codex:one"].has_older);
        assert!(f.state.tracked_chats["codex:one"].messages.len() < 140);
    }

    #[test]
    fn an_unsaved_live_anchor_waits_for_the_head_without_loading_the_entire_archive() {
        let mut f = Fixture::new();
        f.saved = (0..500)
            .map(|index| database_message(index, &format!("Message {index}"), 1))
            .collect();
        f.request(HistoryClient::Window, 1);
        f.fill();
        let reads = f.reads;
        let key = HistoryKey::window("codex:one".into());
        f.chats.conversation(
            &mut f.state,
            key.clone(),
            super::super::tests::session("one", ""),
            2,
            None,
            Some(Anchor {
                message_id: Some("msg_500".into()),
                text: "Not saved yet".into(),
                role: MessageRole::Agent,
                images: vec![],
            }),
            5,
            false,
        );
        f.chats.drive(&mut f.state, &f.agents);
        f.fill();
        assert_eq!(f.reads, reads + 1);
        assert!(f.state.history[&key].loading);
        assert!(f.state.tracked_chats["codex:one"].messages.len() < 140);
        f.saved.push(database_message(500, "Now saved", 1));
        f.chats.chats.get_mut("codex:one").unwrap().checked_at -= HEAD_INTERVAL;
        f.chats.refresh_heads(&mut f.state);
        f.chats.drive(&mut f.state, &f.agents);
        f.fill();
        assert!(!f.state.history[&key].loading);
        assert!(f.state.history[&key].error.is_none());
        assert_eq!(f.state.history[&key].messages.len(), 5);
    }

    #[test]
    fn changed_content_does_not_invalidate_a_cached_pagination_position() {
        let old = database_message(2, "Partial", 1);
        let updated = database_message(2, "Complete", 2);
        let model = TrackedChat {
            messages: vec![database_message(1, "Earlier", 1), updated],
            has_older: false,
            ..Default::default()
        };
        let request = Request::Conversation {
            key: HistoryKey::window("codex:one".into()),
            source: "codex:one".into(),
            generation: 1,
            before: Some(old.cursor),
            anchor: None,
            count: 5,
            agents_only: false,
            requested_at: Instant::now(),
        };
        let page = requested_page(&model, &request).unwrap().unwrap();
        assert_eq!(page.messages.len(), 1);
        assert_eq!(page.messages[0].text, "Earlier");
        let anchor = Anchor {
            message_id: Some("msg_2".into()),
            text: "Earlier".into(),
            role: MessageRole::Agent,
            images: vec![],
        };
        assert!(
            !matches_anchor(&model.messages[0], &anchor),
            "Repeated text must not override a known message ID"
        );
        assert!(matches_anchor(&model.messages[1], &anchor));
    }

    #[test]
    #[ignore = "reads a locally specified saved conversation without printing its contents"]
    fn inspect_local_shared_history() {
        use crate::agents::sessions::SessionProvider;
        let thread = std::env::var("ENGI_AIRPLANE_HISTORY_THREAD_ID").expect("Set ENGI_AIRPLANE_HISTORY_THREAD_ID");
        let provider = crate::agents::codex::Codex::default();
        let mut session = super::super::tests::session("one", "");
        session.id = thread;
        let latest = provider.conversation_page(&session, None, 1, None);
        assert!(latest.error.is_none());
        let latest = latest.messages.last().expect("Saved conversation is empty");
        let anchor = Anchor {
            message_id: latest.source_id(),
            text: latest.text.chars().take(20).collect(),
            role: latest.role,
            images: latest.images.iter().map(|image| image.id.clone()).collect(),
        };
        let mut state = State {
            sessions: vec![session.clone()],
            ..Default::default()
        };
        let key = HistoryKey::window(session.key());
        let mut chats = Chats::default();
        let (sender, mut commands) = mpsc::channel(16);
        let agents = HashMap::from([("codex", sender)]);
        chats.conversation(
            &mut state,
            key.clone(),
            session,
            1,
            None,
            Some(anchor),
            5,
            false,
        );
        chats.drive(&mut state, &agents);
        let mut pages = 0;
        while let Ok(AgentCommand::ChatPage {
            source,
            token,
            session,
            cursor,
            stop_at,
        }) = commands.try_recv()
        {
            pages += 1;
            assert!(
                pages <= 15,
                "A recent anchor must not scan the whole archive"
            );
            let page =
                provider.conversation_page(&session, cursor.as_deref(), 20, stop_at.as_deref());
            assert!(page.error.is_none(), "{:?}", page.error);
            chats.observed(&mut state, &source, token, page);
            chats.drive(&mut state, &agents);
        }
        assert_eq!(state.history[&key].messages.len(), 5);
        assert!(!state.history[&key].loading);
        assert!(state.history[&key].error.is_none());
        println!(
            "Read {pages} pages; {} cached messages; 5 visible messages",
            state.tracked_chats[&key.session].messages.len()
        );
    }

    #[test]
    fn requested_slice_arrives_before_the_reserve_and_read_ahead_stops() {
        let mut f = Fixture::new();
        f.request(HistoryClient::Window, 1);
        f.service_one().unwrap();
        let key = HistoryKey::window("codex:one".into());
        assert_eq!(f.state.history[&key].messages.len(), 5);
        assert!(!f.state.history[&key].loading);
        assert!(f.state.tracked_chats["codex:one"].loading);
        f.fill();
        let model = &f.state.tracked_chats["codex:one"];
        let boundary = model
            .messages
            .iter()
            .position(|message| message.cursor == "495")
            .unwrap();
        assert!((100..120).contains(&boundary));
        assert!(model.has_older);
        assert!(!model.loading);
        assert_eq!(f.reads, 6);
        assert_eq!(
            f.state.history[&key].messages.len(),
            5,
            "Reserve must not appear in the rendered slice"
        );
        f.request(HistoryClient::Web(7), 1);
        assert!(
            !f.state.history[&HistoryKey {
                session: "codex:one".into(),
                client: HistoryClient::Web(7)
            }]
                .loading
        );
        assert_eq!(f.state.tracked_chats.len(), 1);
        assert!(
            f.commands.try_recv().is_err(),
            "Another reader must use the shared cache"
        );
        for generation in 2..=6 {
            f.request(HistoryClient::Window, generation);
        }
        f.fill();
        let model = &f.state.tracked_chats["codex:one"];
        assert!(
            (100..120).contains(
                &model
                    .messages
                    .iter()
                    .position(|message| message.cursor == "470")
                    .unwrap()
            )
        );
    }

    #[test]
    fn heads_refresh_across_multiple_pages_and_replace_streaming_content() {
        let mut f = Fixture::new();
        f.request(HistoryClient::Window, 1);
        f.fill();
        let oldest = f.state.tracked_chats["codex:one"].messages[0]
            .cursor
            .clone();
        f.saved[499].text = "Updated streaming message".into();
        f.saved.extend((500..560).map(message));
        f.chats.chats.get_mut("codex:one").unwrap().checked_at -= HEAD_INTERVAL;
        f.chats.refresh_heads(&mut f.state);
        f.chats.drive(&mut f.state, &f.agents);
        f.fill();
        let model = &f.state.tracked_chats["codex:one"];
        assert_eq!(model.messages[0].cursor, oldest);
        assert_eq!(model.messages.last().unwrap().cursor, "559");
        assert_eq!(
            model
                .messages
                .iter()
                .filter(|message| message.cursor == "499")
                .count(),
            1
        );
        assert_eq!(
            model
                .messages
                .iter()
                .find(|message| message.cursor == "499")
                .unwrap()
                .text,
            "Updated streaming message"
        );
        let history = &f.state.history[&HistoryKey::window("codex:one".into())];
        assert_eq!(history.messages.first().unwrap().cursor, "495");
        assert_eq!(history.messages.last().unwrap().cursor, "559");
        assert_eq!(
            history.messages.len(),
            65,
            "Open history must include every new message, not a stale page plus the live tail"
        );
        assert_eq!(history.messages[4].text, "Updated streaming message");
        let reads = f.reads;
        f.chats.chats.get_mut("codex:one").unwrap().checked_at -= HEAD_INTERVAL;
        f.chats.refresh_heads(&mut f.state);
        f.chats.drive(&mut f.state, &f.agents);
        f.fill();
        assert_eq!(
            f.reads,
            reads + 1,
            "Unchanged head should require one bounded read"
        );
    }

    #[test]
    fn sent_inputs_use_the_same_model_without_exposing_extra_chat_messages() {
        let mut f = Fixture::new();
        f.request(HistoryClient::Window, 1);
        f.fill();
        let (reply, mut response) = tokio::sync::oneshot::channel();
        f.chats.inputs(
            &mut f.state,
            HistoryKey::window("codex:one".into()),
            super::super::tests::session("one", ""),
            None,
            reply,
        );
        f.chats.drive(&mut f.state, &f.agents);
        let page = response.try_recv().unwrap().unwrap();
        assert_eq!(page.items.len(), 20);
        assert_eq!(page.items[0], "Message 498");
        assert_eq!(page.items[19], "Message 460");
        assert!(!page.exhausted);
        f.fill();
        assert_eq!(
            f.state.history[&HistoryKey::window("codex:one".into())]
                .messages
                .len(),
            5
        );
        assert_eq!(f.state.tracked_chats.len(), 1);
    }

    #[test]
    fn inactive_preview_loads_are_not_cancelled_when_selection_is_unchanged() {
        let mut f = Fixture::new();
        f.chats.select(&mut f.state, HistoryClient::Window, None);
        f.request(HistoryClient::Window, 1);
        f.chats.select(&mut f.state, HistoryClient::Window, None);
        assert!(f.state.history[&HistoryKey::window("codex:one".into())].loading);
        f.fill();
        let history = &f.state.history[&HistoryKey::window("codex:one".into())];
        assert_eq!(history.messages.len(), 5);
        assert!(!history.loading);
    }

    #[test]
    fn leaving_a_chat_keeps_ten_messages_without_discarding_another_readers_history() {
        let mut f = Fixture::new();
        let id = "codex:one".to_owned();
        f.chats.select(&mut f.state, HistoryClient::Window, Some(id.clone()));
        f.chats.select(&mut f.state, HistoryClient::Web(7), Some(id.clone()));
        for generation in 1..=30 { f.request(HistoryClient::Window, generation); f.fill(); }
        for generation in 1..=25 { f.request(HistoryClient::Web(7), generation); f.fill(); }
        let window = HistoryKey::window(id.clone());
        let web = HistoryKey {session:id.clone(), client:HistoryClient::Web(7)};
        let other_history = f.state.history[&web].messages.clone();
        assert_eq!(f.state.history[&window].messages.len(), 150);
        f.chats.select(&mut f.state, HistoryClient::Window, None);
        assert_eq!(f.state.history[&window].messages.len(), 10);
        assert_eq!(f.state.history[&web].messages, other_history);
        assert!(!f.state.history[&window].exhausted);
        f.chats.select(&mut f.state, HistoryClient::Web(7), None);
        assert_eq!(f.state.history[&web].messages.len(), 10);
        assert!(f.state.tracked_chats[&id].messages.len() <= READ_AHEAD + 10);
        let boundary = f.state.history[&window].cursor.clone();
        f.chats.select(&mut f.state, HistoryClient::Window, Some(id.clone()));
        let generation = f.state.history[&window].generation + 1;
        f.request(HistoryClient::Window, generation);
        f.fill();
        assert_eq!(f.state.history[&window].messages.len(), 15);
        assert_ne!(f.state.history[&window].cursor, boundary);
        assert_eq!(f.state.history[&web].messages.len(), 10);
    }

    #[test]
    fn selected_task_preserves_all_observed_agents_histories() {
        let mut f = Fixture::new();
        let sibling = super::super::tests::session("two", "");
        let mut other = super::super::tests::session("other", "");
        other.cwd = "/elsewhere".into();
        f.state.sessions.extend([sibling, other]);
        let ids = ["codex:one", "codex:two", "codex:other"];
        f.chats.observe(&mut f.state, HistoryClient::Window, ids.iter().map(|id| (*id).into()).collect());
        for id in ids {
            f.state.history.insert(HistoryKey::window(id.into()), Arc::new(History {
                messages:(0..20).map(message).collect(), ..Default::default()
            }));
        }
        f.chats.select(&mut f.state, HistoryClient::Window, Some("codex:one".into()));
        assert_eq!(f.state.history[&HistoryKey::window("codex:one".into())].messages.len(), 20);
        assert_eq!(f.state.history[&HistoryKey::window("codex:two".into())].messages.len(), 20);
        assert_eq!(f.state.history[&HistoryKey::window("codex:other".into())].messages.len(), 10);
        f.chats.select(&mut f.state, HistoryClient::Window, Some("codex:two".into()));
        assert_eq!(f.state.history[&HistoryKey::window("codex:one".into())].messages.len(), 20);
        assert_eq!(f.state.history[&HistoryKey::window("codex:two".into())].messages.len(), 20);
        f.chats.select(&mut f.state, HistoryClient::Window, None);
        assert_eq!(f.state.history[&HistoryKey::window("codex:one".into())].messages.len(), 10);
        assert_eq!(f.state.history[&HistoryKey::window("codex:two".into())].messages.len(), 10);
    }

    #[test]
    fn explicit_observers_keep_only_needed_models_and_cancel_hidden_reads() {
        let mut f = Fixture::new();
        f.chats.observe(
            &mut f.state,
            HistoryClient::Window,
            vec!["codex:one".into()],
        );
        f.chats.drive(&mut f.state, &f.agents);
        f.fill();
        assert_eq!(f.state.tracked_chats["codex:one"].messages.len(), 100);
        assert!(
            f.state.history.is_empty(),
            "Observing must not expand the rendered history"
        );
        f.request(HistoryClient::Web(7), 1);
        f.fill();
        f.chats
            .observe(&mut f.state, HistoryClient::Window, Vec::new());
        f.chats.reconcile(&mut f.state);
        assert_eq!(
            f.state.tracked_chats.len(),
            1,
            "Another observer still needs the model"
        );
        f.chats
            .observe(&mut f.state, HistoryClient::Web(7), Vec::new());
        f.chats.reconcile(&mut f.state);
        assert!(f.state.tracked_chats.is_empty());

        f.request(HistoryClient::Window, 1);
        assert!(f.state.history[&HistoryKey::window("codex:one".into())].loading);
        f.chats
            .observe(&mut f.state, HistoryClient::Window, Vec::new());
        f.chats.reconcile(&mut f.state);
        assert!(!f.state.history[&HistoryKey::window("codex:one".into())].loading);
        assert!(f.chats.pending.is_empty());
    }

    #[test]
    fn complete_history_and_observer_cleanup_reject_late_pages() {
        let mut f = Fixture::new();
        f.saved = (0..9).map(message).collect();
        f.request(HistoryClient::Window, 1);
        let (source, token) = f.service_one().unwrap();
        assert!(!f.state.tracked_chats[&source].has_older);
        f.chats.forget(HistoryClient::Window);
        f.chats.reconcile(&mut f.state);
        assert!(f.state.tracked_chats.is_empty());
        f.chats
            .observed(&mut f.state, &source, token, Page::default());
        assert!(f.state.tracked_chats.is_empty());
    }

    #[test]
    fn failure_can_be_retried_without_duplicate_inflight_reads() {
        let mut f = Fixture::new();
        f.request(HistoryClient::Window, 1);
        let AgentCommand::ChatPage { source, token, .. } = f.commands.try_recv().unwrap() else {
            panic!()
        };
        f.chats.observed(
            &mut f.state,
            &source,
            token,
            Page {
                error: Some("Read failed".into()),
                ..Default::default()
            },
        );
        f.chats.drive(&mut f.state, &f.agents);
        let key = HistoryKey::window("codex:one".into());
        assert_eq!(f.state.history[&key].error.as_deref(), Some("Read failed"));
        f.request(HistoryClient::Window, 2);
        f.chats.drive(&mut f.state, &f.agents);
        f.fill();
        assert!(f.state.history[&key].error.is_none());
        assert_eq!(f.state.history[&key].messages.len(), 5);
    }
}
