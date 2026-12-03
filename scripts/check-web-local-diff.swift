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
        assert(dialog.querySelectorAll('[data-diff-file]').length === 2, 'File tree missing');
        assert(events.some(event => event.file === 'src/main.rs'), 'First file was not loaded');
        await pause(500);
        const host = dialog.querySelector('.engi-diff-code > diffs-container');
        assert(host?.shadowRoot?.textContent.includes('new'), 'Pierre did not render the patch: ' + JSON.stringify({errors, html:host?.shadowRoot?.innerHTML.slice(-2200),notice:dialog.querySelector('.engi-diff-error').textContent,scroll:dialog.querySelector('.engi-diff-scroll').getBoundingClientRect().toJSON()}));
        assert(!host.shadowRoot.querySelector('script'), 'Patch rendered executable content');
        const catalog = window.EngiDiffs;
        assert(catalog.languages.length > 200 && catalog.themes.length > 50, 'Full catalogs missing');
        assert(dialog.querySelector('[data-diff-option="language"] option[value="cpp"]'), 'C++ language missing');
        assert(dialog.querySelector('[data-diff-option="theme"] option[value="github-light"]'), 'GitHub light theme missing');
        const beforeOptions = events.filter(event => event.type === 'local_diff').length;
        dialog.querySelector('[data-diff-options-toggle]').click();
        const option = async (name, value) => {
          const control = dialog.querySelector(`[data-diff-option="${name}"]`);
          if (control.type === 'checkbox') control.checked = value; else control.value = value;
          control.dispatchEvent(new Event('change', {bubbles:true})); await pause(180);
        };
        await option('diffStyle', 'split');
        assert(host.shadowRoot.querySelector('pre').getAttribute('data-diff-type') === 'split', 'Side-by-side mode did not apply');
        await option('overflow', true);
        await option('disableLineNumbers', false);
        assert(host.shadowRoot.querySelector('pre').getAttribute('data-overflow') === 'wrap', 'Wrapping did not apply');
        assert(host.shadowRoot.querySelector('pre').hasAttribute('data-disable-line-numbers'), 'Line numbers did not hide');
        await option('theme', 'github-light');
        await option('language', 'cpp');
        assert(getComputedStyle(dialog.querySelector('.engi-diff-scroll')).backgroundColor === getComputedStyle(host.shadowRoot.querySelector('pre')).backgroundColor, 'Theme background does not fill the diff panel');
        await option('lineDiffType', 'char');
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
        assert(dialog.querySelector('[data-diff-path]').textContent === 'src/new.py', 'File selection failed');
        assert(dialog.querySelector('.engi-diff-code > diffs-container')?.shadowRoot?.textContent.includes('new'), 'File selection detached the renderer');
        const sourcePicker = dialog.querySelector('[data-diff-source]');
        sourcePicker.value = 'staged'; sourcePicker.dispatchEvent(new Event('change', {bubbles:true})); await pause(500);
        assert(events.filter(event => event.type === 'local_diff').at(-1).source === 'staged', 'Staged source was not requested');
        const separator = dialog.querySelector('[role="separator"]');
        separator.dispatchEvent(new KeyboardEvent('keydown', {key:'ArrowRight',bubbles:true,cancelable:true}));
        const width = separator.getAttribute('aria-valuenow');
        dialog.querySelector('[data-diff-folder]').click();
        dialog.querySelector('[data-diff-close]').click();
        assert(!dialog.open, 'Close button failed');
        button.click(); await pause(500);
        assert(dialog.querySelector('[data-diff-path]').textContent === 'src/new.py', 'Selected file was lost');
        assert(dialog.querySelector('[data-diff-folder]').getAttribute('aria-expanded') === 'false', 'Collapsed tree state was lost');
        assert(separator.getAttribute('aria-valuenow') === width, 'Tree width was lost');
        assert(sourcePicker.value === 'staged', 'Diff source was lost');
        assert(dialog.querySelector('[data-diff-option="diffStyle"]').value === 'split', 'Layout was lost');
        assert(dialog.querySelector('[data-diff-option="theme"]').value === 'github-light', 'Theme was lost');
        assert(dialog.querySelector('[data-diff-option="language"]').value === 'cpp', 'Language was lost');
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
        assert(restored.querySelector('[data-diff-option="language"]').value === 'cpp', 'Reload lost language');
        assert(restored.querySelector('[data-diff-option="diffStyle"]').value === 'split', 'Reload lost layout');
        assert(restored.querySelector('[data-diff-option="overflow"]').checked, 'Reload lost wrapping');
        assert(!restored.querySelector('[data-diff-option="disableLineNumbers"]').checked, 'Reload lost number preference');
        assert(restored.querySelector('.engi-diff-code > diffs-container')?.shadowRoot?.textContent.includes('new'), 'Restored viewer is empty');
        restored.querySelector('[data-diff-close]').click();
        assert(!errors.length, 'Viewer errors: ' + errors.join(';'));
        return 'PASS: full Pierre catalogs, live view controls, persistent context and dirty-only action. 10,000-line virtualized diff: '+renderTime.toFixed(1)+'ms render call, '+rows+' mounted lines, '+totalHeight+'px total height';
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
