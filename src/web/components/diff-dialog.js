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

  function createThemePicker(dialog, select, {icon, preview}) {
    // Native select menus do not send option-hover events in macOS WebKit.
    // Keep the select as the catalog/settings model, and render its menu here.
    select.hidden = true;
    const trigger = document.createElement('button');
    trigger.type = 'button'; trigger.className = 'engi-diff-theme-trigger';
    trigger.dataset.diffThemeTrigger = '';
    trigger.setAttribute('aria-haspopup', 'listbox'); trigger.setAttribute('aria-expanded', 'false');
    trigger.innerHTML = '<span></span>' + icon('chevron-down');
    select.after(trigger);
    const menu = document.createElement('div');
    menu.className = 'engi-diff-theme-menu'; menu.dataset.diffThemeMenu = '';
    menu.setAttribute('role', 'listbox'); menu.setAttribute('aria-label', 'Diff themes');
    menu.hidden = true; dialog.append(menu);
    let previewValue = null;
    function showPreview(value) {
      if (value === previewValue) return;
      previewValue = value; preview(value);
      for (const row of menu.children) row.toggleAttribute('data-preview', row.dataset.theme === value);
    }
    function refresh() {
      const name = select.selectedOptions[0]?.textContent || 'Automatic';
      trigger.querySelector('span').textContent = name;
      trigger.setAttribute('aria-label', 'Theme: ' + name);
      trigger.disabled = select.disabled;
    }
    function close(restore = true, focus = false) {
      if (menu.hidden) return false;
      menu.hidden = true; trigger.setAttribute('aria-expanded', 'false');
      if (restore && previewValue !== null) preview(null);
      previewValue = null;
      if (focus) trigger.focus({preventScroll: true});
      return true;
    }
    function open() {
      if (trigger.disabled) return;
      menu.replaceChildren();
      for (const option of select.options) {
        const row = document.createElement('button');
        row.type = 'button'; row.tabIndex = -1; row.dataset.theme = option.value;
        row.setAttribute('role', 'option'); row.setAttribute('aria-selected', String(option.selected));
        const check = document.createElement('span'); check.className = 'engi-diff-theme-check'; check.textContent = '✓';
        const name = document.createElement('span'); name.textContent = option.textContent;
        row.append(check, name); menu.append(row);
      }
      const box = trigger.getBoundingClientRect(), bounds = dialog.getBoundingClientRect();
      const width = Math.min(Math.max(box.width, 260), bounds.width - 16);
      const below = bounds.bottom - box.bottom - 12, above = box.top - bounds.top - 12;
      const downward = below >= Math.min(160, above);
      const height = Math.min(320, Math.max(80, downward ? below : above));
      menu.style.width = width + 'px'; menu.style.maxHeight = height + 'px';
      menu.style.left = Math.max(bounds.left + 8, Math.min(box.left, bounds.right - width - 8)) + 'px';
      menu.style.top = (downward ? box.bottom + 4 : box.top - height - 4) + 'px';
      menu.hidden = false; trigger.setAttribute('aria-expanded', 'true');
      const selected = menu.querySelector('[aria-selected="true"]');
      selected?.focus({preventScroll: true}); selected?.scrollIntoView({block: 'nearest'});
    }
    trigger.addEventListener('click', () => { if (!close()) open(); });
    trigger.addEventListener('keydown', event => {
      if (!['ArrowDown', 'ArrowUp'].includes(event.key)) return;
      event.preventDefault(); open();
    });
    menu.addEventListener('pointerover', event => {
      const row = event.target.closest('[data-theme]');
      if (row && event.pointerType !== 'touch') showPreview(row.dataset.theme);
    });
    menu.addEventListener('pointerleave', () => showPreview(null));
    menu.addEventListener('click', event => {
      const row = event.target.closest('[data-theme]'); if (!row) return;
      close(false, true);
      select.value = row.dataset.theme;
      select.dispatchEvent(new Event('change', {bubbles: true}));
    });
    menu.addEventListener('keydown', event => {
      if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return;
      event.preventDefault();
      const rows = [...menu.children], index = rows.indexOf(document.activeElement);
      const next = event.key === 'Home' ? 0 : event.key === 'End' ? rows.length - 1
        : Math.max(0, Math.min(rows.length - 1, index + (event.key === 'ArrowDown' ? 1 : -1)));
      rows[next]?.focus({preventScroll: true}); rows[next]?.scrollIntoView({block: 'nearest'});
      if (rows[next]) showPreview(rows[next].dataset.theme);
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
    return {refresh, close, destroy() { close(); window.removeEventListener('resize', onResize); menu.remove(); }};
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
      <header class="engi-diff-heading">
        <div><h2 data-diff-title tabindex="-1" autofocus>Local changes</h2><span data-diff-directory></span></div>
        <select data-diff-source aria-label="Diff source"><option value="all">All changes</option><option value="staged">Staged</option><option value="unstaged">Unstaged</option></select>
        <button type="button" class="engi-icon-button" data-diff-refresh title="Refresh local changes" aria-label="Refresh local changes">${icon('refresh')}</button>
        <button type="button" class="engi-icon-button" data-diff-close title="Close local changes" aria-label="Close local changes">${icon('x')}</button>
      </header>
      <div class="engi-diff-toolbar" aria-label="Diff view">
        <div class="engi-diff-layout-buttons" role="group" aria-label="Diff layout">
          <select data-diff-option="diffStyle" hidden><option value="unified">Unified</option><option value="split">Side by side</option></select>
          <button type="button" class="engi-icon-button" data-diff-layout="unified" aria-label="Unified" title="Unified" aria-pressed="true">${icon('diff-unified')}</button>
          <button type="button" class="engi-icon-button" data-diff-layout="split" aria-label="Side by side" title="Side by side" aria-pressed="false">${icon('diff-split')}</button>
        </div>
        <label class="engi-diff-checkbox"><input type="checkbox" data-diff-option="overflow" data-on="wrap" data-off="scroll">Wrap lines</label>
        <label class="engi-diff-checkbox"><input type="checkbox" data-diff-option="disableLineNumbers" data-invert checked>Line numbers</label>
        <div class="engi-diff-context-buttons" role="group" aria-label="Diff context">
          <button type="button" class="engi-icon-button" data-diff-collapse-all disabled title="Collapse all context" aria-label="Collapse all context">${icon('context-collapse')}</button>
          <button type="button" class="engi-icon-button" data-diff-expand-all disabled title="Expand all context" aria-label="Expand all context">${icon('context-expand')}</button>
        </div>
        <button type="button" class="engi-diff-options-toggle" aria-expanded="false" data-diff-options-toggle>${icon('settings')}View options</button>
      </div>
      <div class="engi-diff-options" hidden>
        <label>Theme <select data-diff-option="theme" disabled><option value="auto">Automatic</option></select></label>
        <label>Appearance <select data-diff-option="themeType"><option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option></select></label>
        <label>Language <select data-diff-option="language" disabled><option value="auto">Automatic</option><option value="text">Plain text</option></select></label>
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
    const contextStatus = dialog.querySelector('[data-diff-context-status]');
    let session, context, viewer, request = 0, saveTimer;
    let renderedPath = null;
    const optionsKey = 'engi.diffViewerOptions.v1';
    const optionControls = [...dialog.querySelectorAll('[data-diff-option]')];
    const optionsPanel = dialog.querySelector('.engi-diff-options');
    const optionsToggle = dialog.querySelector('[data-diff-options-toggle]');
    let settings = {}, optionsExpanded = false, viewerOptionsRequest = 0;
    const themePicker = createThemePicker(dialog, dialog.querySelector('[data-diff-option="theme"]'), {
      icon, preview: theme => applyViewerOptions(theme === null ? settings : {...settings, theme}),
    });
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
        if (value === undefined || (control.disabled && ['theme', 'language'].includes(control.dataset.diffOption))) continue;
        if (control.type === 'checkbox') {
          if (control.dataset.on) control.checked = value === control.dataset.on;
          else if (typeof value === 'boolean') control.checked = control.hasAttribute('data-invert') ? !value : value;
        } else if ([...control.options].some(option => option.value === String(value))) control.value = value;
      }
      const appearance = dialog.querySelector('[data-diff-option="themeType"]');
      appearance.disabled = Boolean(settings.theme && settings.theme !== 'auto');
      appearance.title = appearance.disabled ? 'This theme has its own appearance. Choose Automatic to follow light/dark mode.' : '';
      for (const button of layoutButtons) button.setAttribute('aria-pressed', String(button.dataset.diffLayout === layoutControl.value));
      themePicker.refresh();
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
      for (const button of contextButtons) button.disabled = true;
      contextStatus.hidden = true;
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
        dialog.querySelector('.engi-diff-file').dataset.path = context.selected || '';
        notice.textContent = listing.selected?.notice || (listing.files.length ? '' : 'No uncommitted changes.');
        notice.hidden = !notice.textContent;
        if (listing.selected?.patch) {
          const library = await loadViewer();
          if (serial !== request || !dialog.open) return;
          fillCatalogs(library);
          const owner = context, file = context.selected, source = context.source;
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
            async loadFiles() {
              if (!revision) throw Error('Refresh local changes before expanding context.');
              if (serial === request) { contextStatus.textContent = 'Loading context…'; contextStatus.hidden = false; }
              try {
                return await emit({type:'local_diff_contents',session:sessionId,file,source,revision});
              } catch (failure) {
                if (serial === request && dialog.open) { error.textContent = failure.message || String(failure); error.hidden = false; }
                throw failure;
              } finally {
                if (serial === request) contextStatus.hidden = true;
              }
            },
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
        }
      } finally {
        if (serial === request) { refresh.classList.remove('is-loading'); refresh.disabled = false; }
      }
    }
    function close() {
      themePicker.close();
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
    refresh.addEventListener('click', () => read());
    dialog.addEventListener('cancel', event => {
      event.preventDefault(); event.stopPropagation();
      if (!themePicker.close(true, true)) close();
    });
    dialog.addEventListener('keydown', event => event.stopPropagation());
    return {
      open(source) {
        themePicker.close();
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
        dialog.querySelector('.engi-diff-file').dataset.path = context.selected || '';
        if (!dialog.open) {
          dialog.showModal();
          dialog.querySelector('[data-diff-title]').focus({preventScroll: true});
        }
        read(context.selected, false);
      },
      destroy() { themePicker.destroy(); saveScroll(); clearTimeout(saveTimer); ++request; viewer?.destroy(); dialog.remove(); },
    };
  };
})();
