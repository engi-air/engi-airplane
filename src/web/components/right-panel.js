/* Right panel tabs and persistent views. Each view owns its content and toolbar. */
(() => {
  'use strict';
  let panelSerial = 0;
  window.EngiViews.rightPanelModel = function rightPanelModel(snapshot, selectedSession, panel = {}) {
    const requests = new Map();
    let selectedUrl = null;
    function add(request, branch) {
      const match = /^https:\/\/github\.com\/([^/]+\/[^/]+)\/pull\/(\d+)\/?$/.exec(request?.url || '');
      if (!match) return null;
      const repository = match[1];
      const key = `${repository.toLowerCase()}#${match[2]}`;
      const previous = requests.get(key);
      const current = Object.fromEntries(Object.entries({
        number: Number(match[2]), title: request.title, url: `https://github.com/${repository}/pull/${match[2]}`,
        state: request.state, draft: request.draft, ci: request.ci,
        review: request.review ?? request.details?.review,
        new_comments: request.new_comments ?? request.details?.newComments,
        branch: request.branch || branch, base: request.base,
      }).filter(([, value]) => value !== undefined && value !== null));
      requests.set(key, {...previous, ...current, repository});
      return key;
    }
    for (const entry of snapshot.repositoryEntries || []) {
      for (const request of entry.pullRequests || []) {
        const key = add(request, entry.branch);
        if (entry.id === selectedSession && !selectedUrl) selectedUrl = key;
      }
    }
    for (const session of snapshot.sessions || []) {
      const key = add(session.pullRequest?.pull_request, session.branch);
      if (session.id === selectedSession) selectedUrl = key;
    }
    const items = [...requests.entries()]
      .filter(([key]) => key === selectedUrl)
      .map(([key, request]) => ({
        _key: key, repository: request.repository, selected: key === selectedUrl,
        branch: [request.branch, request.base].filter(Boolean).join(' → '),
        pullRequest: {pullRequest: {pull_request: request}},
        conversation: snapshot.pullRequestDetails?.[request.url]?.data || null,
        detailsLoading: snapshot.pullRequestDetails?.[request.url]?.loading ?? true,
        detailsError: snapshot.pullRequestDetails?.[request.url]?.error || null,
      }));
    const session = (snapshot.sessions || []).find(session => session.id === selectedSession);
    const tabs = items.map(item => ({
      _key: 'pull-request', icon: 'pull', label: `#${item.pullRequest.pullRequest.pull_request.number}`,
      title: item.pullRequest.pullRequest.pull_request.title || 'Pull request', selected: true,
    }));
    if (selectedSession) tabs.push({_key: 'scripts', icon: 'terminal', label: 'Run', title: 'Session launchers', selected: false});
    if (selectedSession) tabs.push({_key: 'agent', icon: 'robot', label: 'Agent', title: 'Agent activity', selected: false});
    const selectedTab = tabs.some(tab => tab._key === panel.tab) ? panel.tab : tabs[0]?._key;
    for (const tab of tabs) tab.selected = tab._key === selectedTab;
    const scripts = window.EngiViews.runPanelModel(snapshot, selectedSession, panel.scripts);
    const agents = (panel.agents || (selectedSession ? [{id:selectedSession, label:'Agent'}] : [])).map(member => {
      const source = (snapshot.sessions || []).find(item => item.id === member.id);
      const runningAction = source?.activities?.findLast(activity =>
        activity.type === 'action' && activity.current && activity.status === 'running');
      return {session:member.id, label:member.label, color:member.color, active:selectedTab === 'agent',
        working:['working', 'waiting'].includes(source?.status), current:runningAction?.text || ''};
    });
    const agent = {agents};
    return {items, tabs, scripts, agent, loading: Boolean(snapshot.loading || session?.pullRequest?.loading)};
  };

  window.EngiViews.createRightPanel = function createRightPanel(environment) {
    const {equal, updateList, updatePart} = window.EngiViews.core;
    const updateRunCounts = window.EngiViews.createRunCounts(environment.icon);
    const panelId = `engi-right-panel-${++panelSerial}`;
    const updatePullRequest = window.EngiViews.createPullRequestView(environment);
    const updateRun = window.EngiViews.createRunPanel(environment);
    const agentPanels = new Map();
    function updateAgents(container, agents) {
      const retained = new Set(agents.map(agent => agent.session));
      for (const [id, record] of agentPanels) if (!retained.has(id)) {
        record.update.dispose(); record.element.remove(); agentPanels.delete(id);
      }
      let cursor = container.firstElementChild;
      for (const agent of agents) {
        let record = agentPanels.get(agent.session);
        if (!record) {
          const element = document.createElement('section');
          element.className = 'engi-agent-group';
          element.innerHTML = '<h3></h3><div class="engi-agent-group-content"></div>';
          record = {element, update:window.EngiViews.createAgentPanel(environment)};
          agentPanels.set(agent.session, record);
        }
        const heading = record.element.querySelector('h3');
        heading.textContent = agent.label;
        heading.style.color = /^#[0-9a-f]{6}$/i.test(agent.color || '') ? agent.color : '';
        if (record.element !== cursor) container.insertBefore(record.element, cursor);
        cursor = record.element.nextElementSibling;
        record.update(record.element.querySelector('.engi-agent-group-content'), agent);
      }
    }
    function updateTab(root, model, previous = null) {
      if (previous === null) {
        root.type = 'button';
        root.className = 'engi-panel-tab';
        root.setAttribute('role', 'tab');
        root.addEventListener('click', () => environment.selectTab?.(root.dataset.panelTab));
        root.innerHTML = '<span data-tab-icon></span><span data-tab-label></span><template data-slot="runs"></template>';
      }
      root.id = `${panelId}-${model._key}`;
      root.dataset.panelTab = model._key;
      root.setAttribute('aria-controls', `${panelId}-${model._key}-content`);
      root.setAttribute('aria-selected', String(model.selected));
      root.tabIndex = model.selected ? 0 : -1;
      root.title = model.title;
      updatePart(root, 'runs', model.runCounts || null, previous?.runCounts || null, updateRunCounts, 'span');
      if (!previous || model.icon !== previous.icon) root.querySelector('[data-tab-icon]').innerHTML = environment.icon(model.icon);
      if (!previous || model.label !== previous.label) root.querySelector('[data-tab-label]').textContent = model.label;
    }

    function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'engi-pull-request-panel engi-right-panel';
        root.innerHTML = `
          <header class="engi-right-panel-heading">
            <div class="engi-panel-tabs" role="tablist" aria-label="Right panel"></div>
          </header>
          <div class="engi-right-panel-view engi-pull-request-view" role="tabpanel"></div>
          <div class="engi-right-panel-view engi-run-view" role="tabpanel"></div>
          <div class="engi-right-panel-view engi-agent-view" role="tabpanel"><header class="engi-pull-request-panel-heading engi-agent-heading"><button type="button" class="engi-icon-button engi-pr-back" data-command="pr-back" title="Back to chat" aria-label="Back to chat">${environment.icon('arrow-left')}</button></header><div class="engi-agent-group-list"></div></div>`;
      }
      const tabs = root.querySelector('.engi-panel-tabs');
      updateList(tabs, model.tabs || [], previous?.tabs, updateTab, 'button');
      tabs.hidden = !model.tabs?.length;
      const selectedTab = model.tabs?.find(tab => tab.selected)?._key;
      const requestView = root.querySelector('.engi-pull-request-view');
      const runView = root.querySelector('.engi-run-view');
      const agentView = root.querySelector('.engi-agent-view');
      for (const [view, key] of [[requestView, 'pull-request'], [runView, 'scripts'], [agentView, 'agent']]) {
        view.id = `${panelId}-${key}-content`;
        view.setAttribute('aria-labelledby', `${panelId}-${key}`);
        view.hidden = key !== selectedTab;
        view.inert = view.hidden;
      }
      root.setAttribute('aria-label', selectedTab === 'agent' ? 'Agent activity' : selectedTab === 'scripts' ? 'Session launchers' : 'Session pull request');
      updatePullRequest(requestView, {items: model.items, loading: model.loading},
        previous ? {items: previous.items, loading: previous.loading} : null);
      updateRun(runView, model.scripts || {files: []}, previous ? previous.scripts || {files: []} : null);
      updateAgents(agentView.querySelector('.engi-agent-group-list'), model.agent?.agents || []);
    }
    update.resume = () => { for (const record of agentPanels.values()) record.update.resume(); };
    update.pause = () => { for (const record of agentPanels.values()) record.update.pause(); };
    update.dispose = () => { for (const record of agentPanels.values()) record.update.dispose(); agentPanels.clear(); };
    return update;
  };
})();
