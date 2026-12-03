// Hidden WebKit fixture: history on entry, five-message paging and visual scroll anchors.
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
 const texts=['**Older**\\nsecond line','Prompt one','Prompt two'];
 const make=(id,text)=>({id,title:id,app:'Test',status:'idle',authoritative:true,directory:'/demo',history:{messages:[],exhausted:true},activities:[
   {id:id+'-user',type:'message',role:'user',text,html:'<p>'+text+'</p>',startedAt:'2026-12-01T10:00:00Z'},
   {id:id+'-agent',type:'message',role:'agent',html:'<p>Reply</p>',startedAt:'2026-12-01T10:00:01Z'}
 ]});
 const chat=make('chat',texts[2]);
 chat.history.messages=[];

 chat.activities.push({id:'answer',type:'message',role:'user',text:'Question answer',questionReplies:[{question:'Question',answer:'Answer'}],html:'<p>Answer</p>',startedAt:'2026-12-01T10:00:02Z'});
 const data={sessions:[chat,make('other','Other session')],usage:[]};
 // The fixture window stays hidden; model foreground visibility explicitly.
 Object.defineProperty(document,'hidden',{configurable:true,get:()=>false});
 const observations=[];
 let reads=0,failNext=false;
 window.engi=window.EngiMonitor.mount(root,event=>{
   if(event.type==='observe_chats'){observations.push(event.sessions);return true;}
   if(event.type!=='sent_messages')return true;
   reads++;
   return new Promise((resolve,reject)=>setTimeout(()=>{
     if(failNext){failNext=false;reject(new Error('Offline'));return;}
     if(event.session==='other')resolve({items:['Other session'],cursor:null,exhausted:true});
     else if(!event.before)resolve({items:[texts[2],texts[1]],cursor:'older',exhausted:false});
     else resolve({items:[texts[0]],cursor:'end',exhausted:true});
   },40));
 },{preview:true,observeChats:true});
 window.engi.setSnapshot(data);root.querySelector('[data-session="chat"] [data-command="session"]').click();await pause(80);
 assert(observations.at(-1)?.includes('chat'),'Selected chat is not observed');
 let input=root.querySelector('[data-session="chat"] .engi-compose-input');input.focus();
 const press=(key,extra={})=>{const event=new KeyboardEvent('keydown',{key,bubbles:true,cancelable:true,...extra});input.dispatchEvent(event);return event;};
 assert(press('ArrowUp').defaultPrevented,'Up was not handled');await pause(80);assert(input.value===texts[2],'Up did not recall latest sent prompt');
 press('ArrowUp');assert(input.value===texts[1],'Up did not recall preceding prompt');
 press('ArrowUp');await pause(80);assert(input.value===texts[0]&&input.value.includes(String.fromCharCode(10)),'Raw Markdown/newline was not preserved');
 assert(reads===2,'History pages were requested twice or older inputs were taken from rendered chat');
 press('ArrowUp');assert(input.value===texts[0],'Oldest history entry did not clamp');
 press('ArrowDown');press('ArrowDown');assert(input.value===texts[2],'Down did not return toward latest');
 press('ArrowDown');assert(input.value===''&&document.activeElement===input,'Down did not return to empty focused editor');
 press('ArrowUp');await pause(80);input.value+=' edited';input.dispatchEvent(new Event('input',{bubbles:true}));
 assert(!press('ArrowUp').defaultPrevented&&!press('ArrowDown').defaultPrevented&&input.value===texts[2]+' edited','Edited recalled input still browses history');
 input.value='';input.dispatchEvent(new Event('input',{bubbles:true}));
 assert(!press('ArrowUp',{shiftKey:true}).defaultPrevented&&input.value==='','Shift+Up was intercepted');
 assert(!press('ArrowUp',{isComposing:true}).defaultPrevented&&input.value==='','IME input was intercepted');
 input.value='Fresh draft';input.dispatchEvent(new Event('input',{bubbles:true}));
 assert(!press('ArrowUp').defaultPrevented&&input.value==='Fresh draft','Fresh draft was replaced by history');
 input.value='';input.dispatchEvent(new Event('input',{bubbles:true}));press('ArrowUp');await pause(80);assert(input.value===texts[2],'Clearing editor did not restart history browsing');
 input.value='';input.dispatchEvent(new Event('input',{bubbles:true}));
 press('ArrowUp');input.value='Typing while loading';input.dispatchEvent(new Event('input',{bubbles:true}));await pause(80);
 assert(input.value==='Typing while loading','Late history response overwrote editing');
 input.value='';input.dispatchEvent(new Event('input',{bubbles:true}));failNext=true;press('ArrowUp');await pause(80);
 assert(root.querySelector('[data-session="chat"] .engi-attachment-error').textContent.includes('Offline'),'History error is not shown beside editor');
 press('ArrowUp');await pause(80);assert(input.value===texts[2],'History read cannot be retried');
 root.querySelector('[data-session="chat"] .engi-chat-back').click();
 root.querySelector('[data-session="other"] [data-command="session"]').click();await pause(50);
 input=root.querySelector('[data-session="other"] .engi-compose-input');input.focus();press('ArrowUp');await pause(80);
 assert(input.value==='Other session','Composer history crossed session boundaries');
 window.engi.visibility(false);await pause(20);assert(observations.at(-1)?.length===0,'Hidden monitor kept observing chats');
 window.engi.visibility(true);await pause(20);assert(observations.at(-1)?.includes('other'),'Visible monitor did not restore chat observation');
 window.engi.destroy();await pause(20);assert(observations.at(-1)?.length===0,'Destroyed monitor kept observing chats');
 return 'PASS: chat observers, input history up/down, raw Markdown, editing lock, modifiers, IME and per-session isolation';
 """,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
