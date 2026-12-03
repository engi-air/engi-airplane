(() => {
  'use strict';

  window.EngiViews.createComposer = function createComposer({icon}) {
    const {equal} = window.EngiViews.core;

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;

      if (previous === null) {
        root.className = 'engi-composer';
        root.innerHTML = `
          <div class="engi-attachments" hidden></div>
          <p class="engi-attachment-error" role="status" hidden></p>
          <div class="engi-compose-field">
            <textarea class="engi-compose-input" rows="1" aria-label="Message agent"
              placeholder="Message agent…" data-focus="compose" autocomplete="off"></textarea>
            <button type="submit" tabindex="-1" class="engi-action" data-focus="compose-send"
              aria-label="Send message" title="Send message"></button>
          </div>
        `;
      }

      const input = root.querySelector('textarea');
      const button = root.querySelector('[data-focus="compose-send"]');
      const images = model.images || [];
      root.classList.toggle('has-draft', Boolean(model.value.trim() || images.length));
      root.classList.toggle('has-images', images.length > 0);
      if (previous === null || !equal(images, previous.images || [])) {
        const attachments = root.querySelector('.engi-attachments');
        attachments.hidden = images.length === 0;
        attachments.replaceChildren(...images.map(image => {
          const item = document.createElement('div');
          item.className = 'engi-attachment';
          const preview = document.createElement('img');
          preview.src = image.src;
          preview.alt = 'Attached image';
          const remove = document.createElement('button');
          remove.type = 'button';
          remove.className = 'engi-attachment-remove';
          remove.dataset.removeImage = image.id;
          remove.setAttribute('aria-label', 'Remove image');
          remove.title = 'Remove image';
          remove.innerHTML = icon('x');
          item.append(preview, remove);
          return item;
        }));
      }
      for (const remove of root.querySelectorAll('[data-remove-image]')) remove.disabled = model.disabled;
      const error = root.querySelector('.engi-attachment-error');
      const errorText = model.imageError || model.historyError || '';
      error.hidden = !errorText;
      if (error.textContent !== errorText) error.textContent = errorText;

      if (previous === null || model.value !== previous.value) {
        if (input.value !== model.value) input.value = model.value;
      }
      if (previous === null || model.disabled !== previous.disabled) {
        input.disabled = model.disabled;
      }

      const sendDisabled = model.disabled || model.sendDisabled || (!model.value.trim() && !images.length) ||
        Array.from(model.value).length > 16000;
      const running = Boolean(model.running);
      const buttonDisabled = running ? !model.canInterrupt || model.interrupting : sendDisabled;
      if (button.disabled !== Boolean(buttonDisabled)) button.disabled = Boolean(buttonDisabled);
      root.classList.toggle('is-running', running);
      root.classList.toggle('is-sending', Boolean(model.sending));
      root.setAttribute('aria-busy', String(running || model.sending));
      button.classList.toggle('is-stop', running);
      button.classList.toggle('engi-work-stop', running);
      button.type = running ? 'button' : 'submit';
      if (running) button.dataset.command = 'interrupt';
      else delete button.dataset.command;
      const label = running ? model.interrupting ? 'Stopping…' : 'Interrupt current turn' : 'Send message';
      button.title = label;
      button.setAttribute('aria-label', label);
      button.setAttribute('aria-busy', String(Boolean(model.interrupting || model.sending)));
      if (previous === null || running !== Boolean(previous.running) || model.sending !== previous.sending) {
        button.innerHTML = running
          ? '<span class="engi-stop-mark" aria-hidden="true"></span>'
          : model.sending ? '<span class="engi-send-spinner" aria-hidden="true"></span>' : icon('arrow-up');
      }

      // Focus events originate in the browser. Never reset an active editor's cursor.
      if (model.focused && document.activeElement !== input && !input.disabled) {
        input.focus({preventScroll: true});
      }
    };
  };
})();
