/* Launchers and their persistent embedded terminals. */
(() => {
  'use strict';
  window.EngiViews.runPanelModel = function runPanelModel(snapshot, selectedSession, cached) {
    const session = (snapshot.sessions || []).find(session => session.id === selectedSession);
    const scripts = {...(cached || {files: [], loading: true})};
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
    return scripts;
  };
  window.EngiViews.createRunPanel = function createRunPanel(environment) {
    const {equal, updateList, updatePart} = window.EngiViews.core;
    const updateScriptOptions = window.EngiViews.createScriptOptions({
      edit: environment.editScriptLaunch, confirm: environment.confirmScriptLaunch, cancel: environment.cancelScriptLaunch,
    });
    function updateRunGroup(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'engi-run-group';
        root.open = true;
        root.innerHTML = '<summary><h3><span data-group-icon></span><span data-group-name></span></h3><span data-group-chevron></span></summary><div class="engi-scripts-list"></div>';
        root.querySelector('[data-group-chevron]').innerHTML = environment.icon('chevron-down');
      }
      root.classList.toggle('engi-run-recent', Boolean(model.recent));
      root.querySelector('[data-group-icon]').hidden = Boolean(model.recent);
      root.querySelector('[data-group-icon]').innerHTML = model.recent ? '' : environment.icon(model.make ? 'code' : 'folder');
      root.querySelector('[data-group-name]').textContent = model.name;
      updateList(root.querySelector('.engi-scripts-list'), model.items, previous?.items, updateScript, 'div');
    }

    function updateScript(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'engi-script-row';
        root.innerHTML = `<span data-script-icon></span><div class="engi-script-info">
          <div class="engi-script-title"><span data-script-path></span>
            <button type="button" class="engi-icon-button" data-script-start title="Run script" aria-label="Run script">${environment.icon('play')}</button>
            <button type="button" class="engi-icon-button" data-script-cancel title="Cancel" aria-label="Cancel" hidden>${environment.icon('x')}</button>
          </div>
          <p data-script-description></p>
          <p data-script-arguments hidden></p>
          <template data-slot="launch-options"></template>
        </div>`;
        root.querySelector('[data-script-cancel]').addEventListener('click', () => environment.cancelScriptLaunch(root.dataset.scriptPath));
      }
      root.dataset.scriptPath = model.path;
      root.querySelector('[data-script-start]').onclick = () => environment.runScript(model.path, model.recentLaunch);
      const hasParameters = script => Boolean(script?.launch?.hasArguments || script?.launch?.options?.length || script?.launch?.commands?.length || script?.recentArgs?.length);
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
      const argumentsLabel = root.querySelector('[data-script-arguments]');
      argumentsLabel.textContent = (model.recentArgs || []).map(arg => /^[a-zA-Z0-9_./:=+-]+$/.test(arg) ? arg : JSON.stringify(arg)).join(' ');
      argumentsLabel.hidden = !argumentsLabel.textContent;
      if (!previous || model.kind !== previous.kind) {
        const typeIcon = root.querySelector('[data-script-icon]');
        typeIcon.hidden = model.kind === 'make';
        const language = model.kind === 'python' ? 'Python' : 'Shell';
        typeIcon.innerHTML = environment.icon(model.kind === 'python' ? 'python' : 'terminal');
        typeIcon.title = language;
        typeIcon.setAttribute('role', 'img');
        typeIcon.setAttribute('aria-label', language);
      }
      updatePart(root.querySelector('.engi-script-info'), 'launch-options', model.launchForm || null,
        previous?.launchForm || null, updateScriptOptions, 'form');
    }

    function updateTerminal(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.className = 'engi-script-run';
        root.innerHTML = `<div class="engi-script-run-heading">
          <span data-script-icon></span><span data-script-path></span>
          <button type="button" class="engi-icon-button" data-script-expand title="Expand terminal" aria-label="Expand terminal">${environment.icon('expand-terminal')}</button>
          <button type="button" class="engi-icon-button" data-script-stop title="Kill process" aria-label="Kill process">${environment.icon('power')}</button>
          <button type="button" class="engi-icon-button" data-script-remove title="Remove terminal" aria-label="Remove terminal">${environment.icon('x')}</button>
        </div>
        <div class="engi-script-terminal">
          <div class="engi-script-xterm" data-script-output aria-label="Script terminal"></div>
          <p data-script-status role="status" hidden></p>
        </div>`;
        root.querySelector('[data-script-expand]').addEventListener('click', () => environment.terminals.expand(root.querySelector('[data-script-output]')));
        root.querySelector('[data-script-stop]').addEventListener('click', () => environment.stopScript(root.dataset.runId));
        root.querySelector('[data-script-remove]').addEventListener('click', () => environment.removeTerminal(root.dataset.runId));
      }
      root.dataset.scriptPath = model.path;
      root.querySelector('[data-script-icon]').innerHTML = environment.icon(model.kind === 'make' ? 'code' : model.kind === 'python' ? 'python' : 'terminal');
      root.querySelector('[data-script-path]').textContent = model.label || model.path;
      const run = model.run;
      root.dataset.runId = run.id || run.key || model.path;
      const exited = run.phase === 'exited';
      root.querySelector('[data-script-stop]').hidden = exited;
      root.querySelector('[data-script-stop]').disabled = !run.id;
      root.querySelector('[data-script-remove]').hidden = !exited;
      environment.terminals.update(root.querySelector('[data-script-output]'), model, previous);
      const status = root.querySelector('[data-script-status]');
      status.textContent = run.error || (run.phase === 'starting' ? 'Starting…' : exited
        ? run.code == null ? 'Stopped' : `Exited · ${run.code}` : '');
      status.hidden = !status.textContent;
    }

    return function update(root, model, previous = null) {
      if (equal(model, previous)) return;
      if (previous === null) {
        root.innerHTML = `
          <header class="engi-pull-request-panel-heading">
            <div class="engi-pull-request-panel-toolbar">
              <button type="button" class="engi-icon-button engi-pr-back" data-command="pr-back" aria-label="Back to chat" title="Back to chat">${environment.icon('arrow-left')}</button>
              <p class="engi-scripts-directory"></p>
              <button type="button" class="engi-icon-button engi-pr-panel-refresh" aria-label="Refresh launchers" title="Refresh launchers">${environment.icon('refresh')}</button>
            </div>
          </header>
          <section class="engi-scripts-panel">
            <div class="engi-script-runs"></div>
            <template data-slot="recent"></template>
            <p class="engi-scripts-note" role="status"></p>
            <div class="engi-run-groups"></div>
          </section>`;
        root.querySelector('.engi-pr-panel-refresh').addEventListener('click', () => environment.refreshRun());
      }
      const scripts = model;
      const oldScripts = previous;
      const recentGroup = scripts => {
        const files = new Map((scripts?.files || []).map(file => [file.path, file]));
        const items = (scripts?.recent || []).filter(launch => files.has(launch.path))
          .map(launch => ({...files.get(launch.path), _key: launch.path, recentArgs: launch.args, recentLaunch: launch, launchForm: files.get(launch.path).launchOrigin === 'recent' ? files.get(launch.path).launchForm : null}));
        return items.length ? {name: 'Recent', recent: true, items} : null;
      };
      updatePart(root.querySelector('.engi-scripts-panel'), 'recent', recentGroup(scripts),
        recentGroup(oldScripts), updateRunGroup, 'details');
      const terminals = scripts => scripts?.terminals || (scripts?.files || []).filter(file => file.run);
      updateList(root.querySelector('.engi-script-runs'), terminals(scripts).map(file => ({...file, _key: file.run.key || file.run.id || file.path})),
        terminals(oldScripts).map(file => ({...file, _key: file.run.key || file.run.id || file.path})), updateTerminal, 'div');
      const directory = root.querySelector('.engi-scripts-directory');
      directory.textContent = scripts.displayDirectory || scripts.directory || '';
      directory.title = scripts.directory || '';
      directory.hidden = !directory.textContent;
      const note = root.querySelector('.engi-scripts-note');
      note.textContent = scripts.error || (!scripts.loading && !scripts.files.length ? 'No launchers found' : '');
      note.hidden = !note.textContent;
      const groups = files => {
        const grouped = new Map();
        for (const file of files || []) {
          const name = file.group || 'scripts/';
          if (!grouped.has(name)) grouped.set(name, {_key: name, name, make: file.kind === 'make', items: []});
          grouped.get(name).items.push({...file, _key: file.path, launchForm: file.launchOrigin === 'recent' ? null : file.launchForm});
        }
        return [...grouped.values()].sort((a, b) => Number(a.make) - Number(b.make));
      };
      updateList(root.querySelector('.engi-run-groups'), groups(scripts.files),
        oldScripts ? groups(oldScripts.files) : undefined, updateRunGroup, 'details');
      environment.terminals.prune();
      const refresh = root.querySelector('.engi-pr-panel-refresh');
      refresh.classList.toggle('is-loading', Boolean(model.loading));
      refresh.setAttribute('aria-busy', String(Boolean(model.loading)));
      refresh.disabled = Boolean(model.loading);
    };
  };
})();
