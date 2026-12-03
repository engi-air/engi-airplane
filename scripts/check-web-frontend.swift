// Hidden WebKit smoke check against an isolated Rust test server; no user data.
import AppKit
import WebKit
let app=NSApplication.shared;app.setActivationPolicy(.prohibited)
let config=WKWebViewConfiguration();config.websiteDataStore = .nonPersistent()
config.userContentController.addUserScript(WKUserScript(source:"window.__socketMessages=0;window.__socketPatches=0;window.__socketExtensions='';const Base=window.WebSocket;window.WebSocket=class extends Base{constructor(...args){super(...args);this.addEventListener('open',()=>window.__socketExtensions=this.extensions);this.addEventListener('message',event=>{window.__socketMessages++;if(JSON.parse(event.data).type==='patch')window.__socketPatches++;});}};",injectionTime:.atDocumentStart,forMainFrameOnly:true))
let web=WKWebView(frame:NSRect(x:0,y:0,width:390,height:844),configuration:config)
let window=NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false);window.contentView=web
final class Check:NSObject,WKNavigationDelegate{
 var started=false
 func webView(_ web:WKWebView,didFinish navigation:WKNavigation!){
  if started{return};started=true
  web.callAsyncJavaScript("""
   const pause=ms=>new Promise(r=>setTimeout(r,ms));
   const until=async(test,label)=>{for(let i=0;i<100;i++){if(test())return;await pause(100);}throw Error(label);};
   await until(()=>document.querySelector('.engi-session')&&window.__socketMessages>0,'No real WebSocket snapshot');
   await until(()=>document.querySelector('.engi-mesh-raster'),'Filtered SVG backdrop was not rasterized');
   const mesh=document.querySelector('.engi-mesh-raster'),meshImage=mesh.style.backgroundImage;
   if(!meshImage.includes('data:image/png')||getComputedStyle(mesh).filter!=='none')throw Error('Backdrop still requires a live blur surface');
   if(!window.__socketExtensions.includes('permessage-deflate'))throw Error('WebSocket compression was not negotiated');
   if(location.hash)throw Error('Pairing token retained in URL');
   if(document.cookie.includes('engi_session'))throw Error('Cookie accessible to JavaScript');
   if(document.querySelector('.engi-open-title').textContent!=='Phone test')throw Error('Wrong session');
   if(document.documentElement.scrollWidth>390)throw Error('Horizontal overflow on phone');
   const header=document.querySelector('.engi-open'),headerArticle=header.closest('.engi-session');
   const expanded=headerArticle.classList.contains('is-expanded');
   if(header.dataset.command!=='toggle'||!headerArticle.querySelector('[data-command="session"]'))throw Error('Header must disclose and trailing arrow must open chat');
   document.querySelector('[data-command="activate-application"]').click();
   if(headerArticle.classList.contains('is-expanded')!==expanded)throw Error('Application activation toggled expansion');
   document.querySelector('[data-command="open"]').click();
   await until(()=>document.querySelector('.engi-open-title')?.textContent==='Updated over diff'&&window.__socketPatches>0,'Live patch was not applied');
   const resetToggle=document.querySelector('[data-command="reset-credits"]');
   if(!resetToggle||resetToggle.getAttribute('aria-expanded')!=='false'||!document.querySelector('.engi-reset-list').hidden)throw Error('Reset inventory must start collapsed');
   const footerHeight=document.querySelector('.engi-footer').getBoundingClientRect().height;
   const quotaBottom=document.querySelector('.engi-usage-main').getBoundingClientRect().bottom;
   for(let attempt=0;attempt<2;attempt++){
   resetToggle.click();
   if(!document.querySelector('.engi-resets-spinner')||document.querySelector('.engi-reset-row'))throw Error('Old reset rows flashed on disclosure');
   if(attempt===1){await pause(300);if(!document.querySelector('.engi-resets-spinner')||document.querySelector('.engi-reset-row'))throw Error('Unrelated revision revealed stale reset rows');}
   await until(()=>document.querySelector('.engi-resets-spinner')&&!document.querySelector('.engi-reset-list').hidden,'Missing reset loading spinner');
   await until(()=>document.querySelector('.engi-reset-count')?.textContent==='3 available','Reset result did not arrive');
   if(document.querySelectorAll('.engi-reset-row').length!==1||document.querySelector('.engi-resets-spinner'))throw Error('Reset count/details or loading resolution incorrect');
   if(!document.querySelector('.engi-reset-expiry').textContent.trim())throw Error('Missing reset expiration');
   if(Math.abs(document.querySelector('.engi-footer').getBoundingClientRect().height-footerHeight)>1||Math.abs(document.querySelector('.engi-usage-main').getBoundingClientRect().bottom-quotaBottom)>1)throw Error('Quota disclosure changed footer height or moved its row');
   resetToggle.click();if(!document.querySelector('.engi-reset-list').hidden)throw Error('Reset disclosure did not close');
   }
   let command=false;const original=window.fetch;window.fetch=async(...args)=>{if(args[0]==='/api/command'&&JSON.parse(args[1]?.body||'{}').type==='history')throw Error('History used HTTP');const response=await original(...args);if(args[0]==='/api/command'&&response.ok)command=true;return response;};
   if(document.querySelector('.engi-only-latest').checked!==true||document.querySelector('.engi-previous'))throw Error('Unexpected initial history controls');
   document.querySelector('.engi-history-previous').click();
   await until(()=>document.querySelector('.engi-messages')?.textContent.includes('Earlier over WebSocket'),'WebSocket history was not displayed');
   if(document.querySelector('.engi-only-latest').checked!==false)throw Error('Latest-only stayed checked after history loaded');
   const scope=document.querySelector('.engi-scope-toggle'),code=document.getElementById(scope.getAttribute('aria-controls'));
   if(!code.hidden||scope.tabIndex!==-1)throw Error('Scope must start hidden and outside keyboard traversal');
   const action=document.querySelector('[data-response="similar"]'),a=action.getBoundingClientRect(),b=scope.getBoundingClientRect();
   if(b.left<a.right||Math.abs((a.top+a.bottom-b.top-b.bottom)/2)>1)throw Error('Scope disclosure must be beside and centered on its action');
   scope.click();await pause(50);
   if(code.hidden||code.textContent!=='cargo test'||scope.getAttribute('aria-expanded')!=='true')throw Error('Scope was not revealed');
   if(command)throw Error('Disclosure submitted an approval');
   scope.click();if(!code.hidden)throw Error('Scope was not collapsed');
   document.querySelector('[data-response="allow"]').click();
   if(!document.querySelector('[data-response="allow"] .engi-send-spinner'))throw Error('Approval spinner was not placed inside the clicked button');
   await until(()=>command,'Approval was not submitted');
   await until(()=>document.querySelector('.engi-compose-input')&&!document.querySelector('.engi-question'),'Composer not enabled after approval');
   const message='Please continue.\\nInclude all checks.';
   let compose=document.querySelector('.engi-compose-input');compose.value=message;compose.dispatchEvent(new Event('input',{bubbles:true}));
   compose.closest('form').querySelector('button').click();
   if(!document.querySelector('.engi-composer .engi-send-spinner'))throw Error('Composer spinner was not placed on Send');
   await until(()=>document.getElementById('engi-remote-notice').textContent.includes('Test delivery failure')&&!document.querySelector('.engi-compose-input').disabled,'Failed message did not restore the composer');
   compose=document.querySelector('.engi-compose-input');if(compose.value!==message)throw Error('Failed message lost its multiline draft');
   compose.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true,cancelable:true}));
   await until(()=>document.querySelector('.engi-compose-input')?.value===''&&!document.querySelector('.engi-compose-input').disabled,'Successful retry did not clear the draft');
   const demo={sessions:[{id:'composer-test',title:'Draft test',appId:'test',app:'Test',status:'idle',expanded:true,activities:[],directory:'/demo',history:{messages:[]}}],usage:[]};
   window.engi.setSnapshot(demo);await pause(50);
   let input=document.querySelector('.engi-compose-input');const compact=input.getBoundingClientRect().height;
   const inset=document.getElementById('engi-ui-preview').classList.contains('engi-inset-composer');
   if(inset&&input.closest('form').querySelector('button').getClientRects().length)throw Error('Empty composer shows Send');
   const draft='Please continue with all checks and provide a detailed summary. '.repeat(15);
   input.focus();input.value=draft;input.dispatchEvent(new Event('input',{bubbles:true}));await pause(50);
   if(input.getBoundingClientRect().height<=compact+36)throw Error('Composer did not grow with wrapping');
   if(input.scrollHeight>input.clientHeight+1||document.documentElement.scrollWidth>390)throw Error('Composer clipped text or overflowed horizontally');
   input.setSelectionRange(5,10);demo.sessions[0].title='Updated draft test';window.engi.setSnapshot(demo);await pause(50);
   if(document.querySelector('.engi-compose-input')!==input)throw Error('Snapshot replaced the active editor');
   input=document.querySelector('.engi-compose-input');
   if(input.value!==draft||input.selectionStart!==5||input.selectionEnd!==10||document.activeElement!==input)throw Error('Composer resize/redraw lost draft, selection or focus');
   input.value='Short';input.dispatchEvent(new Event('input',{bubbles:true}));await pause(50);
   if(input.getBoundingClientRect().height!==compact)throw Error('Composer did not shrink');
   if(inset){
    const form=input.closest('form'),button=form.querySelector('button');
    const field=input.getBoundingClientRect(),send=button.getBoundingClientRect();
    if(!form.classList.contains('is-inline')||Math.abs((field.top+field.bottom-send.top-send.bottom)/2)>1)throw Error('Short composer Send is not centered');
    input.value='X'.repeat(50);input.dispatchEvent(new Event('input',{bubbles:true}));await pause(50);
    if(form.classList.contains('is-inline')||parseFloat(getComputedStyle(input).paddingBottom)<44)throw Error('Long composer has no lower Send row');
    input.value='A\\nB';input.dispatchEvent(new Event('input',{bubbles:true}));await pause(50);
    if(form.classList.contains('is-inline'))throw Error('Explicit newline uses inline Send');
    input.value='';input.dispatchEvent(new Event('input',{bubbles:true}));await pause(50);
    if(input.getBoundingClientRect().height!==compact||button.getClientRects().length)throw Error('Empty composer did not return to compact mode');
   }
   demo.sessions[0].id='codex:web-test';
   demo.sessions[0].activities=Array.from({length:12},(_,index)=>({id:'history-'+index,type:'message',role:index%2?'agent':'user',startedAt:'2026-01-01T00:00:'+String(index).padStart(2,'0')+'Z',html:'<p>Message '+index+'</p>',questionReplies:index===10?[{question:'Question for the user',answer:'First line'+String.fromCharCode(10)+'Second line'}]:[]}));
   window.engi.setSnapshot(demo);await pause(50);
   document.querySelector('.engi-history-previous').click();await pause(50);
   if(document.querySelectorAll('.engi-messages > .engi-message').length!==6)throw Error('Previous did not reveal five cached messages');
   if(document.querySelectorAll('.engi-user-marker').length!==3)throw Error('User messages are missing person markers');
   const threadArticle=document.querySelector('.engi-session'),threadStyle=getComputedStyle(threadArticle,'::before');
   const threadCenter=threadArticle.getBoundingClientRect().left+parseFloat(threadStyle.left)+parseFloat(threadStyle.width)/2;
   for(const person of document.querySelectorAll('.engi-user-marker')){
    const glyph=person.querySelector('.engi-icon'),bounds=glyph.getBoundingClientRect();
    if(Math.abs(bounds.left+bounds.width/2-threadCenter)>.6)throw Error('Human marker is not centered on timeline');
    if(!getComputedStyle(glyph).backgroundImage.includes('linear-gradient')||!person.style.getPropertyValue('--engi-thread-offset'))throw Error('Human marker lost thread gradient');
   }
   const question=document.querySelector('.engi-user-question'),answer=document.querySelector('.engi-user-answer');
   if(!question||answer.textContent!=='First line'+String.fromCharCode(10)+'Second line'||getComputedStyle(question).color===getComputedStyle(answer).color)throw Error('Question/answer boundaries or distinct colors were lost');
   document.querySelector('.engi-history-previous').click();await pause(50);
   if(document.querySelectorAll('.engi-messages > .engi-message').length!==11)throw Error('Second history page did not reveal five more');
   const firstHistoryNode=document.querySelector('.engi-messages > .engi-message'),lastHistoryNode=document.querySelector('.engi-latest');
   demo.sessions[0].activities.push({id:'history-12',type:'message',role:'agent',startedAt:'2026-01-01T00:00:12Z',html:'<p>New history message</p>'});
   window.engi.setSnapshot(demo);await pause(50);
   if(document.querySelectorAll('.engi-messages > .engi-message').length!==12||document.querySelector('.engi-messages > .engi-message')!==firstHistoryNode||!lastHistoryNode.isConnected)throw Error('History update replaced or dropped an opened message');
   document.querySelector('.engi-history-latest').click();await pause(50);
   if(document.querySelectorAll('.engi-messages > .engi-message').length!==1)throw Error('Latest did not clear cached history');
   const lastOnlyNode=document.querySelector('.engi-latest');
   demo.sessions[0].activities.push({id:'history-13',type:'message',role:'agent',startedAt:'2026-01-01T00:00:13Z',html:'<p>Replacement latest message</p>'});
   window.engi.setSnapshot(demo);await pause(50);
   if(document.querySelectorAll('.engi-messages > .engi-message').length!==1||document.querySelector('.engi-latest')!==lastOnlyNode||!lastOnlyNode.textContent.includes('Replacement latest message'))throw Error('Latest mode appended rather than replacing the visible message');
   const historyRoot=document.createElement('div');document.body.append(historyRoot);
   const sentCommands=[],historyUI=window.EngiMonitor.mount(historyRoot,event=>sentCommands.push(event));
   const sendDemo=JSON.parse(JSON.stringify(demo));sendDemo.sessions[0].id='isolated-send';
   historyUI.setSnapshot(sendDemo);
   const sendInput=historyRoot.querySelector('.engi-compose-input');sendInput.value='Continue';
   sendInput.dispatchEvent(new Event('input',{bubbles:true}));
   sendInput.closest('form').dispatchEvent(new Event('submit',{bubbles:true,cancelable:true}));
   if(!sentCommands.some(event=>event.type==='message'&&event.text==='Continue'))throw Error('Isolated composer did not submit');
   sendDemo.sessions[0].activities.push({id:'sent-user',type:'message',role:'user',startedAt:'2026-01-01T00:00:14Z',html:'<p>Continue</p>'},{id:'sent-reply',type:'message',role:'agent',startedAt:'2026-01-01T00:00:15Z',html:'<p>Continued</p>'});
   historyUI.setSnapshot(sendDemo);
   const sentMessages=historyRoot.querySelectorAll('.engi-messages > .engi-message');
   if(sentMessages.length!==1||!sentMessages[0].textContent.includes('Continued'))throw Error('Sending from the list enabled history');
   historyUI.destroy();historyRoot.remove();
   demo.sessions[0].activities=[{id:'code-tree',type:'message',role:'agent',startedAt:'2026-01-01T00:00:00Z',html:'<ol start="9"><li>Parent item<pre><code>TrieQueue'+String.fromCharCode(10)+'├── tree: Trie&lt;72, Leaf, (MerkleHash, Aggregate)&gt;'+String.fromCharCode(10)+'│   └── '+('nested branch '.repeat(12))+'</code></pre><p>Continuation</p><ol><li>Nested item</li></ol></li></ol><p>Inline <code>value</code></p>'}];
   window.engi.setSnapshot(demo);await pause(50);
   const pre=document.querySelector('.engi-message pre'),codeBlock=pre.querySelector('code');
   const list=document.querySelector('.engi-message ol'),item=list.querySelector('li'),nested=list.querySelector('ol');
   if(parseFloat(getComputedStyle(list).paddingLeft)!==26||pre.getBoundingClientRect().left<item.getBoundingClientRect().left||nested.querySelector('li').getBoundingClientRect().left<=item.getBoundingClientRect().left)throw Error('Nested list blocks lost indentation');
   if(getComputedStyle(pre).whiteSpace!=='pre'||pre.scrollWidth<=pre.clientWidth)throw Error('Code tree must preserve lines and scroll horizontally');
   if(getComputedStyle(codeBlock).backgroundColor!=='rgba(0, 0, 0, 0)'||parseFloat(getComputedStyle(codeBlock).paddingLeft)!==0)throw Error('Block code retained inline highlights');
   if(document.documentElement.scrollWidth>390)throw Error('Code block overflowed phone viewport');
   pre.scrollLeft=50;if(pre.scrollLeft===0)throw Error('Code block cannot scroll horizontally');
   demo.sessions[0].activities[0].html='<pre data-code-language="Rust"><code><span data-code-dark="b48ead" data-code-light="a71d5d" onclick="alert(1)" style="display:none">let</span> value = 42;'+String.fromCharCode(10)+'<span data-code-dark="invalid" data-code-light="000000" style="display:none">plain</span></code></pre>';
   window.engi.setSnapshot(demo);await pause(50);
   const token=document.querySelector('.engi-code-token');
   const labeledCode=document.querySelector('.engi-message pre');
   if(labeledCode.dataset.codeLanguage!=='Rust'||getComputedStyle(labeledCode,'::before').content!=='"Rust"'||parseFloat(getComputedStyle(labeledCode,'::before').fontSize)!==10)throw Error('Compact language caption missing');
   if(!token||token.hasAttribute('onclick')||token.style.display||document.querySelectorAll('.engi-message pre span').length!==1)throw Error('Code token sanitizer accepted unexpected attributes or invalid colors');
   const syntaxRoot=document.getElementById('engi-ui-preview'),oldScheme=syntaxRoot.style.colorScheme;
   syntaxRoot.style.colorScheme='dark';await pause(20);
   const darkToken=getComputedStyle(token).color;
   syntaxRoot.style.colorScheme='light';await pause(20);
   if(getComputedStyle(token).color===darkToken)throw Error('Code colors did not follow appearance');
   syntaxRoot.style.colorScheme=oldScheme;
   if(document.querySelector('.engi-message pre code').textContent!=='let value = 42;'+String.fromCharCode(10)+'plain')throw Error('Code token rendering changed source text');
   input=document.querySelector('.engi-compose-input');
   const article=document.querySelector('.engi-session'),clip=article.querySelector('.engi-clip'),latest=article.querySelector('.engi-latest');
   const observer=new MutationObserver(()=>{});observer.observe(document.querySelector('.engi-product'),{childList:true,subtree:true});
   for(let i=0;i<5;i++)window.engi.setSnapshot(demo);
   if(observer.takeRecords().some(record=>record.addedNodes.length||record.removedNodes.length))throw Error('Identical snapshots rebuilt DOM content');
   const toggle=article.querySelector('.engi-open[data-command="toggle"]');toggle.click();await pause(40);
   const transition=article.querySelector('.engi-detail').getAnimations()[0];
   demo.sessions[0].status='finished';demo.sessions[0].activities=[{id:'message-one',type:'message',role:'agent',html:'<p>Fresh output</p>',startedAt:'2026-01-01T00:00:00Z'}];
   window.engi.setSnapshot(demo);
   if(document.querySelector('.engi-session')!==article||article.querySelector('.engi-clip')!==clip||article.querySelector('.engi-latest')!==latest)throw Error('Update replaced a session or its disclosure document');
   if(transition&&article.querySelector('.engi-detail').getAnimations()[0]!==transition)throw Error('Snapshot restarted the disclosure animation');
   if(!latest.textContent.includes('Fresh output'))throw Error('In-place update lost agent output');
   if(document.querySelector('.engi-mesh-raster')!==mesh||mesh.style.backgroundImage!==meshImage)throw Error('Disclosure/update regenerated background artwork');
   await pause(220);toggle.click();await pause(40);
   demo.sessions[0].status='idle';window.engi.setSnapshot(demo);
   if(article.querySelector('.engi-compose-input')!==input)throw Error('Disclosure/update replaced composer');
   observer.disconnect();
   const diagnosticMode=document.getElementById('engi-diagnostics-mode');
   if(diagnosticMode){
    const choose=value=>{diagnosticMode.value=value;diagnosticMode.dispatchEvent(new Event('change'));};
    choose('freeze');await pause(50);
    const frozenArticle=document.querySelector('.engi-session');
    choose('repeat');await pause(800);
    if(document.querySelector('.engi-session')!==frozenArticle)throw Error('Diagnostic repeat rebuilt the session');
    if(!document.getElementById('engi-diagnostics-stats').textContent.includes('sync errors 0'))throw Error('Diagnostics reported a stream error');
    if(document.querySelector('.engi-menu').getBoundingClientRect().top<document.getElementById('engi-diagnostics').getBoundingClientRect().bottom-1)throw Error('Diagnostic panel covers the monitor');
    if(document.documentElement.scrollWidth>390)throw Error('Diagnostic panel overflows the phone viewport');
    choose('live');
   }
   const makeSession=(id,appId,title)=>({id,appId,app:appId,title,status:'idle',authoritative:true,expanded:true,activities:[],directory:'/demo',history:{messages:[]}});
   const first=makeSession('order-a','vscode','Task 2'),second=makeSession('order-b','vscode','Task 10'),third=makeSession('order-c','terminal','A');
   const ordered={sessions:[first,second,third],usage:[]};window.engi.setSnapshot(ordered);await pause(50);
   const secondNode=document.querySelector('[data-session="order-b"]'),editor=secondNode.querySelector('.engi-compose-input');
   editor.focus();editor.value='Keep my draft';editor.dispatchEvent(new Event('input',{bubbles:true}));editor.setSelectionRange(2,5);
   second.title='Task 1';ordered.sessions=[second,first,third];window.engi.setSnapshot(ordered);
   if(document.querySelector('.engi-session')!==secondNode)throw Error('Renamed session did not move to incoming sorted position');
   if(secondNode.querySelector('.engi-compose-input')!==editor||editor.value!=='Keep my draft'||document.activeElement!==editor||editor.selectionStart!==2)throw Error('Reordering lost the editor or its draft/focus/selection');
   ordered.sessions=[third,second,first];window.engi.setSnapshot(ordered);
   if(document.querySelector('.engi-session').dataset.session!=='order-c'||document.querySelector('[data-session="order-b"]')!==secondNode)throw Error('Application group reorder failed or rebuilt sessions');
   return 'Pairing, compressed WebSocket, diffs, history, approval, real multiline message send/retry growing drafts and persistent DOM during disclosure updates passed';
  """,arguments:[:],in:nil,in:.page){result in
   switch result{case .failure(let error):print("FAIL \(error)");exit(1);case .success(let value):
    print("PASS \(value)");web.takeSnapshot(with:nil){image,error in
     if let tiff=image?.tiffRepresentation,let bitmap=NSBitmapImageRep(data:tiff),let png=bitmap.representation(using:.png,properties:[:]){try? png.write(to:URL(fileURLWithPath:"/tmp/engi-web-phone.png"))}
     exit(0)
    }
   }
  }
 }
}
let check=Check();web.navigationDelegate=check
let link=ProcessInfo.processInfo.environment["ENGI_AIRPLANE_WEB_TEST_URL"]!
var components=URLComponents(string:link)!
if ProcessInfo.processInfo.environment["ENGI_AIRPLANE_WEB_TEST_DIAGNOSTICS"] == "1" {
 var items=components.queryItems ?? [];items.append(URLQueryItem(name:"diagnostics",value:"1"));components.queryItems=items
}
web.load(URLRequest(url:components.url!))
DispatchQueue.main.asyncAfter(deadline:.now()+45){print("Timed out");exit(1)}
app.run()
