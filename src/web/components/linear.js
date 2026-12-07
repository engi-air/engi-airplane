/* Selected task details. The monitor owns credentials, links and the shared cache. */
(() => {
  'use strict';
  const escape = value => String(value ?? '').replace(/[&<>"']/g,
    character => ({'&':'&amp;', '<':'&lt;', '>':'&gt;', '"':'&quot;', "'":'&#39;'}[character]));
  window.EngiViews.createLinearPanel = function createLinearPanel(environment) {
    let current = null, host = null, requested = null, pending = false, error = null, lastData = null;
    function canonical(source) {
      return source?.savedSession?.id ? `codex:${source.savedSession.id}` : source?.id;
    }
    function requestKey(model) {
      return JSON.stringify([model.session, model.connection.connected, model.connection.name, model.connection.method, model.connection.revision,
        model.binding, model.hints]);
    }
    function requestSelected() {
      if (!current?.active || !current.session || !current.connection.connected || pending) return;
      const key = requestKey(current);
      if (requested === key) return;
      requested = key;
      queueMicrotask(() => {
        if (current?.active && requestKey(current) === key) request();
      });
    }
    async function request(identifier, force = false) {
      if (!current?.session || pending) return;
      const session = current.session;
      pending = true;
      error = null;
      render();
      try {
        await environment.emit({type:'linear_issue', session, force,
          ...(identifier === undefined ? {} : {identifier})});
        if (current?.session === session && identifier !== undefined) host.querySelector('input').value = '';
      } catch (failure) {
        if (current?.session === session) error = failure.message || 'Could not load Linear task';
      } finally {
        pending = false;
        render();
        requestSelected();
      }
    }
    function render() {
      if (!host || !current) return;
      const {connection, identifier, binding, entry = {}} = current;
      const loading = pending || entry.loading;
      const refresh = host.querySelector('[data-linear-refresh]');
      refresh.disabled = loading || !connection.connected;
      refresh.classList.toggle('is-loading', Boolean(loading));
      const link = host.querySelector('[data-linear-link]');
      const url = entry.data?.url;
      if (url && /^https:\/\/linear\.app\//.test(url)) link.href = url;
      else link.removeAttribute('href');
      link.textContent = entry.data?.identifier || identifier || 'Linear';
      host.querySelector('form').hidden = !connection.connected;
      host.querySelector('[data-linear-bind]').disabled = pending;
      host.querySelector('[data-linear-auto]').hidden = !binding;
      host.querySelector('[data-linear-auto]').disabled = pending;
      const notice = host.querySelector('[data-linear-notice]');
      notice.textContent = error || entry.error || (!connection.connected
        ? 'Connect Linear in Settings → Integrations.' : loading && !entry.data
          ? 'Loading task…' : !identifier ? 'No task linked. Enter a task ID or Linear URL.' : '');
      notice.hidden = !notice.textContent;
      host.querySelector('[data-linear-connect]').hidden = connection.connected;
      const content = host.querySelector('[data-linear-content]');
      if (window.EngiViews.core.equal(entry.data, lastData)) return;
      lastData = entry.data;
      if (!entry.data) { content.replaceChildren(); return; }
      const issue = entry.data;
      const color = /^#[0-9a-f]{3,8}$/i.test(issue.state?.color) ? issue.state.color : 'currentColor';
      content.innerHTML = `
        <h2>${escape(issue.title)}</h2>
        <div class="engi-linear-metadata">
          <span><i style="background:${color}"></i>${escape(issue.state?.name)}</span>
          ${issue.assignee ? `<span>${environment.icon('person')}${escape(issue.assignee.name)}</span>` : ''}
          ${issue.priority && issue.priority !== 'No priority' ? `<span>${escape(issue.priority)}</span>` : ''}
          ${issue.project ? `<span>${environment.icon('folder')}${escape(issue.project.name)}</span>` : ''}
        </div>
        <div class="engi-markdown engi-linear-description">${issue.html || ''}</div>
        ${issue.comments?.length ? `<h3>Comments</h3>${issue.comments.map(comment => `
          <article class="engi-linear-comment">
            <header><strong>${escape(comment.user?.name || 'Unknown author')}</strong>
              <time datetime="${escape(comment.createdAt)}">${escape(new Date(comment.createdAt).toLocaleString())}</time></header>
            <div class="engi-markdown">${comment.html || ''}</div>
          </article>`).join('')}` : ''}
        ${issue.moreComments ? '<p class="engi-settings-help">Showing the latest 50 comments. Open Linear for earlier comments.</p>' : ''}`;
    }
    return function update(root, model) {
      if (!host) {
        host = root;
        root.innerHTML = `
          <header class="engi-pull-request-panel-heading engi-linear-heading">
            <div class="engi-linear-toolbar"><button type="button" class="engi-icon-button engi-pr-back" data-command="pr-back" aria-label="Back to chat" title="Back to chat">${environment.icon('arrow-left')}</button><a data-linear-link></a>
              <button type="button" class="engi-icon-button" data-linear-refresh title="Refresh task" aria-label="Refresh task">${environment.icon('refresh')}</button></div>
            <form class="engi-linear-link-form">
              <input aria-label="Linear task ID or URL" placeholder="Task ID or Linear URL" maxlength="2048" autocomplete="off">
              <button type="submit" class="engi-action" data-linear-bind>Link</button>
              <button type="button" class="engi-icon-button" data-linear-auto title="Use automatic task detection" aria-label="Use automatic task detection">${environment.icon('x')}</button>
            </form>
          </header>
          <section class="engi-linear-panel">
            <p data-linear-notice role="status"></p>
            <button type="button" class="engi-action" data-linear-connect>Connect Linear</button>
            <div data-linear-content></div>
          </section>`;
        root.querySelector('form').addEventListener('submit', event => {
          event.preventDefault(); event.stopPropagation();
          const value = root.querySelector('input').value.trim();
          if (value) request(value, true);
        });
        root.querySelector('[data-linear-auto]').addEventListener('click', () => request('', true));
        root.querySelector('[data-linear-refresh]').addEventListener('click', () => request(undefined, true));
        root.querySelector('[data-linear-connect]').addEventListener('click', () => environment.openSettings?.());
      }
      const changedSession = current?.session !== model.session;
      current = {...model, binding:model.bindings?.[canonical(model.source)]};
      if (changedSession) { error = null; host.querySelector('input').value = ''; host.querySelector('.engi-linear-panel').scrollTop = 0; }
      render();
      if (!current.active) requested = null;
      requestSelected();
    };
  };
})();
