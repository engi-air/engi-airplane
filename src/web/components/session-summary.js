/* Compact session card used only by the split index. */
(() => {
  'use strict';
  window.EngiViews.createSessionSummary = function createSessionSummary(environment) {
    const {equal, updatePart} = window.EngiViews.core;
    const updateHeader = window.EngiViews.createSessionHeader(environment, {summary: true});
    const updateApproval = window.EngiViews.createApproval(environment);
    const updateAgents = window.EngiViews.createAgentChips({rows:true, updateApproval});
    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous && model.id !== previous.id) previous = null;
      updateHeader(root, model, previous);
      root.dataset.component = 'session-summary';
      updatePart(root, 'summary-request', model.agents?.length ? null : model.approval || null,
        previous?.approval, updateApproval);
      updatePart(root, 'folder-agents', model.agents?.length ? model.agents : null,
        previous?.agents, updateAgents);
    };
  };
})();
