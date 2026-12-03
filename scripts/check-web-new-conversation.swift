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
        const pause=()=>new Promise(resolve=>setTimeout(resolve,220));
        const assert=(condition,message)=>{if(!condition)throw Error(message);};
        const root=document.getElementById('engi-ui-preview');window.engi.destroy();
        const events=[];
        window.engi=window.EngiMonitor.mount(root,async event=>{
          events.push(event);
          if(event.setting?.action==='repository_suggestions')return {paths:['/work/new-project']};
          if(event.setting?.action==='new_conversation')return {session:'codex:fresh'};
          return true;
        },{live:true,settings:false});
        const old={id:'codex:old',title:'Existing',app:'Engi',appId:'engi',status:'idle',authoritative:true,expanded:true,activities:[],history:{messages:[],exhausted:true}};
        window.engi.setSnapshot({sessions:[old],usage:[]});
        root.querySelector('.engi-repository-filter-trigger').click();
        root.querySelector('[data-command="new-conversation"]').click();await pause();
        const dialog=root.querySelector('.engi-new-conversation');
        assert(!root.querySelector('.engi-session-controls [data-command="new-conversation"]'),'New remains in the footer');
        assert(root.querySelector('.engi-repository-filter-popup').hidden,'New did not close the repository menu');
        assert(root.querySelector('.engi-repository-filter-actions').lastElementChild.dataset.command==='new-conversation','New is not after Reset/Apply');
        assert(dialog.open&&dialog.textContent.includes('Choose a folder'),'New did not open folder selection');
        assert(!events.some(event=>event.setting?.action==='new_conversation'),'Opening the picker created a conversation');
        dialog.querySelector('[data-new-cancel]').click();assert(!dialog.open,'Cancel did not close the picker');
        root.querySelector('.engi-repository-filter-trigger').click();
        root.querySelector('[data-command="new-conversation"]').click();await pause();
        dialog.querySelector('[data-new-folder]').click();await pause();
        const creates=events.filter(event=>event.setting?.action==='new_conversation');
        assert(creates.length===1&&creates[0].setting.directory==='/work/new-project','Folder selection did not create exactly one conversation');
        assert(!events.some(event=>event.type==='message'),'Folder selection submitted a prompt');
        window.engi.setSnapshot({sessions:[old,{...old,id:'codex:fresh',title:'new-project',fullDirectory:'/work/new-project'}],usage:[]});await pause();
        assert(window.engi.presentation().selectedSession==='codex:fresh','New conversation was not selected after observation');
        assert(root.querySelector('[data-session="codex:old"]'),'Existing conversation was removed');
        return 'PASS: New → folder selection → fresh chat; cancel and existing conversations preserved';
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
