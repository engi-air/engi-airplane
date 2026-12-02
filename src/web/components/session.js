(() => {
  'use strict';

  window.AAMViews.createSession = function createSession(environment) {
    const {
      icon, image, statusMarkup, progressMarkup, highlight,
    } = environment;
    const {equal, updatePart, updateList} = window.AAMViews.core;
    const updateMessage = window.AAMViews.createMessage(environment);
    const updateComposer = window.AAMViews.createComposer(environment);
    const updateRepositoryOperations = window.AAMViews.createRepositoryOperations(environment);

    const updateApproval = window.AAMViews.createApproval(environment);
    const updatePullRequest = window.AAMViews.createPullRequest(environment);
    const updateHeaderPullRequest = window.AAMViews.createPullRequest(environment, true);
    function updateMenuItem(root, model, previous = null, toolbar = false) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.type = 'button';
        root.className = toolbar ? 'aam-icon-button aam-session-command' : 'aam-session-menu-item';
        root.setAttribute('role', toolbar ? 'button' : 'menuitem');
        root.innerHTML = '<span data-menu-icon></span><span data-menu-label></span>';
      }
      root.classList.toggle('is-destructive', Boolean(model.destructive));
      root.classList.toggle('has-separator', Boolean(model.separator));
      if (previous === null || model.label !== previous.label) root.querySelector('[data-menu-label]').textContent = model.label;
      if (previous === null || model.icon !== previous.icon) root.querySelector('[data-menu-icon]').innerHTML = icon(model.icon);
      if (toolbar) { root.title = model.label; root.setAttribute('aria-label', model.label); }
      root.disabled = Boolean(model.disabled);
      for (const [attribute, value] of Object.entries({
        command: model.command, repositoryAction: model.repositoryAction,
        candidate: model.candidate, operation: model.operation, target: model.target,
      })) {
        if (value === undefined) delete root.dataset[attribute];
        else root.dataset[attribute] = value;
      }
    }

    function updateActions(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous && Boolean(model.toolbar) !== Boolean(previous.toolbar)) previous = null;
      if (model.toolbar) {
        if (previous === null) {
          root.className = 'aam-session-actions aam-session-toolbar';
          root.innerHTML = '';
          root.setAttribute('role', 'toolbar');
          root.setAttribute('aria-label', 'Session commands');
        }
        const items = model.items.filter(item => item.command !== 'session-back');
        const oldItems = previous?.items.filter(item => item.command !== 'session-back');
        updateList(root, items, oldItems,
          (button, item, old) => updateMenuItem(button, item, old, true), 'button');
        return;
      }
      if (previous === null) {
        root.className = 'aam-session-actions';
        root.removeAttribute('role');
        root.removeAttribute('aria-label');
        root.innerHTML = `
          <button type="button" class="aam-toggle aam-session-menu-toggle"
            data-session-menu-toggle aria-label="Session commands" title="Session commands"
            aria-haspopup="menu" aria-expanded="false" data-focus="session-menu">
            <span class="aam-icon"><svg viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="5" cy="12" r="1.8" fill="currentColor" stroke="none"/>
              <circle cx="12" cy="12" r="1.8" fill="currentColor" stroke="none"/>
              <circle cx="19" cy="12" r="1.8" fill="currentColor" stroke="none"/>
            </svg></span>
          </button>
          <div class="aam-session-actions-popover" popover="auto" role="menu" aria-label="Session commands">
            <button type="button" class="aam-session-menu-close" data-session-menu-close
              aria-label="Close session commands" title="Close session commands"></button>
            <div class="aam-session-menu-items" role="none"></div>
          </div>
        `;
        const trigger = root.querySelector('button');
        const menu = root.querySelector('[popover]');
        menu.querySelector('[data-session-menu-close]').innerHTML = trigger.innerHTML;
        menu.id = `session-actions:${model.id}`;
        trigger.setAttribute('aria-controls', menu.id);
        menu.addEventListener('toggle', event => {
          trigger.setAttribute('aria-expanded', String(event.newState === 'open'));
        });
      }
      updateList(root.querySelector('.aam-session-menu-items'), model.items, previous?.items, updateMenuItem, 'button');
    }
    function updateStatus(root, model, previous = null) {
      if (equal(model, previous)) return;
      root.className = 'aam-state-slot';
      root.innerHTML = statusMarkup(model);
    }

    function updateDraft(root, model, previous = null) {
      if (previous !== null) return;
      root.className = 'aam-session-draft';
      root.title = 'Unsent draft';
      root.setAttribute('role', 'img');
      root.setAttribute('aria-label', 'Unsent draft');
      root.innerHTML = icon('edit');
    }

    function updateUnread(root, count, previous = null) {
      if (previous === null) {
        root.className = 'aam-session-unread';
        root.setAttribute('role', 'status');
        root.innerHTML = `${icon('chat')}<span data-unread-count></span>`;
      }
      root.querySelector('[data-unread-count]').textContent = count;
      root.title = `${count} new ${count === 1 ? 'message' : 'messages'}`;
      root.setAttribute('aria-label', root.title);
    }

    function updateOverview(root, model, previous = null) {
      if (previous === null) {
        root.className = 'aam-chat-overview';
        root.setAttribute('aria-label', 'Session counts');
        root.innerHTML = `
          <button type="button" class="aam-icon-button aam-chat-back" data-command="session-back"
            aria-label="Back to sessions" title="Back to sessions">
            ${icon('arrow-left')}<span data-chat-counts></span>
          </button>
        `;
      }
      window.AAMViews.updateOverview(root.querySelector('[data-chat-counts]'), model, previous);
    }

    function updateRule(root, model, previous = null) {
      if (previous === null) {
        root.dataset.renderKey = `rule:${model._key}`;
        root.innerHTML = `
          <span></span>
          <button type="button" class="aam-toggle" data-command="remove-auto-allow">${icon('x')}</button>
        `;
      }
      if (previous === null || model.question !== previous.question) {
        root.querySelector('span').textContent = model.question;
        root.querySelector('button').setAttribute('aria-label', `Remove auto allow: ${model.question}`);
        root.querySelector('button').title = `Remove rule ${model.question}`;
      }
      if (previous === null || model.id !== previous.id) {
        root.querySelector('button').dataset.rule = model.id;
      }
    }

    function updateRules(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-chat-auto-settings';
        root.setAttribute('aria-label', 'Auto allow once');
        root.innerHTML = `
          <strong>Auto allow once</strong>
          <ul></ul>
          <p data-bind="empty">No saved questions. Enable Auto allow in a permission request to add one.</p>
          <p role="status" data-bind="error"></p>
        `;
      }
      updateList(root.querySelector('ul'), model.items, previous?.items, updateRule, 'li');
      root.querySelector('ul').hidden = model.items.length === 0;
      root.querySelector('[data-bind="empty"]').hidden = model.items.length !== 0;
      const error = root.querySelector('[data-bind="error"]');
      if (previous === null || model.error !== previous.error) {
        error.textContent = model.error || '';
        error.hidden = !model.error;
      }
    }

    function updateHistoryNote(root, model, previous = null) {
      if (equal(model, previous)) return;
      root.className = model.loading
        ? 'aam-status-note aam-history-loading'
        : 'aam-status-note';
      root.setAttribute('role', 'status');
      if (model.loading) {
        root.setAttribute('aria-label', 'Loading previous messages');
        const spinner = document.createElement('span');
        spinner.className = 'aam-send-spinner';
        spinner.setAttribute('aria-hidden', 'true');
        root.replaceChildren(spinner);
      } else {
        root.removeAttribute('aria-label');
        root.replaceChildren(document.createTextNode(model.error));
      }
      if (!model.loading && model.retry) {
        const retry = document.createElement('button');
        retry.type = 'button';
        retry.className = 'aam-action aam-history-retry';
        retry.dataset.command = 'history';
        retry.textContent = 'Retry';
        root.append(retry);
      }
    }

    function updatePrevious(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-message-navigation aam-message-navigation-previous';
        root.innerHTML = `<button type="button" class="aam-history-previous"
          title="Load 5 earlier messages" aria-label="Previous 5 messages">${icon('history-previous')}<span>Previous messages</span></button>`;
      }
      const button = root.firstElementChild;
      button.disabled = model.disabled;
      if (model.repository) {
        button.dataset.repositoryHistory = 'previous';
        button.dataset.candidate = model.candidate;
      } else {
        button.dataset.command = 'history';
      }
    }

    function updateLatest(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-message-navigation aam-message-navigation-latest';
        root.innerHTML = `<label class="aam-latest-label">
          <input type="checkbox" class="aam-history-latest aam-only-latest" aria-label="Latest message only">
          <span>Only last</span>
        </label>`;
      }
      const button = root.querySelector('input');
      button.disabled = false;
      button.checked = model.checked;
      button.title = model.checked ? 'Keep new messages' : 'Show latest message only';
      if (model.repository) {
        button.dataset.repositoryHistory = 'latest';
        button.dataset.candidate = model.candidate;
      } else {
        button.dataset.command = 'latest';
      }
    }

    function updateNavigation(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-message-controls';
        root.innerHTML = '<template data-slot="previous"></template><template data-slot="latest"></template>';
      }
      updatePart(root, 'previous', model.previous, previous?.previous, updatePrevious);
      updatePart(root, 'latest', model.latest, previous?.latest, updateLatest);
    }

    function updateMessages(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-messages';
        root.innerHTML = `
          <template data-slot="navigation"></template>
          <template data-slot="history-top"></template>
          <template data-slot="messages-end"></template>
          <template data-slot="history-bottom"></template>
        `;
      }
      root.classList.toggle('has-history', model.items.length > 1);
      root.classList.toggle('has-previous-control', !model.selected && Boolean(model.previous));
      root.classList.toggle('has-latest-control', !model.selected && Boolean(model.latest));
      updatePart(root, 'history-top', model.selected ? model.note : null,
        previous?.selected ? previous.note : null, updateHistoryNote);
      updatePart(root, 'navigation', model.selected ? null : {previous: model.previous, latest: model.latest},
        previous && !previous.selected ? {previous: previous.previous, latest: previous.latest} : null, updateNavigation);
      updateList(root, model.items, previous?.items, updateMessage, 'div',
        root.querySelector('[data-slot="messages-end"]'));
      updatePart(root, 'history-bottom', model.selected ? null : model.note,
        previous?.selected ? null : previous?.note, updateHistoryNote);
    }

    function updateProgress(root, model, previous = null) {
      if (equal(model, previous)) return;
      const structureChanged = previous === null || model.status !== previous.status ||
        model.selected !== previous.selected || Boolean(model.request) !== Boolean(previous.request) ||
        model.interrupted !== previous.interrupted;
      root.style.display = 'contents';
      if (structureChanged) {
        root.innerHTML = progressMarkup(model);
        return;
      }

      const caption = model.interrupting ? 'Stopping…' :
        Array.from(model.progress?.trim() || 'Working…').slice(0, 512).join('');
      const status = root.querySelector('.aam-work-status');
      if (status) {
        if (status.title !== caption) status.title = caption;
        for (const text of status.children) {
          if (text.textContent !== caption) text.textContent = caption;
        }
      }
      const row = root.querySelector('.aam-preview-work-row');
      row?.classList.toggle('is-stopping', model.interrupting);

    }

    function updateText(root, model, previous = null) {
      if (previous === null) {
        root.className = 'aam-status-note';
        root.setAttribute('role', 'status');
      }
      if (model !== previous) root.textContent = model;
    }

    function updateMetadataItem(root, model, previous = null) {
      if (previous === null) {
        root.className = 'aam-meta-line';
        root.innerHTML = `${icon(model._key)}<span></span>`;
      }
      const text = root.lastElementChild;
      if (previous === null || model.text !== previous.text) text.textContent = model.text;
      if (previous === null || model.title !== previous.title) text.title = model.title;
    }

    function updateMetadata(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) root.className = 'aam-meta';
      updateList(root, model, previous, updateMetadataItem);
    }

    function updateScrollLatest(root, model, previous = null) {
      if (previous !== null) return;
      root.className = 'aam-scroll-latest';
      root.innerHTML = `
        <button type="button" class="aam-toggle aam-history-latest" data-command="scroll-latest"
          aria-label="Scroll to latest message" title="Scroll to latest message">${icon('arrow-down')}</button>
      `;
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;

      if (previous === null) {
        root.className = 'aam-session';
        root.dataset.session = model.id;
        root.innerHTML = `
          <div class="aam-row">
            <button type="button" class="aam-open" data-focus="title">
              <span class="aam-session-back" aria-hidden="true">${icon('arrow-left')}</span>
              <span class="aam-group-marker"><span class="aam-session-mark" aria-hidden="true"></span></span>
              <span class="aam-open-title" data-bind="title"></span>
            </button>
            <template data-slot="status"></template>
            <template data-slot="draft"></template>
            <template data-slot="unread"></template>
            <template data-slot="actions"></template>
            <template data-slot="overview"></template>
            <template data-slot="header-pr"></template>
            <template data-slot="rules"></template>
          </div>
          <template data-slot="header-pr"></template>
          <header class="aam-session-context" aria-label="Session details" hidden>
            <template data-slot="pull-request"></template>
            <template data-slot="metadata"></template>
          </header>
          <template data-slot="summary-request"></template>
          <div class="aam-detail"></div>
        `;
      }

      if (previous === null && model.repository && !model.summary) {
        root.classList.add('aam-repository-entry');
        root.dataset.renderKey = `repository-entry:${model.id}`;
        root.querySelector('.aam-detail').id = `repository-detail-${model.id}`;
        root.querySelector('.aam-open').removeAttribute('data-focus');
      }
      if (model.repository && (previous === null || !equal(model.repository, previous.repository))) {
        const marker = root.querySelector('.aam-group-marker');
        marker.classList.add('aam-repository-entry-icon');
        marker.setAttribute('aria-hidden', 'true');
        const repository = model.repository;
        marker.innerHTML = repository.kind === 'resume'
          ? '<span class="aam-sleeping-robot"></span>'
          : repository.kind === 'pull_request' ? icon('pull')
            : repository.available ? icon('folder')
              : `<span class="aam-missing-worktree-icon" title="Worktree folder is missing">${icon('folder-missing')}</span>`;
      }

      if (previous === null || model.title !== previous.title || model.filter !== previous.filter) {
        highlight(root.querySelector('[data-bind="title"]'), model.title);
      }
      if (previous === null || model.status !== previous.status) root.dataset.status = model.status;
      if (previous === null || model.expanded !== previous.expanded) {
        root.classList.toggle('is-expanded', model.expanded);
      }
      if (previous === null || model.selected !== previous.selected || model.expanded !== previous.expanded || model.title !== previous.title) {
        const title = root.querySelector('.aam-open');
        const hint = model.summary ? 'Open chat' : model.selected ? 'Back to sessions' : model.expanded ? 'Collapse session' : 'Expand session';
        if (model.summary) {
          title.dataset.command = 'session';
        } else if (model.repository && !model.selected) {
          title.dataset.repositoryToggle = model.id;
          title.setAttribute('aria-controls', `repository-detail-${model.id}`);
        } else {
          delete title.dataset.repositoryToggle;
          if (model.selected) delete title.dataset.command;
          else title.dataset.command = 'toggle';
        }
        title.disabled = Boolean(model.selected);
        if (model.summary) title.removeAttribute('title');
        else title.title = model.selected ? model.title : hint;
        title.setAttribute('aria-label', model.selected ? model.title : hint);
        if (model.selected) title.removeAttribute('aria-expanded');
        else title.setAttribute('aria-expanded', String(model.expanded));
      }

      root.classList.toggle('aam-session-summary', Boolean(model.summary));
      const row = root.querySelector('.aam-row');
      const showStatus = !model.summary || model.status === 'finished';
      const hadStatus = previous && (!previous.summary || previous.status === 'finished');
      updatePart(row, 'status', showStatus ? {status: model.status} : null,
        hadStatus ? {status: previous.status} : null, updateStatus, 'span');
      updatePart(row, 'draft', !model.selected && model.hasDraft ? {} : null,
        previous && !previous.selected && previous.hasDraft ? {} : null, updateDraft, 'span');
      updatePart(row, 'unread', model.summary && model.unreadCount ? model.unreadCount : null,
        previous?.summary && previous.unreadCount ? previous.unreadCount : null, updateUnread, 'span');
      updatePart(row, 'actions', model.actions ? {...model.actions, toolbar: Boolean(model.selected)} : null,
        previous?.actions ? {...previous.actions, toolbar: Boolean(previous.selected)} : null, updateActions, 'span');
      updatePart(row, 'overview', model.overview, previous?.overview, updateOverview);
      updatePart(row, 'rules', model.rules, previous?.rules, updateRules, 'section');

      // Header PR indicators move between the list header and the dedicated chat header.
      const headerPR = root.querySelector('[data-part="header-pr"]');
      const headerParent = model.selected ? row : root;
      const headerAnchor = headerParent.querySelector(':scope > [data-slot="header-pr"]');
      if (headerPR && headerPR.parentElement !== headerParent) {
        headerParent.insertBefore(headerPR, headerAnchor);
      }
      updatePart(headerParent, 'header-pr', model.pullRequest, previous?.pullRequest, updateHeaderPullRequest);

      const context = root.querySelector('.aam-session-context');
      const showContext = model.expanded || model.selected;
      context.hidden = !showContext || (!model.metadata.length && !model.pullRequest);
      if (showContext || context.querySelector('[data-part]')) {
        updatePart(context, 'metadata', model.metadata.length ? model.metadata : null,
          previous?.metadata?.length ? previous.metadata : null, updateMetadata);
        updatePart(context, 'pull-request', model.pullRequest, previous?.pullRequest, updatePullRequest);
      }

      if (model.summary) {
        updatePart(root, 'summary-request', model.approval || null, previous?.approval, updateApproval);
        return;
      }

      const detail = root.querySelector('.aam-detail');
      // A collapsed row has an empty disclosure shell, not hidden messages,
      // forms, image elements or editors. Hydrate on the first real opening.
      // Keep mounted content thereafter to preserve answers, drafts and node IDs.
      if (!detail.firstElementChild) {
        if (!model.expanded && !model.selected) return;
        detail.innerHTML = `<div class="aam-clip"><div class="aam-detail-content">
            <div class="aam-session-body">
              <template data-slot="messages"></template>
              <template data-slot="progress"></template>
              <template data-slot="stop-error"></template>
              <template data-slot="approval"></template>
              <template data-slot="operations"></template>
            </div>
            <div class="aam-session-footer" role="group" aria-label="Session message controls">
              <template data-slot="scroll-latest"></template>
              <template data-slot="composer"></template>
              <template data-slot="stop"></template>
            </div>
          </div></div>`;
      }

      const body = root.querySelector('.aam-session-body');
      updatePart(body, 'messages', model.messages, previous?.messages, updateMessages);
      updatePart(body, 'progress', model.progress, previous?.progress, updateProgress);
      updatePart(body, 'stop-error', model.stopError, previous?.stopError, updateText, 'p');
      updatePart(body, 'approval', model.approval, previous?.approval, updateApproval);
      updatePart(body, 'operations', model.operations || null, previous?.operations, updateRepositoryOperations);

      const footer = root.querySelector('.aam-session-footer');
      updatePart(footer, 'scroll-latest', model.selected ? {} : null,
        previous?.selected ? {} : null, updateScrollLatest);
      if (model.repository) {
        footer.hidden = !model.composer && !model.selected;
        updatePart(footer, 'composer', model.composer, previous?.composer, updateComposer, 'form');
        return;
      }
      updatePart(footer, 'composer', model.composer, previous?.composer, updateComposer, 'form');
    };
  };
})();
