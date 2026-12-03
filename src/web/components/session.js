/* An expandable session card in the regular list. */
(() => {
  'use strict';
  window.EngiViews.createSession = function createSession(environment) {
    const {equal} = window.EngiViews.core;
    const updateHeader = window.EngiViews.createSessionHeader(environment);
    const updateContent = window.EngiViews.createSessionContent(environment);
    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      updateHeader(root, model, previous);
      root.dataset.component = 'session';
      updateContent(root, model, previous);
    };
  };
})();
