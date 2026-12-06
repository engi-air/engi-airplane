// Isolated in-process WKWebView window bridge check. No resident or user data.
import AppKit
import WebKit
import Darwin
let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
typealias Emit = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> Bool
typealias Markdown = @convention(c) (UnsafePointer<UInt8>?, Int, UnsafeMutablePointer<UInt8>?, Int) -> Int
typealias Image = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> UnsafeMutableRawPointer?
typealias Create = @convention(c) (UnsafeMutableRawPointer?, Emit, Markdown, Image, Bool, Bool, Bool, UnsafePointer<UInt8>?, Int, UnsafePointer<UInt8>?, Int) -> UnsafeMutableRawPointer?
typealias View = @convention(c) (UnsafeMutableRawPointer?) -> UnsafeMutableRawPointer?
typealias Update = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> Void
typealias Destroy = @convention(c) (UnsafeMutableRawPointer?) -> Void
let image = dlopen(CommandLine.arguments[1], RTLD_NOW|RTLD_LOCAL)!
func symbol<T>(_ name: String, _: T.Type) -> T { unsafeBitCast(dlsym(image,name)!,to:T.self) }
let create = symbol("engi_webkit_create",Create.self), view = symbol("engi_webkit_view",View.self)
let update = symbol("engi_webkit_update",Update.self), destroy = symbol("engi_webkit_destroy",Destroy.self)
let fixtureDirectory=FileManager.default.temporaryDirectory.appendingPathComponent("engi-wk-reload-"+UUID().uuidString)
try FileManager.default.createDirectory(at:fixtureDirectory,withIntermediateDirectories:true)
for name in [
    "index.html", "monitor.css", "monitor.js", "settings.js", "remote.css", "native.css", "native.js",
    "components/core.js",
    "components/model.js",
    "components/message.js",
    "components/composer.js",
    "components/approval.js",
    "components/pull-request.js",
    "components/overview.js",
    "components/repository.js",
    "components/session-header.js",
    "components/session-content.js",
    "components/chat.js",
    "components/session-summary.js",
    "components/pull-request-view.js",
    "components/run.js",
    "components/diff-dialog.js",
    "components/agent.js",
    "components/right-panel.js",
    "components/script-options.js",
    "components/terminal.js",
    "vendor/xterm.js",
    "vendor/xterm.css",
    "vendor/addon-fit.js",
    "components/session.js",
    "components/usage.js",
] {
    let destination = fixtureDirectory.appendingPathComponent(name)
    try FileManager.default.createDirectory(
        at: destination.deletingLastPathComponent(), withIntermediateDirectories: true)
    try FileManager.default.copyItem(
        at: URL(fileURLWithPath: CommandLine.arguments[2]).appendingPathComponent(name),
        to: destination)
}

var reloadChecked=false
func checkReload(_ web:WKWebView,_ window:NSWindow){
    let css=fixtureDirectory.appendingPathComponent("native.css")
    let original=try! String(contentsOf:css,encoding:.utf8)
    try! (original+"\n:root{--engi-forced-reload-test:refreshed;}\n").write(to:css,atomically:true,encoding:.utf8)
    web.evaluateJavaScript("window.__reloadFixture='old-document'") { _,_ in
        let data=try! JSONSerialization.data(withJSONObject:["delta":true,"baseRevision":2,"revision":3,"frontendReload":1,"sessions":[]])
        data.withUnsafeBytes{update(host,$0.bindMemory(to:UInt8.self).baseAddress,data.count)}
        Timer.scheduledTimer(withTimeInterval:0.1,repeats:true){timer in
            guard !reloadChecked else{timer.invalidate();return}
            web.evaluateJavaScript("!window.__reloadFixture && getComputedStyle(document.documentElement).getPropertyValue('--engi-forced-reload-test').trim()==='refreshed' && !!window.engi && window.engi.presentation().drafts.some(item=>item[0]==='fixture'&&item[1]==='Keep this draft')") { value,_ in
                guard !reloadChecked,value as? Bool == true else{return}
                reloadChecked=true;timer.invalidate();destroy(host);window.contentView=nil
                try? FileManager.default.removeItem(at:fixtureDirectory);print("PASS: checkpoint, sparse diff, node identity, drafts, settings, pin, resync and forced reload loading fresh CSS and retaining draft");exit(0)
            }
        }
    }
}
var host: UnsafeMutableRawPointer?
var received = [[String:Any]]()
let emit: Emit = { _, bytes, count in
    guard let bytes, let value=(try? JSONSerialization.jsonObject(with:Data(bytes:bytes,count:count))) as? [String:Any] else{return false}
    received.append(value)
    DispatchQueue.main.async {
        guard let host, let id=value["id"] else{return}
        let reply=try! JSONSerialization.data(withJSONObject:["reply":id,"value":true])
        reply.withUnsafeBytes { update(host,$0.bindMemory(to:UInt8.self).baseAddress,reply.count) }
    }
    return true
}
let state: [String:Any] = ["revision":1,"sessions":[["id":"fixture","title":"WebKit fixture","app":"VS Code","status":"idle","expanded":true,"authoritative":true,"activities":[["id":"message","type":"message","role":"agent","html":"<p>Fixture message</p>","startedAt":"2026-01-01T00:00:00Z"]]]],"usage":[],"repositoryEntries":[],"version":"0.4.0","animate":true,"settings":["applications":[],"capabilities":[:]]]
let initial = try! JSONSerialization.data(withJSONObject:state)
let directory = Array(fixtureDirectory.path.utf8)
host = directory.withUnsafeBufferPointer { path in initial.withUnsafeBytes { create(nil,emit,{_,_,_,_ in 0},{_,_,_ in nil},false,false,true,path.baseAddress,directory.count,$0.bindMemory(to:UInt8.self).baseAddress,initial.count) } }
let surface = Unmanaged<NSView>.fromOpaque(view(host)!).takeUnretainedValue()
let content = symbol("engi_webkit_content",View.self)
let web = Unmanaged<WKWebView>.fromOpaque(content(host)!).takeUnretainedValue()
let window = NSWindow(contentRect:NSRect(x:0,y:0,width:620,height:800),styleMask:.borderless,backing:.buffered,defer:false)
window.contentView = surface
window.initialFirstResponder = surface
precondition(surface.acceptsFirstResponder, "Menu surface must accept neutral keyboard focus")
precondition(window.makeFirstResponder(surface), "Menu surface refused initial focus")
let end = Date(timeIntervalSinceNow:30)
var started=false
Timer.scheduledTimer(withTimeInterval:0.05,repeats:true) { timer in
    if !started {
        web.evaluateJavaScript("!!document.querySelector('.engi-session')") { result,error in
            guard !started,result as? Bool == true else{return};started=true
            // Production prepares the first responder after measuring the ready page.
            precondition(window.makeFirstResponder(surface), "Menu surface refused opening focus")
            web.callAsyncJavaScript("""
            const pause=ms=>new Promise(r=>setTimeout(r,ms));
            const assert=(value,message)=>{if(!value)throw Error(message);};
            const row=document.querySelector('.engi-session'), title=row.querySelector('.engi-open');
            assert(title.textContent.includes('WebKit fixture'),'Checkpoint did not render');
            if (title.getAttribute('aria-expanded') === 'false') title.click(); await pause(80);
            let input=row.querySelector('.engi-compose-input');
            assert(input, 'Missing composer');
            assert(document.activeElement !== input, 'Menu automatically focused the message editor');
            input.focus();
            assert(document.activeElement === input, 'Explicit editor focus stopped working');
            input.value = 'Keep this draft';
            input.dispatchEvent(new Event('input', {bubbles: true}));
            const saved=window.engi.presentation();assert(saved.drafts[0][1]==='Keep this draft','Missing draft preservation');
            window.EngiNative.update({delta:true,baseRevision:1,revision:2,sessions:[{id:'fixture',fields:{title:'Updated by diff'}}]});
            assert(document.querySelector('.engi-session')===row,'Diff replaced row');
            assert(row.querySelector('.engi-compose-input').value==='Keep this draft','Diff lost draft');
            assert(title.textContent.includes('Updated by diff'),'Sparse delta missing');
            document.querySelector('[data-command="preview-pin"]').click();
            await pause(80);
            window.EngiNative.update({delta:true,baseRevision:999,revision:1000,sessions:[]});
            await pause(80);
            assert(row.querySelector('.engi-compose-input').value==='Keep this draft','Mismatch lost draft');
            document.querySelector('[data-command="settings"]').click();
            assert(document.querySelector('.engi-settings-screen:not([hidden])'),'Settings did not open');
            return true;
            """,arguments:[:],in:nil,in:.page) { result in
                switch result {
                case .success:
                    guard received.contains(where:{($0["event"] as? [String:Any])?["type"] as? String == "pin"}),received.contains(where:{($0["event"] as? [String:Any])?["type"] as? String == "resync"}) else {print("FAIL: missing actor commands");exit(1)}
                    checkReload(web,window)
                case .failure(let error):print("FAIL: \(error)");destroy(host);exit(1)
                }
            }
        }
    }
    if Date()>end { print("FAIL: WebKit window did not become ready");destroy(host);exit(1) }
}
app.run()
