// A source-agnostic patch viewer. Dialogs own navigation, Pierre owns code rendering.
import {VirtualizedFileDiff, Virtualizer, parsePatchFiles, setLanguageOverride} from '@pierre/diffs';
import {bundledLanguagesInfo} from 'shiki/langs';
import {themes} from '@pierre/theming/themes';

const defaults = {
  diffStyle: 'unified', overflow: 'scroll', disableLineNumbers: false,
  disableBackground: false, diffIndicators: 'bars', lineDiffType: 'word-alt',
  hunkSeparators: 'line-info', themeType: 'system', theme: 'auto', language: 'auto',
  enableLineSelection: true,
};
function rendererOptions(settings) {
  const {language, theme, ...options} = {...defaults, ...settings};
  return {
    ...options,
    theme: theme === 'auto' ? {dark: 'pierre-dark', light: 'pierre-light'} : theme,
    disableFileHeader: true,
    preferredHighlighter: 'shiki-js',
    unsafeCSS: ':host{--diffs-font-family:ui-monospace,SFMono-Regular,Menlo,monospace;--diffs-font-size:12px;--diffs-line-height:20px;}',
  };
}
window.EngiDiffs = {
  languages: bundledLanguagesInfo.map(language => ({id: language.id, name: language.name})),
  themes: themes.getThemes().map(theme => ({id: theme.name, name: theme.displayName || theme.name, colorScheme: theme.colorScheme})),
  createViewer(container, scrollContainer, settings = {}) {
    const host = document.createElement('diffs-container');
    container.append(host);
    const virtualizer = new Virtualizer();
    virtualizer.setup(scrollContainer);
    let options = {...defaults, ...settings};
    let fileDiff, annotations = [];
    function syncBackground() {
      const pre = host.shadowRoot?.querySelector('pre');
      if (!pre) return;
      const background = getComputedStyle(pre).backgroundColor;
      if (background && background !== 'rgba(0, 0, 0, 0)') scrollContainer.style.backgroundColor = background;
    }
    function currentOptions() { return {...rendererOptions(options), onPostRender: syncBackground}; }
    const view = new VirtualizedFileDiff(currentOptions(), virtualizer);
    function render() {
      if (!fileDiff) return;
      // Automatic detection uses the full upstream catalog. Overrides are explicit.
      const metadata = options.language === 'auto' ? fileDiff : setLanguageOverride(fileDiff, options.language);
      view.render({fileContainer: host, fileDiff: metadata, lineAnnotations: annotations, forceRender: true});
    }
    return {
      render(patch, lineAnnotations = []) {
        fileDiff = parsePatchFiles(patch, {disableLineMatching: patch.length > 256_000}).flatMap(commit => commit.files)[0];
        if (!fileDiff) throw new Error('No text diff in this patch.');
        annotations = lineAnnotations;
        render();
      },
      setOptions(next) {
        options = {...options, ...next};
        view.setOptions(currentOptions());
        render();
      },
      getScrollLeft() { return view.getCodeScrollLeft(); },
      setScrollLeft(left) { view.setCodeScrollLeft(left); },
      setAnnotations(next) { annotations = next; view.setLineAnnotations(next); },
      setSelectedLines(selection) { view.setSelectedLines(selection); },
      destroy() { view.cleanUp(); virtualizer.cleanUp(); },
    };
  },
};
