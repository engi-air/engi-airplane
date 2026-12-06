/* Local-change navigation and persistent context around the reusable Pierre patch viewer. */
(() => {
  'use strict';
  // Lazy assets must follow the same generation as the page that loads them.
  const loaderURL = new URL(document.currentScript.src);
  const assetVersion = document.querySelector('meta[name="engi-assets-version"]')?.content
    || loaderURL.searchParams.get('native') || loaderURL.searchParams.get('v');
  let library;
  function loadViewer() {
    if (window.EngiDiffs) return Promise.resolve(window.EngiDiffs);
    if (!library) library = new Promise((resolve, reject) => {
      const script = document.createElement('script');
      const url = new URL('vendor/pierre-diffs.js', document.baseURI);
      if (assetVersion) url.searchParams.set('v', assetVersion);
      script.src = url.href;
      script.onload = () => resolve(window.EngiDiffs);
      script.onerror = () => { library = null; script.remove(); reject(Error('Could not load the diff viewer.')); };
      document.head.append(script);
    });
    return library;
  }

  function createSelectPicker(dialog, select, {icon, name, preview, beforeOpen}) {
    // Native select menus do not send option-hover events in macOS WebKit.
    // Keep the select as the catalog/settings model, and render its menu here.
    select.hidden = true;
    const trigger = document.createElement('button');
    const key = select.dataset.diffOption || 'source';
    trigger.type = 'button'; trigger.className = 'engi-diff-select-trigger';
    trigger.dataset.diffSelectTrigger = key;
    trigger.setAttribute('aria-haspopup', 'listbox'); trigger.setAttribute('aria-expanded', 'false');
    trigger.innerHTML = '<span></span>' + icon('chevron-down');
    select.after(trigger);
    const menu = document.createElement('div');
    menu.className = 'engi-diff-select-menu'; menu.dataset.diffSelectMenu = key;
    menu.setAttribute('role', 'listbox'); menu.setAttribute('aria-label', name);
    menu.hidden = true; dialog.append(menu);
    let previewValue = null;
    function showPreview(value) {
      if (value === previewValue) return;
      previewValue = value; preview?.(value);
      for (const row of menu.children) row.toggleAttribute('data-preview', row.dataset.value === value);
    }
    function refresh() {
      const caption = select.selectedOptions[0]?.textContent || 'Automatic';
      trigger.querySelector('span').textContent = caption;
      trigger.setAttribute('aria-label', name + ': ' + caption);
      trigger.disabled = select.disabled;
    }
    function close(restore = true, focus = false) {
      if (menu.hidden) return false;
      menu.hidden = true; trigger.setAttribute('aria-expanded', 'false');
      if (restore && previewValue !== null) preview?.(null);
      previewValue = null;
      if (focus) trigger.focus({preventScroll: true});
      return true;
    }
    function open() {
      if (trigger.disabled) return;
      beforeOpen();
      menu.replaceChildren();
      for (const option of select.options) {
        const row = document.createElement('button');
        row.type = 'button'; row.tabIndex = -1; row.dataset.value = option.value;
        row.setAttribute('role', 'option'); row.setAttribute('aria-selected', String(option.selected));
        const check = document.createElement('span'); check.className = 'engi-diff-select-check'; check.textContent = '✓';
        const name = document.createElement('span'); name.textContent = option.textContent;
        row.append(check, name); menu.append(row);
      }
      const box = trigger.getBoundingClientRect(), bounds = dialog.getBoundingClientRect();
      const below = bounds.bottom - box.bottom - 12, above = box.top - bounds.top - 12;
      const downward = below >= Math.min(160, above);
      menu.style.width = 'max-content'; menu.style.maxWidth = Math.max(0, bounds.width - 16) + 'px';
      menu.style.maxHeight = Math.min(320, Math.max(0, downward ? below : above)) + 'px';
      menu.style.visibility = 'hidden'; menu.hidden = false;
      const {width, height} = menu.getBoundingClientRect();
      menu.style.left = Math.max(bounds.left + 8, Math.min(box.left, bounds.right - width - 8)) + 'px';
      menu.style.top = (downward ? box.bottom + 4 : box.top - height - 4) + 'px';
      menu.style.visibility = ''; trigger.setAttribute('aria-expanded', 'true');
      const selected = menu.querySelector('[aria-selected="true"]');
      selected?.focus({preventScroll: true}); selected?.scrollIntoView({block: 'nearest'});
    }
    select.addEventListener('change', refresh);
    trigger.addEventListener('click', () => { if (!close()) open(); });
    trigger.addEventListener('keydown', event => {
      if (!['ArrowDown', 'ArrowUp'].includes(event.key)) return;
      event.preventDefault(); open();
    });
    menu.addEventListener('pointerover', event => {
      const row = event.target.closest('[data-value]');
      if (row && event.pointerType !== 'touch') showPreview(row.dataset.value);
    });
    menu.addEventListener('pointerleave', () => showPreview(null));
    menu.addEventListener('click', event => {
      const row = event.target.closest('[data-value]'); if (!row) return;
      close(false, true);
      select.value = row.dataset.value;
      select.dispatchEvent(new Event('change', {bubbles: true}));
    });
    menu.addEventListener('keydown', event => {
      if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
      event.preventDefault();
      const rows = [...menu.children], index = rows.indexOf(document.activeElement);
      const next = event.key === 'Home' ? 0 : event.key === 'End' ? rows.length - 1
        : Math.max(0, Math.min(rows.length - 1, index + (event.key === 'ArrowDown' ? 1 : -1)));
      rows[next]?.focus({preventScroll: true}); rows[next]?.scrollIntoView({block: 'nearest'});
      if (rows[next]) showPreview(rows[next].dataset.value);
    });
    dialog.addEventListener('pointerdown', event => {
      if (!trigger.contains(event.target) && !menu.contains(event.target)) close();
    }, true);
    dialog.addEventListener('keydown', event => {
      if (menu.hidden) return;
      if (event.key === 'Escape') { event.preventDefault(); event.stopImmediatePropagation(); close(true, true); }
      else if (event.key === 'Tab') close(true, true);
    }, true);
    const onResize = () => close();
    window.addEventListener('resize', onResize);
    refresh();
    return {refresh, close, destroy() { close(); window.removeEventListener('resize', onResize); select.removeEventListener('change', refresh); menu.remove(); }};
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
    dialog.setAttribute('aria-label', 'Changes');
    dialog.tabIndex = -1;
    dialog.innerHTML = `
      <header class="engi-diff-heading">
        <div class="engi-diff-heading-row">
          <button type="button" class="engi-icon-button engi-diff-files-toggle" data-diff-files-toggle aria-expanded="false" aria-label="Changed files" title="Changed files">${icon('folder')}</button>
          <div class="engi-diff-comparison" role="group" aria-label="Changes to compare">
            <button type="button" data-diff-mode="all" aria-pressed="true">Local changes</button>
            <button type="button" data-diff-mode="branch" aria-pressed="false">Branch changes</button>
          </div>
          <span class="engi-diff-base" hidden title="Changes since branching from this base, including uncommitted changes">
            ${icon('branch')}<select data-diff-base hidden aria-label="Base branch"></select>
          </span>
          <div class="engi-diff-toolbar" aria-label="Diff view">
            <div class="engi-diff-layout-buttons" role="group" aria-label="Diff layout">
              <select data-diff-option="diffStyle" hidden><option value="unified">Unified</option><option value="split">Side by side</option></select>
              <button type="button" class="engi-icon-button" data-diff-layout="unified" aria-label="Unified" title="Unified" aria-pressed="true">${icon('diff-unified')}</button>
              <button type="button" class="engi-icon-button" data-diff-layout="split" aria-label="Side by side" title="Side by side" aria-pressed="false">${icon('diff-split')}</button>
            </div>
            <div class="engi-diff-display-buttons" role="group" aria-label="Diff display">
              <input type="checkbox" data-diff-option="overflow" data-on="wrap" data-off="scroll" hidden>
              <button type="button" class="engi-icon-button" data-diff-toggle="overflow" aria-pressed="false" title="Wrap lines" aria-label="Wrap lines">${icon('wrap-lines')}</button>
              <input type="checkbox" data-diff-option="disableLineNumbers" data-invert checked hidden>
              <button type="button" class="engi-icon-button" data-diff-toggle="disableLineNumbers" aria-pressed="true" title="Line numbers" aria-label="Line numbers">${icon('line-numbers')}</button>
            </div>
            <div class="engi-diff-context-buttons" role="group" aria-label="Diff context">
              <button type="button" class="engi-icon-button" data-diff-collapse-all disabled title="Collapse all context" aria-label="Collapse all context">${icon('context-collapse')}</button>
              <button type="button" class="engi-icon-button" data-diff-expand-all disabled title="Expand all context" aria-label="Expand all context">${icon('context-expand')}</button>
            </div>
            <button type="button" class="engi-icon-button engi-diff-options-toggle" aria-expanded="false" aria-label="View options" title="View options" data-diff-options-toggle>${icon('settings')}</button>
          </div>
          <div class="engi-diff-heading-actions">
            <button type="button" class="engi-icon-button" data-diff-refresh title="Refresh changes" aria-label="Refresh changes">${icon('refresh')}</button>
            <button type="button" class="engi-icon-button" data-diff-close title="Close changes" aria-label="Close changes">${icon('x')}</button>
          </div>
        </div>
      </header>
      <div class="engi-diff-options" hidden>
        <label>Theme <select data-diff-option="theme" disabled><option value="auto">Automatic</option></select></label>
        <label>Inline changes <select data-diff-option="lineDiffType"><option value="word-alt">Words (alternate)</option><option value="word">Words</option><option value="word-line">Words and lines</option><option value="char">Characters</option><option value="none">None</option></select></label>
        <label>Indicators <select data-diff-option="diffIndicators"><option value="bars">Bars</option><option value="classic">Plus / minus</option><option value="none">None</option></select></label>
        <label>Expand by <select data-diff-option="expansionLineCount"><option value="20">20 lines</option><option value="50">50 lines</option><option value="100">100 lines</option><option value="500">500 lines</option></select></label>
        <label>Hunk separators <select data-diff-option="hunkSeparators"><option value="line-info">Line info</option><option value="line-info-basic">Basic line info</option><option value="metadata">Metadata</option><option value="simple">Simple</option></select></label>
        <label class="engi-diff-checkbox"><input type="checkbox" data-diff-option="disableBackground" data-invert checked>Change backgrounds</label>
        <label class="engi-diff-checkbox"><input type="checkbox" data-diff-option="enableLineSelection" checked>Line selection</label>
      </div>
      <p class="engi-diff-error" role="alert" hidden></p>
      <div class="engi-diff-layout">
        <nav class="engi-diff-tree" aria-label="Changed files"></nav>
        <div class="engi-diff-separator" role="separator" tabindex="0" aria-label="Resize file tree" aria-orientation="vertical"></div>
        <section class="engi-diff-file"><header class="engi-diff-file-heading"><span data-diff-context-status role="status" hidden></span></header><div class="engi-diff-scroll"><p class="engi-diff-notice"></p><div class="engi-diff-code"></div></div></section>
      </div>`;
    parent.append(dialog);
    const tree = dialog.querySelector('.engi-diff-tree');
    const filesToggle = dialog.querySelector('[data-diff-files-toggle]');
    function showFiles(open, focus = false) {
      dialog.toggleAttribute('data-files-open', open);
      filesToggle.setAttribute('aria-expanded', String(open));
      if (focus) filesToggle.focus({preventScroll: true});
    }
    filesToggle.addEventListener('click', () => showFiles(!dialog.hasAttribute('data-files-open')));
    dialog.addEventListener('pointerdown', event => {
      if (!tree.contains(event.target) && !filesToggle.contains(event.target)) showFiles(false);
    }, true);
    const scroll = dialog.querySelector('.engi-diff-scroll');
    const code = dialog.querySelector('.engi-diff-code');
    const notice = dialog.querySelector('.engi-diff-notice');
    const error = dialog.querySelector('.engi-diff-error');
    const refresh = dialog.querySelector('[data-diff-refresh]');
    const layout = dialog.querySelector('.engi-diff-layout');
    const separator = dialog.querySelector('.engi-diff-separator');
    const contextButtons = [...dialog.querySelectorAll('[data-diff-collapse-all], [data-diff-expand-all]')];
    const layoutControl = dialog.querySelector('[data-diff-option="diffStyle"]');
    const layoutButtons = [...dialog.querySelectorAll('[data-diff-layout]')];
    const displayButtons = [...dialog.querySelectorAll('[data-diff-toggle]')];
    const contextStatus = dialog.querySelector('[data-diff-context-status]');
    let session, context, viewer, sessionKey, selection, request = 0, saveTimer;
    let renderedPath = null;
    const optionsKey = 'engi.diffViewerOptions.v1';
    const optionControls = [...dialog.querySelectorAll('[data-diff-option]')];
    const optionsPanel = dialog.querySelector('.engi-diff-options');
    const optionsToggle = dialog.querySelector('[data-diff-options-toggle]');
    let settings = {}, optionsExpanded = false, viewerOptionsRequest = 0;
    const selectPickers = [];
    function closeSelectMenus(focus = false) {
      let closed = false;
      for (const picker of selectPickers) closed = picker.close(true, focus) || closed;
      return closed;
    }
    for (const select of dialog.querySelectorAll('select:not([hidden])')) {
      const key = select.dataset.diffOption;
      const name = select.closest('label')?.firstChild?.textContent.trim() || select.getAttribute('aria-label') || 'Choose';
      selectPickers.push(createSelectPicker(dialog, select, {
        icon, name, beforeOpen: () => closeSelectMenus(),
        preview: key ? value => applyViewerOptions(value === null ? settings : {
          ...settings, [key]: key === 'expansionLineCount' ? Number(value) : value,
        }) : undefined,
      }));
    }
    const modeButtons = [...dialog.querySelectorAll('[data-diff-mode]')];
    const baseContainer = dialog.querySelector('.engi-diff-base');
    const baseControl = dialog.querySelector('[data-diff-base]');
    const basePicker = createSelectPicker(dialog, baseControl, {
      icon, name: 'Base branch', beforeOpen: () => closeSelectMenus(),
    });
    selectPickers.push(basePicker);
    function updateComparison(bases = context.bases || [], resolvedBase = context.base) {
      context.bases = bases;
      for (const button of modeButtons) button.setAttribute('aria-pressed', String(button.dataset.diffMode === context.source));
      baseContainer.hidden = context.source !== 'branch';
      const names = [...new Set([resolvedBase, ...bases].filter(Boolean))];
      baseControl.replaceChildren(...names.map(name => new Option(name, name)));
      if (!names.length) baseControl.add(new Option('Choose base', ''));
      baseControl.value = resolvedBase || names[0] || '';
      basePicker.refresh();
    }
    function changeComparison(mode, base, file = null) {
      saveScroll();
      ++request;
      viewer?.destroy(); viewer = null;
      renderedPath = null;
      code.replaceChildren(); tree.replaceChildren();
      selection.mode = mode;
      selection.base = base || null;
      contexts.set(sessionKey + '|selection', selection);
      const key = sessionKey + '|' + mode + '|' + (base || '');
      context = contexts.get(key) || (mode === 'all' ? contexts.get(sessionKey) : null) || {};
      context.source = mode;
      context.base = base || null;
      context.selected = file || (typeof context.selected === 'string' ? context.selected : null);
      context.collapsed = Array.isArray(context.collapsed) ? context.collapsed : [];
      context.scrolls = context.scrolls && typeof context.scrolls === 'object' ? context.scrolls : {};
      context.bases ||= selection.bases || [];
      contexts.set(key, context);
      resize(Number.isFinite(context.ratio) ? context.ratio : 0.25);
      updateComparison();
      notice.textContent = 'Loading changes…'; notice.hidden = false;
      persist();
      read(context.selected, false);
    }
    for (const button of modeButtons) button.addEventListener('click', () => {
      if (button.dataset.diffMode === context.source) return;
      const base = selection.base || session.pullRequest?.pull_request?.base || null;
      changeComparison(button.dataset.diffMode, base);
    });
    baseControl.addEventListener('change', () => changeComparison('branch', baseControl.value));
    try {
      const saved = JSON.parse(localStorage.getItem(optionsKey));
      if (saved?.options && typeof saved.options === 'object') {
        const allowed = new Set(optionControls.map(control => control.dataset.diffOption));
        settings = Object.fromEntries(Object.entries(saved.options).filter(([key]) => allowed.has(key)));
      }
      optionsExpanded = saved?.expanded === true;
    } catch {}
    function controlValue(control) {
      if (control.dataset.diffOption === 'expansionLineCount') return Number(control.value);
      if (control.type !== 'checkbox') return control.value;
      if (control.dataset.on) return control.checked ? control.dataset.on : control.dataset.off;
      return control.hasAttribute('data-invert') ? !control.checked : control.checked;
    }
    function restoreControls() {
      for (const control of optionControls) {
        const value = settings[control.dataset.diffOption];
        if (value === undefined || (control.disabled && control.dataset.diffOption === 'theme')) continue;
        if (control.type === 'checkbox') {
          if (control.dataset.on) control.checked = value === control.dataset.on;
          else if (typeof value === 'boolean') control.checked = control.hasAttribute('data-invert') ? !value : value;
        } else if ([...control.options].some(option => option.value === String(value))) control.value = value;
      }
      for (const button of layoutButtons) button.setAttribute('aria-pressed', String(button.dataset.diffLayout === layoutControl.value));
      for (const button of displayButtons) {
        button.setAttribute('aria-pressed', String(dialog.querySelector(`[data-diff-option="${button.dataset.diffToggle}"]`).checked));
      }
      for (const picker of selectPickers) picker.refresh();
      optionsPanel.hidden = !optionsExpanded;
      optionsToggle.setAttribute('aria-expanded', String(optionsExpanded));
    }
    function saveOptions() {
      try { localStorage.setItem(optionsKey, JSON.stringify({options: settings, expanded: optionsExpanded})); } catch {}
    }
    function fillCatalogs(library) {
      for (const [name, entries] of [['theme', library.themes]]) {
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
      applyViewerOptions(settings);
    });

    function applyViewerOptions(next) {
      if (!viewer) return;
      const activeViewer = viewer, serial = ++viewerOptionsRequest;
      const top = scroll.scrollTop, left = viewer.getScrollLeft();
      try {
        viewer.setOptions(next);
        requestAnimationFrame(() => { if (viewer === activeViewer && serial === viewerOptionsRequest) { scroll.scrollTop = top; viewer.setScrollLeft(left); } });
        error.hidden = true;
      } catch (failure) {
        error.textContent = failure.message || String(failure); error.hidden = false;
      }
    }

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
      const root = {children: new Map(), statuses: new Set()};
      function fileIcon(name) {
        const extension = name.split('.').pop().toLowerCase();
        if (extension === 'rs') return {kind: 'rust', markup: `<span class="engi-icon"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8" stroke-dasharray="2 1" stroke-width="3"/><text x="12" y="16" text-anchor="middle" fill="currentColor" stroke="none" font-size="12" font-weight="700" font-family="monospace">R</text></svg></span>`};
        if (extension === 'py') return {kind: 'python', markup: icon('python')};
        if (['sh', 'bash', 'zsh'].includes(extension)) return {kind: 'shell', markup: icon('terminal')};
        if (['toml', 'yaml', 'yml', 'json', 'ini', 'conf'].includes(extension)) return {kind: 'config', markup: icon('settings')};
        if (/^readme(?:\.|$)/i.test(name)) return {kind: 'markdown', markup: icon('info')};
        if (['md', 'mdx'].includes(extension)) return {kind: 'markdown', markup: icon('arrow-down')};
        return {kind: 'source', markup: icon('diff')};
      }
      for (const file of files) {
        let node = root;
        const parts = file.path.split('/');
        parts.forEach((name, index) => {
          node.statuses.add(file.status);
          if (!node.children.has(name)) node.children.set(name, {name, children: new Map(), statuses: new Set()});
          node = node.children.get(name);
          node.statuses.add(file.status);
          if (index === parts.length - 1) node.file = file;
        });
      }
      function branch(node, prefix = '', depth = 0) {
        const list = document.createElement('ul');
        list.style.setProperty('--engi-tree-depth', depth);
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
            const fileType = fileIcon(child.name);
            button.dataset.fileKind = fileType.kind;
            button.innerHTML = fileType.markup;
            button.append(label);
            const status = document.createElement('small');
            status.textContent = child.file.status;
            status.dataset.status = child.file.status;
            button.append(status);
          } else {
            button.dataset.diffFolder = path;
            button.innerHTML = icon('chevron-down');
            button.title = path;
            button.append(label);
            button.setAttribute('aria-expanded', String(!context.collapsed.includes(path)));
            const status = document.createElement('small');
            status.className = 'engi-diff-folder-status';
            status.dataset.status = child.statuses.size === 1 ? [...child.statuses][0] : 'M';
            status.title = 'Contains changed files';
            status.setAttribute('aria-label', status.title);
            button.append(status);
          }
          row.append(button);
          if (!child.file) {
            const nested = branch(child, path + '/', depth + 1);
            nested.hidden = context.collapsed.includes(path);
            row.append(nested);
          }
          list.append(row);
        }
        return list;
      }
      tree.replaceChildren(branch(root));
      tree.scrollTop = context.treeScroll || 0;
      if (!files.length) tree.textContent = 'No changes';
    }
    async function read(file = context.selected, remember = true) {
      if (remember) saveScroll();
      const serial = ++request;
      for (const button of contextButtons) button.disabled = true;
      contextStatus.hidden = true;
      refresh.classList.add('is-loading');
      refresh.disabled = true;
      error.hidden = true;
      try {
        const listing = await emit({type: 'local_diff', session: session.id, file: file || null, source: context.source, base: context.base});
        if (serial !== request || !dialog.open) return;
        if (!Array.isArray(listing?.files)) throw Error('Could not read local changes.');
        selection.bases = listing.bases || [];
        if (listing.base) context.base = selection.base = listing.base;
        contexts.set(sessionKey + '|' + context.source + '|' + (context.base || ''), context);
        updateComparison(selection.bases, context.base);
        renderTree(listing.files);
        if (!listing.files.some(item => item.path === file)) {
          context.selected = listing.files[0]?.path || null;
          if (context.selected) { await read(context.selected); return; }
        } else context.selected = file;
        viewer?.destroy(); viewer = null;
        code.replaceChildren(); renderedPath = null;
        dialog.querySelector('.engi-diff-file').dataset.path = context.selected || '';
        notice.textContent = listing.selected?.notice || (listing.files.length ? '' : context.source === 'branch' ? 'No changes against the base branch.' : 'No uncommitted changes.');
        notice.hidden = !notice.textContent;
        if (listing.selected?.patch) {
          const library = await loadViewer();
          if (serial !== request || !dialog.open) return;
          fillCatalogs(library);
          const owner = context, file = context.selected, source = context.source, base = context.base;
          const key = source + ':' + file, revision = listing.selected.revision;
          owner.expansions ||= {};
          let expansion = owner.expansions[key];
          if (!expansion || expansion.revision !== revision) expansion = {revision, all: false, operations: []};
          const sessionId = session.id;
          const position = [...(owner.scrolls[key] || [0, 0])];
          const restoring = expansion.all || expansion.operations?.length;
          viewer = library.createViewer(code, scroll, settings, {
            expansionState: expansion,
            trailingContextLines: listing.selected.trailingContextLines,
            onReady() {
              if (!restoring) return;
              requestAnimationFrame(() => requestAnimationFrame(() => {
                if (serial === request) { scroll.scrollTop = position[0]; viewer?.setScrollLeft(position[1]); }
              }));
            },
            onExpansion(value) {
              owner.expansions[key] = {revision, ...value};
              owner.expansions = Object.fromEntries(Object.entries(owner.expansions).slice(-64));
              persist();
            },
            loadFiles: revision ? async () => {
              if (serial === request) { contextStatus.textContent = 'Loading context…'; contextStatus.hidden = false; }
              try {
                return await emit({type:'local_diff_contents',session:sessionId,file,source,base,revision});
              } catch (failure) {
                if (serial === request && dialog.open) { error.textContent = failure.message || String(failure); error.hidden = false; }
                throw failure;
              } finally {
                if (serial === request) contextStatus.hidden = true;
              }
            } : undefined,
          });
          viewer.render(listing.selected.patch);
          for (const button of contextButtons) button.disabled = !revision;
          renderedPath = key;
          requestAnimationFrame(() => {
            if (serial === request) { scroll.scrollTop = position[0]; scroll.scrollLeft = position[1]; viewer?.setScrollLeft(position[1]); }
          });
        }
        renderTree(listing.files);
        persist();
      } catch (failure) {
        if (serial === request && dialog.open) {
          error.textContent = failure.message || String(failure); error.hidden = false;
          notice.hidden = true;
          if (context.source === 'branch' && !context.bases?.length) {
            try {
              const local = await emit({type:'local_diff',session:session.id,source:'all'});
              if (serial === request && dialog.open) {
                selection.bases = local.bases || [];
                updateComparison(selection.bases, context.base);
              }
            } catch {}
          }
        }
      } finally {
        if (serial === request) { refresh.classList.remove('is-loading'); refresh.disabled = false; }
      }
    }
    function close() {
      closeSelectMenus();
      showFiles(false);
      saveScroll(); ++request;
      viewer?.destroy(); viewer = null;
      renderedPath = null;
      dialog.close();
    }
    tree.addEventListener('click', event => {
      const file = event.target.closest('[data-diff-file]');
      if (file) {
        if (dialog.hasAttribute('data-files-open')) showFiles(false, true);
        read(file.dataset.diffFile); return;
      }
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
    dialog.querySelector('[data-diff-expand-all]').addEventListener('click', () => viewer?.setFullContext(true));
    dialog.querySelector('[data-diff-collapse-all]').addEventListener('click', () => viewer?.collapseAllContext());
    for (const button of layoutButtons) {
      button.addEventListener('click', () => {
        layoutControl.value = button.dataset.diffLayout;
        layoutControl.dispatchEvent(new Event('change', {bubbles: true}));
      });
      button.addEventListener('keydown', event => {
        if (!['ArrowLeft', 'ArrowRight'].includes(event.key)) return;
        event.preventDefault();
        const next = layoutButtons[event.key === 'ArrowLeft' ? 0 : 1];
        next.focus({preventScroll: true}); next.click();
      });
    }
    for (const button of displayButtons) button.addEventListener('click', () => {
      const control = dialog.querySelector(`[data-diff-option="${button.dataset.diffToggle}"]`);
      control.checked = !control.checked;
      control.dispatchEvent(new Event('change', {bubbles: true}));
    });
    refresh.addEventListener('click', () => read());
    dialog.addEventListener('cancel', event => {
      event.preventDefault(); event.stopPropagation();
      if (dialog.hasAttribute('data-files-open')) showFiles(false, true);
      else if (!closeSelectMenus(true)) close();
    });
    dialog.addEventListener('keydown', event => event.stopPropagation());
    return {
      open(source, file = null) {
        closeSelectMenus();
        showFiles(false);
        if (dialog.open) saveScroll();
        context = null; renderedPath = null;
        session = source;
        sessionKey = source.id + '|' + (source.fullDirectory || source.directory || '');
        selection = contexts.get(sessionKey + '|selection') || {mode: 'all', base: null};
        if (!['all', 'branch'].includes(selection.mode)) selection.mode = 'all';
        if (!dialog.open) {
          dialog.showModal();
          dialog.focus({preventScroll: true});
        }
        changeComparison(selection.mode, selection.base || source.pullRequest?.pull_request?.base || null, file);
      },
      destroy() { for (const picker of selectPickers) picker.destroy(); saveScroll(); clearTimeout(saveTimer); ++request; viewer?.destroy(); dialog.remove(); },
    };
  };
})();
