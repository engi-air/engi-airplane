/* The selected conversation, shared by compact and split layouts. */
(() => {
  'use strict';
  window.EngiViews.createChat = function createChat(environment) {
    const {equal} = window.EngiViews.core;
    const updateHeader = window.EngiViews.createSessionHeader(environment);
    const updateContent = window.EngiViews.createSessionContent(environment);
    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      updateHeader(root, model, previous);
      root.dataset.component = 'chat';
      updateContent(root, model, previous);
    };
  };
})();
