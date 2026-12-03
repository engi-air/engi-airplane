/* Local-change navigation and persistent context around the reusable Pierre patch viewer. */
(() => {
  'use strict';
  let library;
  function loadViewer() {
    if (window.EngiDiffs) return Promise.resolve(window.EngiDiffs);
    if (!library) library = new Promise((resolve, reject) => {
      const script = document.createElement('script');
      script.src = new URL('vendor/pierre-diffs.js', document.baseURI).href;
      script.onload = () => resolve(window.EngiDiffs);
      script.onerror = () => { library = null; script.remove(); reject(Error('Could not load the diff viewer.')); };
      document.head.append(script);
    });
    return library;
  }

  window.EngiViews.createDiffDialog = function createDiffDialog(parent, {icon, emit}) {
    const storageKey = 'engi.diffContexts.v1';
    const contexts = new Map();
    try {
      for (const [key, value] of JSON.parse(localStorage.getItem(storageKey)) || []) {
        if (typeof key === 'string' && value && typeof value === 'object') contexts.set(key, value);
      }
    } catch {}
    const dialog = document.createElement('dialog');
    dialog.className = 'engi-diff-dialog';
    dialog.setAttribute('aria-label', 'Local changes');
    dialog.innerHTML = `
      <header class="engi-diff-heading"><div><strong>Local changes</strong><span data-diff-directory></span></div>
        <select data-diff-source aria-label="Diff source"><option value="all">All changes</option><option value="staged">Staged</option><option value="unstaged">Unstaged</option></select>
        <button type="button" class="engi-icon-button" data-diff-refresh title="Refresh local changes" aria-label="Refresh local changes">${icon('refresh')}</button>
        <button type="button" class="engi-icon-button" data-diff-close title="Close local changes" aria-label="Close local changes">${icon('x')}</button>
      </header>
      <div class="engi-diff-toolbar" aria-label="Diff view">
        <label>Layout <select data-diff-option="diffStyle"><option value="unified">Unified</option><option value="split">Side by side</option></select></label>
        <label class="engi-diff-checkbox"><input type="checkbox" data-diff-option="overflow" data-on="wrap" data-off="scroll">Wrap lines</label>
        <label class="engi-diff-checkbox"><input type="checkbox" data-diff-option="disableLineNumbers" data-invert checked>Line numbers</label>
        <button type="button" class="engi-diff-options-toggle" aria-expanded="false" data-diff-options-toggle>${icon('settings')}View options</button>
      </div>
      <div class="engi-diff-options" hidden>
        <label>Theme <select data-diff-option="theme" disabled><option value="auto">Automatic</option></select></label>
        <label>Appearance <select data-diff-option="themeType"><option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option></select></label>
        <label>Language <select data-diff-option="language" disabled><option value="auto">Automatic</option><option value="text">Plain text</option></select></label>
        <label>Inline changes <select data-diff-option="lineDiffType"><option value="word-alt">Words (alternate)</option><option value="word">Words</option><option value="word-line">Words and lines</option><option value="char">Characters</option><option value="none">None</option></select></label>
        <label>Indicators <select data-diff-option="diffIndicators"><option value="bars">Bars</option><option value="classic">Plus / minus</option><option value="none">None</option></select></label>
        <label>Hunk separators <select data-diff-option="hunkSeparators"><option value="line-info">Line info</option><option value="line-info-basic">Basic line info</option><option value="metadata">Metadata</option><option value="simple">Simple</option></select></label>
        <label class="engi-diff-checkbox"><input type="checkbox" data-diff-option="disableBackground" data-invert checked>Change backgrounds</label>
        <label class="engi-diff-checkbox"><input type="checkbox" data-diff-option="enableLineSelection" checked>Line selection</label>
      </div>
      <p class="engi-diff-error" role="alert" hidden></p>
      <div class="engi-diff-layout">
        <nav class="engi-diff-tree" aria-label="Changed files"></nav>
        <div class="engi-diff-separator" role="separator" tabindex="0" aria-label="Resize file tree" aria-orientation="vertical"></div>
        <section class="engi-diff-file"><header data-diff-path></header><div class="engi-diff-scroll"><p class="engi-diff-notice"></p><div class="engi-diff-code"></div></div></section>
      </div>`;
    parent.append(dialog);
    const tree = dialog.querySelector('.engi-diff-tree');
    const scroll = dialog.querySelector('.engi-diff-scroll');
    const code = dialog.querySelector('.engi-diff-code');
    const notice = dialog.querySelector('.engi-diff-notice');
    const error = dialog.querySelector('.engi-diff-error');
    const refresh = dialog.querySelector('[data-diff-refresh]');
    const layout = dialog.querySelector('.engi-diff-layout');
    const separator = dialog.querySelector('.engi-diff-separator');
    let session, context, viewer, request = 0, saveTimer;
    let renderedPath = null;
    const optionsKey = 'engi.diffViewerOptions.v1';
    const optionControls = [...dialog.querySelectorAll('[data-diff-option]')];
    const optionsPanel = dialog.querySelector('.engi-diff-options');
    const optionsToggle = dialog.querySelector('[data-diff-options-toggle]');
    let settings = {}, optionsExpanded = false;
    try {
      const saved = JSON.parse(localStorage.getItem(optionsKey));
      if (saved?.options && typeof saved.options === 'object') {
        const allowed = new Set(optionControls.map(control => control.dataset.diffOption));
        settings = Object.fromEntries(Object.entries(saved.options).filter(([key]) => allowed.has(key)));
      }
      optionsExpanded = saved?.expanded === true;
    } catch {}
    function controlValue(control) {
      if (control.type !== 'checkbox') return control.value;
      if (control.dataset.on) return control.checked ? control.dataset.on : control.dataset.off;
      return control.hasAttribute('data-invert') ? !control.checked : control.checked;
    }
    function restoreControls() {
      for (const control of optionControls) {
        const value = settings[control.dataset.diffOption];
        if (value === undefined || (control.disabled && ['theme', 'language'].includes(control.dataset.diffOption))) continue;
        if (control.type === 'checkbox') {
          if (control.dataset.on) control.checked = value === control.dataset.on;
          else if (typeof value === 'boolean') control.checked = control.hasAttribute('data-invert') ? !value : value;
        } else if ([...control.options].some(option => option.value === value)) control.value = value;
      }
      const appearance = dialog.querySelector('[data-diff-option="themeType"]');
      appearance.disabled = Boolean(settings.theme && settings.theme !== 'auto');
      appearance.title = appearance.disabled ? 'This theme has its own appearance. Choose Automatic to follow light/dark mode.' : '';
      optionsPanel.hidden = !optionsExpanded;
      optionsToggle.setAttribute('aria-expanded', String(optionsExpanded));
    }
    function saveOptions() {
      try { localStorage.setItem(optionsKey, JSON.stringify({options: settings, expanded: optionsExpanded})); } catch {}
    }
    function fillCatalogs(library) {
      for (const [name, entries] of [['theme', library.themes], ['language', library.languages]]) {
        const select = dialog.querySelector(`[data-diff-option="${name}"]`);
        if (select.dataset.loaded) continue;
        for (const entry of [...entries].sort((a, b) => a.name.localeCompare(b.name))) {
          const option = document.createElement('option');
          option.value = entry.id; option.textContent = entry.name;
          select.append(option);
        }
        select.disabled = false; select.dataset.loaded = 'true';
      }
      restoreControls();
      for (const control of optionControls) settings[control.dataset.diffOption] = controlValue(control);
    }
    restoreControls();
    for (const control of optionControls) if (!control.disabled) settings[control.dataset.diffOption] = controlValue(control);
    optionsToggle.addEventListener('click', () => {
      optionsExpanded = !optionsExpanded; restoreControls(); saveOptions();
    });
    for (const control of optionControls) control.addEventListener('change', () => {
      settings[control.dataset.diffOption] = controlValue(control);
      restoreControls();
      saveOptions();
      if (!viewer) return;
      const activeViewer = viewer;
      const top = scroll.scrollTop, left = viewer.getScrollLeft();
      try {
        viewer.setOptions(settings);
        requestAnimationFrame(() => { if (viewer === activeViewer) { scroll.scrollTop = top; viewer.setScrollLeft(left); } });
        error.hidden = true;
      } catch (failure) {
        error.textContent = failure.message || String(failure); error.hidden = false;
      }
    });

    function persist() {
      try { localStorage.setItem(storageKey, JSON.stringify([...contexts].slice(-64))); } catch {}
    }
    function saveScroll() {
      if (!context) return;
      context.treeScroll = tree.scrollTop;
      if (renderedPath) {
        context.scrolls[renderedPath] = [scroll.scrollTop, viewer?.getScrollLeft() || scroll.scrollLeft];
        context.scrolls = Object.fromEntries(Object.entries(context.scrolls).slice(-64));
      }
      persist();
    }
    function resize(ratio) {
      context.ratio = Math.max(0.15, Math.min(0.6, ratio));
      layout.style.gridTemplateColumns = `minmax(110px,${context.ratio}fr) 6px minmax(0,${1 - context.ratio}fr)`;
      separator.setAttribute('aria-valuenow', Math.round(context.ratio * 100));
    }
    function renderTree(files) {
      const root = {children: new Map()};
      for (const file of files) {
        let node = root;
        const parts = file.path.split('/');
        parts.forEach((name, index) => {
          if (!node.children.has(name)) node.children.set(name, {name, children: new Map()});
          node = node.children.get(name);
          if (index === parts.length - 1) node.file = file;
        });
      }
      function branch(node, prefix = '') {
        const list = document.createElement('ul');
        const entries = [...node.children.values()].sort((a, b) => Boolean(a.file) - Boolean(b.file) || a.name.localeCompare(b.name));
        for (const child of entries) {
          const path = prefix + child.name;
          const row = document.createElement('li');
          const button = document.createElement('button');
          button.type = 'button';
          const label = document.createElement('span');
          label.textContent = child.name;
          if (child.file) {
            button.dataset.diffFile = child.file.path;
            button.title = child.file.path;
            button.setAttribute('aria-current', String(child.file.path === context.selected));
            button.innerHTML = icon('diff');
            button.append(label);
            const status = document.createElement('small');
            status.textContent = child.file.status;
            status.dataset.status = child.file.status;
            button.append(status);
          } else {
            button.dataset.diffFolder = path;
            button.innerHTML = icon('folder');
            button.append(label);
            button.setAttribute('aria-expanded', String(!context.collapsed.includes(path)));
          }
          row.append(button);
          if (!child.file) {
            const nested = branch(child, path + '/');
            nested.hidden = context.collapsed.includes(path);
            row.append(nested);
          }
          list.append(row);
        }
        return list;
      }
      tree.replaceChildren(branch(root));
      tree.scrollTop = context.treeScroll || 0;
      if (!files.length) tree.textContent = 'No local changes';
    }
    async function read(file = context.selected, remember = true) {
      if (remember) saveScroll();
      const serial = ++request;
      refresh.classList.add('is-loading');
      refresh.disabled = true;
      error.hidden = true;
      try {
        const listing = await emit({type: 'local_diff', session: session.id, file: file || null, source: context.source});
        if (serial !== request || !dialog.open) return;
        if (!Array.isArray(listing?.files)) throw Error('Could not read local changes.');
        dialog.querySelector('[data-diff-directory]').textContent = listing.directory || '';
        renderTree(listing.files);
        if (!listing.files.some(item => item.path === file)) {
          context.selected = listing.files[0]?.path || null;
          if (context.selected) { await read(context.selected); return; }
        } else context.selected = file;
        viewer?.destroy(); viewer = null;
        code.replaceChildren(); renderedPath = null;
        dialog.querySelector('[data-diff-path]').textContent = context.selected || 'Local changes';
        notice.textContent = listing.selected?.notice || (listing.files.length ? '' : 'No uncommitted changes.');
        notice.hidden = !notice.textContent;
        if (listing.selected?.patch) {
          const library = await loadViewer();
          if (serial !== request || !dialog.open) return;
          fillCatalogs(library);
          viewer = library.createViewer(code, scroll, settings);
          viewer.render(listing.selected.patch);
          renderedPath = context.source + ':' + context.selected;
          const position = context.scrolls[renderedPath] || [0, 0];
          requestAnimationFrame(() => {
            if (serial === request) { scroll.scrollTop = position[0]; scroll.scrollLeft = position[1]; viewer?.setScrollLeft(position[1]); }
          });
        }
        renderTree(listing.files);
        persist();
      } catch (failure) {
        if (serial === request && dialog.open) {
          error.textContent = failure.message || String(failure); error.hidden = false;
        }
      } finally {
        if (serial === request) { refresh.classList.remove('is-loading'); refresh.disabled = false; }
      }
    }
    function close() {
      saveScroll(); ++request;
      viewer?.destroy(); viewer = null;
      renderedPath = null;
      dialog.close();
    }
    tree.addEventListener('click', event => {
      const file = event.target.closest('[data-diff-file]');
      if (file) { read(file.dataset.diffFile); return; }
      const folder = event.target.closest('[data-diff-folder]');
      if (!folder) return;
      const path = folder.dataset.diffFolder;
      const collapsed = !context.collapsed.includes(path);
      context.collapsed = collapsed ? [...context.collapsed, path] : context.collapsed.filter(item => item !== path);
      folder.setAttribute('aria-expanded', String(!collapsed));
      folder.nextElementSibling.hidden = collapsed;
      persist();
    });
    for (const element of [tree, scroll]) element.addEventListener('scroll', () => {
      clearTimeout(saveTimer); saveTimer = setTimeout(saveScroll, 100);
    }, {passive: true});
    separator.addEventListener('pointerdown', event => {
      if (event.button !== 0) return;
      event.preventDefault(); separator.setPointerCapture(event.pointerId);
    });
    separator.addEventListener('pointermove', event => {
      if (!separator.hasPointerCapture(event.pointerId)) return;
      const box = layout.getBoundingClientRect(); resize((event.clientX - box.left) / box.width);
    });
    separator.addEventListener('pointerup', event => {
      if (separator.hasPointerCapture(event.pointerId)) separator.releasePointerCapture(event.pointerId);
      persist();
    });
    separator.addEventListener('keydown', event => {
      if (!['ArrowLeft', 'ArrowRight'].includes(event.key)) return;
      event.preventDefault(); resize(context.ratio + (event.key === 'ArrowLeft' ? -0.02 : 0.02)); persist();
    });
    dialog.querySelector('[data-diff-close]').addEventListener('click', close);
    dialog.querySelector('[data-diff-source]').addEventListener('change', event => {
      saveScroll(); context.source = event.target.value; persist(); read(context.selected, false);
    });
    refresh.addEventListener('click', () => read());
    dialog.addEventListener('cancel', event => {event.preventDefault(); event.stopPropagation(); close();});
    dialog.addEventListener('keydown', event => event.stopPropagation());
    return {
      open(source) {
        if (dialog.open) saveScroll();
        session = source;
        const key = source.id + '|' + (source.fullDirectory || source.directory || '');
        context = contexts.get(key) || {};
        context.source = ['all', 'staged', 'unstaged'].includes(context.source) ? context.source : 'all';
        dialog.querySelector('[data-diff-source]').value = context.source;
        context.selected = typeof context.selected === 'string' ? context.selected : null;
        context.collapsed = Array.isArray(context.collapsed) ? context.collapsed : [];
        context.scrolls = context.scrolls && typeof context.scrolls === 'object' ? context.scrolls : {};
        contexts.set(key, context);
        resize(Number.isFinite(context.ratio) ? context.ratio : 0.25);
        viewer?.destroy(); viewer = null;
        code.replaceChildren(); tree.replaceChildren();
        renderedPath = null;
        notice.textContent = 'Loading local changes…'; notice.hidden = false;
        dialog.querySelector('[data-diff-path]').textContent = context.selected || 'Local changes';
        if (!dialog.open) dialog.showModal();
        read(context.selected, false);
      },
      destroy() { saveScroll(); clearTimeout(saveTimer); ++request; viewer?.destroy(); dialog.remove(); },
    };
  };
})();
