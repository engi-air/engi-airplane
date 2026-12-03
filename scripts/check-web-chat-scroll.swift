// Hidden WebKit fixture: bottom alignment survives layout changes without stealing user scroll.
import AppKit
import WebKit
let app=NSApplication.shared;app.setActivationPolicy(.prohibited)
let web=WKWebView(frame:NSRect(x:0,y:0,width:390,height:844))
let window=NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false);window.contentView=web
final class Check:NSObject,WKNavigationDelegate{
func webView(_ web:WKWebView,didFinish navigation:WKNavigation!){
web.callAsyncJavaScript("""
 const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
 const assert=(condition,message)=>{if(!condition)throw Error(message);};
 const root=document.getElementById('engi-ui-preview');window.engi.destroy();
 const data={animate:false,sessions:[{id:'chat',title:'Chat',app:'Test',status:'idle',authoritative:true,expanded:false,directory:'/demo',history:{messages:[],exhausted:true},activities:[{id:'latest',type:'message',role:'agent',startedAt:'2026-12-01T10:00:00Z',html:'<p>'+('Long message. '.repeat(800))+'</p>'}]}],usage:[]};
 window.engi=window.EngiMonitor.mount(root,()=>true,{preview:true});
 window.engi.setSnapshot(data);await pause(80);
 root.querySelector('[data-command="session"]').click();await pause(100);
 const body=root.querySelector('.engi-session-body'),footer=root.querySelector('.engi-session-footer');
 const distance=()=>body.scrollHeight-body.clientHeight-body.scrollTop;
 assert(distance()<=1,'Opening chat did not reach latest message: '+distance());
 footer.style.paddingBottom='120px';await pause(100);
 assert(distance()<=1,'Composer resize left chat above latest message: '+distance());
 body.dispatchEvent(new WheelEvent('wheel',{deltaY:-80,bubbles:true}));
 body.scrollTop-=80;await pause(80);
 const reading=body.scrollTop;
 window.engi.setSnapshot(data);await pause(80);
 assert(Math.abs(body.scrollTop-reading)<=1,'Unchanged snapshot jumped to bottom after user scroll');
 footer.style.paddingBottom='150px';await pause(80);
 assert(Math.abs(body.scrollTop-reading)<=1,'Composer resize moved a reading user');
 root.querySelector('[data-command="scroll-latest"]').click();await pause(60);
 const content=body.querySelector('.engi-message');
 const extra=document.createElement('p');extra.textContent='Late content '.repeat(60);content.append(extra);await pause(80);
 assert(distance()<=1,'Late content growth lost the bottom position: '+distance());
 window.engi.destroy();
 data.sessions[0].history={messages:[],exhausted:false};
 let requested=false;
 window.engi=window.EngiMonitor.mount(root,event=>{if(event.type==='history'){requested=true;data.sessions[0].history.loading=true;}return true;},{preview:true});
 window.engi.setSnapshot(data);await pause(60);
 root.querySelector('[data-command="session"]').click();await pause(80);
 assert(requested,'Opening chat did not request history');
 const loadingBody=root.querySelector('.engi-session-body');
 loadingBody.dispatchEvent(new WheelEvent('wheel',{deltaY:-80,bubbles:true}));loadingBody.scrollTop-=80;await pause(50);
 const topBefore=loadingBody.scrollTop;
 window.engi.setSnapshot(data);await pause(50);
 assert(Math.abs(loadingBody.scrollTop-topBefore)<=1,'Pending initial history kept forcing the reader to bottom');
 const last=loadingBody.querySelector('.engi-message'),anchorTop=last.getBoundingClientRect().top;
 data.sessions[0].history={messages:[{id:'older',role:'user',html:'<p>Earlier saved message</p>'}],loading:false,exhausted:true};
 window.engi.setSnapshot(data);await pause(80);
 assert(Math.abs(last.getBoundingClientRect().top-anchorTop)<=1,'Loaded history moved the reader after cancelling initial bottom');
 window.engi.destroy();
 data.sessions[0].status='working';
 data.sessions[0].history={messages:[],exhausted:true};
 data.sessions[0].activities=[
   {id:'short',type:'message',role:'agent',html:'<p>A short conversation after restart.</p>',startedAt:'2026-12-01T10:00:00Z'},
   {id:'action',type:'action',current:true,status:'running',text:'Compacting context…',startedAt:'2026-12-01T10:01:00Z'}
 ];
 window.engi=window.EngiMonitor.mount(root,()=>true,{preview:true});window.engi.setSnapshot(data);await pause(60);
 root.querySelector('[data-command="session"]').click();await pause(100);
 const shortBody=root.querySelector('.engi-session-body'),composer=root.querySelector('.engi-composer');
 const status=shortBody.querySelector('.engi-work-status');
 const gap=composer.getBoundingClientRect().top-status.getBoundingClientRect().bottom;
 assert(gap>=0&&gap<=32,'Short chat leaves a gap above the composer on opening: '+gap);
 data.sessions[0].history.loading=true;window.engi.setSnapshot(data);await pause(80);
 const loader=shortBody.querySelector('.engi-history-loading');
 assert(loader?.querySelector('.engi-send-spinner'),'Loading history has no spinner');
 const oldest=shortBody.querySelector('.engi-message');
 assert(loader.parentElement===oldest.parentElement&&loader.getBoundingClientRect().bottom<=oldest.getBoundingClientRect().top,'History spinner is not immediately before the oldest message');
 assert(oldest.getBoundingClientRect().top-loader.getBoundingClientRect().bottom<=32,'History spinner is detached from the oldest message');
 assert(composer.getBoundingClientRect().top-status.getBoundingClientRect().bottom<=32,'History spinner pulled short messages away from the composer');
 data.sessions[0].history.loading=false;window.engi.setSnapshot(data);await pause(80);
 assert(!shortBody.querySelector('.engi-history-loading'),'History spinner remained after loading');
 return 'PASS: initial chat bottom, short conversation alignment, history loading, composer resize and stable reading';
 """,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
