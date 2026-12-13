import AppKit
import WebKit

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let web = WKWebView(frame:NSRect(x:0,y:0,width:800,height:800))
let window = NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false)
window.contentView = web
final class Check: NSObject, WKNavigationDelegate {
    func webView(_ web: WKWebView, didFinish navigation: WKNavigation!) {
        web.callAsyncJavaScript("""
        const root = document.getElementById('engi-ui-preview');
        window.engi.destroy();
        Object.defineProperty(document, 'hidden', {value:false, configurable:true});
        window.engi = window.EngiMonitor.mount(root, () => Promise.resolve(true), {preview:true,observeChats:true});
        const session = (id, model) => ({id, title:id, directory:'/task', fullDirectory:'/task', app:'Test', status:'idle', model,
          authoritative:true, history:{messages:[],exhausted:true}, activities:[{id:'message-'+id,type:'message',role:'agent',
          startedAt:'2026-01-01T10:00:00Z',updatedAt:'2026-01-01T10:00:00Z',html:`<p>Message ${id}</p>`}]});
        const data = {sessions:[session('a','Model A'),session('b','Model B')],repositoryEntries:[],usage:[],agentNames:{a:'mentor',b:'coder'}};
        window.engi.setSnapshot(data);
        window.engi.restorePresentation({expanded:[],selectedSession:'a'});
        await new Promise(resolve => setTimeout(resolve, 150));
        if (root.classList.contains('engi-split-mode')) throw Error('Fixture is not compact');
        const chat = () => root.querySelector('.engi-list .engi-session:not([hidden])');
        const header = () => chat().querySelector('.engi-session-context [data-part="chat-agents"]');
        const rows = header()?.querySelectorAll('.engi-agent-row');
        if (rows?.length !== 2 || !header().textContent.includes('mentor') || !header().textContent.includes('coder') ||
            !header().textContent.includes('Model A') || !header().textContent.includes('Model B')) throw Error('Compact header does not show agent rows and models');
        if ([...rows].some(row => !row.querySelector('.engi-agent-status') || !row.querySelector('.engi-agent-rename')?.getClientRects().length)) throw Error('Compact header lacks status or edit button');
        const context = chat().querySelector('.engi-session-context');
        const body = chat().querySelector('.engi-session-body');
        const headerHeight = parseFloat(getComputedStyle(chat()).getPropertyValue('--engi-chat-header-height'));
        if (headerHeight + 1 < context.getBoundingClientRect().bottom - chat().querySelector('.engi-row').getBoundingClientRect().top || parseFloat(getComputedStyle(body).paddingTop) + 1 < headerHeight) throw Error('Chat content overlaps the expanded header');
        header().querySelector('[data-agent-session="b"]').click();
        await new Promise(resolve => setTimeout(resolve, 100));
        if (header().querySelector('[data-agent-session="b"]').getAttribute('aria-pressed') !== 'true' || !chat().textContent.includes('Message a') || !chat().textContent.includes('Message b')) throw Error('Switching agents from the compact header lost the shared chat');
        if (!chat().querySelector('.engi-session-footer [data-agent-session="a"]')) throw Error('Footer recipient chips disappeared');
        header().querySelector('[data-rename-agent="b"]').click();
        if (!root.querySelector('dialog:has([data-agent-name-form])')?.open) throw Error('Compact header edit button does not work');
        return 'PASS: compact agent header';
        """, arguments:[:], in:nil, in:.page) { result in
            switch result {
            case .success(let value): print(value); exit(0)
            case .failure(let error): print(error); exit(1)
            }
        }
    }
}
let check = Check()
web.navigationDelegate = check
let root = URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
