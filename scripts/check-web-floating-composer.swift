// Hidden WebKit fixture: floating composer clips the scroll surface along its lower contour.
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
 const data={animate:false,sessions:[{id:'chat',title:'Chat',app:'Test',status:'idle',authoritative:true,directory:'/demo',history:{messages:[],exhausted:true},activities:[{id:'reply',type:'message',role:'agent',html:Array.from({length:100},(_,i)=>'<p>Message line '+i+' with content near the floating composer.</p>').join(''),startedAt:'2026-12-01T10:00:00Z'}]}],usage:[]};
 window.engi=window.EngiMonitor.mount(root,()=>true,{preview:true});window.engi.setSnapshot(data);await pause(60);root.querySelector('[data-command="session"]').click();await pause(100);
 const body=root.querySelector('.engi-session-body'),form=root.querySelector('.engi-composer'),input=form.querySelector('textarea');
 const footer=root.querySelector('.engi-session-footer'),shortcut=footer.querySelector('.engi-scroll-latest');
 function checkContour() {
   const viewport=body.getBoundingClientRect(),panel=form.getBoundingClientRect();
   assert(viewport.bottom>panel.top+20,'Messages do not extend behind the floating composer');
   assert(getComputedStyle(body).clipPath.startsWith('path('),'Message viewport has no geometric clipping');
   assert(getComputedStyle(footer).pointerEvents==='none'&&getComputedStyle(form).pointerEvents==='auto','Transparent footer blocks interaction with messages');
   const hit=(x,y)=>{const node=document.elementFromPoint(x,y);return node===body||body.contains(node);};
   assert(hit(panel.left+1,panel.top+1),'Messages are rectangularly cut above the rounded panel: '+JSON.stringify({clip:getComputedStyle(body).clipPath,viewport:viewport.toJSON(),panel:panel.toJSON(),hit:document.elementFromPoint(panel.left+1,panel.top+1)?.outerHTML.slice(0,200)}));
   assert(!hit(panel.left+1,panel.bottom-1),'Messages leak through the lower rounded corner');
   assert(!hit(panel.left+panel.width/2,panel.bottom+2),'Messages leak below the panel');
   assert(body.querySelector('.engi-message').getBoundingClientRect().bottom<=panel.top,'Latest message is hidden behind the composer at the bottom');
 }
 assert(body.scrollHeight-body.clientHeight-body.scrollTop<=1,'Opening floating chat did not reach the bottom');
 checkContour();
 input.focus({preventScroll:true});await pause(60);
 const emptyTop=body.scrollTop,emptyHeight=form.getBoundingClientRect().height;
 input.value='x';input.dispatchEvent(new Event('input',{bubbles:true}));
 const firstTop=body.scrollTop,firstHeight=form.getBoundingClientRect().height;
 await pause(100);
 assert(Math.abs(firstHeight-emptyHeight)<=1,'First character temporarily resized the composer: '+JSON.stringify({emptyHeight,firstHeight,finalHeight:form.getBoundingClientRect().height}));
 assert(Math.abs(firstTop-emptyTop)<=1&&Math.abs(body.scrollTop-emptyTop)<=1,'First character moved the chat: '+JSON.stringify({emptyTop,firstTop,finalTop:body.scrollTop}));
 input.value='';input.dispatchEvent(new Event('input',{bubbles:true}));await pause(100);
 body.dispatchEvent(new WheelEvent('wheel',{deltaY:-250,bubbles:true}));body.scrollTop-=250;await pause(70);
 assert(!shortcut.hidden,'Scroll-to-bottom shortcut is missing away from the latest message');
 const readingTop=body.scrollTop;
 input.value='y';input.dispatchEvent(new Event('input',{bubbles:true}));
 assert(Math.abs(body.scrollTop-readingTop)<=1,'First character immediately moved the reading position');
 await pause(100);
 assert(Math.abs(body.scrollTop-readingTop)<=1,'First character moved the reading position after layout');
 input.value='';input.dispatchEvent(new Event('input',{bubbles:true}));await pause(70);
 const arrow=shortcut.getBoundingClientRect(),panel=form.getBoundingClientRect();
 assert(Math.abs(arrow.left+arrow.width/2-panel.left-panel.width/2)<=1&&arrow.bottom<panel.top,'Shortcut is not centered above the panel');
 shortcut.querySelector('button').click();await pause(60);checkContour();
 input.value='First line'+String.fromCharCode(10)+'Second line'+String.fromCharCode(10)+'Third line';input.dispatchEvent(new Event('input',{bubbles:true}));await pause(100);
 assert(input.getBoundingClientRect().height>44,'Multiline fixture did not grow');checkContour();
 input.value='';input.dispatchEvent(new Event('input',{bubbles:true}));await pause(100);checkContour();
 data.sessions[0].status='working';
 data.sessions[0].activities.push({id:'compact',type:'action',current:true,status:'running',text:'Compacting context…',startedAt:'2026-12-01T10:01:00Z'});
 window.engi.setSnapshot(data);await pause(100);
 const progress=body.querySelector('.engi-work-status');
 assert(progress?.textContent==='Compacting context…','Compaction status is missing from the chat');
 assert(progress.getBoundingClientRect().top>=body.getBoundingClientRect().top&&progress.getBoundingClientRect().bottom<=form.getBoundingClientRect().top,'Compaction status is hidden behind the composer');
 root.querySelector('[data-command="session-back"]').click();await pause(60);
 assert(body.style.clipPath==='','Leaving chat kept a viewport clip on the session list');
 return 'PASS: floating composer, lower rounded clipping, corner hit testing, latest visibility, multiline resizing and centered shortcut';
 """,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
