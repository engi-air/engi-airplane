/* xterm.js is the terminal screen; the monitor remains the PTY/process owner. */
(() => {
  'use strict';
  window.EngiViews.createScriptTerminals = function createScriptTerminals(environment) {
    const terminals = new Map();
    const theme = () => ({background: '#202026', foreground: '#e5e5e5', cursor: '#e5e5e5',
      selectionBackground: '#8c7ac866'});
    function create(host, model) {
      const terminal = new window.Terminal({cols: 80, rows: 12, fontSize: 12,
        fontFamily: 'ui-monospace, SFMono-Regular, Menlo, monospace',
        cursorBlink: true, scrollback: 1000, theme: theme(), allowProposedApi: false,
        disableStdin: true, rightClickSelectsWord: true});
      const fit = new window.FitAddon.FitAddon();
      terminal.loadAddon(fit);
      terminal.open(host);
      const record = {terminal, fit, id: null, cursor: null, model, frame: null, timer: null, pending: false, disposed: false};
      const fitVisible = () => {
        if (record.disposed || !host.isConnected || host.clientWidth < 20 || host.clientHeight < 20) return;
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
      record.disposed = true;
      record.observer.disconnect();
      if (record.frame !== null) cancelAnimationFrame(record.frame);
      clearTimeout(record.timer);
      record.data.dispose(); record.binary.dispose(); record.terminal.dispose();
      terminals.delete(host);
    }
    return {update,
      remove(host) {
        const record = terminals.get(host);
        if (record) disposeHost(host, record);
        host.replaceChildren();
      },
      prune() { for (const [host, record] of terminals) if (!host.isConnected) disposeHost(host, record); },
      dispose() { for (const [host, record] of terminals) disposeHost(host, record); },
      // Public xterm API only, also used by the hidden WebKit fixtures.
      get(host) { return terminals.get(host)?.terminal || null; },
    };
  };
})();
