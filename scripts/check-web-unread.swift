// Hidden WebKit fixture: split summaries show unread messages beside unsent drafts.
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
 const root=document.getElementById('aam-ui-preview');window.aam.destroy();
 const message=(id,second,role='agent')=>({id,type:'message',role,html:'<p>'+id+'</p>',startedAt:'2026-12-01T10:00:'+String(second).padStart(2,'0')+'Z'});
 const data={animate:false,sessions:['a','b'].map(id=>({id,title:'Session '+id,app:'Test',status:'idle',authoritative:true,directory:'/demo',history:{messages:[],exhausted:true},activities:[message(id+'-initial',0)]})),usage:[]};
 const mount=()=>window.aam=window.AAMMonitor.mount(root,()=>true,{preview:true});
 mount();window.aam.setSnapshot(data);await pause(80);
 const rail=()=>root.querySelector('.aam-session-rail');
 const badge=id=>rail().querySelector('[data-session="'+id+'"] .aam-session-unread');
 const count=id=>Number(badge(id)?.querySelector('[data-unread-count]')?.textContent||0);
 const open=id=>rail().querySelector('[data-session="'+id+'"] .aam-open').click();
 assert(!badge('a')&&!badge('b'),'Initial snapshot was counted as unread');
 data.sessions[1].activities.push(message('b-one',1),message('own-input',2,'user'),message('b-two',3));
 window.aam.setSnapshot(data);await pause(40);
 assert(count('b')===2&&badge('b').querySelector('svg'),'Missing message icon or unread count');
 window.aam.setSnapshot(data);data.sessions[1].activities.at(-1).html='<p>Streaming changed text</p>';window.aam.setSnapshot(data);
 assert(count('b')===2,'Repeated snapshot or streaming text increased unread count');
 data.sessions[1].activities.unshift({...message('old-message',0),startedAt:'2026-11-30T10:00:00Z'});window.aam.setSnapshot(data);
 assert(count('b')===2,'Older messages were counted as new');
 open('b');await pause(50);assert(!badge('b'),'Opening chat did not reset its count');
 const input=root.querySelector('.aam-list [data-session="b"] .aam-compose-input');input.value='Unsent draft';input.dispatchEvent(new Event('input',{bubbles:true}));
 data.sessions[1].activities.push(message('visible-message',4));window.aam.setSnapshot(data);
 assert(!badge('b'),'Open chat accumulated unread messages');
 open('a');await pause(40);
 data.sessions[1].activities.push(message('b-three',5),message('b-four',6));window.aam.setSnapshot(data);await pause(40);
 assert(count('b')===2,'Leaving chat did not save its read boundary');
 const draft=rail().querySelector('[data-session="b"] .aam-session-draft');
 assert(draft&&badge('b'),'Draft and unread indicators do not coexist');
 const draftBox=draft.getBoundingClientRect(),badgeBox=badge('b').getBoundingClientRect();
 assert(badgeBox.left>=draftBox.right&&Math.abs(badgeBox.top+badgeBox.height/2-draftBox.top-draftBox.height/2)<=1,'Draft and unread indicators overlap or are misaligned');
 const presentation=window.aam.presentation();window.aam.destroy();mount();window.aam.setSnapshot(data);window.aam.restorePresentation(presentation);await pause(60);
 assert(count('b')===2,'Unread count did not survive restoring presentation');
 data.sessions[1].activities=data.sessions[1].activities.slice(-1);window.aam.setSnapshot(data);
 assert(count('b')===2,'A bounded activity window changed the count');
 data.sessions[1].activities.push(message('b-five',7));window.aam.setSnapshot(data);
 assert(count('b')===3,'New message after window eviction was missed');
 data.sessions[1].status='finished';data.sessions[1].completion=42;window.aam.setSnapshot(data);
 const finished=rail().querySelector('[data-session="b"] .aam-state[data-status="finished"]');
 if(!finished?.getClientRects().length)throw Error('Split summary lost the Finished indicator');
 assert(count('b')===3,'Finished status replaced the unread count');
 const nextIndicator=finished.closest('.aam-row').querySelector('.aam-session-draft,.aam-session-unread');
 const indicatorGap=nextIndicator.getBoundingClientRect().left-finished.getBoundingClientRect().right;
 assert(indicatorGap>=0&&indicatorGap<=8,'Finished is separated from the right-hand indicators: '+indicatorGap);
 finished.click();await pause(40);
 assert(!rail().querySelector('[data-session="b"] .aam-state[data-status="finished"]'),'Mark as seen did not clear Finished');
 assert(count('b')===3&&root.querySelector('.aam-list .aam-session:not([hidden])').dataset.session==='a','Mark as seen opened the chat or cleared unread messages');
 data.sessions[1].completion=43;window.aam.setSnapshot(data);
 assert(rail().querySelector('[data-session="b"] .aam-state[data-status="finished"]'),'A new completion did not restore Finished');
 open('b');await pause(40);assert(!badge('b'),'Reopening chat did not clear the badge');
 const stored=localStorage.getItem('aam.chatReadStates.v1');
 try {
   localStorage.removeItem('aam.chatReadStates.v1');window.aam.destroy();
   window.aam=window.AAMMonitor.mount(root,()=>true,{live:true});window.aam.setSnapshot(data);await pause(40);
   data.sessions[1].activities.push(message('b-persisted',8));window.aam.setSnapshot(data);
   assert(count('b')===1,'Persistent unread setup failed');
   window.aam.destroy();window.aam=window.AAMMonitor.mount(root,()=>true,{live:true});window.aam.setSnapshot(data);await pause(40);
   assert(count('b')===1,'Unread count did not survive reloading the frontend');
 } finally {
   if(stored===null)localStorage.removeItem('aam.chatReadStates.v1');else localStorage.setItem('aam.chatReadStates.v1',stored);
 }
 return 'PASS: split unread icon/count, open/reset, leave boundary, streaming, older pages, draft and persistence';
 """,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
