// Hidden WebKit fixture: unchanged snapshots preserve measured geometry.
import AppKit
import WebKit
let app=NSApplication.shared;app.setActivationPolicy(.prohibited)
let web=WKWebView(frame:NSRect(x:0,y:0,width:460,height:844))
let window=NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false);window.contentView=web
final class Check:NSObject,WKNavigationDelegate {
func webView(_ web:WKWebView,didFinish navigation:WKNavigation!) {
web.callAsyncJavaScript("""
const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
const root=document.getElementById('engi-ui-preview');window.engi.destroy();
let sizeUpdates=0;
window.engi=window.EngiMonitor.mount(root,event=>{if(event.type==='size')sizeUpdates++;}, {preview:true});
const data={animate:false,sessions:[{id:'stable',title:'Stable geometry',app:'Test',status:'working',expanded:true,directory:'/demo',branch:'main',activities:[{id:'reply',type:'message',role:'agent',html:'<p>Ready.</p>',startedAt:'2026-11-29T00:00:00Z'}]}],usage:[]};
window.engi.setSnapshot(data);await pause(150);
const records=[];
const observer=new MutationObserver(changes=>records.push(...changes.filter(change=>change.target.matches('.engi-session,.engi-row,.engi-message-dot,.engi-user-marker,.engi-backdrop,.engi-product'))));
observer.observe(root,{subtree:true,attributes:true,attributeFilter:['style']});
for(let i=0;i<5;i++)window.engi.setSnapshot(data);
await pause(150);observer.disconnect();
if(records.length)throw Error('Unchanged geometry was rewritten '+records.length+' times: '+records.map(record=>record.target.className).join(', '));
const configuration={detached:false,windowControlsInset:78,windowControlsCenterY:22};
window.engi.configure(configuration);await pause(150);
const previousSizeUpdates=sizeUpdates;
for(let i=0;i<5;i++)window.engi.configure(configuration);
await pause(150);
if(sizeUpdates!==previousSizeUpdates)throw Error('Unchanged window configuration triggered another layout');
const before=root.querySelector('.engi-messages').getBoundingClientRect().height;
data.sessions[0].activities[0].html='<p>'+('More content. '.repeat(150))+'</p>';
window.engi.setSnapshot(data);await pause(150);
if(root.querySelector('.engi-messages').getBoundingClientRect().height<=before)throw Error('Changed content did not update layout');
return 'PASS: unchanged snapshots preserve geometry; changed content still relayouts';
""",arguments:[:],in:nil,in:.page) { result in
switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}
}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
