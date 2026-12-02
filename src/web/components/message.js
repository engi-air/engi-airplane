(() => {
  'use strict';

  window.AAMViews.createMessage = function createMessage({icon, safeHTML}) {
    const {equal} = window.AAMViews.core;

    function createReply(reply) {
      const element = document.createElement('div');
      element.className = 'aam-user-reply';

      for (const field of ['question', 'answer']) {
        const text = document.createElement('div');
        text.className = `aam-user-${field}`;
        text.textContent = String(reply[field] ?? '').replace(/^[\r\n]+|[\r\n]+$/g, '');
        element.append(text);
      }

      return element;
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;

      const user = model.role === 'user';
      if (previous === null || user !== (previous.role === 'user')) {
        root.className = 'aam-message';
        root.innerHTML = `
          <span class="aam-message-dot" aria-hidden="true"></span>
          ${user ? `
            <div class="aam-user-layout"><div class="aam-user-card"></div>
            <span class="aam-user-marker" aria-hidden="true">${icon('person')}</span></div>
          ` : '<div data-bind="content" style="display: contents"></div>'}
        `;
        previous = null;
      }

      root.classList.toggle('aam-latest', model.latest);
      root.classList.toggle('aam-user-message', user);

      if (model.history && model.id) {
        root.dataset.renderKey = `message:${model.id}`;
      } else {
        root.removeAttribute('data-render-key');
      }

      const contentChanged = previous === null || model.html !== previous.html ||
        !equal(model.questionReplies, previous.questionReplies);
      if (!contentChanged) return;

      const content = user ? root.querySelector('.aam-user-card') : root.querySelector('[data-bind="content"]');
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
