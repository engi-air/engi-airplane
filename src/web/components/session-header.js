/* Shared identity, metadata and commands for session cards and chats. */
(() => {
  'use strict';
  window.EngiViews.createAgentChips = function createAgentChips({rows = false, updateApproval} = {}) {
    const {equal, updateList, updatePart} = window.EngiViews.core;
    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      root.className = rows ? 'engi-agent-chips is-list' : 'engi-agent-chips';
      root.setAttribute('role', 'group');
      root.setAttribute('aria-label', 'Agents in this folder');
      updateList(root, model, previous, (item, agent, old = null) => {
        if (rows && old === null) {
          item.className = 'engi-agent-row';
          item.innerHTML = '<div class="engi-agent-row-heading"><button type="button"></button><span class="engi-agent-status" aria-hidden="true"></span><span class="engi-agent-model"><span data-agent-model-label></span></span><button type="button" class="engi-agent-rename">✎</button></div><template data-slot="agent-request"></template>';
        }
        const button = rows ? item.querySelector('button') : item;
        button.type = 'button';
        button.className = 'engi-agent-chip';
        button.textContent = agent.label;
        if (!rows) button.style.color = /^#[0-9a-f]{6}$/i.test(agent.color || '') ? agent.color : '';
        button.title = agent.title;
        if (agent.add) {
          button.classList.add('is-add');
          button.dataset.command = 'new-folder-agent';
          button.dataset.agentDirectory = agent.directory;
          button.setAttribute('aria-label', agent.title);
        } else button.dataset.agentSession = agent.id;
        button.dataset.status = agent.status;
        button.setAttribute('aria-pressed', String(agent.selected));
        if (rows) {
          const rename = item.querySelector('.engi-agent-rename');
          rename.dataset.renameAgent = agent.id;
          rename.title = `Edit ${agent.label}`;
          rename.setAttribute('aria-label', rename.title);
          item.dataset.requestSession = agent.id;
          const status = item.querySelector('.engi-agent-status');
          status.dataset.status = agent.status;
          status.hidden = false;
          const caption = item.querySelector('.engi-agent-model');
          caption.querySelector('[data-agent-model-label]').textContent = agent.model || '';
          caption.title = agent.model || '';
          caption.hidden = !agent.model;
          updatePart(item, 'agent-request', agent.approval || null, old?.approval, updateApproval);
        }
      }, rows ? 'div' : 'button');
    };
  };
  // A transient transport gap must not turn a live chat into a launch command.
  window.EngiViews.createResumeAvailability = function createResumeAvailability(refresh, delay = 3000) {
    const pending = new Map();
    function clear(id) {
      const entry = pending.get(id);
      if (entry) clearTimeout(entry.timer);
      pending.delete(id);
    }
    return {
      update(session, selected) {
        if (!selected || !session.failure || session.authoritative !== false) {
          clear(session.id);
          return false;
        }
        let entry = pending.get(session.id);
        if (!entry) {
          entry = {ready:false, timer:null};
          pending.set(session.id, entry);
          entry.timer = setTimeout(() => {
            if (pending.get(session.id) !== entry) return;
            entry.ready = true;
            refresh();
          }, delay);
        }
        return entry.ready;
      },
      retain(ids) {
        for (const id of pending.keys()) if (!ids.has(id)) clear(id);
      },
      dispose() {
        for (const id of pending.keys()) clear(id);
      },
    };
  };

  window.EngiViews.createSessionHeader = function createSessionHeader(environment, {summary = false} = {}) {
    const {icon, statusMarkup, highlight} = environment;
    const {equal, updatePart, updateList} = window.EngiViews.core;
    const updateRunCounts = window.EngiViews.createRunCounts(icon, true);
    const updatePullRequest = window.EngiViews.createPullRequest(environment);
    const updateHeaderPullRequest = window.EngiViews.createPullRequest({
      ...environment, hideComments: true, hideOpen: true,
    }, true);

    function updateMenuItem(root, model, previous = null, toolbar = false) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.type = 'button';
        root.className = toolbar ? 'engi-icon-button engi-session-command' : 'engi-session-menu-item';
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
          root.className = 'engi-session-actions engi-session-toolbar';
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
        root.className = 'engi-session-actions';
        root.removeAttribute('role');
        root.removeAttribute('aria-label');
        root.innerHTML = `
          <button type="button" class="engi-toggle engi-session-menu-toggle"
            data-session-menu-toggle aria-label="Session commands" title="Session commands"
            aria-haspopup="menu" aria-expanded="false" data-focus="session-menu">
            <span class="engi-icon"><svg viewBox="0 0 24 24" aria-hidden="true">
              <circle cx="5" cy="12" r="1.8" fill="currentColor" stroke="none"/>
              <circle cx="12" cy="12" r="1.8" fill="currentColor" stroke="none"/>
              <circle cx="19" cy="12" r="1.8" fill="currentColor" stroke="none"/>
            </svg></span>
          </button>
          <div class="engi-session-actions-popover" popover="auto" role="menu" aria-label="Session commands">
            <button type="button" class="engi-session-menu-close" data-session-menu-close
              aria-label="Close session commands" title="Close session commands"></button>
            <div class="engi-session-menu-items" role="none"></div>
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
      updateList(root.querySelector('.engi-session-menu-items'), model.items, previous?.items, updateMenuItem, 'button');
    }
    function updateStatus(root, model, previous = null) {
      if (equal(model, previous)) return;
      root.className = 'engi-state-slot';
      root.innerHTML = statusMarkup(model);
    }

    function updatePin(root, pinned, previous = null) {
      if (previous === null) {
        root.type = 'button';
        root.className = 'engi-icon-button engi-session-pin';
        root.dataset.command = 'toggle-session-pin';
        root.innerHTML = icon('pin');
      }
      root.title = pinned ? 'Unpin session' : 'Pin session';
      root.setAttribute('aria-label', root.title);
      root.setAttribute('aria-pressed', String(pinned));
    }

    function updateDraft(root, model, previous = null) {
      if (previous !== null) return;
      root.className = 'engi-session-draft';
      root.title = 'Unsent draft';
      root.setAttribute('role', 'img');
      root.setAttribute('aria-label', 'Unsent draft');
      root.innerHTML = icon('edit');
    }

    function updateUnread(root, count, previous = null) {
      if (previous === null) {
        root.className = 'engi-session-unread';
        root.setAttribute('role', 'status');
        root.innerHTML = `${icon('chat')}<span data-unread-count></span>`;
      }
      root.querySelector('[data-unread-count]').textContent = count;
      root.title = `${count} new ${count === 1 ? 'message' : 'messages'}`;
      root.setAttribute('aria-label', root.title);
    }

    function updateBack(root, model, previous = null) {
      if (previous !== null) return;
      root.type = 'button';
      root.className = 'engi-icon-button engi-chat-back';
      root.dataset.command = 'session-back';
      root.setAttribute('aria-label', 'Back to sessions');
      root.title = 'Back to sessions';
      root.innerHTML = icon('arrow-left');
    }

    function updateOverview(root, model, previous = null) {
      if (previous !== null) return;
      root.className = 'engi-chat-overview';
    }

    function updateRule(root, model, previous = null) {
      if (previous === null) {
        root.dataset.renderKey = `rule:${model._key}`;
        root.innerHTML = `
          <span></span>
          <button type="button" class="engi-toggle" data-command="remove-auto-allow">${icon('x')}</button>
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
        root.className = 'engi-chat-auto-settings';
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

    function updateMetadataItem(root, model, previous = null) {
      if (previous === null) {
        root.className = 'engi-meta-line';
        root.innerHTML = `${icon(model._key)}<span></span>`;
      }
      const text = root.lastElementChild;
      if (previous === null || model.text !== previous.text) text.textContent = model.text;
      if (previous === null || model.title !== previous.title) text.title = model.title;
    }

    function updateMetadata(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) root.className = 'engi-meta';
      updateList(root, model, previous, updateMetadataItem);
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;

      if (previous === null) {
        root.className = 'engi-session';
        root.dataset.session = model.id;
        root.innerHTML = `
          <div class="engi-row">
            <template data-slot="back"></template>
            <button type="button" class="engi-open" data-focus="title">
              <span class="engi-session-back" aria-hidden="true">${icon('arrow-left')}</span>
              <span class="engi-group-marker"><span class="engi-session-mark" aria-hidden="true"></span></span>
              <span class="engi-open-title" data-bind="title"></span>
            </button>
            <template data-slot="status"></template>
            <template data-slot="runs"></template>
            <template data-slot="draft"></template>
            <template data-slot="unread"></template>
            <template data-slot="pin"></template>
            <template data-slot="actions"></template>
            <template data-slot="overview"></template>
            <template data-slot="header-pr"></template>
            <template data-slot="rules"></template>
          </div>
          <template data-slot="header-pr"></template>
          <header class="engi-session-context" aria-label="Session details" hidden>
            <template data-slot="pull-request"></template>
            <template data-slot="metadata"></template>
            <template data-slot="chat-agents"></template>
          </header>
          <template data-slot="summary-request"></template>
        `;
      }

      root.dataset.session = model.id;
      if (previous === null && model.repository && !summary) {
        root.classList.add('engi-repository-entry');
        root.dataset.renderKey = `repository-entry:${model.id}`;
        root.querySelector('.engi-open').removeAttribute('data-focus');
      }
      if (model.repository && (previous === null || !equal(model.repository, previous.repository))) {
        const marker = root.querySelector('.engi-group-marker');
        marker.classList.add('engi-repository-entry-icon');
        marker.setAttribute('aria-hidden', 'true');
        const repository = model.repository;
        marker.innerHTML = repository.kind === 'resume'
          ? '<span class="engi-sleeping-robot"></span>'
          : repository.kind === 'pull_request' ? icon('pull')
            : repository.available ? icon('folder')
              : `<span class="engi-missing-worktree-icon" title="Worktree folder is missing">${icon('folder-missing')}</span>`;
      }

      if (previous === null || model.title !== previous.title || model.filter !== previous.filter) {
        highlight(root.querySelector('[data-bind="title"]'), model.title);
      }
      if (previous === null || model.status !== previous.status) root.dataset.status = model.status;
      if (previous === null || model.expanded !== previous.expanded) {
        root.classList.toggle('is-expanded', model.expanded);
      }
      if (previous === null || model.selected !== previous.selected || model.expanded !== previous.expanded || model.title !== previous.title) {
        const title = root.querySelector('.engi-open');
        const hint = summary ? 'Open chat' : model.selected ? 'Back to sessions' : model.expanded ? 'Collapse session' : 'Expand session';
        if (summary) {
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
        if (summary) title.removeAttribute('title');
        else title.title = model.selected ? model.title : hint;
        title.setAttribute('aria-label', model.selected ? model.title : hint);
        if (model.selected) title.removeAttribute('aria-expanded');
        else title.setAttribute('aria-expanded', String(model.expanded));
      }

      root.classList.toggle('engi-session-summary', Boolean(summary));
      root.classList.toggle('is-pinned', Boolean(model.pinned));
      root.style.order = String(model.pinOrder || 0);
      const marker = root.querySelector('.engi-session-mark');
      if (marker) marker.title = model.stopError || '';
      const row = root.querySelector('.engi-row');
      const showStatus = !summary;
      const hadStatus = previous && !summary;
      updatePart(row, 'status', showStatus ? {status: model.status, failure: model.stopError} : null,
        hadStatus ? {status: previous.status, failure: previous.stopError} : null, updateStatus, 'span');
      updatePart(row, 'runs', !model.selected ? model.runCounts || null : null,
        previous && !previous.selected ? previous.runCounts || null : null, updateRunCounts, 'span');
      updatePart(row, 'draft', !model.selected && model.hasDraft ? {} : null,
        previous && !previous.selected && previous.hasDraft ? {} : null, updateDraft, 'span');
      updatePart(row, 'unread', summary && model.unreadCount ? model.unreadCount : null,
        summary && previous?.unreadCount ? previous.unreadCount : null, updateUnread, 'span');
      updatePart(row, 'pin', !model.selected ? Boolean(model.pinned) : null,
        previous && !previous.selected ? Boolean(previous.pinned) : null, updatePin, 'button');
      updatePart(row, 'actions', model.selected && model.actions ? {...model.actions, toolbar: true} : null,
        previous?.selected && previous.actions ? {...previous.actions, toolbar: true} : null, updateActions, 'span');
      updatePart(row, 'back', model.selected ? {} : null, previous?.selected ? {} : null, updateBack, 'button');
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

      const context = root.querySelector('.engi-session-context');
      const showContext = model.expanded || model.selected;
      context.hidden = !showContext || (!model.metadata.length && !model.pullRequest);
      if (showContext || context.querySelector('[data-part]')) {
        updatePart(context, 'metadata', model.metadata.length ? model.metadata : null,
          previous?.metadata?.length ? previous.metadata : null, updateMetadata);
        updatePart(context, 'pull-request', model.pullRequest, previous?.pullRequest, updatePullRequest);
      }

    };
  };
})();
