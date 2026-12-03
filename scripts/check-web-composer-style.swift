// Hidden WebKit fixture: unified rounded chat composer and its action states.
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
 const events=[];
 const data={animate:false,sessions:[{id:'chat',title:'Chat',app:'Test',status:'idle',authoritative:true,directory:'/demo',history:{messages:[],exhausted:true},activities:[{id:'reply',type:'message',role:'agent',html:'<p>Ready to help.</p>',startedAt:'2026-12-01T10:00:00Z'}]}],usage:[]};
 window.engi=window.EngiMonitor.mount(root,event=>{events.push(event);return true;},{preview:true});
 window.engi.setSnapshot(data);await pause(60);root.querySelector('[data-command="session"]').click();await pause(80);
 const form=root.querySelector('.engi-composer'),input=form.querySelector('textarea'),button=form.querySelector('[data-focus="compose-send"]');
 const draft=async value=>{input.value=value;input.dispatchEvent(new Event('input',{bubbles:true}));await pause(70);};
 const inside=()=>{const f=form.getBoundingClientRect(),b=button.getBoundingClientRect();return b.left>=f.left&&b.right<=f.right&&b.top>=f.top&&b.bottom<=f.bottom;};
 assert(parseFloat(getComputedStyle(form).borderRadius)===24&&input.getBoundingClientRect().height>=44,'Chat composer is not a rounded pill: '+JSON.stringify({root:root.className,radius:getComputedStyle(form).borderRadius,height:input.getBoundingClientRect().height,padding:getComputedStyle(input).padding}));
 assert(button.disabled&&!button.getClientRects().length,'Empty chat still shows Send');
 input.focus();await pause(40);
 assert(getComputedStyle(input).backgroundColor==='rgba(0, 0, 0, 0)'&&getComputedStyle(input).boxShadow==='none','Editor draws a second surface inside the pill');
 await draft('Check authorization');
 assert(form.classList.contains('is-inline')&&!button.disabled,'Single-line draft is not inline');
 let field=input.getBoundingClientRect(),action=button.getBoundingClientRect();
 assert(action.width===26&&action.height===26,'Send did not use the smaller size');
 assert(Math.abs(field.top+field.height/2-action.top-action.height/2)<=1&&inside(),'Inline send is not centered');
 await draft('First line'+String.fromCharCode(10)+'Second line');
 assert(!form.classList.contains('is-inline')&&parseFloat(getComputedStyle(input).paddingBottom)>=48&&inside(),'Multiline draft has no contained action row');
 data.sessions[0].title='Updated chat';window.engi.setSnapshot(data);
 assert(form.querySelector('textarea')===input&&input.value.includes('Second line'),'Updating chat replaced the editor');
 data.sessions[0].status='working';data.sessions[0].canInterrupt=true;window.engi.setSnapshot(data);await pause(60);
 assert(form.querySelector('[data-command="interrupt"]')===button&&!input.disabled&&inside(),'Stop lost its position or disabled editing');
 assert(getComputedStyle(button).backgroundColor==='rgba(0, 0, 0, 0)'&&getComputedStyle(button).backgroundImage==='none','Stop gained a filled surface');
 form.requestSubmit();assert(!events.some(event=>event.type==='message'),'Working composer sent a message');
 await draft('');assert(button.getClientRects().length&&button.getBoundingClientRect().width===26&&inside(),'Empty working composer lost the smaller Stop');
 button.click();assert(events.some(event=>event.type==='interrupt'),'Stop did not dispatch');
 data.sessions[0].status='idle';window.engi.setSnapshot(data);await draft('');
 assert(input.getBoundingClientRect().height===44&&!button.getClientRects().length,'Empty composer did not return to pill height without Send');
 return 'PASS: rounded chat composer, empty/single/multiline geometry, stable editor and Stop';
 """,arguments:[:],in:nil,in:.page){result in
 switch result {case .success(let value):print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
