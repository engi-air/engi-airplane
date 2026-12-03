// Initial disclosure and saved presentation must render without opening transitions.
import AppKit
import WebKit

let application = NSApplication.shared
application.setActivationPolicy(.prohibited)
let configuration = WKWebViewConfiguration()
configuration.websiteDataStore = .nonPersistent()
let width = Double(ProcessInfo.processInfo.environment["ENGI_AIRPLANE_PREVIEW_WIDTH"] ?? "460")!
let web = WKWebView(frame: NSRect(x: 0, y: 0, width: width, height: 844), configuration: configuration)
let window = NSWindow(contentRect: web.frame, styleMask: .borderless, backing: .buffered, defer: false)
window.contentView = web

final class Check: NSObject, WKNavigationDelegate {
    func webView(_ web: WKWebView, didFinish navigation: WKNavigation!) {
        web.callAsyncJavaScript("""
        const pause = milliseconds => new Promise(resolve => setTimeout(resolve, milliseconds));
        const assert = (condition, message) => { if (!condition) throw new Error(message); };
        if (remoteStyles) {
          await new Promise((resolve, reject) => {
            const stylesheet = document.createElement('link');
            stylesheet.rel = 'stylesheet';
            stylesheet.href = 'remote.css';
            stylesheet.onload = resolve;
            stylesheet.onerror = reject;
            document.head.append(stylesheet);
          });
        }
        const root = document.getElementById('engi-ui-preview');
        window.engi.destroy();
        window.engi = window.EngiMonitor.mount(root, () => {}, {settings: false, live: true});
        const session = (id, expanded) => ({
          id, title: id, app: 'Test', status: 'idle', expanded, authoritative: true,
          directory: '/fixture', history: {messages: []},
          activities: [{id: 'message', type: 'message', role: 'agent',
            html: '<p>' + 'Initial content. '.repeat(80) + '</p>'}],
        });
        const data = {version: '0.4.0+1906', sessions: [session('expanded', true), session('restored', false), session('lazy', false)], usage: []};
        const transitions = element => element.getAnimations({subtree: true})
          .filter(animation => 'transitionProperty' in animation);

        window.engi.setSnapshot(data);
        const name = root.querySelector('.engi-brand h1').getBoundingClientRect();
        const version = root.querySelector('.engi-version').getBoundingClientRect();
        assert(version.left >= name.right && version.top < name.bottom && version.bottom > name.top,
          'Version is not beside the application name');
        assert(root.scrollWidth <= root.clientWidth, 'Header caused horizontal overflow');
        const expanded = root.querySelector('[data-session="expanded"]');
        const restored = root.querySelector('[data-session="restored"]');
        assert(expanded.querySelector('.engi-detail').getBoundingClientRect().height > 100,
          'Initial expanded row did not have its final height');
        assert(transitions(expanded).length === 0, 'Initial expansion started a transition');
        restored.querySelector('.engi-detail').getBoundingClientRect();
        assert(!restored.querySelector('.engi-clip'), 'Collapsed row was not lazy');

        // Native checkpoints can arrive after the initial snapshot was applied.
        window.engi.restorePresentation({expanded: ['expanded', 'restored']});
        assert(restored.querySelector('.engi-detail').getBoundingClientRect().height > 100,
          'Saved expansion did not apply immediately');
        assert(transitions(restored).length === 0, 'Restoring saved expansion started a transition');
        await pause(140);
        assert(!root.classList.contains('engi-initial-render'), 'Initial suppression did not finish');
        assert(transitions(expanded).length === 0 && transitions(restored).length === 0,
          'Finishing initial render started a delayed opening transition');
        assert(parseFloat(getComputedStyle(expanded.querySelector('.engi-detail')).transitionDuration) > 0,
          'Disclosure transitions were disabled permanently');

        const lazy = root.querySelector('[data-session="lazy"]');
        const detail = lazy.querySelector('.engi-detail');
        detail.getBoundingClientRect();
        lazy.querySelector('.engi-open').click();
        detail.getBoundingClientRect();
        assert(lazy.querySelector('.engi-clip'), 'First user opening did not mount lazy content');
        assert(transitions(lazy).length > 0, 'First user opening lost its animation');
        // Hidden WebKit views can pause the document animation timeline.
        for (const animation of transitions(lazy)) animation.finish();
        assert(detail.getBoundingClientRect().height > 100, 'User opening did not finish');
        const input = lazy.querySelector('.engi-compose-input');
        input.value = 'Keep this draft';
        input.dispatchEvent(new Event('input', {bubbles: true}));

        // A later checkpoint is also an immediate restoration, not a user toggle.
        window.engi.restorePresentation({expanded: ['expanded', 'restored'], drafts: [['lazy', 'Keep this draft']]});
        assert(detail.getBoundingClientRect().height < 1, 'Restored collapse was animated');
        assert(transitions(lazy).length === 0, 'Late restoration left an active transition');
        await pause(140);
        lazy.querySelector('.engi-open').click();
        detail.getBoundingClientRect();
        assert(transitions(lazy).length > 0, 'User animation did not resume after late restoration');
        assert(lazy.querySelector('.engi-compose-input') === input && input.value === 'Keep this draft',
          'Restoration replaced lazy content or lost its draft');

        const release = {version: '0.5.0', url: 'https://github.com/melsomino/engi-airplane/releases/tag/v0.5.0'};
        window.engi.setSnapshot({...data, versions: {current: data.version, available: release}});
        const installedVersion = root.querySelector('.engi-version');
        const update = root.querySelector('.engi-update-link');
        assert(installedVersion.getClientRects().length && !installedVersion.hidden && installedVersion.textContent === data.version,
          'Available update hid the installed version');
        assert(!update.hidden && update.href === release.url && update.getAttribute('aria-label').includes(release.version),
          'Update indicator lost its destination or accessible version');
        assert(installedVersion.getBoundingClientRect().right <= root.querySelector('.engi-tools').getBoundingClientRect().left,
          'Installed version overlaps the toolbar');
        assert(root.scrollWidth <= root.clientWidth, 'Update indicator caused horizontal overflow');
        window.engi.setSnapshot(data);
        assert(!installedVersion.hidden && update.hidden && !update.hasAttribute('href'),
          'Clearing available update did not preserve the installed version');
        window.engi.destroy();
        assert(!root.classList.contains('engi-initial-render'), 'Destroy left initial-render state behind');
        return 'PASS: immediate initial and restored disclosure, lazy content, later user animations and draft retention';
        """, arguments: ["remoteStyles": ProcessInfo.processInfo.environment["ENGI_AIRPLANE_REMOTE_STYLES"] == "1"], in: nil, in: .page) { result in
            switch result {
            case .success(let value): print(value); exit(0)
            case .failure(let error): print(error); exit(1)
            }
        }
    }
}

let check = Check()
web.navigationDelegate = check
let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"), allowingReadAccessTo: root)
DispatchQueue.main.asyncAfter(deadline: .now() + 20) { print("Timed out"); exit(1) }
application.run()
