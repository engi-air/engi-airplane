/* Conversation content shared by expanded list cards and the dedicated chat. */
(() => {
  'use strict';
  window.EngiViews.createSessionContent = function createSessionContent(environment) {
    const {icon, progressMarkup} = environment;
    const {equal, updatePart, updateList} = window.EngiViews.core;
    const updateMessage = window.EngiViews.createMessage(environment);
    const updateComposer = window.EngiViews.createComposer(environment);
    const updateRepositoryOperations = window.EngiViews.createRepositoryOperations(environment);
    const updateApproval = window.EngiViews.createApproval(environment);
    const updateAgents = window.EngiViews.createAgentChips();

    function updateHistoryNote(root, model, previous = null) {
      if (equal(model, previous)) return;
      root.className = model.loading
        ? 'engi-status-note engi-history-loading'
        : 'engi-status-note';
      root.setAttribute('role', 'status');
      if (model.loading) {
        root.setAttribute('aria-label', 'Loading previous messages');
        const spinner = document.createElement('span');
        spinner.className = 'engi-send-spinner';
        spinner.setAttribute('aria-hidden', 'true');
        root.replaceChildren(spinner);
      } else if (model.failures?.length) {
        root.removeAttribute('aria-label');
        root.replaceChildren(...model.failures.map(failure => {
          const row = document.createElement('div');
          const label = document.createElement('span');
          label.textContent = `${failure.label}: ${failure.error} `;
          const retry = document.createElement('button');
          retry.type = 'button'; retry.className = 'engi-action engi-history-retry';
          retry.dataset.command = 'history'; retry.dataset.historySession = failure.id;
          retry.textContent = 'Retry';
          row.append(label, retry);
          return row;
        }));
      } else {
        root.removeAttribute('aria-label');
        root.replaceChildren(document.createTextNode(model.error));
      }
      if (!model.loading && model.retry) {
        const retry = document.createElement('button');
        retry.type = 'button';
        retry.className = 'engi-action engi-history-retry';
        retry.dataset.command = 'history';
        retry.textContent = 'Retry';
        root.append(retry);
      }
    }

    function updateMessages(root, model, previous = null) {
      // Retire a long chat in one DOM operation when it returns to a preview.
      if (previous?.selected && !model.selected && previous.items.length > 10) previous = null;
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'engi-messages';
        root.innerHTML = `
          <template data-slot="history-top"></template>
          <template data-slot="messages-end"></template>
          <template data-slot="history-bottom"></template>
        `;
      }
      root.classList.toggle('has-history', model.items.length > 1);
      updatePart(root, 'history-top', model.selected ? model.note : null,
        previous?.selected ? previous.note : null, updateHistoryNote);
      updateList(root, model.items, previous?.items, updateMessage, 'div',
        root.querySelector('[data-slot="messages-end"]'));
      updatePart(root, 'history-bottom', model.selected ? null : model.note,
        previous?.selected ? null : previous?.note, updateHistoryNote);
    }

    function updateProgress(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (model.agents?.length) {
        root.style.display = 'contents';
        const rows = model.agents.map(agent => {
          const row = document.createElement('div');
          row.className = 'engi-preview-work-row engi-agent-progress-row';
          const status = document.createElement('p');
          status.className = 'engi-work-status engi-agent-work-status';
          status.setAttribute('role', 'status');
          const name = document.createElement('span');
          name.className = 'engi-agent-work-name';
          name.textContent = agent.label;
          if (/^#[0-9a-f]{6}$/i.test(agent.color || '')) name.style.color = agent.color;
          const text = document.createElement('span');
          text.className = 'engi-work-text';
          text.textContent = Array.from(agent.progress).slice(0, 512).join('');
          status.title = `${agent.label} ${text.textContent}`;
          status.setAttribute('aria-label', status.title);
          status.append(name, text);
          row.append(status);
          return row;
        });
        root.replaceChildren(...rows);
        return;
      }
      const structureChanged = previous === null || model.status !== previous.status ||
        model.selected !== previous.selected || Boolean(model.request) !== Boolean(previous.request) ||
        model.interrupted !== previous.interrupted || Boolean(previous.agents?.length);
      root.style.display = 'contents';
      if (structureChanged) {
        root.innerHTML = progressMarkup(model);
        return;
      }

      const caption = model.interrupting ? 'Stopping…' :
        Array.from(model.progress?.trim() || 'Working…').slice(0, 512).join('');
      const status = root.querySelector('.engi-work-status');
      if (status) {
        if (status.title !== caption) status.title = caption;
        for (const text of status.children) {
          if (text.textContent !== caption) text.textContent = caption;
        }
      }
      const row = root.querySelector('.engi-preview-work-row');
      row?.classList.toggle('is-stopping', model.interrupting);

    }

    function updateText(root, model, previous = null) {
      if (previous === null) {
        root.className = 'engi-status-note';
        root.setAttribute('role', 'status');
      }
      if (model !== previous) root.textContent = model;
    }

    function updateScrollLatest(root, model, previous = null) {
      if (previous !== null) return;
      root.className = 'engi-scroll-latest';
      root.innerHTML = `
        <button type="button" class="engi-toggle engi-history-latest" data-command="scroll-latest"
          aria-label="Scroll to latest message" title="Scroll to latest message">${icon('arrow-down')}</button>
      `;
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      let detail = root.querySelector('.engi-detail');
      if (!detail) {
        detail = document.createElement('div');
        detail.className = 'engi-detail';
        if (model.repository) detail.id = `repository-detail-${model.id}`;
        root.append(detail);
      }
      // A collapsed row has an empty disclosure shell, not hidden messages,
      // forms, image elements or editors. Hydrate on the first real opening.
      // Keep mounted content thereafter to preserve answers, drafts and node IDs.
      if (!detail.firstElementChild) {
        if (!model.expanded && !model.selected) return;
        detail.innerHTML = `<div class="engi-clip"><div class="engi-detail-content">
            <div class="engi-session-body">
              <template data-slot="messages"></template>
              <template data-slot="progress"></template>
              <template data-slot="stop-error"></template>
              <template data-slot="approval"></template>
              <template data-slot="operations"></template>
            </div>
            <div class="engi-session-footer" role="group" aria-label="Session message controls">
              <template data-slot="scroll-latest"></template>
              <template data-slot="composer"></template>
              <template data-slot="agents"></template>
              <template data-slot="stop"></template>
            </div>
          </div></div>`;
      }

      const body = root.querySelector('.engi-session-body');
      updatePart(body, 'messages', model.messages, previous?.messages, updateMessages);
      updatePart(body, 'progress', model.progress, previous?.progress, updateProgress);
      updatePart(body, 'stop-error', model.stopError, previous?.stopError, updateText, 'p');
      updatePart(body, 'approval', model.approval, previous?.approval, updateApproval);
      updatePart(body, 'operations', model.operations || null, previous?.operations, updateRepositoryOperations);

      const footer = root.querySelector('.engi-session-footer');
      const agents = value => value?.selected && value.agentDirectory ? [...(value.agents || []),
        {_key:'add-agent', add:true, label:'+', title:'Add agent to chat', directory:value.agentDirectory}] : null;
      updatePart(footer, 'agents', agents(model), agents(previous), updateAgents);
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
