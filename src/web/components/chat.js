/* The selected conversation, shared by compact and split layouts. */
(() => {
  'use strict';
  window.EngiViews.createChat = function createChat(environment) {
    const {equal, updatePart} = window.EngiViews.core;
    const updateHeader = window.EngiViews.createSessionHeader(environment);
    const updateContent = window.EngiViews.createSessionContent(environment);
    const updateAgents = window.EngiViews.createAgentChips({rows:true, updateApproval:window.EngiViews.createApproval(environment)});
    const headerAgents = model => model?.compactChat && model.agents?.length ? model.agents.map(agent => ({...agent, approval:null})) : null;
    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      updateHeader(root, model, previous);
      const context = root.querySelector('.engi-session-context');
      const agents = headerAgents(model);
      updatePart(context, 'chat-agents', agents, headerAgents(previous), updateAgents);
      if (agents) context.hidden = false;
      root.dataset.component = 'chat';
      root.querySelector(':scope > [data-part="folder-agents"]')?.remove();
      updateContent(root, model, previous);
    };
  };
})();
