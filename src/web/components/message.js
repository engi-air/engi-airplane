(() => {
  'use strict';

  window.EngiViews.createMessage = function createMessage({icon, safeHTML}) {
    const {equal} = window.EngiViews.core;

    function createReply(reply) {
      const element = document.createElement('div');
      element.className = 'engi-user-reply';

      for (const field of ['question', 'answer']) {
        const text = document.createElement('div');
        text.className = `engi-user-${field}`;
        text.textContent = String(reply[field] ?? '').replace(/^[\r\n]+|[\r\n]+$/g, '');
        element.append(text);
      }

      return element;
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;

      const user = model.role === 'user';
      if (previous === null || user !== (previous.role === 'user')) {
        root.className = 'engi-message';
        root.innerHTML = `
          <span class="engi-message-dot" aria-hidden="true"></span>
          ${user ? `
            <div class="engi-user-layout"><div class="engi-user-card"></div>
            <span class="engi-user-marker" aria-hidden="true">${icon('person')}</span></div>
          ` : '<div data-bind="content" style="display: contents"></div>'}
        `;
        previous = null;
      }

      root.classList.toggle('engi-latest', model.latest);
      root.classList.toggle('engi-user-message', user);
      root._engiForwardText = typeof model.text === 'string' ? model.text : null;
      root._engiForwardAuthor = user ? null : model.agentId || null;
      let actions = root.querySelector(':scope > .engi-message-actions');
      if (model.forwardable) {
        if (!actions) {
          actions = document.createElement('div');
          actions.className = 'engi-message-actions';
          actions.innerHTML = '<button type="button" class="engi-icon-button engi-message-menu-button" data-message-menu aria-label="Message actions" title="Message actions" aria-haspopup="menu" aria-expanded="false">⋯</button>';
          root.append(actions);
        }
      } else actions?.remove();

      let author = root.querySelector(':scope > .engi-message-agent');
      if (model.agentLabel && model.showAgentLabel !== false) {
        if (!author) {
          author = document.createElement('span');
          author.className = 'engi-message-agent';
          root.insertBefore(author, root.children[1]);
        }
        author.replaceChildren();
        if (user) author.append(document.createTextNode('To '));
        const name = document.createElement('span');
        name.textContent = model.agentLabel;
        if (/^#[0-9a-f]{6}$/i.test(model.agentColor || '')) name.style.color = model.agentColor;
        author.append(name);
      } else author?.remove();

      if (model.history && model.id) {
        root.dataset.renderKey = `message:${model.id}`;
      } else {
        root.removeAttribute('data-render-key');
      }

      const contentChanged = previous === null || model.html !== previous.html ||
        !equal(model.questionReplies, previous.questionReplies);
      if (!contentChanged) return;

      const content = user ? root.querySelector('.engi-user-card') : root.querySelector('[data-bind="content"]');
      const replies = user && model.questionReplies?.length ? model.questionReplies : null;
      if (replies) {
        content.replaceChildren(...replies.map(createReply));
        return;
      }

      // Rich text is one content value. Only this leaf is replaced when it changes.
      content.innerHTML = safeHTML(model.html) || (user ? '' : '<p>No messages yet</p>');
    };
  };
})();
