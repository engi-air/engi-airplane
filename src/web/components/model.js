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

  function mergeMessages(saved, recent) {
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
        if ((transcript || alias) && message.role === candidate.role && message.html === candidate.html) {
          matches[at] = index; used.add(index); break;
        }
      }
    }
    return saved.map((message, index) => matches[index] === undefined ? message :
      {...recent[matches[index]], id: message.id}).concat(recent.filter((_, index) => !used.has(index)));
  }

  window.AAMViews.sessionModel = function sessionModel(session, presentation) {
    const {
      selected, expanded, history, historyVisible, conversationStart, draft, filter, composerFocused,
      historyError, counts, contexts, preview,
    } = presentation;
    const targetBranch = session.pullRequest?.pull_request?.base;
    const branchLabel = session.branch
      ? session.branch + (targetBranch ? ` → ${targetBranch}` : '') : null;
    const recent = (session.conversation || []).slice(conversationStart);
    const fileHistoryVisible = presentation.fileHistoryVisible ?? historyVisible;
    const displayed = mergeMessages(fileHistoryVisible ? history.messages || [] : [], recent);
    if (displayed.length === 0) displayed.push({role: 'agent', html: session.html});

    const messages = displayed.map((message, index) => ({
      _key: historyVisible ? `message:${message.id || 'empty'}` : 'latest',
      id: message.id || null,
      role: message.role,
      html: message.html || '',
      questionReplies: message.questionReplies || [],
      latest: index === displayed.length - 1,
      history: historyVisible,
    }));

    const available = !session.request && ['idle', 'finished'].includes(session.status);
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
      'open-vscode': 'vscode', 'open-terminal': 'terminal',
      session: 'chat', 'session-back': 'arrow-left', rename: 'edit',
      'chat-settings': 'settings', seen: 'check', open: 'arrow-right', 'leave-session': 'log-out',
      'activate-application': session.app === 'Terminal' ? 'terminal' : session.app === 'VS Code' ? 'vscode' : 'arrow-right',
    };
    const command = (name, label, extra = {}) => ({_key: name, command: name, icon: commandIcons[name], label, ...extra});
    if (!selected || !presentation.splitMode) {
      actions.push(command(selected ? 'session-back' : 'session', selected ? 'Back to sessions' : 'Open chat'));
    }
    if (session.app && session.appId !== 'engi') {
      actions.push(command('activate-application', `Activate ${session.app}`));
      if (session.app !== 'Terminal') actions.push(command('open', `Open in ${session.app}`));
    }
    if (session.appId === 'engi' && session.directory) {
      actions.push(command('open-vscode', 'Open in VS Code'));
      actions.push(command('open-terminal', 'Resume in Terminal'));
    }
    if (session.canRename) actions.push(command('rename', 'Rename…', {separator: true}));
    if (session.appId === 'engi') actions.push(command('leave-session', 'Leave session', {separator: true}));


    const model = {
      _key: session.id,
      id: session.id,
      title: session.title,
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
        previous: {disabled: Boolean(history.loading || (fileHistoryVisible && history.exhausted && conversationStart === 0))},
        latest: {checked: !historyVisible},
        selected,
        note: showNote ? {
          loading: Boolean(history.loading),
          error: historyError || null,
          retry: selected && Boolean(historyError),
        } : null,
      },
      progress,
      stopError: session.stopError || null,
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
        session.pullRequest.pull_request || session.pullRequest.loading || session.pullRequest.error
      ) ? {pullRequest: session.pullRequest} : null,
      composer: {
        value: draft,
        images: presentation.images || [],
        imageError: presentation.imageError || null,
        historyError: presentation.inputHistoryError || null,
        focused: Boolean(composerFocused),
        disabled: false,
        sendDisabled: !available || session.authoritative === false || sending,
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
