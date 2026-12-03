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

final class Check: NSObject, WKNavigationDelegate {
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        webView.callAsyncJavaScript("""
        const pause = () => new Promise(resolve => setTimeout(resolve, 70));
        const assert = (condition, message) => { if (!condition) throw Error(message); };
        const root = document.getElementById('engi-ui-preview');
        window.engi.destroy();
        const commands=[];
        window.engi=window.EngiMonitor.mount(root, async event => {
          commands.push(event);
          if(event.type==='settings' && event.setting.action==='github') {
            if(event.setting.operation==='connect' && event.setting.token==='reject-token') throw Error('Token could not be verified');
            return {github:{connected:event.setting.operation!=='disconnect',login:'tester'}};
          }
          return {accepted:true};
        }, {live:true});
        window.engi.setSnapshot({version:'test',sessions:[],usage:[],settings:{
          repositories:[],applications:[],agents:[],animation:true,login:'Enabled',
          capabilities:{},telegram:{connected:false},github:{connected:false}
        }});
        root.querySelector('[data-command="settings"]').click();
        root.querySelector('[data-live-pane="integrations"]').click();
        await pause();
        const screen=root.querySelector('.engi-settings-screen');
        const field=()=>screen.querySelector('[data-live-secret="github"]');
        assert(field()?.type==='password','Missing password field for GitHub');
        assert(!commands.some(event=>event.setting?.action==='github'),'Opening settings imported credentials');
        const enter=value=>{field().value=value;field().dispatchEvent(new Event('input',{bubbles:true}));};
        enter('test-token');
        field().closest('form').dispatchEvent(new Event('submit',{bubbles:true,cancelable:true}));await pause();
        assert(commands.some(event=>event.setting?.action==='github'&&event.setting.operation==='connect'&&event.setting.token==='test-token'),'Connect did not route through settings');
        assert(screen.textContent.includes('@tester'),'Connection status missing');
        assert(field().value===''&&!screen.innerHTML.includes('test-token'),'Token remained in DOM after connecting');
        enter('reject-token');field().closest('form').dispatchEvent(new Event('submit',{bubbles:true,cancelable:true}));await pause();
        assert(screen.textContent.includes('Token could not be verified'),'Verification failure missing');
        assert(field().value==='reject-token','Failed token draft was lost');
        screen.querySelector('[data-live-action="github-import"]').click();await pause();
        assert(commands.some(event=>event.setting?.operation==='import'),'Explicit import missing');
        screen.querySelector('[data-live-action="github-disconnect"]').click();await pause();
        assert(!screen.querySelector('[data-live-action="github-disconnect"]'),'Disconnect did not update status');
        enter('unsaved-token');screen.querySelector('[data-live-action="back"]').click();
        assert(!field()||field().value==='','Closing settings retained token draft');
        return 'PASS: GitHub settings connect/import/disconnect, errors and secret clearing';
        """, arguments: [:], in: nil, in: .page) { result in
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
DispatchQueue.main.asyncAfter(deadline: .now() + 25) { print("Timed out"); exit(1) }
application.run()
