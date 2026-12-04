// Component lifecycle and targeted mutations in a hidden WebKit view, using synthetic data.
import AppKit
import WebKit

let application = NSApplication.shared
application.setActivationPolicy(.prohibited)
let configuration = WKWebViewConfiguration()
configuration.websiteDataStore = .nonPersistent()
let webView = WKWebView(frame: NSRect(x: 0, y: 0, width: 460, height: 844), configuration: configuration)
let window = NSWindow(contentRect: webView.frame, styleMask: .borderless, backing: .buffered, defer: false)
window.contentView = webView
window.orderBack(nil)

final class Check: NSObject, WKNavigationDelegate {
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        webView.callAsyncJavaScript(#"""
        const pause = (ms = 200) => new Promise(resolve => setTimeout(resolve, ms));
        const assert = (condition, message) => {if (!condition) throw Error(message);};
        const errors = [];
        window.addEventListener('unhandledrejection', event => errors.push(String(event.reason)));
        const root = document.getElementById('engi-ui-preview');
        window.engi.destroy();
        const events = [];
        const patch = 'diff --git a/src/main.rs b/src/main.rs\nindex 1234567..abcdef0 100644\n--- a/src/main.rs\n+++ b/src/main.rs\n@@ -1,2 +1,2 @@\n-old\n+new\n context\n';
        let pending;
        const respond = async event => {
          events.push(event);
          if (event.type !== 'local_diff') return true;
          if (pending) return await pending;
          return {directory:'/work/project', files:[{path:'src/main.rs',status:'M'},{path:'src/new.py',status:'A'}],
            selected:event.file ? {path:event.file,patch,notice:null} : null};
        };
        window.engi = window.EngiMonitor.mount(root, respond, {live:true, settings:false});
        const source = {id:'codex:diff-test',title:'Changes',app:'Engi',appId:'engi',status:'idle',authoritative:true,
          activities:[],history:{messages:[],exhausted:true},directory:'/work/project',pullRequest:{local_changes:true,local_diff:{added:4025,removed:285},error:'GitHub unavailable'}};
        window.engi.setSnapshot({sessions:[source],usage:[]});
        root.querySelector('[data-command="session"]').click();
        await pause();
        assert(!root.textContent.includes('Pull request unavailable'), 'Local changes show an unavailable PR caption');
        const counts = root.querySelector('.engi-list .engi-pr-diff');
        assert(counts?.querySelector('.engi-pr-added').textContent === '+4025', 'Added line count is missing without a PR');
        assert(counts.querySelector('.engi-pr-removed').textContent === '−285', 'Removed line count is missing without a PR');
        assert(!counts.textContent.includes('Local changes'), 'Line counts still use the text placeholder');

        const button = root.querySelector('.engi-list [data-command="local-diff"]');
        assert(button && button.getClientRects().length, 'Dirty chat has no diff button');
        assert(!window.EngiDiffs, 'Pierre was loaded before opening a diff');
        button.click();
        const dialog = root.querySelector('.engi-diff-dialog');
        for (let index = 0; index < 60 && !dialog.querySelector('.engi-diff-code > diffs-container')?.shadowRoot; index++) await pause(100);
        assert(dialog.open, 'Diff dialog did not open');
        assert(!dialog.querySelector('[data-diff-directory]'), 'Diff header must not display the folder path');
        const closeButton = dialog.querySelector('[data-diff-close]');
        assert(document.activeElement !== closeButton, 'Close button receives automatic focus');
        const closeBox = closeButton.getBoundingClientRect(), dialogBox = dialog.getBoundingClientRect();
        assert(dialogBox.right - closeBox.right < 12 && closeBox.top - dialogBox.top < 12, 'Close button is too far from the corner');
        const headingRow=dialog.querySelector('.engi-diff-heading-row');
        const center = element => {const box=element.getBoundingClientRect();return box.top+box.height/2;};
        for (const control of [dialog.querySelector('[data-diff-refresh]'),dialog.querySelector('[data-diff-layout="split"]'),dialog.querySelector('[data-diff-expand-all]'),dialog.querySelector('[data-diff-options-toggle]')]) {
          assert(headingRow.contains(control) && Math.abs(center(control)-center(closeButton))<1, 'Diff controls must share the title and close-button row');
        }
        assert(dialog.querySelectorAll('[data-diff-file]').length === 2, 'File tree missing');
        const filesToggle = dialog.querySelector('[data-diff-files-toggle]');
        const fileTree = dialog.querySelector('.engi-diff-tree');
        assert(!fileTree.getClientRects().length, 'Compact file picker must start closed');
        assert(dialog.querySelector('.engi-diff-heading').getBoundingClientRect().height <= 36, 'Compact header is too tall');
        const toggleBox=dialog.querySelector('[data-diff-toggle="overflow"]').getBoundingClientRect();
        assert(toggleBox.width>toggleBox.height, 'Compact toggles must be oval');
        assert(dialog.querySelector('.engi-diff-scroll').getBoundingClientRect().width>=innerWidth-1, 'File tree still reserves compact diff width');
        filesToggle.click();
        assert(fileTree.getClientRects().length && filesToggle.getAttribute('aria-expanded')==='true', 'File picker did not open');
        dialog.querySelector('[data-diff-file="src/main.rs"]').click();
        assert(!fileTree.getClientRects().length, 'Selecting a file did not close the picker');
        filesToggle.click();
        dialog.dispatchEvent(new Event('cancel', {cancelable:true}));
        assert(dialog.open && !fileTree.getClientRects().length, 'Escape must close files before the diff');

        assert(events.some(event => event.file === 'src/main.rs'), 'First file was not loaded');
        await pause(500);
        const host = dialog.querySelector('.engi-diff-code > diffs-container');
        assert(host?.shadowRoot?.textContent.includes('new'), 'Pierre did not render the patch: ' + JSON.stringify({errors, html:host?.shadowRoot?.innerHTML.slice(-2200),notice:dialog.querySelector('.engi-diff-error').textContent,scroll:dialog.querySelector('.engi-diff-scroll').getBoundingClientRect().toJSON()}));
        assert(!host.shadowRoot.querySelector('script'), 'Patch rendered executable content');
        const catalog = window.EngiDiffs;
        assert(catalog.languages.length > 200 && catalog.themes.length > 50, 'Full catalogs missing');
        assert(!dialog.querySelector('[data-diff-option="language"]') && !dialog.querySelector('[data-diff-option="themeType"]'), 'Language and appearance controls must be removed');
        assert(dialog.querySelector('[data-diff-option="theme"] option[value="github-light"]'), 'GitHub light theme missing');
        assert([...dialog.querySelectorAll('select')].every(select=>select.hidden), 'Every diff dropdown must use the custom picker');
        const beforeOptions = events.filter(event => event.type === 'local_diff').length;
        dialog.querySelector('[data-diff-options-toggle]').click();
        const option = async (name, value) => {
          const control = dialog.querySelector(`[data-diff-option="${name}"]`);
          if (control.type === 'checkbox') control.checked = value; else control.value = value;
          control.dispatchEvent(new Event('change', {bubbles:true})); await pause(180);
        };
        const splitButton = dialog.querySelector('[data-diff-layout="split"]');
        const unifiedButton = dialog.querySelector('[data-diff-layout="unified"]');
        assert(dialog.querySelector('[data-diff-option="diffStyle"]').hidden && splitButton.querySelector('svg') && unifiedButton.querySelector('svg'), 'Layouts must be icon toggles');
        splitButton.click(); await pause(180);
        assert(splitButton.getAttribute('aria-pressed')==='true' && unifiedButton.getAttribute('aria-pressed')==='false', 'Layout icon selection is incorrect');
        splitButton.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowLeft',bubbles:true,cancelable:true})); await pause(180);
        assert(unifiedButton.getAttribute('aria-pressed')==='true' && host.shadowRoot.querySelector('pre').getAttribute('data-diff-type')==='single', 'Keyboard layout toggle failed: '+JSON.stringify({unified:unifiedButton.getAttribute('aria-pressed'),split:splitButton.getAttribute('aria-pressed'),value:dialog.querySelector('[data-diff-option="diffStyle"]').value,rendered:host.shadowRoot.querySelector('pre').getAttribute('data-diff-type')}));
        splitButton.click(); await pause(180);
        assert(host.shadowRoot.querySelector('pre').getAttribute('data-diff-type') === 'split', 'Side-by-side mode did not apply');
        const wrapIcon=dialog.querySelector('[data-diff-toggle="overflow"]');
        const numbersIcon=dialog.querySelector('[data-diff-toggle="disableLineNumbers"]');
        assert(dialog.querySelector('[data-diff-option="overflow"]').hidden && dialog.querySelector('[data-diff-option="disableLineNumbers"]').hidden && wrapIcon.querySelector('svg') && numbersIcon.querySelector('svg'), 'Wrap and line-number controls must be icon toggles');
        wrapIcon.click(); await pause(180);
        assert(wrapIcon.getAttribute('aria-pressed')==='true' && host.shadowRoot.querySelector('pre').getAttribute('data-overflow')==='wrap', 'Wrap icon did not enable wrapping');
        wrapIcon.click(); await pause(180);
        assert(wrapIcon.getAttribute('aria-pressed')==='false' && host.shadowRoot.querySelector('pre').getAttribute('data-overflow')==='scroll', 'Wrap icon did not disable wrapping');
        numbersIcon.click(); await pause(180);
        assert(numbersIcon.getAttribute('aria-pressed')==='false' && host.shadowRoot.querySelector('pre').hasAttribute('data-disable-line-numbers'), 'Number icon did not hide line numbers');
        numbersIcon.click(); await pause(180);
        assert(numbersIcon.getAttribute('aria-pressed')==='true' && !host.shadowRoot.querySelector('pre').hasAttribute('data-disable-line-numbers'), 'Number icon did not restore line numbers');
        await option('overflow', true);
        await option('disableLineNumbers', false);
        assert(host.shadowRoot.querySelector('pre').getAttribute('data-overflow') === 'wrap', 'Wrapping did not apply');
        assert(host.shadowRoot.querySelector('pre').hasAttribute('data-disable-line-numbers'), 'Line numbers did not hide');
        const themeTrigger = dialog.querySelector('[data-diff-select-trigger="theme"]');
        const themeMenu = dialog.querySelector('[data-diff-select-menu="theme"]');
        const appearance = () => getComputedStyle(host.shadowRoot.querySelector('pre')).backgroundColor;
        const hoverTheme = async value => {
          const row = themeMenu.querySelector(`[data-value="${value}"]`);
          row.dispatchEvent(new PointerEvent('pointerover',{bubbles:true,pointerType:'mouse'})); await pause(180);
        };
        const savedOptions = () => localStorage.getItem('engi.diffViewerOptions.v1');
        const committedTheme = dialog.querySelector('[data-diff-option="theme"]').value;
        const originalAppearance=appearance(), persistedBeforePreview=savedOptions();
        themeTrigger.click();
        assert(!themeMenu.hidden && themeMenu.querySelectorAll('[role="option"]').length>50, 'Theme preview menu has no catalog');
        const menuBounds=themeMenu.getBoundingClientRect(), modalBounds=dialog.getBoundingClientRect();
        assert(menuBounds.left>=modalBounds.left && menuBounds.right<=modalBounds.right && menuBounds.top>=modalBounds.top && menuBounds.bottom<=modalBounds.bottom, 'Theme preview menu is clipped by the dialog');
        await hoverTheme('github-light'); const lightPreview=appearance();
        await hoverTheme('github-dark');
        assert(appearance()!==lightPreview, 'Moving across theme options did not preview immediately');
        assert(savedOptions()===persistedBeforePreview && dialog.querySelector('[data-diff-option="theme"]').value===committedTheme, 'Hover persisted an uncommitted theme');
        for (const value of ['github-light','github-dark','github-light']) {
          themeMenu.querySelector(`[data-value="${value}"]`).dispatchEvent(new PointerEvent('pointerover',{bubbles:true,pointerType:'mouse'}));
        }
        await pause(180);
        assert(appearance()===lightPreview, 'Fast pointer movement left a stale theme preview');
        themeMenu.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true})); await pause(180);
        assert(themeMenu.hidden && dialog.open && appearance()===originalAppearance, 'Escape must restore the committed theme without closing the diff');
        themeTrigger.click(); await hoverTheme('github-light');
        dialog.querySelector('.engi-diff-heading').dispatchEvent(new PointerEvent('pointerdown',{bubbles:true})); await pause(180);
        assert(themeMenu.hidden && appearance()===originalAppearance, 'Clicking outside the menu did not undo preview');
        themeTrigger.click(); await hoverTheme('github-light');
        themeMenu.querySelector('[data-value="github-light"]').click(); await pause(180);
        assert(themeMenu.hidden && dialog.querySelector('[data-diff-option="theme"]').value==='github-light', 'Click did not commit the previewed theme');
        assert(JSON.parse(savedOptions()).options.theme==='github-light' && appearance()===lightPreview, 'Committed preview was not saved');
        themeTrigger.click();
        themeMenu.querySelector('[aria-selected="true"]').dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowUp',bubbles:true,cancelable:true})); await pause(180);
        assert(themeMenu.querySelector('[data-preview]'), 'Keyboard navigation did not preview themes');
        dialog.dispatchEvent(new Event('cancel',{cancelable:true})); await pause(180);
        assert(themeMenu.hidden && dialog.open && appearance()===lightPreview, 'Cancel must dismiss the theme menu and restore the saved theme');
        await option('theme', 'github-light');
        assert(getComputedStyle(dialog.querySelector('.engi-diff-scroll')).backgroundColor === getComputedStyle(host.shadowRoot.querySelector('pre')).backgroundColor, 'Theme background does not fill the diff panel');
        const inlineTrigger=dialog.querySelector('[data-diff-select-trigger="lineDiffType"]');
        inlineTrigger.click();
        const inlineMenu=dialog.querySelector('[data-diff-select-menu="lineDiffType"]');
        inlineMenu.querySelector('[data-value="char"]').click(); await pause(180);
        assert(dialog.querySelector('[data-diff-option="lineDiffType"]').value==='char' && inlineMenu.hidden, 'Custom inline-change picker failed');
        await option('diffIndicators', 'classic');
        await option('hunkSeparators', 'metadata');
        await option('disableBackground', false);
        await option('enableLineSelection', false);
        assert(host.shadowRoot.querySelector('pre').getAttribute('data-indicators') === 'classic', 'Indicators did not apply');
        assert(!host.shadowRoot.querySelector('pre').hasAttribute('data-background'), 'Background toggle did not apply');
        assert(!host.shadowRoot.querySelector('[data-error-message]'), 'Pierre rejected a view option');
        assert(events.filter(event => event.type === 'local_diff').length === beforeOptions, 'View options reloaded Git data');
        assert(host.shadowRoot.textContent.includes('new'), 'Options erased diff content');
        dialog.querySelector('[data-diff-file="src/new.py"]').click(); await pause(500);
        assert(dialog.querySelector('.engi-diff-file').dataset.path === 'src/new.py', 'File selection failed');
        assert(dialog.querySelector('.engi-diff-code > diffs-container')?.shadowRoot?.textContent.includes('new'), 'File selection detached the renderer');
        assert(!dialog.querySelector('[data-diff-title]') && !dialog.querySelector('[data-diff-source]'), 'Removed title/source controls are still present');
        assert(events.filter(event => event.type === 'local_diff').every(event => event.source === 'all'), 'Local changes must include staged and unstaged edits');
        const separator = dialog.querySelector('[role="separator"]');
        separator.dispatchEvent(new KeyboardEvent('keydown', {key:'ArrowRight',bubbles:true,cancelable:true}));
        const width = separator.getAttribute('aria-valuenow');
        dialog.querySelector('[data-diff-folder]').click();
        dialog.querySelector('[data-diff-close]').click();
        assert(!dialog.open, 'Close button failed');
        button.click(); await pause(500);
        assert(dialog.querySelector('.engi-diff-file').dataset.path === 'src/new.py', 'Selected file was lost');
        assert(dialog.querySelector('[data-diff-folder]').getAttribute('aria-expanded') === 'false', 'Collapsed tree state was lost');
        assert(separator.getAttribute('aria-valuenow') === width, 'Tree width was lost');
        assert(events.filter(event => event.type === 'local_diff').at(-1).source === 'all', 'Reopening did not use all changes');
        assert(dialog.querySelector('[data-diff-option="diffStyle"]').value === 'split', 'Layout was lost');
        assert(dialog.querySelector('[data-diff-option="theme"]').value === 'github-light', 'Theme was lost');
        assert(!dialog.querySelector('.engi-diff-options').hidden, 'Options panel state was lost');

        assert(dialog.querySelector('.engi-diff-code > diffs-container')?.shadowRoot?.textContent.includes('new'), 'Reopening detached the renderer');
        const count = events.filter(event => event.type === 'local_diff').length;
        window.engi.setSnapshot({sessions:[{...source,title:'Updated title'}],usage:[]}); await pause();
        assert(events.filter(event => event.type === 'local_diff').length === count, 'Snapshot caused a diff reload');
        const benchmarkScroll = document.createElement('div');
        benchmarkScroll.style.cssText = 'height:400px;width:650px;overflow:auto;position:fixed;inset:30px;background:#17151e';
        const benchmarkHost = document.createElement('div'); benchmarkScroll.append(benchmarkHost); dialog.append(benchmarkScroll);
        const benchmarkViewer = window.EngiDiffs.createViewer(benchmarkHost, benchmarkScroll);
        const lines = Array.from({length:5000}, (_, index) => '-old line ' + index + '\n+new line ' + index + '\n').join('');
        const largePatch = 'diff --git a/large.txt b/large.txt\n--- a/large.txt\n+++ b/large.txt\n@@ -1,5000 +1,5000 @@\n' + lines;
        const started = performance.now(); benchmarkViewer.render(largePatch);
        const renderTime = performance.now() - started;
        await pause(500);
        const rows = benchmarkHost.querySelector('diffs-container').shadowRoot.querySelectorAll('[data-line]').length;
        const totalHeight = benchmarkScroll.scrollHeight;
        assert(rows < 1500 && totalHeight > 50000, 'Large diff did not virtualize: '+JSON.stringify({rows,totalHeight}));
        benchmarkViewer.destroy(); benchmarkScroll.remove();
        dialog.querySelector('[data-diff-close]').click();
        window.engi.setSnapshot({sessions:[{...source,pullRequest:{local_changes:false}}],usage:[]}); await pause();
        assert(!root.querySelector('.engi-list [data-command="local-diff"]'), 'Clean chat retained diff button');
        window.engi.destroy();
        window.engi = window.EngiMonitor.mount(root, respond, {live:true, settings:false});
        window.engi.setSnapshot({sessions:[source],usage:[]});
        root.querySelector('[data-command="session"]').click(); await pause();
        root.querySelector('.engi-list [data-command="local-diff"]').click(); await pause(500);
        const restored = root.querySelector('.engi-diff-dialog');
        assert(restored.querySelector('[data-diff-option="theme"]').value === 'github-light', 'Reload lost theme');
        assert(restored.querySelector('[data-diff-option="diffStyle"]').value === 'split', 'Reload lost layout');
        assert(restored.querySelector('[data-diff-option="overflow"]').checked, 'Reload lost wrapping');
        assert(!restored.querySelector('[data-diff-option="disableLineNumbers"]').checked, 'Reload lost number preference');
        assert(restored.querySelector('.engi-diff-code > diffs-container')?.shadowRoot?.textContent.includes('new'), 'Restored viewer is empty');
        restored.querySelector('[data-diff-close]').click();
        assert(!errors.length, 'Viewer errors: ' + errors.join(';'));
        return 'PASS: hover/keyboard theme preview, commit/cancel and saved-theme restoration; full Pierre catalogs, live view controls, persistent context and dirty-only action. 10,000-line virtualized diff: '+renderTime.toFixed(1)+'ms render call, '+rows+' mounted lines, '+totalHeight+'px total height';
        """#, arguments: [:], in: nil, in: .page) { result in
            switch result {
            case .success(let value): print(value); exit(0)
            case .failure(let error): print(error); exit(1)
            }
        }
    }
}

let check = Check()
webView.navigationDelegate = check
let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
webView.loadFileURL(root.appendingPathComponent("src/web/index.html"), allowingReadAccessTo: root)
DispatchQueue.main.asyncAfter(deadline: .now() + 40) { print("Timed out"); exit(1) }
application.run()
