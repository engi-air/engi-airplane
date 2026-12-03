// Hidden WebKit fixture: inactive history loaders precede the oldest message in the transcript.
import AppKit
import WebKit
let app=NSApplication.shared;app.setActivationPolicy(.prohibited)
let web=WKWebView(frame:NSRect(x:0,y:0,width:1400,height:900))
let window=NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false);window.contentView=web
final class Check:NSObject,WKNavigationDelegate{
func webView(_ web:WKWebView,didFinish navigation:WKNavigation!){
web.callAsyncJavaScript("""
 const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
 const assert=(condition,message)=>{if(!condition)throw Error(message);};
 const root=document.getElementById('engi-ui-preview');window.engi.destroy();
 const data={sessions:[],usage:[],repositoryEntries:[{id:'saved',title:'Inactive conversation',kind:'resume',directory:'/demo/saved',savedSession:{id:'saved-thread'},worktree:{available:true},history:{messages:[],exhausted:false}}]};
 const requests=[];
 window.engi=window.EngiMonitor.mount(root,event=>{if(event.type==='history'){requests.push(event);return new Promise(()=>{});}return true;},{preview:true});
 window.engi.setSnapshot(data);await pause(100);
 const body=root.querySelector('.engi-list .engi-session-body');
 const spinner=()=>body.querySelector('.engi-history-loading .engi-send-spinner');
 assert(requests.length===1,'Inactive chat did not request history');
 assert(spinner(),'Inactive chat has no spinner while waiting for initial history');
 assert(spinner().getBoundingClientRect().top>=body.getBoundingClientRect().top,'Initial history spinner is outside viewport');
 data.repositoryEntries[0].history={messages:[{id:'saved-message',role:'agent',html:'<p>'+('Saved reply. '.repeat(1000))+'</p>'}],loading:false,exhausted:false};
 window.engi.setSnapshot(data);await pause(80);
 assert(!spinner(),'Inactive chat spinner remained after initial history');
 body.scrollTop=0;
 body.dispatchEvent(new WheelEvent('wheel',{deltaY:-80,bubbles:true}));await pause(80);
 assert(requests.length===2,'Inactive chat did not request older history');
 assert(spinner(),'Inactive chat has no spinner while paging history');
 const loader=spinner().parentElement,oldest=body.querySelector('.engi-message');
 assert(loader.parentElement===oldest.parentElement&&loader.getBoundingClientRect().bottom<=oldest.getBoundingClientRect().top,'Inactive history spinner is not before the oldest message');
 assert(getComputedStyle(loader).position==='static','History spinner is pinned outside the transcript');
 body.scrollTop=0;await pause(60);
 assert(spinner().getBoundingClientRect().top>=body.getBoundingClientRect().top,'History spinner cannot be reached by scrolling to the oldest message');
 window.engi.destroy();
 const entry=data.repositoryEntries[0];
 entry.history={messages:[{id:'last',role:'agent',html:'<p>Last saved reply</p>'}],loading:false,exhausted:false};
 let fills=0;
 window.engi=window.EngiMonitor.mount(root,event=>{
   if(event.type!=='history')return true;
   fills++;
   return new Promise(resolve=>setTimeout(()=>{
     entry.history.messages.unshift(...Array.from({length:5},(_,i)=>({id:'fill-'+fills+'-'+i,role:'agent',html:'<p>'+('Older saved reply. '.repeat(12))+'</p>'})));
     window.engi.setSnapshot(data);resolve(true);
   },30));
 },{preview:true});
 window.engi.setSnapshot(data);await pause(600);
 const filled=root.querySelector('.engi-list .engi-session-body');
 assert(fills>0,'Short saved chat waits for a scroll gesture instead of filling the viewport');
 assert(filled.scrollHeight>filled.clientHeight+1,'Automatic history stopped before filling the viewport');
 assert(filled.scrollHeight-filled.clientHeight-filled.scrollTop<=1,'Filling short history lost the latest message');
 const settled=fills;await pause(120);assert(fills===settled,'History kept loading after the viewport was filled');
 window.engi.destroy();
 entry.history={messages:[{id:'only',role:'agent',html:'<p>Complete short conversation</p>'}],loading:false,exhausted:true};
 let exhaustedRequests=0;
 window.engi=window.EngiMonitor.mount(root,event=>{if(event.type==='history')exhaustedRequests++;return true;},{preview:true});
 window.engi.setSnapshot(data);await pause(150);
 assert(exhaustedRequests===0,'Complete short history kept requesting pages');
 window.engi.destroy();
 const active={sessions:[{id:'active',title:'Active short chat',status:'idle',authoritative:true,directory:'/demo',history:{messages:[],exhausted:false},activities:[{id:'last',type:'message',role:'agent',html:'<p>Latest active reply</p>',startedAt:'2026-12-01T10:00:00Z'}]}],usage:[]};
 let activeFills=0;
 window.engi=window.EngiMonitor.mount(root,event=>{
   if(event.type!=='history')return true;
   activeFills++;
   return new Promise(resolve=>setTimeout(()=>{
     active.sessions[0].history.messages.unshift(...Array.from({length:5},(_,i)=>({id:'active-'+activeFills+'-'+i,role:'agent',html:'<p>'+('Older active reply. '.repeat(12))+'</p>'})));
     window.engi.setSnapshot(active);resolve(true);
   },30));
 },{preview:true});
 window.engi.setSnapshot(active);await pause(600);
 const activeBody=root.querySelector('.engi-list .engi-session-body');
 assert(activeFills>1&&activeBody.scrollHeight>activeBody.clientHeight+1,'Active chat did not continue filling its short history');
 return 'PASS: history spinners, active/inactive viewport filling and exhaustion guard';
 """,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
