/* xterm.js is the terminal screen; the monitor remains the PTY/process owner. */
(() => {
  'use strict';
  window.EngiViews.createScriptTerminals = function createScriptTerminals(environment) {
    const terminals = new Map();
    let expanded = null, dialog = null, screen = null;
    function updateExpanded(record) {
      if (expanded?.record !== record) return;
      const run = record.model.run;
      dialog.querySelector('[data-terminal-title]').textContent = record.model.label || record.model.path;
      dialog.querySelector('.engi-terminal-dialog-icon').innerHTML = environment.icon(
        record.model.kind === 'make' ? 'code' : record.model.kind === 'python' ? 'python' : 'terminal');
      const kill = dialog.querySelector('[data-terminal-kill]');
      kill.hidden = run.phase === 'exited';
      kill.disabled = !run.id;
      const status = dialog.querySelector('[data-terminal-status]');
      status.textContent = run.error || (run.phase === 'starting' ? 'Starting…' : run.phase === 'exited'
        ? run.code == null ? 'Stopped' : `Exited · ${run.code}` : '');
      status.hidden = !status.textContent;
    }
    function closeExpanded(focus = true) {
      if (!expanded) return;
      const {host, record} = expanded;
      expanded = null;
      record.terminal.options.fontSize = 10;
      record.observer.unobserve(screen);
      if (host.isConnected) host.append(record.terminal.element);
      if (dialog.open) dialog.close();
      record.fitVisible();
      const expandButton = host.closest('.engi-script-run')?.querySelector('[data-script-expand]');
      if (focus) expandButton?.focus({preventScroll: true});
      else if (document.activeElement === expandButton) expandButton.blur();
    }
    function expand(host) {
      const record = terminals.get(host);
      if (!record || record.disposed) return;
      closeExpanded(false);
      if (!dialog) {
        dialog = document.createElement('dialog');
        dialog.className = 'engi-diff-dialog engi-terminal-dialog';
        dialog.tabIndex = -1;
        dialog.setAttribute('aria-label', 'Script terminal');
        dialog.innerHTML = `<header class="engi-terminal-dialog-heading">
          <span class="engi-terminal-dialog-icon">${environment.icon('terminal')}</span>
          <span data-terminal-title></span>
          <button type="button" class="engi-icon-button" data-terminal-close title="Collapse terminal" aria-label="Collapse terminal">${environment.icon('collapse-terminal')}</button>
          <button type="button" class="engi-icon-button" data-terminal-kill title="Kill process" aria-label="Kill process">${environment.icon('power')}</button>
        </header><div class="engi-terminal-dialog-screen"></div><p data-terminal-status role="status" hidden></p>`;
        screen = dialog.querySelector('.engi-terminal-dialog-screen');
        dialog.addEventListener('keydown', event => event.stopPropagation());
        dialog.addEventListener('input', event => event.stopPropagation());
        dialog.querySelector('[data-terminal-close]').addEventListener('click', event => closeExpanded(event.detail === 0));
        dialog.querySelector('[data-terminal-kill]').addEventListener('click', () => {
          const model = expanded?.record.model;
          if (model?.run.id) environment.stop(model.session, model.run.id);
        });
        dialog.addEventListener('cancel', event => {event.preventDefault();closeExpanded();});
        (environment.parent || host.closest('#engi-ui-preview')).append(dialog);
      }
      expanded = {host, record};
      screen.append(record.terminal.element);
      record.terminal.options.fontSize = 13;
      updateExpanded(record);
      dialog.showModal();
      record.observer.observe(screen);
      record.fitVisible();
      record.terminal.focus();
    }

    const theme = () => ({background: '#151419', foreground: '#e5e5e5', cursor: '#e5e5e5',
      selectionBackground: '#8c7ac866'});
    function create(host, model) {
      const terminal = new window.Terminal({cols: 80, rows: 12, fontSize: 10,
        fontFamily: 'ui-monospace, SFMono-Regular, Menlo, monospace',
        cursorBlink: true, scrollback: 1000, theme: theme(), allowProposedApi: false,
        disableStdin: true, rightClickSelectsWord: true});
      const fit = new window.FitAddon.FitAddon();
      terminal.loadAddon(fit);
      terminal.open(host);
      const record = {terminal, fit, id: null, cursor: null, model, frame: null, timer: null, pending: false, disposed: false};
      const fitVisible = () => {
        const target = expanded?.record === record ? screen : host;
        if (record.disposed || !host.isConnected || target.clientWidth < 20 || target.clientHeight < 20) return;
        fit.fit();
        if (record.model.run?.phase === 'running') {
          environment.resize(record.model.session, (record.model.run.id || record.model.run.key), terminal.cols, terminal.rows);
        }
      };
      const observer = new ResizeObserver(() => {
        if (record.pending) return;
        record.pending = true;
        const resize = () => {
          if (!record.pending) return;
          record.pending = false;
          cancelAnimationFrame(record.frame); clearTimeout(record.timer);
          record.frame = record.timer = null;
          fitVisible();
        };
        record.frame = requestAnimationFrame(resize);
        // WebKit can pause animation frames while a native window is occluded.
        record.timer = setTimeout(resize, 50);
      });
      observer.observe(host);
      record.observer = observer;
      record.fitVisible = fitVisible;
      record.data = terminal.onData(data => {
        if (record.model.run?.phase === 'running') environment.input(record.model.session, (record.model.run.id || record.model.run.key), data, false);
      });
      record.binary = terminal.onBinary(data => {
        if (record.model.run?.phase === 'running') environment.input(record.model.session, (record.model.run.id || record.model.run.key),
          Array.from(data, character => character.charCodeAt(0)), true);
      });
      host.addEventListener('keydown', event => event.stopPropagation());
      host.addEventListener('input', event => event.stopPropagation());
      terminals.set(host, record);
      return record;
    }
    function update(host, model, previous = null) {
      const record = terminals.get(host) || create(host, model);
      record.model = model;
      const run = model.run;
      record.terminal.options.disableStdin = run.phase !== 'running';
      updateExpanded(record);
      record.fitVisible();
      const changedRun = record.id !== run.id;
      if (changedRun || record.cursor !== run.cursor) {
        const continuation = !changedRun && !run.reset && record.cursor === run.outputStart;
        record.terminal.write(continuation ? run.output : '\x1bc' + (run.raw || ''));
        record.id = run.id;
        record.cursor = run.cursor;
      }
      if (run.phase === 'running' && previous?.run?.phase === 'starting') record.terminal.focus();
    }
    function disposeHost(host, record) {
      if (expanded?.record === record) closeExpanded(false);
      record.disposed = true;
      record.observer.disconnect();
      if (record.frame !== null) cancelAnimationFrame(record.frame);
      clearTimeout(record.timer);
      record.data.dispose(); record.binary.dispose(); record.terminal.dispose();
      terminals.delete(host);
    }
    return {update, expand,
      remove(host) {
        const record = terminals.get(host);
        if (record) disposeHost(host, record);
        host.replaceChildren();
      },
      prune() { for (const [host, record] of terminals) if (!host.isConnected) disposeHost(host, record); },
      dispose() {
        closeExpanded(false);
        for (const [host, record] of terminals) disposeHost(host, record);
        dialog?.remove();
      },
      // Public xterm API only, also used by the hidden WebKit fixtures.
      get(host) { return terminals.get(host)?.terminal || null; },
    };
  };
})();
