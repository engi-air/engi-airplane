// Exercise the production browser transport with deterministic HTTP/WebSocket failures.
import AppKit
import WebKit
let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let configuration = WKWebViewConfiguration()
configuration.websiteDataStore = .nonPersistent()
let web = WKWebView(frame: NSRect(x: 0, y: 0, width: 390, height: 844), configuration: configuration)
let window = NSWindow(contentRect: web.frame, styleMask: .borderless, backing: .buffered, defer: false)
window.contentView = web
let source = try String(contentsOfFile: "src/web/remote.js", encoding: .utf8)
final class Check: NSObject, WKNavigationDelegate {
    func webView(_ web: WKWebView, didFinish navigation: WKNavigation!) {
        web.callAsyncJavaScript("""
        const realTimeout=window.setTimeout.bind(window),pause=ms=>new Promise(resolve=>realTimeout(resolve,ms));
        const assert=(condition,message)=>{if(!condition)throw Error(message);};
        const until=async condition=>{for(let i=0;i<100&&!condition();i++)await pause(20);};
        window.setTimeout=(callback,delay,...args)=>realTimeout(callback,delay===2000||delay===3000?5:delay===15000?60:delay,...args);
        let fetchMode='fail',socketMode='fail',requests=0;
        const sockets=[],state={sessions:[],usage:[],revision:1};
        window.fetch=async (_url,options)=>{
          requests++;
          if(fetchMode==='fail')throw Error('Network unavailable');
          if(fetchMode==='hang')return await new Promise((resolve,reject)=>options.signal.addEventListener('abort',()=>reject(Error('Timed out'))));
          if(fetchMode==='unauthorized')return {status:401,ok:false,json:async()=>({error:'Pair again'})};
          return {status:200,ok:true,json:async()=>state};
        };
        window.WebSocket=class {
          static OPEN=1;
          constructor(){this.readyState=0;sockets.push(this);if(socketMode==='hang')return;realTimeout(()=>{if(socketMode==='fail'){this.close();return;}this.readyState=1;this.onopen?.();this.onmessage?.({data:JSON.stringify(state)});},1);}
          send(){}
          close(){if(this.readyState===3)return;this.readyState=3;this.onclose?.();}
        };
        window.EngiStream=class {receive(message){return message;}};
        window.EngiMonitor={mount(){return {setSnapshot(){},messageResult(){}};}};
        (0,eval)(source);
        const dialog=document.getElementById('engi-reconnect-dialog');
        await pause(100);
        assert(dialog.open&&requests===3,'Three failed HTTP attempts must pause');
        document.dispatchEvent(new Event('visibilitychange'));await pause(40);
        assert(requests===3,'Visibility changes bypassed paused retries');
        const buttons=dialog.querySelectorAll('button');
        assert(buttons[1].textContent==='Reload page','Reload choice missing');
        fetchMode='good';socketMode='fail';buttons[0].click();await pause(100);
        assert(dialog.open&&requests===6&&sockets.length===3,'Failed WebSocket attempts must count after HTTP succeeds');
        socketMode='good';buttons[0].click();await pause(30);
        assert(!dialog.open&&requests===7,'Continue must reconnect successfully');
        socketMode='fail';sockets.at(-1).close();await pause(100);
        assert(dialog.open&&requests===10,'Success must reset failures; a healthy disconnect is not a failed attempt');
        socketMode='hang';buttons[0].click();await until(()=>dialog.open);
        assert(dialog.open&&requests===13,'Stalled WebSocket attempts must time out');
        fetchMode='hang';buttons[0].click();await until(()=>dialog.open);
        assert(dialog.open&&requests===16,'Stalled HTTP attempts must time out: requests='+requests+' dialog='+dialog.open);
        fetchMode='unauthorized';buttons[0].click();await pause(100);
        assert(!dialog.open&&requests===17&&!document.getElementById('engi-remote-gate').hidden,'Expired pairing must use its existing gate without repeated retries');
        return 'PASS: HTTP and WebSocket failures, timeouts, pause, continue, successful reset, visibility and expired pairing';
        """, arguments: ["source": source], in: nil, in: .page) { result in
            switch result {
            case .success(let value): print(value); exit(0)
            case .failure(let error): print("FAIL \(error)"); exit(1)
            }
        }
    }
}
let check = Check()
web.navigationDelegate = check
web.loadHTMLString("<html><body><main id='engi-ui-preview'><button data-command='quit'>Disconnect</button></main></body></html>", baseURL: URL(string: "https://monitor.example/"))
DispatchQueue.main.asyncAfter(deadline: .now() + 15) { print("Timed out"); exit(1) }
app.run()
