(() => {
  'use strict';

  window.EngiViews.repositoryModel = function repositoryModel(entry, presentation) {
    const session = presentation.session;
    const history = presentation.history || entry.history || {};
    const entryError = entry.error === 'Some branch PRs or review details are pending or unavailable. Retrying in the background.'
      ? null : entry.error;
    const messages = history.messages || [];
    const start = presentation.hideEarlierMessages
      ? Math.max(0, messages.findIndex(message => message.id === presentation.messageStart)) : 0;
    const retained = window.EngiViews.mergeVisibleTail(
      presentation.selected ? messages.slice(start) : messages.slice(-10), presentation.retainedTail);
    const displayed = presentation.selected ? retained : retained.slice(-1);
    const historyError = history.error || presentation.historyError;
    const model = window.EngiViews.sessionModel(session, {
      ...presentation,
      selected: Boolean(presentation.selected),
      history,
      historyError,
      historyVisible: true,
      conversationStart: 0,
      draft: '',
      filter: '',
      counts: {},
      contexts: [],
      autoChecks: [],
    });
    const tree = entry.worktree || {};
    const local = tree.local;
    const available = Boolean(entry.directory) && tree.available !== false;
    const destinations = [];
    if (presentation.native !== false && available && ['resume', 'worktree'].includes(entry.kind)) {
      for (const target of ['vscode', 'terminal']) {
        destinations.push({
          _key: target,
          target,
          candidate: entry.id,
          title: target === 'terminal'
            ? entry.savedSession ? 'Resume Codex in Terminal' : 'Start Codex in Terminal'
            : 'Open worktree in VS Code',
        });
      }
    }

    model.repository = {kind: entry.kind, available: tree.available !== false};
    model.composer = available ? {
      value: presentation.draft || '', focused: false,
      images: presentation.images || [], imageError: presentation.imageError || null,
      historyError: presentation.inputHistoryError || null,
      disabled: Boolean(presentation.opening), sending: Boolean(presentation.opening),
    } : null;
    model.progress = null;
    model.messages.previous = null;
    model.messages.latest = null;
    model.messages.items = displayed.map((message, index) => ({
      _key: `message:${message.id || index}`,
      id: message.id || null,
      startedAt: message.startedAt || null,
      role: message.role,
      text: message.text,
      html: message.html || '',
      questionReplies: message.questionReplies || [],
      latest: index === displayed.length - 1,
      history: true,
    }));
    if (!displayed.length && !history.loading && !historyError) {
      model.messages.items.push({
        _key: 'empty', role: 'agent', latest: true, history: true,
        html: entry.savedSession ? '<p>No saved messages found</p>' : '<p>No messages yet</p>',
      });
    }

    const button = (title, operation, disabled) => ({
      _key: operation,
      title,
      operation,
      disabled: Boolean(disabled),
      candidate: entry.id,
    });
    const buttons = available ? [
      {
        _key: 'monitor', title: entry.savedSession ? 'Resume' : 'Start',
        action: entry.savedSession ? 'choose_chat' : 'open', target: 'monitor', candidate: entry.id,
        disabled: presentation.opening,
      },
      button(tree.prunable ? 'Remove worktree registration…' : 'Remove worktree…', 'delete', entry.directory === entry.repository || tree.locked),
      button('Commit worktree changes…', 'commit', local?.dirty !== true),
      button('Discard worktree changes…', 'discard', local?.dirty !== true),
    ] : [
      button(entry.directory ? 'Restore worktree…' : 'Create worktree…', 'create', tree.locked),
      ...(entry.directory ? [button('Remove worktree registration…', 'delete', tree.locked)] : []),
    ];
    const actions = [];
    for (const destination of destinations) {
      actions.push({
        _key: destination.target, icon: destination.target, label: destination.title,
        repositoryAction: 'open', candidate: entry.id, target: destination.target,
      });
    }
    if (available) {
      actions.push(...(model.actions?.items || []).filter(action => action.command === 'local-diff'));
    }
    if (entry.savedSession) actions.push({_key: 'rename', command: 'rename', icon: 'edit', label: 'Rename…', separator: true});
    for (const button of buttons) {
      actions.push({
        _key: button._key, label: button.title, repositoryAction: button.action || 'plan',
        icon: button._key === 'monitor' ? 'engi'
          : {delete: 'trash', commit: 'commit', discard: 'undo', create: 'folder'}[button.operation],
        target: button.target, candidate: button.candidate, operation: button.operation,
        disabled: button.disabled, destructive: ['delete', 'discard'].includes(button.operation),
        separator: button._key === 'monitor' || button.operation === 'create',
      });
    }
    const availableActions = actions.filter(action => !action.disabled);
    const primaryIndex = availableActions.findIndex(action => action._key === 'monitor');
    if (primaryIndex !== -1) {
      const [primary] = availableActions.splice(primaryIndex, 1);
      availableActions.unshift({...primary, separator: false});
    }
    model.actions = availableActions.length ? {id: entry.id, items: availableActions} : null;
    model.operations = {
      related: (entry.pullRequests || []).slice(1)
        .filter(request => /^https:\/\/github\.com\/[^/]+\/[^/]+\/pull\/\d+$/.test(request.url))
        .map(request => ({_key: request.url, url: request.url, text: `#${request.number} ${request.title} → ${request.base}`})),
      notes: [
        tree.available === false ? {_key: 'missing', text: 'Worktree folder is missing'} : null,
        tree.locked ? {_key: 'locked', text: 'Locked worktree'} : null,
        local?.error || entryError ? {_key: 'error', text: local?.error || entryError} : null,
      ].filter(Boolean),
    };
    return JSON.parse(JSON.stringify(model));
  };

  window.EngiViews.createRepositoryOperations = function createRepositoryOperations({icon}) {
    const {equal, updateList} = window.EngiViews.core;

    function updateRelated(root, model, previous = null) {
      if (previous === null) {
        root.className = 'engi-pr-title';
        root.innerHTML = `${icon('pull')}<span></span>`;
        root.href = model.url;
      }
      if (previous === null || model.text !== previous.text) root.lastElementChild.textContent = model.text;
    }

    function updateNote(root, model, previous = null) {
      if (previous === null) root.className = 'engi-status-note';
      if (previous === null || model.text !== previous.text) root.textContent = model.text;
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.style.display = 'contents';
        root.innerHTML = `
          <div data-part="related" style="display: contents"></div>
          <div data-part="notes" style="display: contents"></div>
        `;
      }
      updateList(root.querySelector('[data-part="related"]'), model.related, previous?.related, updateRelated, 'a');
      updateList(root.querySelector('[data-part="notes"]'), model.notes, previous?.notes, updateNote, 'p');
    };
  };
})();
