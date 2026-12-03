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
        const pause=()=>new Promise(resolve=>setTimeout(resolve,80));
        const assert=(condition,message)=>{if(!condition)throw Error(message);};
        const root=document.getElementById('engi-ui-preview');
        window.engi.destroy();
        window.engi=window.EngiMonitor.mount(root,()=>true,{live:true,settings:false});
        const at=index=>`2026-12-03T10:00:0${index}.000Z`;
        const ghost={id:'monitor-auto-allow:old',type:'message',role:'user',text:'Question: Allowed once automatically.',html:'<p>Legacy automatic decision</p>',startedAt:at(9)};
        const agent=index=>({id:'agent:'+index,type:'message',role:'agent',html:`<p>Reply ${index}</p>`,startedAt:at(index)});
        const session={id:'one',title:'Chat',app:'Test',status:'idle',authoritative:true,expanded:true,
          activities:[agent(1),ghost],history:{messages:[agent(1),ghost],exhausted:true}};
        window.engi.setSnapshot({sessions:[session],usage:[]});
        root.querySelector('[data-command="session"]').click();await pause();
        for(const index of [2,3]){
          session.activities=[agent(index),ghost];
          session.history.messages=[agent(1),agent(index),ghost];
          window.engi.setSnapshot({sessions:[session],usage:[]});await pause();
          assert(!root.textContent.includes('Legacy automatic decision'),'Permission decision remained pinned below the conversation');
          assert(root.textContent.includes(`Reply ${index}`),'Latest agent reply disappeared');
        }
        return 'PASS: legacy automatic permission messages do not reappear across chat/history updates';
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
