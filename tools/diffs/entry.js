// A source-agnostic patch viewer. Dialogs own navigation, Pierre owns code rendering.
import {VirtualizedFileDiff, Virtualizer, parsePatchFiles} from '@pierre/diffs';
import {bundledLanguagesInfo} from 'shiki/langs';
import {themes} from '@pierre/theming/themes';
import {contextCSS, createContextControls} from './context-controls.js';

const defaults = {
  diffStyle: 'unified', overflow: 'scroll', disableLineNumbers: false,
  disableBackground: false, diffIndicators: 'bars', lineDiffType: 'word-alt',
  hunkSeparators: 'line-info', themeType: 'system', theme: 'auto', language: 'auto',
  enableLineSelection: true, expansionLineCount: 20,
};
function rendererOptions(settings) {
  const {language, theme, ...options} = {...defaults, ...settings};
  return {
    ...options,
    // Use Pierre's compact 32px layout metrics for our full-width context row.
    hunkSeparators: options.hunkSeparators === 'line-info' ? 'line-info-basic' : options.hunkSeparators,
    theme: theme === 'auto' ? {dark: 'pierre-dark', light: 'pierre-light'} : theme,
    disableFileHeader: true,
    preferredHighlighter: 'shiki-js',
    unsafeCSS: ':host{--diffs-font-family:ui-monospace,SFMono-Regular,Menlo,monospace;--diffs-font-size:12px;--diffs-line-height:20px;}' + contextCSS,
  };
}
window.EngiDiffs = {
  languages: bundledLanguagesInfo.map(language => ({id: language.id, name: language.name})),
  themes: themes.getThemes().map(theme => ({id: theme.name, name: theme.displayName || theme.name, colorScheme: theme.colorScheme})),
  createViewer(container, scrollContainer, settings = {}, context = {}) {
    let host = document.createElement('diffs-container');
    container.append(host);
    const virtualizer = new Virtualizer();
    virtualizer.setup(scrollContainer, container);
    const originalMinHeight = container.style.minHeight;
    let dragging = false, scrollBuffer = false;
    function reserveScrollRange() {
      container.style.minHeight = `${container.getBoundingClientRect().height}px`;
      scrollBuffer = true;
    }
    function trimScrollBuffer() {
      if (!scrollBuffer || dragging) return;
      const naturalHeight = host.getBoundingClientRect().height;
      const spare = Math.max(0, scrollContainer.scrollHeight - scrollContainer.scrollTop - scrollContainer.clientHeight);
      const needed = Math.max(naturalHeight, container.getBoundingClientRect().height - spare);
      if (needed <= naturalHeight + 0.5) {
        container.style.minHeight = originalMinHeight;
        scrollBuffer = false;
      } else container.style.minHeight = `${Math.ceil(needed)}px`;
    }
    scrollContainer.addEventListener('scroll', trimScrollBuffer, {passive: true});
    let options = {...defaults, ...settings};
    let fileDiff, automaticLanguage, controls, view, originalExpand, pendingLoad, annotations = [], contextReady = false;
    const expansion = {all: context.expansionState?.all === true, operations: []};
    const restoredOperations = Array.isArray(context.expansionState?.operations) ? context.expansionState.operations.slice(-256) : [];
    function rememberExpansion() {
      context.onExpansion?.({all: expansion.all, operations: expansion.operations.map(operation => ({...operation}))});
    }
    function syncBackground() {
      controls?.decorate(host.shadowRoot, !fileDiff?.isPartial, true);
      const pre = host.shadowRoot?.querySelector('pre');
      if (!pre) return;
      const background = getComputedStyle(pre).backgroundColor;
      if (background && background !== 'rgba(0, 0, 0, 0)') scrollContainer.style.backgroundColor = background;
      if (fileDiff && !fileDiff.isPartial && !contextReady) { contextReady = true; context.onReady?.(); }
    }
    function loadFiles(metadata) {
      // Share concurrent full-file reads while context is being hydrated.
      if (!pendingLoad) pendingLoad = Promise.resolve().then(() => context.loadFiles(metadata))
        .finally(() => { pendingLoad = undefined; });
      return pendingLoad;
    }
    function currentOptions() {
      return {...rendererOptions(options), onPostRender: syncBackground,
        expandUnchanged: expansion.all, loadDiffFiles: context.loadFiles ? loadFiles : undefined};
    }
    function createView() {
      view = new VirtualizedFileDiff(currentOptions(), virtualizer);
      originalExpand = view.expandHunk;
      view.expandHunk = (hunk, direction, count) => {
        const amount = count ?? options.expansionLineCount;
        expansion.operations.push({hunk, direction, count: amount === Infinity ? 'all' : amount});
        expansion.operations = expansion.operations.slice(-256);
        rememberExpansion();
        originalExpand(hunk, direction, amount);
      };
    }
    function openedLines(operations, hunk, direction) {
      return operations.reduce((total, operation) => {
        if (operation.hunk !== hunk || ![direction, 'both'].includes(operation.direction)) return total;
        return total + (operation.count === 'all' ? Infinity : operation.count);
      }, 0);
    }
    function resizedOperations(baseline, hunk, direction, delta) {
      const remaining = Math.max(0, openedLines(baseline, hunk, direction) + delta);
      const operations = [];
      for (const operation of baseline) {
        if (operation.hunk !== hunk) operations.push({...operation});
        else if (operation.direction === 'both') {
          // Changing one edge must leave the opposite edge exactly as it was.
          operations.push({...operation, direction: direction === 'up' ? 'down' : 'up'});
        } else if (operation.direction !== direction) operations.push({...operation});
      }
      if (remaining) operations.push({hunk, direction, count: remaining === Infinity ? 'all' : remaining});
      return operations;
    }
    createView();
    controls = createContextControls(container, {
      trailingContext: () => fileDiff?.isPartial ? context.trailingContextLines : undefined,
      scrollBy: amount => { scrollContainer.scrollTop += amount; trimScrollBuffer(); },
      endDrag: pending => { dragging = false; if (!pending) trimScrollBuffer(); },
      snapshot: (hunk, direction) => {
        dragging = true;
        return {
          operations: expansion.operations.map(operation => ({...operation})),
          opened: openedLines(expansion.operations, hunk, direction),
        };
      },
      expand: (hunk, direction, count) => view.expandHunk(hunk, direction, count),
      decorate: () => controls.decorate(host.shadowRoot, !fileDiff?.isPartial),
      resize(baseline, hunk, direction, count, previousCount) {
        expansion.operations = resizedOperations(baseline, hunk, direction, count);
        // Keep the viewport's scroll range while rows disappear. Otherwise the
        // browser clamps scrollTop before our boundary anchor can be applied.
        if (count < previousCount) reserveScrollRange();
        // Pinned Pierre 1.7.2 accepts signed expansion deltas. Retraction uses
        // the same renderer and row reconciliation as growth, preserving its
        // measurements, DOM, horizontal scroll and active pointer capture.
        originalExpand(hunk, direction, count - previousCount);
        rememberExpansion();
      },
    });
    function render() {
      if (!fileDiff) return;
      // Pierre hydrates this object in place. Keep its identity while changing
      // view options, otherwise loaded context and expansion would be discarded.
      fileDiff.lang = options.language === 'auto' ? automaticLanguage : options.language;
      view.render({fileContainer: host, fileDiff, lineAnnotations: annotations, forceRender: true});
    }
    return {
      render(patch, lineAnnotations = []) {
        fileDiff = parsePatchFiles(patch, {disableLineMatching: patch.length > 256_000}).flatMap(commit => commit.files)[0];
        if (!fileDiff) throw new Error('No text diff in this patch.');
        automaticLanguage = fileDiff.lang;
        annotations = lineAnnotations;
        render();
        for (const operation of restoredOperations) {
          if (!Number.isInteger(operation.hunk) || operation.hunk < 0 || operation.hunk > fileDiff.hunks.length ||
              !['up', 'down', 'both'].includes(operation.direction)) continue;
          const count = operation.count === 'all' ? Infinity : operation.count;
          if (count !== Infinity && (!Number.isSafeInteger(count) || count <= 0)) continue;
          expansion.operations.push({...operation});
          originalExpand(operation.hunk, operation.direction, count);
        }
      },
      setOptions(next) {
        options = {...options, ...next};
        view.setOptions(currentOptions());
        render();
      },
      setFullContext(enabled) {
        expansion.all = Boolean(enabled);
        rememberExpansion();
        view.setOptions(currentOptions());
        render();
      },
      collapseAllContext() {
        expansion.all = false;
        expansion.operations = [];
        rememberExpansion();
        const left = view.getCodeScrollLeft();
        // A whole-file reset is an explicit command, outside pointer movement.
        // Reuse the hydrated metadata, without fetching or reparsing contents.
        view.cleanUp();
        host = document.createElement('diffs-container'); container.append(host);
        container.style.minHeight = originalMinHeight; scrollBuffer = false;
        createView(); render(); view.setCodeScrollLeft(left);
      },
      getScrollLeft() { return view.getCodeScrollLeft(); },
      setScrollLeft(left) { view.setCodeScrollLeft(left); },
      setAnnotations(next) { annotations = next; view.setLineAnnotations(next); },
      setSelectedLines(selection) { view.setSelectedLines(selection); },
      destroy() {
        scrollContainer.removeEventListener('scroll', trimScrollBuffer);
        container.style.minHeight = originalMinHeight;
        controls.destroy(); view.cleanUp(); virtualizer.cleanUp();
      },
    };
  },
};
