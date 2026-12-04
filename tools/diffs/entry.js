// A source-agnostic patch viewer. Dialogs own navigation, Pierre owns code rendering.
import {VirtualizedFileDiff, Virtualizer, parsePatchFiles} from '@pierre/diffs';
import {bundledLanguagesInfo} from 'shiki/langs';
import {themes} from '@pierre/theming/themes';
import {contextCSS, contextSeparatorHeight, createContextControls} from './context-controls.js';

// A zero-line side names the insertion boundary rather than a consumed line.
function lineBeforeHunk(start, count) { return start - (count === 0 ? 0 : 1); }
function lastHunkLine(start, count) { return lineBeforeHunk(start, count) + count; }

const defaults = {
  diffStyle: 'unified', overflow: 'scroll', disableLineNumbers: false,
  disableBackground: false, diffIndicators: 'bars', lineDiffType: 'word-alt',
  hunkSeparators: 'line-info', themeType: 'system', theme: 'auto', language: 'auto',
  enableLineSelection: true, expansionLineCount: 20, collapsedContextThreshold: 1,
};
function rendererOptions(settings) {
  const {language, theme, ...options} = {...defaults, ...settings};
  return {
    ...options,
    // Use the compact separator without Pierre's extra hunk margins.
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
    let regions = [], trailingKnown = false, expandedRegionsCache;
    let singleLineRegions = new Set();
    const expansion = {all: context.expansionState?.all === true, operations: []};
    const restoredOperations = Array.isArray(context.expansionState?.operations) ? context.expansionState.operations.slice(-256) : [];
    function rememberExpansion() {
      expandedRegionsCache = undefined;
      context.onExpansion?.({all: expansion.all, operations: expansion.operations.map(operation => ({...operation}))});
    }
    function syncBackground() {
      controls?.decorate(host.shadowRoot, !fileDiff?.isPartial, true);
      const pre = host.shadowRoot?.querySelector('pre');
      if (!pre) return;
      const background = getComputedStyle(pre).backgroundColor;
      if (background && background !== 'rgba(0, 0, 0, 0)') scrollContainer.style.backgroundColor = background;
      if (fileDiff && !fileDiff.isPartial && !contextReady) { contextReady = true; context.onReady?.(); }
      if (scrollBuffer && !dragging) queueMicrotask(trimScrollBuffer);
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
    function viewerMetrics() {
      return {hunkSeparatorHeight: options.hunkSeparators === 'simple' ? 4 : contextSeparatorHeight};
    }
    function ensureTrailingRegion() {
      if (trailingKnown || !fileDiff?.hunks.length) return;
      const last = fileDiff.hunks.at(-1);
      let length = context.trailingContextLines;
      const oldLine = lastHunkLine(last.deletionStart, last.deletionCount) + 1;
      const newLine = lastHunkLine(last.additionStart, last.additionCount) + 1;
      if (!Number.isSafeInteger(length) && !fileDiff.isPartial) {
        length = Math.min(fileDiff.deletionLines.length-oldLine+1, fileDiff.additionLines.length-newLine+1);
      }
      if (!Number.isSafeInteger(length) || length < 0) return;
      trailingKnown = true;
      if (length) regions.push({hunk: fileDiff.hunks.length, oldLine, newLine, length});
      if (length === 1) singleLineRegions.add(fileDiff.hunks.length);
    }
    function expandedRegions() {
      if (!fileDiff || fileDiff.isPartial) return [];
      ensureTrailingRegion();
      if (!expandedRegionsCache) {
        const totals = new Map();
        for (const operation of expansion.operations) {
          const count = operation.count === 'all' ? Infinity : operation.count;
          totals.set(operation.hunk, (totals.get(operation.hunk) || 0) + count * (operation.direction === 'both' ? 2 : 1));
        }
        expandedRegionsCache = regions.filter(region => region.length > 1 && (expansion.all || (totals.get(region.hunk) || 0) >= region.length));
      }
      return expandedRegionsCache;
    }
    function resetView(preservePosition = false) {
      if (preservePosition) reserveScrollRange();
      const top = scrollContainer.scrollTop;
      controls.resetHover();
      const left = view.getCodeScrollLeft();
      view.cleanUp();
      host = document.createElement('diffs-container'); container.append(host);
      if (!preservePosition) { container.style.minHeight = originalMinHeight; scrollBuffer = false; }
      createView(); render();
      for (const operation of expansion.operations) {
        originalExpand(operation.hunk, operation.direction, operation.count === 'all' ? Infinity : operation.count);
      }
      view.setCodeScrollLeft(left);
      if (preservePosition) scrollContainer.scrollTop = top;
    }
    function collapseRegion(hunk) {
      ensureTrailingRegion();
      if (expansion.all) {
        expansion.all = false;
        expansion.operations = regions.filter(region => region.hunk !== hunk)
          .map(region => ({hunk: region.hunk, direction: 'both', count: region.length}));
      } else expansion.operations = expansion.operations.filter(operation => operation.hunk !== hunk);
      rememberExpansion(); resetView(true);
    }
    function createView() {
      view = new VirtualizedFileDiff(currentOptions(), virtualizer, viewerMetrics());
      originalExpand = view.expandHunk;
      view.expandHunk = (hunk, direction, count) => {
        let amount = count ?? options.expansionLineCount;
        if (amount === Infinity) {
          ensureTrailingRegion();
          amount = regions.find(region => region.hunk === hunk)?.length ?? Infinity;
        }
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
      expandedRegions, collapseRegion,
      isSingleLineRegion: hunk => singleLineRegions.has(hunk),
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
        regions = fileDiff.hunks.flatMap((hunk, index) => hunk.collapsedBefore > 0 ? [{
          hunk: index, length: hunk.collapsedBefore,
          oldLine: lineBeforeHunk(hunk.deletionStart, hunk.deletionCount) - hunk.collapsedBefore + 1,
          newLine: lineBeforeHunk(hunk.additionStart, hunk.additionCount) - hunk.collapsedBefore + 1,
        }] : []);
        singleLineRegions = new Set(regions.filter(region => region.length === 1).map(region => region.hunk));
        trailingKnown = false; expandedRegionsCache = undefined; ensureTrailingRegion();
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
        // A one-line gap costs more space as a folding bar than as code.
        // Hydrate it automatically; Pierre reveals it via its threshold.
        if (fileDiff.isPartial && context.loadFiles && singleLineRegions.size) {
          originalExpand(singleLineRegions.values().next().value, 'both', 0);
        }
      },
      setOptions(next) {
        options = {...options, ...next};
        view.setMetrics(viewerMetrics());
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
        // A whole-file reset is an explicit command, outside pointer movement.
        // Reuse the hydrated metadata, without fetching or reparsing contents.
        resetView();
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
