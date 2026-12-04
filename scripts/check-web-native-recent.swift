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

// Run write/read as separate processes with the same executable name.
let phase=CommandLine.arguments[3]
let backup=URL(fileURLWithPath:CommandLine.arguments[4])
let key="recentLaunchers.v1"
if phase == "write" {
    try (UserDefaults.standard.data(forKey:key) ?? Data()).write(to:backup)
    UserDefaults.standard.removeObject(forKey:key)
    UserDefaults.standard.synchronize()
}
func restoreDefaults() {
    if let previous=try? Data(contentsOf:backup), !previous.isEmpty {UserDefaults.standard.set(previous,forKey:key)}
    else {UserDefaults.standard.removeObject(forKey:key)}
    UserDefaults.standard.synchronize()
}
var host:UnsafeMutableRawPointer?
let emit:Emit={_,_,_ in true}
let initial=try JSONSerialization.data(withJSONObject:["sessions":[],"usage":[],"repositoryEntries":[],"settings":["applications":[]]])
let directory=Array(CommandLine.arguments[2].utf8)
host=directory.withUnsafeBufferPointer{path in initial.withUnsafeBytes{bytes in
    create(nil,emit,{_,_,_,_ in 0},{_,_,_ in nil},false,false,false,path.baseAddress,path.count,bytes.bindMemory(to:UInt8.self).baseAddress,initial.count)
}}
guard let host,let pointer=view(host) else{fatalError("Missing WebKit host")}
let surface=Unmanaged<NSView>.fromOpaque(pointer).takeUnretainedValue()
let window=NSWindow(contentRect:NSRect(x:0,y:0,width:460,height:844),styleMask:.borderless,backing:.buffered,defer:false)
window.contentView=surface
let web=surface.subviews.compactMap{$0 as? WKWebView}.first!
let entries:[[Any]]=[["/fixture/recent",[["path":"hello.py","args":["--name","two words"],"state":["extra":"--name 'two words'","enabled":["verbose":true],"values":["name":"two words"]]]]]]
let deadline=Date().addingTimeInterval(15)
var checking=false
Timer.scheduledTimer(withTimeInterval:0.1,repeats:true){timer in
    if checking{return}
    checking=true
    web.evaluateJavaScript("!!window.EngiNative"){value,error in
        guard value as? Bool == true else{
            checking=false
            if Date()>deadline {print("FAIL: WebKit did not initialize");exit(1)}
            return
        }
        timer.invalidate()
        let source=phase == "write" ? "window.webkit.messageHandlers.monitor.postMessage({native:'recent-launchers',value:entries}); return true;"
            : "const launch=window.EngiSavedRecentLaunchers?.find(entry=>entry[0]==='/fixture/recent')?.[1]?.[0]; return launch?.path==='hello.py' && launch.args[1]==='two words' && launch.state.enabled.verbose===true && launch.state.values.name==='two words';"
        web.callAsyncJavaScript(source,arguments:["entries":entries],in:nil,in:.page){result in
            DispatchQueue.main.asyncAfter(deadline:.now()+0.2){
                let success:Bool
                switch result {case .success(let value):success=value as? Bool == true;case .failure:success=false}
                let stored=UserDefaults.standard.data(forKey:key)
                let storedEntries=stored.flatMap{try? JSONSerialization.jsonObject(with:$0)} as? [[Any]]
                let storedOK=storedEntries?.first?.first as? String == "/fixture/recent"
                if phase == "read" {restoreDefaults()}
                destroy(host);window.contentView=nil
                if success && storedOK {print("PASS: native Recent \(phase) with saved arguments and form state");exit(0)}
                print("FAIL: native Recent \(phase)");exit(1)
            }
        }
    }
}
app.run()
