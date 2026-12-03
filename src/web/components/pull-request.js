(() => {
  'use strict';

  window.EngiViews.createPullRequest = function createPullRequest({icon, hideComments = false, hideReview = false, hideNumber = false, hideOpen = false}, header = false) {
    const {equal, updateList, updatePart} = window.EngiViews.core;

    function workingCopyDiff(state) {
      const changed = state?.local_changes ?? state?.pull_request?.local_changes;
      if (!changed) return null;
      const diff = state.local_diff ?? state.pull_request?.local_diff;
      return {available: Number.isFinite(diff?.added) && Number.isFinite(diff?.removed), added: diff?.added || 0, removed: diff?.removed || 0};
    }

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
        root.className = `engi-pr-indicator ${model.kind}`;
      }
      if (previous === null || model.label !== previous.label) {
        root.title = model.label;
        root.setAttribute('aria-label', model.label);
        if (model.url || model.commentsUrl) root.removeAttribute('role');
        else root.setAttribute('role', 'img');
      }
      if (previous === null || model.icon !== previous.icon || model.text !== previous.text) {
        root.innerHTML = model.url
          ? `<button type="button" class="engi-icon-button engi-pr-ready" data-command="ready-pr">${icon(model.icon)}</button>`
          : model.commentsUrl
            ? `<button type="button" class="engi-icon-button engi-pr-comments" data-pr-comments>${icon(model.icon)}</button>`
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
        root.className = 'engi-pr-diff';
        root.title = 'Uncommitted changes: staged, unstaged and untracked files. Binary files have no line counts.';
        root.innerHTML = `
          <span class="engi-pr-added"></span><span class="engi-pr-removed"></span><span data-bind="empty"></span>
        `;
      }
      const values = [
        ['.engi-pr-added', model.available ? `+${model.added}` : ''],
        ['.engi-pr-removed', model.available ? `−${model.removed}` : ''],
      ];
      for (const [selector, text] of values) {
        const element = root.querySelector(selector);
        if (element.textContent !== text) element.textContent = text;
        element.hidden = text === '';
      }
      const fallback = root.querySelector('[data-bind="empty"]');
      fallback.hidden = model.available;
      if (!model.available) fallback.innerHTML = icon('diff');
      root.title = model.available
        ? 'Uncommitted changes: staged, unstaged and untracked files. Binary files have no line counts.'
        : 'Uncommitted changes. Line counts are unavailable.';
    }

    function updateTitle(root, model, previous = null) {
      if (previous === null) {
        root.className = 'engi-pr-title';
        root.innerHTML = `${icon('pull')}<span data-bind="identity"></span>`;
      }
      if (previous === null || model.title !== previous.title) {
        root.title = model.title;
        root.querySelector('[data-bind="identity"]').textContent = model.title;
      }
    }

    function updateNumber(root, model, previous = null) {
      if (previous === null) root.className = 'engi-pr-number';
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
      const text = 'Checking pull request…';
      if (root.textContent !== text) root.textContent = text;
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      const state = model.pullRequest;
      const oldState = previous?.pullRequest;
      const request = state.pull_request;
      if (header) {
        root.className = 'engi-pr-indicators engi-header-pr-status';
        if (previous === null) {
          root.innerHTML = '<template data-slot="number"></template>' + (hideNumber || hideOpen ? '' :
            `<button type="button" class="engi-icon-button engi-open-pr" data-command="open-pr" aria-label="Open pull request" title="Open pull request">${icon('pull')}</button>`);
        }
        const open = root.querySelector('.engi-open-pr');
        if (open) open.hidden = !request?.number;
        updatePart(root, 'number', !hideNumber && request?.number ? request : null,
          !hideNumber && oldState?.pull_request?.number ? oldState.pull_request : null, updateNumber, 'a');
        const badges = indicators(state);
        const diffModel = workingCopyDiff(state);
        const oldDiff = workingCopyDiff(oldState);
        let diff = root.querySelector(':scope > .engi-pr-diff');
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
        root.className = 'engi-pr';
        root.innerHTML = '<div class="engi-pr-content"><template data-slot="title"></template><template data-slot="status"></template></div>';
      }
      const content = root.firstElementChild;
      const visibleRequest = request?.number ? request : null;
      updatePart(content, 'title', visibleRequest, oldState?.pull_request?.number ? oldState.pull_request : null, updateTitle, 'span');
      const showStatus = !request && Boolean(state.loading);
      const hadStatus = oldState && !oldState.pull_request && Boolean(oldState.loading);
      updatePart(content, 'status', showStatus ? state : null, hadStatus ? oldState : null, updateStatus, 'span');
      root.hidden = !visibleRequest && !showStatus;
    };
  };
})();
