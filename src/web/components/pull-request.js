(() => {
  'use strict';
  let panelSerial = 0;

  window.AAMViews.createPullRequest = function createPullRequest({icon, hideComments = false, hideReview = false, hideNumber = false}, header = false) {
    const {equal, updateList, updatePart} = window.AAMViews.core;

    function indicators(state) {
      const request = state.pull_request;
      if (!request) return [];
      const draft = request.draft && !['closed', 'merged'].includes(request.state);
      const review = request.state === 'merged'
        ? ['github-pr-merged', 'Merged', 'is-pr-merged']
        : request.state === 'closed'
          ? ['github-pr-closed', 'Closed', 'is-pr-closed']
          : {
            waiting: ['github-review-pending', 'Review requested', 'is-review-waiting'],
            approved: ['github-review-approved', 'Approved', 'is-approved'],
            changes: ['github-review-changes', 'Changes requested', 'is-review-changes'],
            missing: ['circle-alert', 'Changes pushed without requesting review', 'is-warning'],
          }[request.review];
      const result = [];
      if (draft) result.push({_key: 'draft', icon: 'github-pr-draft', label: 'Mark pull request ready for review', kind: 'is-draft', url: request.url});
      const ci = {
        success: ['github-ci-passed', 'CI passed', 'is-approved is-ci-passed'],
        failure: ['circle-alert', 'CI failed', 'is-review-changes'],
        error: ['circle-alert', 'CI error', 'is-review-changes'],
        pending: ['clock', 'CI running', 'is-review-waiting'],
        expected: ['clock', 'CI expected', 'is-review-waiting'],
      }[request.ci];
      if (review && (!hideReview || ['closed', 'merged'].includes(request.state))) result.push({_key: 'review', icon: review[0], label: review[1], kind: review[2]});
      if (request.new_comments && !hideComments) {
        result.push({_key: 'comments', icon: 'comments', label: 'Comments since the last push or rebase', kind: 'is-new', commentsUrl: request.url});
      }
      if (state.error || state.local_error) {
        result.push({_key: 'error', icon: 'circle-alert', label: state.error || state.local_error, kind: 'is-warning'});
      }
      if (ci) result.push({_key: 'ci', icon: ci[0], label: ci[1], kind: ci[2] + ' is-ci'});
      return result;
    }

    function updateIndicator(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null || model.kind !== previous.kind) {
        root.className = `aam-pr-indicator ${model.kind}`;
      }
      if (previous === null || model.label !== previous.label) {
        root.title = model.label;
        root.setAttribute('aria-label', model.label);
        if (model.url || model.commentsUrl) root.removeAttribute('role');
        else root.setAttribute('role', 'img');
      }
      if (previous === null || model.icon !== previous.icon || model.text !== previous.text) {
        root.innerHTML = model.url
          ? `<button type="button" class="aam-icon-button aam-pr-ready" data-command="ready-pr">${icon(model.icon)}</button>`
          : model.commentsUrl
            ? `<button type="button" class="aam-icon-button aam-pr-comments" data-pr-comments>${icon(model.icon)}</button>`
            : icon(model.icon);
        if (model.text) {
          const label = document.createElement('span');
          label.textContent = model.text;
          root.append(label);
        }
      }
      if (model.commentsUrl) {
        const button = root.querySelector('button');
        button.dataset.prUrl = model.commentsUrl;
        button.title = model.label;
        button.setAttribute('aria-label', model.label);
      }
      if (model.url) {
        const button = root.querySelector('button');
        button.dataset.prUrl = model.url;
        button.title = model.label;
        button.setAttribute('aria-label', model.label);
      }
    }

    function updateDiff(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-pr-diff';
        root.title = 'Uncommitted changes: staged, unstaged and untracked files. Binary files have no line counts.';
        root.innerHTML = `
          <span class="aam-pr-added"></span><span class="aam-pr-removed"></span><span data-bind="empty"></span>
        `;
      }
      const values = [
        ['.aam-pr-added', model.added > 0 || model.removed > 0 ? `+${model.added}` : ''],
        ['.aam-pr-removed', model.added > 0 || model.removed > 0 ? `−${model.removed}` : ''],
        ['[data-bind="empty"]', model.added > 0 || model.removed > 0 ? '' : 'Local changes'],
      ];
      for (const [selector, text] of values) {
        const element = root.querySelector(selector);
        if (element.textContent !== text) element.textContent = text;
        element.hidden = text === '';
      }
    }

    function updateTitle(root, model, previous = null) {
      if (previous === null) {
        root.className = 'aam-pr-title';
        root.innerHTML = `${icon('pull')}<span data-bind="identity"></span>`;
      }
      if (previous === null || model.title !== previous.title) {
        root.title = model.title;
        root.querySelector('[data-bind="identity"]').textContent = model.title;
      }
    }

    function updateNumber(root, model, previous = null) {
      if (previous === null) root.className = 'aam-pr-number';
      if (previous === null || model.number !== previous.number) {
        root.textContent = `#${model.number}`;
      }
      if (previous === null || model.url !== previous.url) {
        root.setAttribute('href', /^https:\/\/github\.com\//.test(model.url) ? model.url : '');
      }
      if (previous === null || model.title !== previous.title) root.title = model.title || '';
    }

    function updateStatus(root, model, previous = null) {
      if (previous === null || model.error !== previous.error) root.title = model.error || '';
      const text = model.loading ? 'Checking pull request…' : 'Pull request unavailable';
      if (root.textContent !== text) root.textContent = text;
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      const state = model.pullRequest;
      const oldState = previous?.pullRequest;
      const request = state.pull_request;
      if (header) {
        root.className = 'aam-pr-indicators aam-header-pr-status';
        if (previous === null) {
          root.innerHTML = '<template data-slot="number"></template>' + (hideNumber ? '' :
            `<button type="button" class="aam-icon-button aam-open-pr" data-command="open-pr" aria-label="Open pull request" title="Open pull request">${icon('pull')}</button>`);
        }
        const open = root.querySelector('.aam-open-pr');
        if (open) open.hidden = !request?.number;
        updatePart(root, 'number', !hideNumber && request?.number ? request : null,
          !hideNumber && oldState?.pull_request?.number ? oldState.pull_request : null, updateNumber, 'a');
        const badges = indicators(state);
        const diffModel = request?.local_changes ? {
          added: request.local_diff?.added || 0,
          removed: request.local_diff?.removed || 0,
        } : null;
        const oldDiff = oldState?.pull_request?.local_changes ? {
          added: oldState.pull_request.local_diff?.added || 0,
          removed: oldState.pull_request.local_diff?.removed || 0,
        } : null;
        let diff = root.querySelector(':scope > .aam-pr-diff');
        if (!diffModel) {
          diff?.remove();
          diff = null;
        } else {
          if (!diff) {
            diff = document.createElement('span');
            root.append(diff);
          }
          updateDiff(diff, diffModel, oldDiff);
        }
        updateList(root, badges, oldState ? indicators(oldState) : null, updateIndicator, 'span', diff);
        root.style.display = request?.number || badges.length || diffModel ? '' : 'none';
        return;
      }

      if (previous === null) {
        root.className = 'aam-pr';
        root.innerHTML = '<div class="aam-pr-content"><template data-slot="title"></template><template data-slot="status"></template></div>';
      }
      const content = root.firstElementChild;
      const visibleRequest = request?.number ? request : null;
      updatePart(content, 'title', visibleRequest, oldState?.pull_request?.number ? oldState.pull_request : null, updateTitle, 'span');
      updatePart(content, 'status', request ? null : state, oldState?.pull_request ? null : oldState, updateStatus, 'span');
      root.hidden = Boolean(request && !request.number);
    };
  };
  window.AAMViews.pullRequestPanelModel = function pullRequestPanelModel(snapshot, selectedSession, panel = {}) {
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
    const selectedTab = tabs.some(tab => tab._key === panel.tab) ? panel.tab : tabs[0]?._key;
    for (const tab of tabs) tab.selected = tab._key === selectedTab;
    const scripts = {...(panel.scripts || {files: [], loading: true})};
    scripts.files = scripts.files.filter(file => file.role !== 'library');
    const entry = (snapshot.repositoryEntries || []).find(entry => entry.id === selectedSession);
    const sourceDirectory = session?.fullDirectory || entry?.directory || session?.directory;
    if (!scripts.directory && sourceDirectory) scripts.directory = sourceDirectory.replace(/\/$/, '');
    const directories = [
      ...(snapshot.sessions || []).map(source => [source.fullDirectory, source.directory]),
      ...(snapshot.repositoryEntries || []).map(source => [source.directory, source.directoryLabel]),
    ];
    const homeSource = directories.find(([full, short]) => typeof full === 'string' &&
      typeof short === 'string' && (short === '~' || short.startsWith('~/')) && full.endsWith(short.slice(1)));
    scripts.displayDirectory = scripts.directory || '';
    if (homeSource) {
      const [full, short] = homeSource;
      const home = full.slice(0, full.length - short.length + 1);
      if (scripts.directory === home || scripts.directory?.startsWith(home + '/')) {
        scripts.displayDirectory = '~' + scripts.directory.slice(home.length);
      }
    }
    return {items, tabs, scripts, loading: Boolean(snapshot.loading || session?.pullRequest?.loading)};
  };

  window.AAMViews.createPullRequestPanel = function createPullRequestPanel(environment) {
    const {equal, updateList, updatePart} = window.AAMViews.core;
    const updateIndicators = window.AAMViews.createPullRequest({...environment, hideComments: true, hideReview: true, hideNumber: true}, true);
    const panelId = `aam-right-panel-${++panelSerial}`;
    const updateScriptOptions = window.AAMViews.createScriptOptions({
      edit: environment.editScriptLaunch, confirm: environment.confirmScriptLaunch, cancel: environment.cancelScriptLaunch,
    });

    function updateTab(root, model, previous = null) {
      if (previous === null) {
        root.type = 'button';
        root.className = 'aam-panel-tab';
        root.setAttribute('role', 'tab');
        root.addEventListener('click', () => environment.selectTab?.(root.dataset.panelTab));
        root.innerHTML = '<span data-tab-icon></span><span data-tab-label></span>';
      }
      root.id = `${panelId}-${model._key}`;
      root.dataset.panelTab = model._key;
      root.setAttribute('aria-controls', `${panelId}-content`);
      root.setAttribute('aria-selected', String(model.selected));
      root.tabIndex = model.selected ? 0 : -1;
      root.title = model.title;
      if (!previous || model.icon !== previous.icon) root.querySelector('[data-tab-icon]').innerHTML = environment.icon(model.icon);
      if (!previous || model.label !== previous.label) root.querySelector('[data-tab-label]').textContent = model.label;
    }

    let selectedRequest = null;
    let activeComment = null;
    let commentElements = [];
    let navigationScrollTop = null;

    function updateNavigation(root) {
      const scroller = root.querySelector('.aam-pull-request-list');
      const count = commentElements.length;
      let index = commentElements.findIndex(comment => comment.dataset.viewKey === activeComment);
      if (index < 0) index = 0;
      activeComment = commentElements[index]?.dataset.viewKey || null;
      root.querySelector('[data-pr-comment-navigation]').hidden = count === 0;
      root.querySelector('[data-pr-comment-position]').textContent = count ? `${index + 1} of ${count}` : '';
      root.querySelector('[data-pr-previous-comment]').disabled = index === 0;
      root.querySelector('[data-pr-next-comment]').disabled = index >= count - 1;
      root.querySelector('[data-pr-top]').hidden = !selectedRequest || scroller.scrollTop <= scroller.clientHeight * 0.25;
    }
    function jumpToComment(root, direction) {
      if (!commentElements.length) return;
      const current = Math.max(0, commentElements.findIndex(comment => comment.dataset.viewKey === activeComment));
      const index = Math.max(0, Math.min(commentElements.length - 1, current + direction));
      const comment = commentElements[index];
      const scroller = root.querySelector('.aam-pull-request-list');
      activeComment = comment.dataset.viewKey;
      scroller.scrollTop += comment.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
      navigationScrollTop = scroller.scrollTop;
      updateNavigation(root);
    }
    function trackCommentPosition(root) {
      const scroller = root.querySelector('.aam-pull-request-list');
      if (navigationScrollTop !== null && Math.abs(scroller.scrollTop - navigationScrollTop) < 1) {
        navigationScrollTop = null;
        return;
      }
      navigationScrollTop = null;
      const top = scroller.getBoundingClientRect().top;
      let start = 0, end = commentElements.length;
      while (start < end) {
        const middle = Math.floor((start + end) / 2);
        if (commentElements[middle].getBoundingClientRect().bottom <= top + 1) start = middle + 1;
        else end = middle;
      }
      activeComment = commentElements[Math.min(start, commentElements.length - 1)]?.dataset.viewKey || null;
      updateNavigation(root);
    }

    function updatePanelTitle(root, model, previous = null) {
      const request = model.pullRequest.pull_request;
      if (previous === null) {
        root.className = 'aam-pull-request-title';
        root.innerHTML = '<span class="aam-pr-panel-title"></span>';
      }
      const title = root.firstElementChild;
      if (title.textContent !== request.title) title.textContent = request.title;
    }

    function timeLabel(value) {
      const date = new Date(value);
      return Number.isNaN(date.getTime()) ? '' : date.toLocaleString(undefined, {
        month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit',
      });
    }
    function updateHTML(root, html, previous) {
      if (html !== previous) root.innerHTML = environment.safeHTML(html);
    }
    function updateComment(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-pull-request-comment';
        root.innerHTML = `
          <header><strong data-author></strong><a data-date></a></header>
          <p data-review-state></p><p data-code-location></p>
          <div class="aam-message" data-comment-body></div>
          <details data-diff><summary>Code context</summary><pre><code></code></pre></details>
        `;
      }
      root.querySelector('[data-author]').textContent = model.author ? `@${model.author}` : 'Deleted user';
      const date = root.querySelector('[data-date]');
      date.textContent = timeLabel(model.createdAt);
      date.title = model.createdAt || '';
      if (/^https:\/\/github\.com\//.test(model.url || '')) date.href = model.url;
      else date.removeAttribute('href');
      const state = root.querySelector('[data-review-state]');
      state.textContent = {
        APPROVED: 'Approved', CHANGES_REQUESTED: 'Changes requested',
        COMMENTED: 'Review', DISMISSED: 'Review dismissed',
      }[model.state] || (model.resolved === true ? 'Resolved' : model.kind === 'inline' ? 'Code review' : '');
      state.hidden = !state.textContent;
      const location = root.querySelector('[data-code-location]');
      location.textContent = model.path ? model.path + (model.line ? `:${model.line}` : '') : '';
      location.hidden = !model.path;
      updateHTML(root.querySelector('[data-comment-body]'), model.html || '', previous?.html);
      const diff = root.querySelector('[data-diff]');
      diff.hidden = !model.diff;
      if (previous === null || model.diff !== previous.diff) diff.querySelector('code').textContent = model.diff || '';
    }
    function updateReviews(root, model, previous = null) {
      if (equal(model, previous)) return;
      root.className = 'aam-pr-reviews';
      const statuses = {
        waiting: ['github-review-pending', 'Review requested', 'is-review-waiting'],
        approved: ['github-review-approved', 'Approved', 'is-approved'],
        changes: ['github-review-changes', 'Changes requested', 'is-review-changes'],
        missing: ['circle-alert', 'Review not requested', 'is-warning'],
      };
      const states = {
        APPROVED: 'approved', CHANGES_REQUESTED: 'changes',
        COMMENTED: 'commented', DISMISSED: 'dismissed',
      };
      const reviewers = new Map();
      for (const review of model.items) {
        if (review.author) reviewers.set(review.author, review);
      }
      const entries = [...reviewers.values()].map(review => ({
        status: states[review.state], author: review.author,
      }));
      for (const author of model.requestedReviewers) {
        const existing = entries.find(entry => entry.author.toLowerCase() === author.toLowerCase());
        if (existing) existing.status = 'waiting';
        else entries.push({status: 'waiting', author});
      }
      if (model.status && !entries.some(entry => entry.status === model.status)) {
        entries.unshift({status: model.status});
      }
      root.replaceChildren(...entries.map(entry => {
        const [icon, label, kind] = statuses[entry.status] || [
          'comments', entry.status === 'dismissed' ? 'Review dismissed' : 'Reviewed', '',
        ];
        const line = document.createElement('div');
        line.className = 'aam-pr-reviewer';
        const indicator = document.createElement('span');
        indicator.className = `aam-pr-indicator ${kind}`;
        indicator.title = label;
        indicator.setAttribute('role', 'img');
        indicator.setAttribute('aria-label', label);
        indicator.innerHTML = environment.icon(icon);
        line.append(indicator);
        if (entry.author) line.append(document.createTextNode(`@${entry.author}`));
        return line;
      }));
    }

    function updateConversation(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-pull-request-conversation';
        root.innerHTML = `
          <div class="aam-message" data-description></div>
          <p class="aam-pull-request-author"></p>
          <p class="aam-pull-request-statistics"></p>
          <section><h3 data-discussion-heading></h3><div data-discussion></div><p data-no-comments>No comments yet</p></section>
        `;
      }
      root.querySelector('.aam-pull-request-author').textContent = [
        model.author ? `@${model.author}` : null, timeLabel(model.createdAt),
      ].filter(Boolean).join(' · ');
      root.querySelector('.aam-pull-request-statistics').textContent =
        `${model.changedFiles || 0} files · +${model.additions || 0} −${model.deletions || 0}`;
      const description = root.querySelector('[data-description]');
      updateHTML(description, model.html || '', previous?.html);
      description.hidden = !model.html;
      const comments = (model.comments || []).map(comment => ({...comment, _key: comment.id}));
      const oldComments = previous?.comments?.map(comment => ({...comment, _key: comment.id}));
      root.querySelector('[data-discussion-heading]').textContent = `Discussion · ${comments.length}`;
      root.querySelector('[data-no-comments]').hidden = comments.length > 0;
      updateList(root.querySelector('[data-discussion]'), comments, oldComments, updateComment, 'article');
    }

    function updateRunGroup(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-run-group';
        root.open = true;
        root.innerHTML = '<summary><h3><span data-group-icon></span><span data-group-name></span></h3><span data-group-chevron></span></summary><div class="aam-scripts-list"></div>';
        root.querySelector('[data-group-chevron]').innerHTML = environment.icon('chevron-down');
      }
      root.querySelector('[data-group-icon]').innerHTML = environment.icon(model.make ? 'code' : 'folder');
      root.querySelector('[data-group-name]').textContent = model.name;
      updateList(root.querySelector('.aam-scripts-list'), model.items, previous?.items, updateScript, 'div');
    }

    function updateScript(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-script-row';
        root.innerHTML = `<span data-script-icon></span><div class="aam-script-info">
          <div class="aam-script-title"><span data-script-path></span>
            <button type="button" class="aam-icon-button" data-script-start title="Run script" aria-label="Run script">${environment.icon('play')}</button>
            <button type="button" class="aam-icon-button" data-script-cancel title="Cancel" aria-label="Cancel" hidden>${environment.icon('x')}</button>
            <button type="button" class="aam-icon-button" data-script-stop title="Stop script" aria-label="Stop script" hidden>${environment.icon('stop')}</button>
          </div>
          <p data-script-description></p>
          <template data-slot="launch-options"></template>
          <div class="aam-script-terminal" hidden>
            <div class="aam-script-xterm" data-script-output aria-label="Script terminal"></div>
            <div class="aam-script-terminal-footer">
              <p data-script-status role="status"></p>
              <button type="button" class="aam-icon-button" data-script-remove title="Remove terminal" aria-label="Remove terminal" hidden>${environment.icon('x')}</button>
            </div>
          </div>
        </div>`;
        root.querySelector('[data-script-start]').addEventListener('click', () => environment.runScript(root.dataset.scriptPath));
        root.querySelector('[data-script-cancel]').addEventListener('click', () => environment.cancelScriptLaunch(root.dataset.scriptPath));
        root.querySelector('[data-script-stop]').addEventListener('click', () => environment.stopScript(root.dataset.scriptPath));
        root.querySelector('[data-script-remove]').addEventListener('click', () => environment.removeTerminal(root.dataset.scriptPath));

      }
      root.dataset.scriptPath = model.path;
      const hasParameters = script => Boolean(script?.launch?.hasArguments || script?.launch?.options?.length || script?.launch?.commands?.length);
      if (!previous || hasParameters(model) !== hasParameters(previous) || Boolean(model.launchForm) !== Boolean(previous.launchForm)) {
        const start = root.querySelector('[data-script-start]');
        const parameterized = hasParameters(model);
        start.innerHTML = environment.icon(model.launchForm ? 'play' : parameterized ? 'play-options' : 'play');
        start.title = model.launchForm ? 'Run script' : parameterized ? 'Run with parameters' : 'Run script';
        start.setAttribute('aria-label', start.title);
      }
      root.querySelector('[data-script-cancel]').hidden = !model.launchForm;
      root.querySelector('[data-script-start]').disabled = Boolean(model.launchForm?.error);
      root.querySelector('[data-script-path]').textContent = model.label || model.path;
      const description = root.querySelector('[data-script-description]');
      description.textContent = model.description || '';
      description.hidden = !model.description;
      if (!previous || model.kind !== previous.kind) {
        const typeIcon = root.querySelector('[data-script-icon]');
        typeIcon.hidden = model.kind === 'make';
        const language = model.kind === 'python' ? 'Python' : 'Shell';
        typeIcon.innerHTML = environment.icon(model.kind === 'python' ? 'python' : 'terminal');
        typeIcon.title = language;
        typeIcon.setAttribute('role', 'img');
        typeIcon.setAttribute('aria-label', language);
      }
      updatePart(root.querySelector('.aam-script-info'), 'launch-options', model.launchForm || null,
        previous?.launchForm || null, updateScriptOptions, 'form');
      const run = model.run;
      const running = run && ['starting', 'running'].includes(run.phase);
      root.querySelector('[data-script-start]').hidden = Boolean(running);
      root.querySelector('[data-script-stop]').hidden = !running;
      root.querySelector('[data-script-stop]').disabled = !run?.id;
      const terminal = root.querySelector('.aam-script-terminal');
      terminal.hidden = !run;
      root.querySelector('[data-script-remove]').hidden = run?.phase !== 'exited';
      if (!run && previous?.run) environment.terminals.remove(root.querySelector('[data-script-output]'));
      if (run) {
        environment.terminals.update(root.querySelector('[data-script-output]'), model, previous);
        const status = root.querySelector('[data-script-status]');
        status.textContent = run.error || (run.phase === 'starting' ? 'Starting…' : run.phase === 'exited'
          ? run.code == null ? 'Stopped' : `Exited · ${run.code}` : '');
        status.hidden = !status.textContent;
        root.querySelector('.aam-script-terminal-footer').hidden = !status.textContent && run.phase !== 'exited';
      }
    }

    function updateRow(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-pull-request-card';
        root.innerHTML = `
          <template data-slot="pull-request"></template>
          <template data-slot="conversation"></template>
          <p class="aam-pull-request-detail-loading" role="status"></p>
        `;
      }
      root.classList.toggle('is-current', model.selected);
      updatePart(root, 'pull-request', model.pullRequest, previous?.pullRequest, updatePanelTitle, 'h3');
      updatePart(root, 'conversation', model.conversation, previous?.conversation, updateConversation);
      const note = root.querySelector('.aam-pull-request-detail-loading');
      note.textContent = model.detailsError || (model.detailsLoading ? 'Loading details…' : '');
      note.hidden = !note.textContent;
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'aam-pull-request-panel';
        root.setAttribute('aria-label', 'Session pull request');
        root.innerHTML = `
          <header class="aam-pull-request-panel-heading">
            <div class="aam-panel-tabs" role="tablist" aria-label="Right panel"></div>
            <div class="aam-pull-request-panel-toolbar">
              <button type="button" class="aam-icon-button aam-pr-back" data-command="pr-back" aria-label="Back to chat" title="Back to chat">${environment.icon('arrow-left')}</button>
              <p class="aam-scripts-directory" hidden></p>
              <a class="aam-icon-button aam-pr-panel-github" aria-label="Open pull request on GitHub" title="Open pull request on GitHub">${environment.icon('github')}</a>
              <div class="aam-pr-panel-navigation">
                <div class="aam-pr-comment-navigation" data-pr-comment-navigation hidden>
                  <button type="button" class="aam-icon-button" data-pr-comments aria-label="Jump to comments" title="Jump to comments">${environment.icon('comments')}</button>
                  <button type="button" class="aam-icon-button" data-pr-previous-comment aria-label="Previous comment" title="Previous comment">${environment.icon('chevron-up')}</button>
                  <span data-pr-comment-position aria-live="polite"></span>
                  <button type="button" class="aam-icon-button" data-pr-next-comment aria-label="Next comment" title="Next comment">${environment.icon('chevron-down')}</button>
                </div>
                <button type="button" class="aam-icon-button aam-pr-panel-refresh" aria-label="Refresh pull request" title="Refresh pull request">${environment.icon('refresh')}</button>
              </div>
            </div>
            <div class="aam-pr-panel-details">
              <template data-slot="indicators"></template>
              <template data-slot="reviews"></template>
            </div>
          </header>
          <div class="aam-pr-panel-content" id="${panelId}-content" role="tabpanel">
            <button type="button" class="aam-toggle aam-pr-scroll-top" data-pr-top aria-label="Scroll to top" title="Scroll to top" hidden>${environment.icon('arrow-up')}</button>
            <div class="aam-pull-request-list"></div>
            <section class="aam-scripts-panel" hidden>
              <p class="aam-scripts-note" role="status"></p>
              <div class="aam-run-groups"></div>
            </section>
          </div>
          <p class="aam-pull-request-empty" role="status"></p>
        `;
      }
      if (previous === null) {
        root.querySelector('.aam-pr-panel-refresh').addEventListener('click', () => environment.refresh());
        root.querySelector('[data-pr-top]').addEventListener('click', () => {
          root.querySelector('.aam-pull-request-list').scrollTop = 0;
          navigationScrollTop = 0; activeComment = null;
          updateNavigation(root);
        });
        root.querySelector('[data-pr-previous-comment]').addEventListener('click', () => jumpToComment(root, -1));
        root.querySelector('[data-pr-next-comment]').addEventListener('click', () => jumpToComment(root, 1));
        root.querySelector('.aam-pull-request-list').addEventListener('scroll', () => trackCommentPosition(root), {passive: true});
      }
      const heading = root.querySelector('.aam-pull-request-panel-heading');
      const tabs = heading.querySelector('.aam-panel-tabs');
      updateList(tabs, model.tabs || [], previous?.tabs, updateTab, 'button');
      tabs.hidden = !model.tabs?.length;
      const selectedTab = model.tabs?.find(tab => tab.selected);
      const content = root.querySelector('.aam-pr-panel-content');
      if (selectedTab) content.setAttribute('aria-labelledby', `${panelId}-${selectedTab._key}`);
      else content.removeAttribute('aria-labelledby');
      const current = model.items[0], old = previous?.items[0];
      const refresh = root.querySelector('.aam-pr-panel-refresh');
      const refreshing = Boolean(current?.detailsLoading);
      refresh.classList.toggle('is-loading', refreshing);
      refresh.setAttribute('aria-busy', String(refreshing));
      refresh.disabled = !current || refreshing;
      const request = current?.pullRequest.pullRequest.pull_request;
      const github = heading.querySelector('.aam-pr-panel-github');
      github.hidden = !/^https:\/\/github\.com\//.test(request?.url || '');
      if (!github.hidden) github.href = request.url;
      else github.removeAttribute('href');
      const details = heading.querySelector('.aam-pr-panel-details');
      details.hidden = !current;
      updatePart(details, 'indicators', current?.pullRequest || null, old?.pullRequest, updateIndicators);
      const reviewItems = (current?.conversation?.comments || [])
        .filter(comment => comment.kind === 'review').map(comment => ({...comment, _key: comment.id}));
      const oldReviewItems = (old?.conversation?.comments || [])
        .filter(comment => comment.kind === 'review').map(comment => ({...comment, _key: comment.id}));
      const reviewStatus = current?.pullRequest.pullRequest.pull_request.review || null;
      const oldReviewStatus = old?.pullRequest.pullRequest.pull_request.review || null;
      updatePart(details, 'reviews', current && (reviewStatus || reviewItems.length) ? {
        id: current._key, status: reviewStatus, items: reviewItems, requestedReviewers: current.conversation?.requestedReviewers || [],
      } : null, old && (oldReviewStatus || oldReviewItems.length) ? {
        id: old._key, status: oldReviewStatus, items: oldReviewItems, requestedReviewers: old.conversation?.requestedReviewers || [],
      } : null, updateReviews);
      const empty = root.querySelector('.aam-pull-request-empty');
      empty.hidden = model.items.length > 0;
      empty.textContent = model.loading ? 'Loading pull request…' : 'No pull request for this session';
      updateList(root.querySelector('.aam-pull-request-list'), model.items, previous?.items, updateRow, 'article');
      if (selectedRequest !== (current?._key || null)) {
        selectedRequest = current?._key || null;
        activeComment = null; navigationScrollTop = null;
        root.querySelector('.aam-pull-request-list').scrollTop = 0;
      }
      commentElements = [...root.querySelectorAll('[data-discussion] > .aam-pull-request-comment')];
      root.querySelector('[data-pr-comment-navigation] [data-pr-comments]').dataset.prUrl = current?.pullRequest.pullRequest.pull_request.url || '';
      updateNavigation(root);
      const scriptsSelected = selectedTab?._key === 'scripts';
      root.setAttribute('aria-label', scriptsSelected ? 'Session launchers' : 'Session pull request');
      root.querySelector('.aam-pull-request-list').hidden = scriptsSelected;
      root.querySelector('.aam-scripts-panel').hidden = !scriptsSelected;
      github.hidden = scriptsSelected || !request;
      details.hidden = scriptsSelected || !current;
      root.querySelector('[data-pr-comment-navigation]').hidden = scriptsSelected || !commentElements.length;
      if (scriptsSelected) {
        empty.hidden = true;
        root.querySelector('[data-pr-top]').hidden = true;
      }
      const scripts = model.scripts || {files: []};
      const oldScripts = previous?.scripts;
      const directory = root.querySelector('.aam-scripts-directory');
      directory.textContent = scripts.displayDirectory || scripts.directory || '';
      directory.title = scripts.directory || '';
      directory.hidden = !scriptsSelected || !directory.textContent;
      const note = root.querySelector('.aam-scripts-note');
      note.textContent = scripts.error || (!scripts.loading && !scripts.files.length ? 'No launchers found' : '');
      note.hidden = !note.textContent;
      const groups = files => {
        const grouped = new Map();
        for (const file of files || []) {
          const name = file.group || 'scripts/';
          if (!grouped.has(name)) grouped.set(name, {_key: name, name, make: file.kind === 'make', items: []});
          grouped.get(name).items.push({...file, _key: file.path});
        }
        return [...grouped.values()].sort((a, b) => Number(a.make) - Number(b.make));
      };
      updateList(root.querySelector('.aam-run-groups'), groups(scripts.files),
        oldScripts ? groups(oldScripts.files) : undefined, updateRunGroup, 'details');
      environment.terminals.prune();
      if (scriptsSelected) {
        refresh.classList.toggle('is-loading', Boolean(scripts.loading));
        refresh.setAttribute('aria-busy', String(Boolean(scripts.loading)));
        refresh.disabled = Boolean(scripts.loading);
      }
      refresh.title = scriptsSelected ? 'Refresh launchers' : 'Refresh pull request';
      refresh.setAttribute('aria-label', refresh.title);
    };
  };
})();
