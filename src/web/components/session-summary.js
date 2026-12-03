/* Compact session card used only by the split index. */
(() => {
  'use strict';
  window.EngiViews.createSessionSummary = function createSessionSummary(environment) {
    const {equal, updatePart} = window.EngiViews.core;
    const updateHeader = window.EngiViews.createSessionHeader(environment, {summary: true});
    const updateApproval = window.EngiViews.createApproval(environment);
    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      updateHeader(root, model, previous);
      root.dataset.component = 'session-summary';
      updatePart(root, 'summary-request', model.approval || null, previous?.approval, updateApproval);
    };
  };
})();
