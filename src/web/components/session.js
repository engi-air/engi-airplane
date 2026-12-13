/* An expandable session card in the regular list. */
(() => {
  'use strict';
  window.EngiViews.createSession = function createSession(environment) {
    const {equal, updatePart} = window.EngiViews.core;
    const updateAgents = window.EngiViews.createAgentChips({rows:true,
      updateApproval:window.EngiViews.createApproval(environment)});
    const updateHeader = window.EngiViews.createSessionHeader(environment);
    const updateContent = window.EngiViews.createSessionContent(environment);
    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      updateHeader(root, model, previous);
      root.querySelector('.engi-session-context > [data-part="chat-agents"]')?.remove();
      root.dataset.component = 'session';
      updateContent(root, model.agents?.length ? {...model, approval:null} : model,
        previous?.agents?.length ? {...previous, approval:null} : previous);
      updatePart(root, 'folder-agents', model.agents?.length ? model.agents : null,
        previous?.agents, updateAgents);
    };
  };
})();
