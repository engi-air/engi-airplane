/* Projection into plain display data. No DOM nodes or rendering instructions. */
(() => {
  'use strict';

  function messageIdentity(message) {
    const id = message.id || '';
    if (id.startsWith('codex-db:')) {
      try { return 'rollout-message:' + JSON.parse(id.slice(9)).item; } catch {}
    }
    if (/^\d+:\d+:\d+:\d+:\d+$/.test(id)) return id.slice(0, id.lastIndexOf(':'));
    return id;
  }

  function imageSources(message) {
    return [...(message.html || '').matchAll(/<img\b[^>]*\bsrc=["']([^"']+)["']/gi)].map(match => match[1]);
  }

  function sameUserMessageContent(left, right, {allowMissingImages = false} = {}) {
    if (left.role !== 'user' || right.role !== 'user') return false;
    if (left.html === right.html) return true;
    if (typeof left.text !== 'string' || typeof right.text !== 'string' ||
        left.text.trimEnd() !== right.text.trimEnd()) return false;
    const leftImages = imageSources(left), rightImages = imageSources(right);
    if (leftImages.length !== rightImages.length) {
      return allowMissingImages && (!leftImages.length || !rightImages.length);
    }
    return leftImages.every((image, index) => image === rightImages[index]);
  }

  function mergeMessageContent(previous, incoming) {
    const merged = {...previous, ...incoming};
    if (sameUserMessageContent(previous, incoming, {allowMissingImages:true}) && imageSources(previous).length && !imageSources(incoming).length) {
      merged.html = previous.html;
    }
    return merged;
  }

  window.EngiViews.sameUserMessageContent = sameUserMessageContent;
  window.EngiViews.mergeMessageContent = mergeMessageContent;

  function isConversationMessage(message) {
    return !(message.id || '').startsWith('monitor-auto-allow:');
  }
  window.EngiViews.isConversationMessage = isConversationMessage;

  function mergeMessages(saved, recent) {
    return mergeMessageSequences(saved.filter(isConversationMessage), recent.filter(isConversationMessage));
  }

  // Conversation identities survive moving between live and saved worktree rows.
  window.EngiViews.sessionPin = function sessionPin(snapshot, source) {
    const keys = snapshot.pinnedSessions || [];
    const directory = source.fullDirectory || source.directory;
    const identities = new Set([source.id]);
    if (source.savedSession?.id) identities.add(`codex:${source.savedSession.id}`);
    const exact = keys.findIndex(key => identities.has(key));
    const index = exact !== -1 ? exact : keys.findIndex(key =>
      (key.startsWith('worktree:') && directory &&
        (directory === key.slice(9) || directory.startsWith(key.slice(9) + '/'))));
    return {pinned: index !== -1, pinOrder: index === -1 ? 0 : index - 512,
      pinKey: index === -1 ? source.id : keys[index]};
  };

  const inactiveMessages = 10;
  function sessionHeading(session) {
    const directory = session.fullDirectory || session.directory || '';
    return directory.replace(/\/+$/, '').split('/').at(-1) || directory || session.title;
  }
  window.EngiViews.sessionHeading = sessionHeading;
  // Merge chronological per-agent streams without ever reordering a stream.
  // Untimed heads are taken in stable agent order: their relative time is unknown.
  window.EngiViews.mergeAgentMessages = function mergeAgentMessages(streams) {
    const positions = streams.map(() => 0), result = [];
    while (true) {
      let chosen = -1, chosenTime = Infinity;
      for (let index = 0; index < streams.length; index++) {
        const message = streams[index].messages[positions[index]];
        if (!message) continue;
        const parsed = Date.parse(message.startedAt);
        const time = Number.isFinite(parsed) ? parsed : -Infinity;
        if (chosen < 0 || time < chosenTime) { chosen = index; chosenTime = time; }
      }
      if (chosen < 0) break;
      const stream = streams[chosen], message = stream.messages[positions[chosen]++];
      result.push({...message, _key:JSON.stringify([stream.id, message._key || message.id || positions[chosen]]),
        agentId:stream.id, agentLabel:stream.label, agentColor:stream.color});
    }
    return result.map((message, index) => ({...message,
      showAgentLabel: !(message.role === 'user' && result[index - 1]?.role === 'user' &&
        result[index - 1].agentId === message.agentId),
      latest:index === result.length - 1,
    }));
  };
  window.EngiViews.agentRequestRows = function agentRequestRows(agents, models, selected) {
    const sources = new Map(models.map(model => [model.id, model]));
    return agents.map(agent => {
      const approval = agent.id === selected ? null : sources.get(agent.id)?.approval || null;
      return {...agent, approval:approval ? {...approval, agentLabel:agent.label, agentColor:agent.color} : null};
    });
  };
  window.EngiViews.groupFolderSessions = function groupFolderSessions(sources, selected, choices, numbering, names = {}) {
    const folders = new Map(), byId = new Map();
    for (const source of sources) {
      const directory = source.fullDirectory || source.directory;
      const key = directory ? directory.replace(/\/+$/, '') || '/' : `session:${source.id}`;
      if (!folders.has(key)) folders.set(key, {key, members:[]});
      const group = folders.get(key);
      if (!group.members.some(member => member.id === source.id)) group.members.push(source);
      byId.set(source.id, group);
    }
    for (const group of folders.values()) {
      group.members.sort((a, b) => a.id.localeCompare(b.id));
      const order = numbering.get(group.key) || [];
      const identity = member => member.savedSession?.id ? `codex:${member.savedSession.id}` : member.id;
      for (const member of group.members) if (!order.includes(identity(member))) order.push(identity(member));
      numbering.set(group.key, order);
      const preferred = group.members.find(member => member.id === selected) ||
        group.members.find(member => member.id === choices.get(group.key)) || group.members[0];
      group.current = preferred.id;
      choices.set(group.key, preferred.id);
      group.status = group.members.some(member => member.request || member.status === 'request') ? 'request' :
        group.members.some(member => member.status === 'working') ? 'working' : preferred.status || 'idle';
      const agents = group.members.filter(member => !member.kind || member.savedSession);
      group.agents = agents.map(member => ({
        _key:member.id, id:member.id, number:order.indexOf(identity(member)) + 1,
        label:names[identity(member)] || (agents.length === 1 ? 'Agent' : member.title && member.title !== sessionHeading(member)
          ? member.title : `Agent ${order.indexOf(identity(member)) + 1}`),
        title:member.title || member.id, selected:member.id === group.current,
        model:member.model || member.savedSession?.model || '',
        status:member.request ? 'request' : member.status || 'idle',
      })).sort((a, b) => a.number - b.number);
    }
    for (const key of numbering.keys()) if (!folders.has(key)) { numbering.delete(key); choices.delete(key); }
    return byId;
  };
  window.EngiViews.compactChatCache = function compactChatCache(source) {
    const history = source.history;
    const old = history?.messages || [];
    const recent = source.conversation || [];
    if (old.length <= inactiveMessages && recent.length <= inactiveMessages) return source;
    return {...source,
      ...(old.length > inactiveMessages ? {history:{...history, messages:old.slice(-inactiveMessages), exhausted:false, loading:false}} : {}),
      ...(recent.length > inactiveMessages ? {conversation:recent.slice(-inactiveMessages)} : {}),
    };
  };

  function sameVisibleMessage(left, right) {
    if (left.id && right.id && messageIdentity(left) === messageIdentity(right)) return true;
    if (left.role !== right.role) return false;
    const transcript = message => /^\d+:\d+:\d+:\d+:\d+$/.test(message.id || '');
    const leftId = messageIdentity(left), rightId = messageIdentity(right);
    const userAlias = left.role === 'user' &&
      ((/^rollout-message:msg_/.test(leftId) && /^rollout-message:[0-9a-f-]{36}$/.test(rightId)) ||
       (/^rollout-message:msg_/.test(rightId) && /^rollout-message:[0-9a-f-]{36}$/.test(leftId)));
    if (transcript(left) || transcript(right) || userAlias) {
      const timeDifference = Math.abs(Date.parse(left.startedAt) - Date.parse(right.startedAt));
      if (userAlias && Number.isFinite(timeDifference) && timeDifference > 1000) return false;
      const timedEcho = timeDifference <= 1000;
      if (left.html === right.html || sameUserMessageContent(left, right, {allowMissingImages:timedEcho})) return true;
    }
    const acknowledgement = (left.id || '').startsWith('monitor-input:') || (left.id || '').startsWith('monitor-answer:');
    return acknowledgement && !(right.id || '').startsWith('monitor-') && left.role === 'user' && right.role === 'user' &&
      Date.parse(right.startedAt) >= Date.parse(left.startedAt) && sameUserMessageContent(left, right, {allowMissingImages:true});
  }

  function preferCurrentMessage(cached, current) {
    const cachedTime = Date.parse(cached.updatedAt), currentTime = Date.parse(current.updatedAt);
    const plain = message => (message.html || '').replace(/<[^>]*>/g, '');
    const oldText = plain(cached), newText = plain(current);
    const newer = Number.isFinite(cachedTime) && Number.isFinite(currentTime) && currentTime > cachedTime;
    const regressed = currentTime < cachedTime ||
      (!newer && oldText.length > newText.length && oldText.startsWith(newText));
    const lostImage = /<img\b/.test(cached.html || '') && !/<img\b/.test(current.html || '');
    return regressed || lostImage ? {...current, ...cached, id:current.id} : mergeMessageContent(cached, current);
  }

  function storagePosition(message) {
    const id = message?.id || '';
    if (id.startsWith('codex-db:')) {
      try {
        const cursor = JSON.parse(id.slice(9));
        if (Number.isFinite(cursor.ordinal)) return {source:`db:${cursor.thread}`, position:cursor.ordinal};
      } catch {}
    }
    if (/^\d+:\d+:\d+:\d+:\d+$/.test(id)) {
      const [device, inode, offset] = id.split(':');
      return {source:`file:${device}:${inode}`, position:BigInt(offset)};
    }
    return null;
  }

  function compareMessageOrder(left, right) {
    const a = storagePosition(left), b = storagePosition(right);
    if (a && b && a.source === b.source) return a.position < b.position ? -1 : a.position > b.position ? 1 : 0;
    const leftTime = Date.parse(left?.startedAt), rightTime = Date.parse(right?.startedAt);
    if (Number.isFinite(leftTime) && Number.isFinite(rightTime)) return Math.sign(leftTime - rightTime);
    return null;
  }

  // The primary sequence owns chronology and visible IDs. Supplemental messages
  // fill gaps using storage positions or neighbouring matches, never an old tail
  // blindly appended after the newest saved message.
  function mergeMessageSequences(primary, supplemental, cached = false) {
    if (!supplemental.length) return primary.slice();
    if (!primary.length) return supplemental.slice();
    const exact = new Map(primary.map(message => [messageIdentity(message), message]));
    const positions = new Map(primary.map((message, index) => [message, index]));
    const byHtml = new Map(), byUserText = new Map();
    const addCandidate = (index, key, message) => {
      if (!index.has(key)) index.set(key, []);
      index.get(key).push(message);
    };
    for (const message of primary) {
      addCandidate(byHtml, `${message.role}:${message.html || ''}`, message);
      if (message.role === 'user' && typeof message.text === 'string') {
        addCandidate(byUserText, message.text.trimEnd(), message);
      }
    }
    const matches = supplemental.map(message => message.id ? exact.get(messageIdentity(message)) : undefined);
    const used = new Set(matches.filter(Boolean));
    for (let index = supplemental.length - 1; index >= 0; index--) {
      if (matches[index]) continue;
      const message = supplemental[index];
      const candidates = [...(byHtml.get(`${message.role}:${message.html || ''}`) || []),
        ...(message.role === 'user' && typeof message.text === 'string' ? byUserText.get(message.text.trimEnd()) || [] : [])];
      let current;
      for (const candidate of candidates) {
        if (!used.has(candidate) && (!current || positions.get(candidate) > positions.get(current)) && sameVisibleMessage(message, candidate)) current = candidate;
      }
      if (current) { matches[index] = current; used.add(current); }
    }
    const overlaps = matches.some(Boolean);
    if (cached && !overlaps) {
      const order = compareMessageOrder(primary.at(-1), supplemental.at(-1));
      // An older cache is outside this refreshed window. An unrelated cache with
      // no ordering evidence must not resurrect old messages at the bottom.
      if (order === null || order >= 0) return primary;
    }
    const result = [];
    let nextPrimary = 0;
    for (let index = 0; index < supplemental.length; index++) {
      const message = supplemental[index], matched = matches[index];
      if (matched) {
        const position = positions.get(matched);
        if (position < nextPrimary) continue;
        result.push(...primary.slice(nextPrimary, position));
        const content = cached ? preferCurrentMessage(message, matched) : preferCurrentMessage(matched, message);
        result.push({...content, id:matched.id});
        nextPrimary = position + 1;
        continue;
      }
      let following = primary.length;
      for (let next = index + 1; next < matches.length; next++) {
        if (matches[next]) { following = positions.get(matches[next]); break; }
      }
      let position = nextPrimary;
      while (position < following) {
        const order = compareMessageOrder(primary[position], message);
        if (order === null || order > 0) break;
        position++;
      }
      // Without a shared clock, preserve gaps in the supplemental sequence before
      // its next anchor. A wholly new live sequence follows the saved window.
      if (!overlaps && !cached && position === nextPrimary &&
          compareMessageOrder(primary[position], message) === null) position = following;
      result.push(...primary.slice(nextPrimary, position), message);
      nextPrimary = position;
    }
    result.push(...primary.slice(nextPrimary));
    return result;
  }

  function mergeVisibleTail(messages, retained = []) {
    return mergeMessageSequences(messages, retained.slice(-inactiveMessages), true);
  }

  function rememberVisibleTail(items, previous = [], recent = []) {
    const metadata = new Map();
    for (const message of [...previous, ...recent.slice(-50)]) {
      if (!message.id) continue;
      const key = messageIdentity(message), known = metadata.get(key);
      metadata.set(key, known ? preferCurrentMessage(known, message) : message);
    }
    return items.slice(-inactiveMessages).filter(message => message.id).map(message => ({
      ...metadata.get(messageIdentity(message)), ...message,
    }));
  }
  window.EngiViews.mergeVisibleTail = mergeVisibleTail;
  window.EngiViews.rememberVisibleTail = rememberVisibleTail;

  window.EngiViews.sessionModel = function sessionModel(session, presentation) {
    const {
      selected, expanded, history, historyVisible, conversationStart, draft, filter, composerFocused,
      historyError, counts, contexts, preview,
    } = presentation;
    const targetBranch = session.pullRequest?.pull_request?.base;
    const branchLabel = session.branch
      ? session.branch + (targetBranch ? ` → ${targetBranch}` : '') : null;
    const recent = (session.conversation || []).slice(conversationStart);
    const fileHistoryVisible = presentation.fileHistoryVisible ?? historyVisible;
    const saved = fileHistoryVisible ? history.messages || [] : [];
    const displayed = mergeVisibleTail(
      mergeMessages(selected ? saved : saved.slice(-inactiveMessages), selected ? recent : recent.slice(-inactiveMessages)),
      presentation.retainedTail);
    if (displayed.length === 0) displayed.push({role: 'agent', html: session.html});

    const visibleMessages = selected ? displayed : displayed.slice(-1);
    const messages = visibleMessages.map((message, index) => ({
      _key: historyVisible ? `message:${message.id || 'empty'}` : 'latest',
      id: message.id || null,
      startedAt: message.startedAt || null,
      updatedAt: message.updatedAt || null,
      text: message.text,
      role: message.role,
      html: message.html || '',
      questionReplies: message.questionReplies || [],
      latest: index === visibleMessages.length - 1,
      history: historyVisible,
    }));

    const available = !session.request && ['idle', 'finished', 'error'].includes(session.status);
    const sending = session.sending === true;
    const showNote = history.loading || historyError;
    const progress = {
      id: session.id,
      status: session.status,
      selected,
      preview,
      request: Boolean(session.request),
      progress: session.progress || '',
      interrupted: Boolean(session.interrupted),
      interrupting: Boolean(session.interrupting),
      canInterrupt: Boolean(session.canInterrupt),
    };

    const actions = [];
    const commandIcons = {
      'resume-session': 'engi', 'local-diff': 'diff', 'open-vscode': 'vscode', 'open-terminal': 'terminal',
      session: 'chat', 'session-back': 'arrow-left', rename: 'edit',
      'chat-settings': 'settings', seen: 'check', open: 'arrow-right', 'leave-session': 'log-out',
      'activate-application': session.app === 'Terminal' ? 'terminal' : session.app === 'VS Code' ? 'vscode' : 'arrow-right',
    };
    const command = (name, label, extra = {}) => ({_key: name, command: name, icon: commandIcons[name], label, ...extra});
    if (!selected || !presentation.splitMode) {
      actions.push(command(selected ? 'session-back' : 'session', selected ? 'Back to sessions' : 'Open chat'));
    }
    if (presentation.native !== false && session.app && session.appId !== 'engi') {
      actions.push(command('activate-application', `Activate ${session.app}`));
      if (session.app !== 'Terminal') actions.push(command('open', `Open in ${session.app}`));
    }
    if (presentation.native !== false && session.appId === 'engi' && session.directory) {
      actions.push(command('open-vscode', 'Open in VS Code'));
      actions.push(command('open-terminal', 'Resume in Terminal'));
    }
    if (selected && (session.branch || session.pullRequest?.local_changes || session.pullRequest?.pull_request?.local_changes || session.pullRequest?.pull_request?.number)) {
      actions.push(command('local-diff', 'Changes'));
    }
    if (selected && session.failure && session.authoritative === false && presentation.resumeReady === true) {
      actions.unshift(command('resume-session', 'Resume', {disabled:sending}));
    }
    if (session.canRename) actions.push(command('rename', 'Rename…', {separator: true}));
    if (session.appId === 'engi') actions.push(command('leave-session', 'Leave session', {separator: true}));


    const model = {
      _key: session.id,
      id: session.id,
      title: sessionHeading(session),
      pinned: Boolean(presentation.pinned),
      pinOrder: presentation.pinOrder || 0,
      hasDraft: Boolean((draft || '').trim() || presentation.images?.length),
      filter,
      status: session.status,
      selected,
      expanded: selected || expanded,
      actions: {id: session.id, items: actions},
      overview: selected ? counts : null,
      rules: null,
      messages: {
        items: messages,
        previous: null,
        latest: null,
        selected,
        note: showNote ? {
          loading: Boolean(history.loading),
          error: historyError || null,
          retry: selected && Boolean(historyError),
        } : null,
      },
      progress,
      stopError: session.failure || session.stopError || null,
      approval: session.request ? {
        id: session.id,
        request: session.request,
        contexts,
      } : null,
      metadata: [
        {_key: 'branch', text: branchLabel, title: branchLabel},
        {_key: 'folder', text: session.directory, title: session.fullDirectory || session.directory},
        {_key: 'cpu', text: session.model, title: session.model},
      ].filter(item => item.text),
      pullRequest: session.pullRequest && (
        session.pullRequest.pull_request || session.pullRequest.loading || session.pullRequest.error ||
        session.pullRequest.local_changes === true || session.pullRequest.local_error
      ) ? {pullRequest: session.pullRequest} : null,
      composer: {
        value: draft,
        images: presentation.images || [],
        imageError: presentation.imageError || null,
        historyError: presentation.inputHistoryError || null,
        focused: Boolean(composerFocused),
        disabled: false,
        sendDisabled: !available || (session.authoritative === false && !session.failure) || sending,
        running: session.status === 'working' || Boolean(session.interrupting),
        interrupting: Boolean(session.interrupting),
        canInterrupt: !session.request && (preview || Boolean(session.canInterrupt)),
        sending,
      },
    };

    // Hosts may reuse and mutate incoming snapshots. The previous display model
    // must retain its old values until the next component update finishes.
    return JSON.parse(JSON.stringify(model));
  };
})();
