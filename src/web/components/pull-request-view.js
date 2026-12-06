/* Pull request details, reviews and comment navigation. */
(() => {
  'use strict';
  window.EngiViews.createPullRequestView = function createPullRequestView(environment) {
    const {equal, updateList, updatePart} = window.EngiViews.core;
    const updateIndicators = window.EngiViews.createPullRequest({...environment, hideComments: true, hideReview: true, hideNumber: true}, true);
    let selectedRequest = null;
    let activeComment = null;
    let commentElements = [];
    let navigationScrollTop = null;

    function updateNavigation(root) {
      const scroller = root.querySelector('.engi-pull-request-list');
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
      const scroller = root.querySelector('.engi-pull-request-list');
      activeComment = comment.dataset.viewKey;
      scroller.scrollTop += comment.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
      navigationScrollTop = scroller.scrollTop;
      updateNavigation(root);
    }
    function trackCommentPosition(root) {
      const scroller = root.querySelector('.engi-pull-request-list');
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
        root.className = 'engi-pull-request-title';
        root.innerHTML = '<span class="engi-pr-panel-title"></span>';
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
        root.className = 'engi-pull-request-comment';
        root.innerHTML = `
          <header><strong data-author></strong><a data-date></a></header>
          <p data-review-state></p><p data-code-location></p>
          <div class="engi-message" data-comment-body></div>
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
      root.className = 'engi-pr-reviews';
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
        line.className = 'engi-pr-reviewer';
        const indicator = document.createElement('span');
        indicator.className = `engi-pr-indicator ${kind}`;
        indicator.title = label;
        indicator.setAttribute('role', 'img');
        indicator.setAttribute('aria-label', label);
        indicator.innerHTML = environment.icon(icon);
        line.append(indicator);
        if (entry.author) {
          const name = document.createElement('span');
          name.className = 'engi-pr-reviewer-name';
          name.textContent = `@${entry.author}`;
          line.append(name);
        }
        return line;
      }));
    }

    function updateConversation(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'engi-pull-request-conversation';
        root.innerHTML = `
          <div class="engi-message" data-description></div>
          <p class="engi-pull-request-author"></p>
          <p class="engi-pull-request-statistics"></p>
          <section><h3 data-discussion-heading></h3><div data-discussion></div><p data-no-comments>No comments yet</p></section>
        `;
      }
      root.querySelector('.engi-pull-request-author').textContent = [
        model.author ? `@${model.author}` : null, timeLabel(model.createdAt),
      ].filter(Boolean).join(' · ');
      root.querySelector('.engi-pull-request-statistics').textContent =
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

    function updateRow(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'engi-pull-request-card';
        root.innerHTML = `
          <template data-slot="pull-request"></template>
          <template data-slot="conversation"></template>
          <p class="engi-pull-request-detail-loading" role="status"></p>
        `;
      }
      root.classList.toggle('is-current', model.selected);
      updatePart(root, 'pull-request', model.pullRequest, previous?.pullRequest, updatePanelTitle, 'h3');
      updatePart(root, 'conversation', model.conversation, previous?.conversation, updateConversation);
      const note = root.querySelector('.engi-pull-request-detail-loading');
      note.textContent = model.detailsError || (model.detailsLoading ? 'Loading details…' : '');
      note.hidden = !note.textContent;
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.setAttribute('aria-label', 'Session pull request');
        root.innerHTML = `
          <header class="engi-pull-request-panel-heading">
            <div class="engi-pr-panel-details">
              <a class="engi-icon-button engi-pr-panel-github" aria-label="Open pull request on GitHub" title="Open pull request on GitHub">${environment.icon('github')}</a>
              <template data-slot="indicators"></template>
              <template data-slot="reviews"></template>
            </div>
            <div class="engi-pull-request-panel-toolbar">
              <button type="button" class="engi-icon-button engi-pr-back" data-command="pr-back" aria-label="Back to chat" title="Back to chat">${environment.icon('arrow-left')}</button>
              <div class="engi-pr-panel-navigation">
                <div class="engi-pr-comment-navigation" data-pr-comment-navigation hidden>
                  <button type="button" class="engi-icon-button" data-pr-comments aria-label="Jump to comments" title="Jump to comments">${environment.icon('comments')}</button>
                  <button type="button" class="engi-icon-button" data-pr-previous-comment aria-label="Previous comment" title="Previous comment">${environment.icon('chevron-up')}</button>
                  <span data-pr-comment-position aria-live="polite"></span>
                  <button type="button" class="engi-icon-button" data-pr-next-comment aria-label="Next comment" title="Next comment">${environment.icon('chevron-down')}</button>
                </div>
                <button type="button" class="engi-icon-button engi-pr-panel-refresh" aria-label="Refresh pull request" title="Refresh pull request">${environment.icon('refresh')}</button>
              </div>
            </div>
          </header>
          <div class="engi-pr-panel-content">
            <button type="button" class="engi-toggle engi-pr-scroll-top" data-pr-top aria-label="Scroll to top" title="Scroll to top" hidden>${environment.icon('arrow-up')}</button>
            <div class="engi-pull-request-list"></div>
          </div>
          <p class="engi-pull-request-empty" role="status"></p>
        `;
      }
      if (previous === null) {
        root.querySelector('.engi-pr-panel-refresh').addEventListener('click', () => environment.refreshPullRequest());
        root.querySelector('[data-pr-top]').addEventListener('click', () => {
          root.querySelector('.engi-pull-request-list').scrollTop = 0;
          navigationScrollTop = 0; activeComment = null;
          updateNavigation(root);
        });
        root.querySelector('[data-pr-previous-comment]').addEventListener('click', () => jumpToComment(root, -1));
        root.querySelector('[data-pr-next-comment]').addEventListener('click', () => jumpToComment(root, 1));
        root.querySelector('.engi-pull-request-list').addEventListener('scroll', () => trackCommentPosition(root), {passive: true});
      }
      const heading = root.querySelector('.engi-pull-request-panel-heading');
      const current = model.items[0], old = previous?.items[0];
      const refresh = root.querySelector('.engi-pr-panel-refresh');
      const refreshing = Boolean(current?.detailsLoading);
      refresh.classList.toggle('is-loading', refreshing);
      refresh.setAttribute('aria-busy', String(refreshing));
      refresh.disabled = !current || refreshing;
      const request = current?.pullRequest.pullRequest.pull_request;
      const github = heading.querySelector('.engi-pr-panel-github');
      github.hidden = !/^https:\/\/github\.com\//.test(request?.url || '');
      if (!github.hidden) github.href = request.url;
      else github.removeAttribute('href');
      const details = heading.querySelector('.engi-pr-panel-details');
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
      const empty = root.querySelector('.engi-pull-request-empty');
      empty.hidden = model.items.length > 0;
      empty.textContent = model.loading ? 'Loading pull request…' : 'No pull request for this session';
      updateList(root.querySelector('.engi-pull-request-list'), model.items, previous?.items, updateRow, 'article');
      if (selectedRequest !== (current?._key || null)) {
        selectedRequest = current?._key || null;
        activeComment = null; navigationScrollTop = null;
        root.querySelector('.engi-pull-request-list').scrollTop = 0;
      }
      commentElements = [...root.querySelectorAll('[data-discussion] > .engi-pull-request-comment')];
      root.querySelector('[data-pr-comment-navigation] [data-pr-comments]').dataset.prUrl = current?.pullRequest.pullRequest.pull_request.url || '';
      updateNavigation(root);
    };
  };
})();
