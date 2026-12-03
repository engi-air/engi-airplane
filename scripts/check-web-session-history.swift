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
 const root=document.getElementById('engi-ui-preview');window.engi.destroy();
 const historyCalls=[];let networkAnchor,networkTop,request=0;
 const paragraphs=text=>'<p>'+text+' '+('Content for testing scroll position. '.repeat(10))+'</p>';
 const session={id:'chat',title:'History test',app:'Test',status:'idle',authoritative:true,directory:'/demo',history:{messages:[],loading:false,exhausted:false},activities:Array.from({length:12},(_,index)=>({id:'cached-'+index,type:'message',role:index%2?'agent':'user',startedAt:'2026-11-22T00:00:'+String(index).padStart(2,'0')+'Z',html:paragraphs('Message '+index)}))};
 const data={sessions:[session],usage:[]};
 window.engi=window.EngiMonitor.mount(root,event=>{
  if(event.type!=='history')return;
  historyCalls.push(event);request++;
  session.history.loading=true;window.engi.setSnapshot(data);
  return new Promise(resolve=>setTimeout(()=>{
   const body=root.querySelector('.engi-session-body');
   networkAnchor=Array.from(body.querySelectorAll('.engi-message')).find(message=>message.getBoundingClientRect().bottom>body.getBoundingClientRect().top+1);
   networkTop=networkAnchor.getBoundingClientRect().top;
   if(request===1)session.history.messages=Array.from({length:4},(_,index)=>({id:'older-'+index,role:'agent',html:paragraphs('Older '+index)}));
   else session.history.exhausted=true;
   session.history.loading=false;window.engi.setSnapshot(data);resolve(true);
  },200));
 },{preview:true});
 window.engi.setSnapshot(data);await pause(100);root.querySelector('[data-command="session"]').click();await pause(100);
 const body=root.querySelector('.engi-session-body');
 const messages=()=>Array.from(body.querySelectorAll('.engi-message'));
 if(messages().length!==6||historyCalls.length)throw Error('Entry must reveal five cached messages plus the latest');
 if(Math.abs(body.scrollHeight-body.clientHeight-body.scrollTop)>1)throw Error('Entry is not at the newest message: '+JSON.stringify({height:body.scrollHeight,client:body.clientHeight,top:body.scrollTop}));
 const old=messages()[0];body.scrollTop=0;const oldTop=old.getBoundingClientRect().top;
 body.dispatchEvent(new Event('scroll'));await pause(80);
 if(messages().length!==11||historyCalls.length)throw Error('Upward paging did not reveal five cached messages');
 if(!old.isConnected||Math.abs(old.getBoundingClientRect().top-oldTop)>1)throw Error('Cached prepend moved the reading anchor');
 body.scrollTop=0;body.dispatchEvent(new Event('scroll'));body.dispatchEvent(new Event('scroll'));await pause(70);
 if(historyCalls.length!==1||historyCalls[0].count!==4||historyCalls[0].anchor!=='cached-0')throw Error('Network remainder/anchor or duplicate request guard failed');
 body.dispatchEvent(new Event('scroll'));await pause(220);
 if(historyCalls.length!==1||messages().length!==16)throw Error('Page was dropped or requested twice');
 if(!networkAnchor.isConnected||Math.abs(networkAnchor.getBoundingClientRect().top-networkTop)>1)throw Error('Network prepend moved the reading anchor: '+networkTop+' -> '+networkAnchor.getBoundingClientRect().top+' at scroll '+body.scrollTop+'; connected '+networkAnchor.isConnected);
 body.scrollTop=0;body.dispatchEvent(new Event('scroll'));await pause(280);
 if(historyCalls.length!==2||historyCalls[1].count!==5)throw Error('Next file page must contain five messages');
 body.scrollTop=0;body.dispatchEvent(new Event('scroll'));body.dispatchEvent(new WheelEvent('wheel',{deltaY:-80,bubbles:true}));await pause(80);
 if(historyCalls.length!==2)throw Error('Exhausted history keeps loading');
 if(body.querySelector('.engi-message-controls,.engi-history-previous,.engi-only-latest'))throw Error('Previous/Only last controls remain in chat');
 window.engi.destroy();
 const one={sessions:[{id:'single',title:'Single message',app:'Test',status:'idle',authoritative:true,directory:'/demo',history:{messages:[],loading:false,exhausted:false},activities:[{id:'latest',type:'message',role:'agent',startedAt:'2026-11-22T00:01:00Z',html:paragraphs('Latest')}]}],usage:[]};
 let initialCalls=0;
 window.engi=window.EngiMonitor.mount(root,event=>{
  if(event.type!=='history')return;
  initialCalls++;if(event.count!==5)throw Error('Initial file page must contain five messages');
  one.sessions[0].history.loading=true;window.engi.setSnapshot(one);
  return new Promise(resolve=>setTimeout(()=>{
   one.sessions[0].history={messages:Array.from({length:5},(_,index)=>({id:'initial-'+index,role:'agent',html:paragraphs('Initial '+index)})),loading:false,exhausted:true};
   window.engi.setSnapshot(one);resolve(true);
  },150));
 },{preview:true});
 window.engi.setSnapshot(one);root.querySelector('[data-command="session"]').click();await pause(260);
 const initialBody=root.querySelector('.engi-session-body');
 if(initialCalls!==1||initialBody.querySelectorAll('.engi-message').length!==6||Math.abs(initialBody.scrollHeight-initialBody.clientHeight-initialBody.scrollTop)>1)throw Error('Initial asynchronous history did not remain at the newest message');
 window.engi.destroy();
 one.sessions[0].history={messages:[],loading:false,exhausted:false};
 let failures=0;
 window.engi=window.EngiMonitor.mount(root,event=>event.type==='history'?(failures++,Promise.resolve(false)):undefined,{preview:true});
 window.engi.setSnapshot(one);root.querySelector('[data-command="session"]').click();await pause(60);
 const failedBody=root.querySelector('.engi-session-body');
 for(let index=0;index<4;index++){failedBody.dispatchEvent(new Event('scroll'));failedBody.dispatchEvent(new WheelEvent('wheel',{deltaY:-80,bubbles:true}));}
 await pause(50);if(failures!==1)throw Error('Failed request keeps retrying automatically');
 root.querySelector('.engi-history-retry').click();await pause(50);if(failures!==2)throw Error('Manual history retry did not work');
 window.engi.destroy();
 return 'PASS: history on entry; five-message pages; stable cached/network anchors; duplicate/exhausted guards; initial load and explicit retry';
 """,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
