/* Shared operations for components. Models contain data, never DOM references. */
(() => {
  'use strict';

  const components = window.EngiViews = window.EngiViews || {};

  function equal(previous, current) {
    if (previous === current) return true;
    if (!previous || !current) return false;
    if (typeof previous !== 'object' || typeof current !== 'object') return false;

    const keys = Object.keys(previous);
    return keys.length === Object.keys(current).length && keys.every(key =>
      Object.hasOwn(current, key) && equal(previous[key], current[key])
    );
  }

  function moveElement(parent, element, before) {
    if (element === before) return;

    if (parent.moveBefore && element.isConnected && parent.isConnected) {
      parent.moveBefore(element, before);
      return;
    }

    const focused = element.contains(document.activeElement) ? document.activeElement : null;
    const selection = focused && 'selectionStart' in focused
      ? [focused.selectionStart, focused.selectionEnd]
      : null;

    parent.insertBefore(element, before);

    if (focused && document.activeElement !== focused) {
      focused.focus({preventScroll: true});
      if (selection && selection[0] !== null) {
        try {
          focused.setSelectionRange(...selection);
        } catch {
          // Some input types do not support selections.
        }
      }
    }
  }

  // A template marks a fixed child's position without adding a layout container.
  function updatePart(parent, name, model, previous, update, tagName = 'div') {
    const anchor = parent.querySelector(`:scope > template[data-slot="${name}"]`);
    let element = parent.querySelector(`:scope > [data-part="${name}"]`);

    if (model === null) {
      element?.remove();
      return;
    }

    if (!element) {
      element = document.createElement(tagName);
      element.dataset.part = name;
      parent.insertBefore(element, anchor);
      previous = null;
    }

    update(element, model, previous);
  }

  function updateList(root, model, previous, update, tagName = 'div', before = null) {
    const keys = new Set();
    for (const item of model) {
      if (typeof item._key !== 'string' || keys.has(item._key)) {
        throw new Error('Component lists require unique string keys.');
      }
      keys.add(item._key);
    }

    const elements = new Map(
      Array.from(root.children)
        .filter(element => element.hasAttribute('data-view-key'))
        .map(element => [element.dataset.viewKey, element])
    );
    const previousItems = new Map((previous || []).map(item => [item._key, item]));

    for (const [key, element] of elements) {
      if (!keys.has(key)) element.remove();
    }

    let cursor = Array.from(root.children)
      .find(element => element.hasAttribute('data-view-key')) || before;

    for (const item of model) {
      let element = elements.get(item._key);
      let previousItem = previousItems.get(item._key) || null;

      if (!element) {
        element = document.createElement(tagName);
        element.dataset.viewKey = item._key;
        previousItem = null;
      }

      update(element, item, previousItem);
      moveElement(root, element, cursor);
      cursor = element.nextSibling;
    }
  }

  components.createRunCounts = function createRunCounts(icon, showIcon = false) {
    return function updateRunCounts(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'engi-run-counts';
        root.innerHTML = `${showIcon ? icon('terminal') : ''}<span data-runs-running></span><span data-runs-divider="succeeded" aria-hidden="true">/</span><span data-runs-succeeded></span><span data-runs-divider="failed" aria-hidden="true">/</span><span data-runs-failed></span>`;
      }
      let visible = false;
      for (const phase of ['running', 'succeeded', 'failed']) {
        const count = root.querySelector(`[data-runs-${phase}]`);
        count.textContent = model[phase];
        count.hidden = !model[phase];
        const divider = root.querySelector(`[data-runs-divider="${phase}"]`);
        if (divider) divider.hidden = !visible || !model[phase];
        visible ||= Boolean(model[phase]);
      }
      root.title = `${model.running} running · ${model.succeeded} exited with code 0 · ${model.failed} failed or stopped`;
      root.setAttribute('aria-label', root.title);
    };
  };

  components.core = {equal, moveElement, updatePart, updateList};
})();
