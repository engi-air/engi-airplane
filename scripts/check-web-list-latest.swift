// List summaries show the latest message while chats retain their complete history.
import AppKit
import WebKit

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let web = WKWebView(frame: NSRect(x: 0, y: 0, width: 460, height: 844))
let window = NSWindow(contentRect: web.frame, styleMask: .borderless, backing: .buffered, defer: false)
window.contentView = web

final class Check: NSObject, WKNavigationDelegate {
    func webView(_ web: WKWebView, didFinish navigation: WKNavigation!) {
        web.callAsyncJavaScript("""
        const pause = () => new Promise(resolve => setTimeout(resolve, 80));
        const assert = (condition, message) => { if (!condition) throw Error(message); };
        const root = document.getElementById('engi-ui-preview');window.engi.destroy();
        window.engi = window.EngiMonitor.mount(root, () => true, {preview:true});
        const saved = (id, text) => ({id,role:'agent',html:'<p>'+text+'</p>'});
        const data = {sessions:[{id:'active',title:'Active',pullRequest:{pull_request:{number:123,url:'https://github.com/example/repo/pull/123',title:'Example',new_comments:true,review:'waiting',draft:true,ci:'success'}},status:'idle',expanded:true,authoritative:true,
          history:{messages:[saved('old','Old saved'),saved('middle','Middle saved')],exhausted:true,show:true},
          activities:[{...saved('new','Newest live'),type:'message',startedAt:'2026-12-03T00:00:00Z'}]}],
          repositoryEntries:[{id:'saved',title:'Saved',kind:'resume',directory:'/demo',savedSession:{id:'saved-thread'},
            worktree:{available:true},history:{messages:[saved('s1','Saved first'),saved('s2','Saved latest')],exhausted:true}}],usage:[]};
        window.engi.setSnapshot(data);await pause();
        const active = root.querySelector('.engi-list [data-session="active"]');
        const assertSummary = (card, text) => {
          assert(card.querySelectorAll('.engi-message').length === 1 && card.querySelector('.engi-message').textContent.includes(text), 'List card is not latest-only');
          assert(!card.querySelector('.engi-message-controls,.engi-history-previous,.engi-only-latest'), 'History controls remain in the list');
          assert(getComputedStyle(card,'::before').display === 'none', 'List timeline remains visible');
        };
        assertSummary(active, 'Newest live');
        assert(!active.querySelector('[data-pr-comments],.engi-open-pr'), 'List PR indicators retain comments or hidden shortcut');
        assert(getComputedStyle(active.querySelector('.engi-header-pr-status')).columnGap === '4px', 'List PR indicators are not compact');
        data.sessions[0].activities.push({...saved('newer','Newest update'),type:'message',startedAt:'2026-12-03T00:01:00Z'});
        window.engi.setSnapshot(data);await pause();assertSummary(active, 'Newest update');
        active.querySelector('[data-command="session"]').click();await pause();
        assert(!active.querySelector('[data-pr-comments],.engi-open-pr'), 'Chat PR indicators retain comments or PR shortcut');
        assert(active.querySelectorAll('.engi-message').length === 4, 'Opening chat lost its saved history');
        active.querySelector('[data-command="session-back"]').click();await pause();assertSummary(active, 'Newest update');
        const repository = root.querySelector('.engi-repository-entries [data-session="saved"]');
        repository.querySelector('.engi-open').click();await pause();assertSummary(repository, 'Saved latest');
        for (const [type,x] of [['touchstart',180],['touchmove',80],['touchend',80]]) {
          const point = {identifier:1,clientX:x,clientY:200};
          const event = new Event(type,{bubbles:true,cancelable:true});
          Object.defineProperties(event,{touches:{value:type === 'touchend' ? [] : [point]},changedTouches:{value:[point]}});
          repository.dispatchEvent(event);
        }
        for (let attempt = 0; attempt < 50 && root.classList.contains('engi-page-turning'); attempt++) await new Promise(resolve => setTimeout(resolve, 20));
        await pause();
        assert(repository.querySelectorAll('.engi-message').length === 2, 'Saved chat lost full history');
        repository.querySelector('[data-command="session-back"]').click();await pause();assertSummary(repository, 'Saved latest');
        data.sessions[0].pullRequest = {pull_request:null,loading:false,local_changes:true,local_diff:{added:7,removed:2}};
        window.engi.setSnapshot(data);await pause();
        const localRow = root.querySelector('.engi-list [data-session="active"]');
        const diff = () => localRow.querySelector('.engi-header-pr-status .engi-pr-diff');
        assert(diff()?.textContent.includes('+7') && diff().textContent.includes('−2'), 'Local changes without a PR are missing from the list');
        assert(!localRow.querySelector('.engi-pr-number') && !localRow.textContent.includes('Pull request unavailable'), 'Local-only changes create a fake PR');
        localRow.querySelector('[data-command="session"]').click();await pause();
        assert(diff()?.getClientRects().length, 'Local changes without a PR are missing from chat');
        data.sessions[0].pullRequest.local_changes = false;
        window.engi.setSnapshot(data);await pause();
        assert(!diff(), 'Committing local-only changes did not clear the indicator');
        return 'PASS: latest-only active/saved list cards, no timeline or history controls, live updates and full chat history';
        """, arguments: [:], in: nil, in: .page) { result in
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
DispatchQueue.main.asyncAfter(deadline: .now() + 25) { print("Timed out"); exit(1) }
app.run()
