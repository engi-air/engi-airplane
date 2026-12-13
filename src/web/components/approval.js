(() => {
  'use strict';

  window.EngiViews.createApproval = function createApproval({requestMarkup}) {
    const {equal} = window.EngiViews.core;

    function initialize(root, model) {
      const template = document.createElement('template');
      template.innerHTML = requestMarkup(model);
      const content = template.content.firstElementChild;
      root.className = content.className;
      root.dataset.renderKey = `request:${model.request.context}`;
      root.replaceChildren(...content.childNodes);
    }

    function setAttribute(element, name, value) {
      const text = String(value);
      if (element.getAttribute(name) !== text) element.setAttribute(name, text);
    }

    function updateNote(root, name, text) {
      let note = root.querySelector(`:scope > [data-bind="${name}"]`);
      if (!text) {
        note?.remove();
        return;
      }
      if (!note) {
        note = document.createElement('p');
        note.className = 'engi-status-note';
        note.dataset.bind = name;
        note.setAttribute('role', 'status');
        root.append(note);
      }
      if (note.textContent !== text) note.textContent = text;
    }

    function updateButton(button, busy, sendingControl) {
      let control = 'submit';
      if (button.hasAttribute('data-response')) {
        control = `action:${button.dataset.response}`;
      } else if (button.hasAttribute('data-preset')) {
        control = `choice:${button.dataset.question}:${button.dataset.preset}`;
      }
      const sending = busy && sendingControl === control;
      setAttribute(button, 'aria-busy', sending);
      const spinner = button.querySelector('.engi-send-spinner');
      if (sending && !spinner) {
        const element = document.createElement('span');
        element.className = 'engi-send-spinner';
        element.setAttribute('aria-hidden', 'true');
        button.prepend(element);
      } else if (!sending) {
        spinner?.remove();
      }
    }

    function updateDisclosures(root, contexts) {
      for (const button of root.querySelectorAll('[data-context], [data-scope]')) {
        const scope = button.hasAttribute('data-scope');
        const expanded = contexts.includes(scope ? button.dataset.scope : button.dataset.context);
        const content = Array.from(root.querySelectorAll('[id]')).find(element => element.id === button.getAttribute('aria-controls')) ||
          document.getElementById(button.getAttribute('aria-controls'));
        if (!content) continue;
        setAttribute(button, 'aria-expanded', expanded);
        setAttribute(button, 'aria-label', `${expanded ? 'Hide' : 'Show'} command${scope ? ' scope' : ''}`);
        if (scope) {
          if (content.hidden === expanded) content.hidden = !expanded;
        } else {
          content.classList.toggle('is-expanded', expanded);
          const wrapper = content.closest('.engi-command-wrap');
          if (wrapper.hidden === expanded) wrapper.hidden = !expanded;
        }
      }
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      const request = model.request;
      const oldRequest = previous?.request;
      const newRequest = previous === null || request.context !== oldRequest.context;
      if (newRequest) initialize(root, model);
      const title = root.querySelector('.engi-question-title');
      let agent = title?.querySelector(':scope > .engi-request-agent');
      if (title && model.agentLabel) {
        if (!agent) {
          agent = document.createElement('span');
          agent.className = 'engi-request-agent';
          title.prepend(agent);
        }
        agent.textContent = `${model.agentLabel} `;
        agent.style.color = /^#[0-9a-f]{6}$/i.test(model.agentColor || '') ? model.agentColor : '';
      } else agent?.remove();

      const busy = request.phase === 'sending' || request.phase === 'reconciling';
      const disabled = !request.enabled || busy;
      const wasBusy = oldRequest?.phase === 'sending' || oldRequest?.phase === 'reconciling';
      const availabilityChanged = newRequest || disabled !== (!oldRequest.enabled || wasBusy);
      if (availabilityChanged) {
        for (const input of root.querySelectorAll('input, textarea, [data-response], [data-preset]')) {
          if (input.disabled !== disabled) input.disabled = disabled;
        }
        for (const form of root.querySelectorAll('form')) {
          form.dataset.enabled = String(!disabled);
        }
      }
      if (newRequest || busy !== wasBusy || request.sendingControl !== oldRequest.sendingControl) {
        for (const button of root.querySelectorAll('[data-response], [data-preset], button[type="submit"]')) {
          updateButton(button, busy, request.sendingControl);
        }
      }

      const note = busy
        ? request.sendingControl ? '' : request.phase === 'sending' ? 'Sending…' : 'Checking delivery…'
        : request.error || (!request.enabled ? 'Waiting for a live connection to the agent.' : '');
      updateNote(root, 'delivery-note', note);
      updateNote(root, 'auto-allow-error', model.autoAllowError);

      const checkbox = root.querySelector('[data-auto-allow]');
      if (checkbox) {
        const checked = model.autoChecks.includes(request.context);
        if (checkbox.checked !== checked) checkbox.checked = checked;
      }
      if (newRequest || !equal(model.contexts, previous.contexts)) {
        updateDisclosures(root, model.contexts);
      }
    };
  };
})();
