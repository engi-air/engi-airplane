/* Projection into plain display data. No DOM nodes or rendering instructions. */
(() => {
  'use strict';

  function messageIdentity(message) {
    const id = message.id || '';
    if (id.startsWith('codex-db:')) {
      try { return 'rollout-message:' + JSON.parse(id.slice(9)).item; } catch {}
    }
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
    saved = saved.filter(isConversationMessage);
    recent = recent.filter(isConversationMessage);
    const used = new Set();
    const exact = new Map(recent.map((message, index) => [messageIdentity(message), index]));
    const matches = saved.map(message => exact.get(messageIdentity(message)));
    for (const index of matches) if (index !== undefined) used.add(index);
    // Transcript positions have no provider ID. Codex also mirrors a user
    // input under a UUID and a msg_ ID. Pair these one-to-one, preserving repeats.
    for (let at = saved.length - 1; at >= 0; at--) {
      if (matches[at] !== undefined) continue;
      const message = saved[at], identity = messageIdentity(message);
      for (let index = recent.length - 1; index >= 0; index--) {
        if (used.has(index)) continue;
        const candidate = recent[index], other = messageIdentity(candidate);
        const transcript = /^\d+:\d+:\d+:\d+:\d+$/.test(message.id || '');
        const alias = message.role === 'user' &&
          ((/^rollout-message:msg_/.test(identity) && /^rollout-message:[0-9a-f-]{36}$/.test(other)) ||
           (/^rollout-message:msg_/.test(other) && /^rollout-message:[0-9a-f-]{36}$/.test(identity)));
        const timedEcho = Math.abs(Date.parse(message.startedAt) - Date.parse(candidate.startedAt)) <= 1000;
        if ((transcript || alias) && message.role === candidate.role &&
            (message.html === candidate.html || sameUserMessageContent(message, candidate, {allowMissingImages:timedEcho}))) {
          matches[at] = index; used.add(index); break;
        }
      }
    }
    return saved.map((message, index) => matches[index] === undefined ? message :
      {...mergeMessageContent(message, recent[matches[index]]), id: message.id}).concat(recent.filter((_, index) => !used.has(index)));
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

  function savedPosition(message) {
    if (!(message?.id || '').startsWith('codex-db:')) return null;
    try { return JSON.parse(message.id.slice(9)); } catch { return null; }
  }

  // Fill gaps in a temporarily stale head without rebuilding the older archive.
  function mergeVisibleTail(messages, retained = []) {
    if (!retained.length) return messages;
    const prefix = messages.slice(0, Math.max(0, messages.length - 100));
    const head = messages.slice(-100);
    const tail = retained.slice(-inactiveMessages);
    const hasOverlap = tail.some(cached => head.some(current => sameVisibleMessage(cached, current)));
    if (!hasOverlap && head.length) {
      const current = head.at(-1), cached = tail.at(-1);
      const currentPosition = savedPosition(current), cachedPosition = savedPosition(cached);
      const newerSavedHead = currentPosition && cachedPosition && currentPosition.thread === cachedPosition.thread && currentPosition.ordinal > cachedPosition.ordinal;
      const newerLiveHead = Date.parse(current.startedAt) > Date.parse(cached.startedAt);
      if (newerSavedHead || newerLiveHead) return messages;
    }
    let previous = -1;
    for (let index = 0; index < tail.length; index++) {
      const cached = tail[index];
      const current = head.findIndex(message => sameVisibleMessage(cached, message));
      if (current !== -1) {
        head[current] = preferCurrentMessage(cached, head[current]);
        previous = current;
        continue;
      }
      let following = -1;
      for (let next = index + 1; next < tail.length && following === -1; next++) {
        following = head.findIndex(message => sameVisibleMessage(tail[next], message));
      }
      const position = following !== -1 ? following : previous !== -1 ? previous + 1 : head.length;
      head.splice(position, 0, cached);
      previous = position;
    }
    return prefix.concat(head);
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
      title: session.title,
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
