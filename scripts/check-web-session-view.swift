// Hidden WebKit fixture: fixed session header/composer and independent content scrolling.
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
 const commands=[];window.engi=window.EngiMonitor.mount(root,event=>commands.push(event),{preview:true});
 const data={animate:false,sessions:[{id:'chat',title:'A very long session title that must be truncated immediately without delaying the counters or wrapping header buttons',app:'Test',status:'idle',authoritative:true,expanded:false,directory:'/demo',history:{messages:[],exhausted:true},activities:[{id:'message',type:'message',role:'agent',startedAt:'2026-11-22T00:00:00Z',html:'<p>'+('Long message content. '.repeat(250))+'</p>'}]},{id:'other',title:'Other session',app:'Test',status:'working',directory:'/demo',activities:[]}],usage:[{label:'Weekly',remaining:60,reset:'Tomorrow'}]};
 window.engi.setSnapshot(data);await pause(100);
 // The main list header remains fixed independently of session content.
 root.querySelector('[data-session="chat"] .engi-open').click();await pause(100);
 const list=root.querySelector('.engi-list'),brandTop=root.querySelector('.engi-brand').getBoundingClientRect().top;
 const art=root.querySelector('.engi-backdrop'),wave=root.querySelector('.engi-scrolling-header-wave'),waveTop=wave.getBoundingClientRect().top;
 list.scrollTop=200;await pause(50);
 if(list.scrollTop<100||Math.abs(root.querySelector('.engi-brand').getBoundingClientRect().top-brandTop)>1)throw Error('List header scrolled with sessions: '+JSON.stringify({scroll:list.scrollTop,height:list.scrollHeight,viewport:list.clientHeight,before:brandTop,after:root.querySelector('.engi-brand').getBoundingClientRect().top,position:getComputedStyle(root.querySelector('.engi-brand')).position,session:root.querySelector('.engi-session').className,detail:root.querySelector('.engi-detail').getBoundingClientRect().height,content:root.querySelector('.engi-detail-content').getBoundingClientRect().height,command:root.querySelector('.engi-open').dataset.command}));
 if(Math.abs(new DOMMatrix(getComputedStyle(art).transform).m42+list.scrollTop)>1||Math.abs(wave.getBoundingClientRect().top-(waveTop-list.scrollTop))>1)throw Error('Header artwork did not scroll with the backdrop');
 if(getComputedStyle(root.querySelector('.engi-brand')).backgroundColor!=='rgba(0, 0, 0, 0)')throw Error('Header has a stationary fill');
 list.scrollTop=0;root.querySelector('[data-session="chat"] .engi-open').click();await pause(50);
 const touchStyle=document.createElement('style');touchStyle.textContent=touchCSS;document.head.append(touchStyle);
 await pause(50);
 const brand=root.querySelector('.engi-brand').getBoundingClientRect(),brandRobot=root.querySelector('.engi-brand-robot').getBoundingClientRect();
 if(brand.height>75||brandRobot.width!==32||brandRobot.height!==28)throw Error('General header is not compact: '+brand.height);
 data.sessions[0].activities.unshift({id:'older',type:'message',role:'agent',startedAt:'2026-11-21T23:59:00Z',html:'<p>Older message</p>'});window.engi.setSnapshot(data);
 root.querySelector('.engi-history-latest').click();
 data.sessions[0].autoAllow=[{id:'allow test?',question:'Allow test?'}];window.engi.setSnapshot(data);
 const titleControl=root.querySelector('.engi-open');titleControl.click();
 if(root.classList.contains('engi-session-mode')||titleControl.getAttribute('aria-expanded')!=='true')throw Error('Header click must expand inline');
 titleControl.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowLeft',bubbles:true}));
 if(titleControl.getAttribute('aria-expanded')!=='true')throw Error('Spatial Left changed expansion');
 titleControl.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true}));
 if(root.classList.contains('engi-session-mode')||titleControl.getAttribute('aria-expanded')!=='true')throw Error('Spatial Right changed expansion or entered chat');
 root.querySelector('[data-command="session"]').click();
 const initialCounters=root.querySelector('.engi-chat-overview');
 if(initialCounters?.querySelector('[data-state="working"]')?.getAttribute('aria-label')!=='1 working'||initialCounters.getBoundingClientRect().height<10)throw Error('Counters missing in the first chat frame');
 await pause(100);
 if(!root.classList.contains('engi-session-mode'))throw Error('Did not enter session');
 if(root.querySelectorAll('.engi-session:not([hidden])').length!==1)throw Error('Other session is visible');
 if(!root.querySelector('.engi-chat-overview .engi-usage-windows')?.getClientRects().length)throw Error('Quota missing from chat');
 if(root.querySelector('[data-command="chat-settings"],.engi-chat-auto-settings'))throw Error('Auto allow settings remain visible');
 const row=root.querySelector('.engi-row'),footer=root.querySelector('.engi-session-footer'),body=root.querySelector('.engi-session-body');
 const previous=document.createElement('button');previous.textContent='Body control';body.prepend(previous);
 const arrowUp=()=>{previous.focus({preventScroll:true});previous.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowUp',bubbles:true,cancelable:true}));};
 body.scrollTop=10;
 if(body.scrollTop<2)throw Error('Chat scroll navigation fixture failed');
 arrowUp();
 if(document.activeElement.closest('.engi-row,.engi-brand'))throw Error('Chat navigation jumped to pinned controls before reaching the top');
 body.scrollTop=0;arrowUp();
 if(!document.activeElement.closest('.engi-row'))throw Error('Chat header unavailable at scroll top: '+document.activeElement.outerHTML);
 previous.remove();
 const down=footer.querySelector('[data-command="scroll-latest"]');
 if(!down||body.querySelector('.engi-message-controls,.engi-history-previous,.engi-only-latest'))throw Error('Chat navigation has Previous/Only last or lacks its floating shortcut');
 let downTop=down.getBoundingClientRect().top;
 if(down.getBoundingClientRect().bottom>footer.getBoundingClientRect().top)throw Error('Latest shortcut overlaps composer');
 const top=row.getBoundingClientRect().top,bottom=footer.getBoundingClientRect().bottom;
 const listTop=root.querySelector('.engi-list').getBoundingClientRect().top;
 if(Math.abs(row.getBoundingClientRect().top-listTop)>.5)throw Error('Chat has a gap above its header');
 if(parseFloat(getComputedStyle(row.closest('.engi-session')).borderTopWidth)!==0)throw Error('Chat retained a separator above its header');
 const context=root.querySelector('.engi-session-context'),contextTop=context.getBoundingClientRect().top;
 if(context.hidden||context.querySelector('.engi-meta')===null||body.querySelector('.engi-meta'))throw Error('Session details must be in header');

 const counters=root.querySelector('.engi-chat-overview'),counterBox=counters.getBoundingClientRect(),rowBox=row.getBoundingClientRect();
 if(!(counters.querySelector('[data-state="working"]')?.getAttribute('aria-label')==='1 working'))throw Error('Missing global chat counters');
 if(counterBox.height<10||counterBox.top<rowBox.top||counterBox.bottom>rowBox.bottom||counterBox.right>rowBox.right+1)throw Error('Chat counters are clipped: '+JSON.stringify({counter:counterBox.toJSON(),row:rowBox.toJSON()}));
 if(body.scrollHeight<=body.clientHeight)throw Error('Session body is not scrollable');
 const shortcut=down.closest('.engi-scroll-latest');
 body.scrollTop=0;await pause(50);
 if(shortcut.hidden)throw Error('Latest shortcut is hidden far from bottom');
 downTop=down.getBoundingClientRect().top;
 body.scrollTop=body.scrollHeight-body.clientHeight-body.clientHeight*.20;await pause(50);
 if(!shortcut.hidden)throw Error('Latest shortcut is visible within 25 percent of the viewport');
 body.scrollTop=body.scrollHeight-body.clientHeight-body.clientHeight*.30;await pause(50);
 if(shortcut.hidden)throw Error('Latest shortcut is hidden beyond 25 percent of the viewport');
 body.scrollTop=body.scrollHeight;await pause(50);
 if(!shortcut.hidden)throw Error('Latest shortcut remains visible at the bottom');
 if(Math.abs(row.getBoundingClientRect().top-top)>.5||Math.abs(footer.getBoundingClientRect().bottom-bottom)>.5)throw Error('Header or composer scrolled');
 if(Math.abs(context.getBoundingClientRect().top-contextTop)>.5)throw Error('Session details scroll with messages');
 body.scrollTop=0;await pause(50);
 if(Math.abs(down.getBoundingClientRect().top-downTop)>.5)throw Error('Floating shortcut scrolled with messages');
 down.click();await pause(50);
 if(body.scrollHeight-body.clientHeight-body.scrollTop>1)throw Error('Floating shortcut did not scroll to latest');
 const input=root.querySelector('.engi-compose-input');input.value='Keep draft';input.dispatchEvent(new Event('input',{bubbles:true}));
 data.sessions[0].title='Updated session title with a very long description that must never push the return button onto another line';window.engi.setSnapshot(data);await pause(50);
 const titleBox=root.querySelector('.engi-open').getBoundingClientRect(),toolbarBox=root.querySelector('.engi-session-toolbar').getBoundingClientRect();
 if(Math.abs(toolbarBox.top+toolbarBox.height/2-titleBox.top-titleBox.height/2)>1||toolbarBox.left<titleBox.right-1||toolbarBox.right>row.getBoundingClientRect().right+1)throw Error('Long title displaced the command toolbar beside it');
 if(root.querySelector('.engi-compose-input')!==input||input.value!=='Keep draft')throw Error('Update replaced composer or draft');
 data.sessions[0].status='working';data.sessions[0].canInterrupt=true;window.engi.setSnapshot(data);await pause(50);
 const stop=root.querySelector('.engi-composer [data-command="interrupt"]');if(!stop||stop.disabled)throw Error('Missing Stop');
 await pause(50);
 if(getComputedStyle(stop).backgroundColor!=='rgba(0, 0, 0, 0)'||getComputedStyle(stop).backgroundImage!=='none')throw Error('Stop has a filled action surface');
 const stopBox=stop.getBoundingClientRect(),headerBox=root.querySelector('.engi-row').getBoundingClientRect();
 const inputBox=input.getBoundingClientRect();
 if(stopBox.top<inputBox.top||stopBox.bottom>inputBox.bottom||stopBox.right>inputBox.right)throw Error('Stop is outside the composer send position');
 if(input.disabled||root.querySelectorAll('.engi-work-stop').length!==1)throw Error('Working composer is disabled or Stop is duplicated');
 for(const draftValue of ['', 'First line\\nSecond line']) {
   input.value=draftValue;input.dispatchEvent(new Event('input',{bubbles:true}));await pause(50);
   const actionBox=stop.getBoundingClientRect(),editorBox=input.getBoundingClientRect();
   if(!stop.getClientRects().length||actionBox.top<editorBox.top||actionBox.bottom>editorBox.bottom)throw Error('Stop is misplaced for empty or multiline working draft');
 }
 const sendsBefore=commands.filter(command=>command.type==='message').length;
 input.value='Draft while working';input.dispatchEvent(new Event('input',{bubbles:true}));
 input.closest('form').requestSubmit();
 if(commands.filter(command=>command.type==='message').length!==sendsBefore)throw Error('Working composer sent a message');

 stop.click();if(!commands.some(event=>event.type==='interrupt'&&event.session==='chat'))throw Error('Stop did not dispatch');
 const back=root.querySelector('.engi-row [data-command="session-back"]');if(!back)throw Error('Missing header return button');
 back.click();await pause(50);
 if(root.classList.contains('engi-session-mode')||root.querySelectorAll('.engi-session:not([hidden])').length!==2)throw Error('Did not restore list');
 if(!root.querySelector('.engi-brand .engi-usage-windows').getClientRects().length)throw Error('Header quota did not return');
 if(root.querySelectorAll('[data-session="chat"] .engi-message').length!==1)throw Error('Leaving chat changed latest-only list mode');
 data.sessions[0].status='idle';data.sessions[0].activities.push({id:'before-send',type:'message',role:'agent',html:'<p>Latest before sending</p>',startedAt:'2026-11-22T00:00:30Z'});window.engi.setSnapshot(data);
 root.querySelector('.engi-history-latest').click();
 const listInput=root.querySelector('.engi-compose-input');listInput.value='Continue';listInput.dispatchEvent(new Event('input',{bubbles:true}));
 listInput.closest('form').dispatchEvent(new Event('submit',{bubbles:true,cancelable:true}));
 data.sessions[0].activities.push({id:'reply',type:'message',role:'agent',html:'<p>New reply</p>',startedAt:'2026-11-22T00:01:00Z'});window.engi.setSnapshot(data);
 if(root.querySelectorAll('[data-session="chat"] .engi-message').length!==2)throw Error('Append mode did not retain the message before sending');
 const userMessages=()=>[...root.querySelectorAll('[data-session="chat"] .engi-user-message')];
 const localInput={id:'monitor-input:send-one',type:'message',role:'user',html:'<p>Continue</p>',startedAt:'2026-11-22T00:01:10Z'};
 data.sessions[0].activities.push(localInput);window.engi.setSnapshot(data);
 if(userMessages().length!==1)throw Error('Local send acknowledgement is missing');
 data.sessions[0].activities=data.sessions[0].activities.filter(item=>item.id!==localInput.id);
 data.sessions[0].activities.push({...localInput,id:'provider-one',startedAt:'2026-11-22T00:01:11Z'});window.engi.setSnapshot(data);
 if(userMessages().length!==1)throw Error('Provider echo duplicated the retained send acknowledgement');
 const repeatedInput={...localInput,id:'monitor-input:send-two',startedAt:'2026-11-22T00:01:12Z'};
 data.sessions[0].activities.push(repeatedInput);window.engi.setSnapshot(data);
 if(userMessages().length!==2)throw Error('A repeated identical input was incorrectly collapsed');
 data.sessions[0].activities=data.sessions[0].activities.filter(item=>item.id!==repeatedInput.id);
 data.sessions[0].activities.push({...repeatedInput,id:'provider-two',startedAt:'2026-11-22T00:01:13Z'});window.engi.setSnapshot(data);
 if(userMessages().length!==2)throw Error('Repeated input echo duplicated or removed a real message');
 data.sessions[0].activities=data.sessions[0].activities.filter(item=>item.id==='provider-two');window.engi.setSnapshot(data);
 if(userMessages().length!==2)throw Error('Bounded snapshot eviction removed a retained real message');
 const localAnswer={id:'monitor-answer:question-one',type:'message',role:'user',html:'<p>Which SDK? Keep both versions</p>',questionReplies:[{question:'Which SDK?',answer:'Keep both versions'}],startedAt:'2026-11-22T00:01:14Z'};
 data.sessions[0].activities.push(localAnswer);window.engi.setSnapshot(data);
 if(userMessages().length!==3)throw Error('Local question answer acknowledgement is missing');
 data.sessions[0].activities=data.sessions[0].activities.filter(item=>item.id!==localAnswer.id);
 data.sessions[0].activities.push({...localAnswer,id:'rollout-message:answer-one',startedAt:'2026-11-22T00:01:15Z'});window.engi.setSnapshot(data);
 if(userMessages().length!==3)throw Error('Provider answer duplicated its retained acknowledgement');
 const repeatedAnswer={...localAnswer,id:'monitor-answer:question-two',startedAt:'2026-11-22T00:01:16Z'};
 data.sessions[0].activities.push(repeatedAnswer);window.engi.setSnapshot(data);
 if(userMessages().length!==4)throw Error('A genuine repeated question answer was collapsed');
 data.sessions[0].activities=data.sessions[0].activities.filter(item=>item.id!==repeatedAnswer.id);
 data.sessions[0].activities.push({...repeatedAnswer,id:'rollout-message:answer-two',startedAt:'2026-11-22T00:01:17Z'});window.engi.setSnapshot(data);
 if(userMessages().length!==4)throw Error('Repeated answer echo duplicated or removed a genuine answer');
 data.sessions[0].status='request';data.sessions[0].canAutoAllow=true;data.sessions[0].activities.push({id:'approval',type:'request',status:'pending',startedAt:'2026-11-22T00:02:00Z',request:{context:'auto-context',body:'Allow test?',enabled:true,actions:[{id:'allow',label:'Allow once',primary:true}],questions:[]}});window.engi.setSnapshot(data);
 if(root.querySelector('[data-auto-allow]'))throw Error('Auto allow checkbox remains visible');
 const approval=root.querySelector('.engi-approval'),detail=approval.closest('.engi-detail-content'),detailStyle=getComputedStyle(detail);
 const availableWidth=detail.clientWidth-parseFloat(detailStyle.paddingLeft)-parseFloat(detailStyle.paddingRight);
 if(approval.getBoundingClientRect().width>=availableWidth-1)throw Error('Short confirmation stretches across the message area');
 const latestLabel=root.querySelector('.engi-latest-label');
 if(getComputedStyle(latestLabel).color!==getComputedStyle(root.querySelector('.engi-history-previous')).color)throw Error('Only last is not muted like Previous');
 data.sessions[0].activities.at(-1).request.body='Разрешить закрепить окончательные разрешения rebase и обновлённый статус проверки в репозитории?';
 window.engi.setSnapshot(data);await pause(100);
 const longCard=root.querySelector('.engi-approval'),longTitle=longCard.querySelector('.engi-question-title');
 if(getComputedStyle(longTitle).textWrapStyle!=='balance')throw Error('Approval title does not balance hanging lines');
 if(!longCard.style.width||longCard.getBoundingClientRect().width>availableWidth+1)throw Error('Wrapped approval was not fitted to its content');
 window.engi.setSnapshot(data);
 root.querySelector('[data-response="allow"]').click();
 if(!commands.some(event=>event.type==='submit'&&event.autoAllow===undefined&&event.context==='auto-context'))throw Error('Auto allow consent not dispatched with Allow once');
 root.querySelector('[data-command="session-back"]')?.click();await pause(50);
 const nativeStyle=document.createElement('style');nativeStyle.textContent=nativeCSS;document.head.append(nativeStyle);
 root.classList.add('engi-preview-detached');await pause(50);
 const nativeError=document.createElement('p');nativeError.className='engi-native-error';nativeError.textContent='A history boundary error should use the full heading width rather than a narrow grid column.';
 root.querySelector('.engi-brand').append(nativeError);await pause(50);
 if(nativeError.getBoundingClientRect().width<root.querySelector('.engi-brand').getBoundingClientRect().width*.8)throw Error('Native error is squeezed into a heading grid column');
 nativeError.remove();await pause(50);
 const generalHeader=root.querySelector('.engi-brand').getBoundingClientRect();
 const generalCounts=root.querySelector('.engi-brand .engi-overview').getBoundingClientRect();
 const quotaBox=root.querySelector('.engi-brand .engi-usage-windows').getBoundingClientRect();
 if(Math.abs(generalCounts.top+generalCounts.height/2-quotaBox.top-quotaBox.height/2)>1||quotaBox.left-generalCounts.right>11)throw Error('Counts are not beside percentages');
 const generalTitle=root.querySelector('.engi-brand h1');
 const titleSize=getComputedStyle(generalTitle).fontSize;
 const titleAnchor=generalTitle.getBoundingClientRect().left;
 root.querySelector('[data-session="chat"] [data-command="session"]').click();await pause(50);
 const chatHeader=root.querySelector('[data-session="chat"] > .engi-row').getBoundingClientRect();
 const chatCounts=root.querySelector('.engi-chat-overview').getBoundingClientRect();
 const chatTitle=root.querySelector('[data-session="chat"] .engi-open');
 if(!chatTitle.disabled||chatTitle.hasAttribute('data-command'))throw Error('Chat title is still an action');
 chatTitle.click();
 if(!root.classList.contains('engi-session-mode'))throw Error('Clicking the chat title returned to the list');
 if(chatCounts.width<10)throw Error('Chat counters are missing');
 if(chatTitle.getBoundingClientRect().left<=titleAnchor)throw Error('Chat identity has no room for Back before it');
 if(getComputedStyle(chatTitle).fontSize!==titleSize)throw Error('Chat title uses a different heading size');
 const chatArticle=root.querySelector('[data-session="chat"]');
 const metadataLeft=chatArticle.querySelector('.engi-session-context .engi-meta').getBoundingClientRect().left;
 if(Math.abs(metadataLeft-chatCounts.left)>.5)throw Error('Chat metadata is not aligned with the counters');
 const timelineTop=chatArticle.getBoundingClientRect().top+parseFloat(getComputedStyle(chatArticle,'::before').top);
 const bodyTop=chatArticle.querySelector('.engi-session-body').getBoundingClientRect().top;
 if(timelineTop<bodyTop-.5)throw Error('Timeline extends into the chat heading');
 data.sessions[0].pullRequest={pull_request:{number:42,title:'Feature',url:'https://github.com/example/demo/pull/42',state:'open'}};
 window.engi.setSnapshot(data);await pause(50);
 const headingLines=[chatArticle.querySelector('.engi-chat-overview'),chatArticle.querySelector('.engi-header-pr-status'),chatArticle.querySelector('.engi-session-context > .engi-pr'),chatArticle.querySelector('.engi-session-context > .engi-meta')];
 const lineBoxes=headingLines.map(line=>line.getBoundingClientRect());
 for(let index=1;index<lineBoxes.length;index++){
   const gap=lineBoxes[index].top-lineBoxes[index-1].bottom;
   if(Math.abs(gap-6)>.5)throw Error('Chat heading row gaps are uneven: '+gap);
   if(Math.abs(lineBoxes[index].left-lineBoxes[0].left)>.5)throw Error('Chat heading content rows are not aligned');
 }
 const chatBody=chatArticle.querySelector('.engi-session-body');
 const latestShortcut=chatArticle.querySelector('.engi-scroll-latest');
 const appendReply=(id,time)=>{
   data.sessions[0].activities.push({id,type:'message',role:'agent',html:'<p>'+('Reply content. '.repeat(800))+'</p>',startedAt:time});
   window.engi.setSnapshot(data);
 };
 appendReply('scroll-baseline','2026-11-22T00:03:00Z');await pause(50);
 chatBody.scrollTop=chatBody.scrollHeight-chatBody.clientHeight-chatBody.clientHeight*.20;await pause(50);
 if(!latestShortcut.hidden)throw Error('Follow test did not start inside the hidden-button threshold');
 appendReply('follow-new-reply','2026-11-22T00:04:00Z');await pause(50);
 if(chatBody.scrollHeight-chatBody.clientHeight-chatBody.scrollTop>1)throw Error('New reply did not follow to bottom when Down was hidden');
 chatBody.scrollTop=chatBody.scrollHeight-chatBody.clientHeight-chatBody.clientHeight*.30;await pause(50);
 if(latestShortcut.hidden)throw Error('Preserve test did not start with a visible Down button');
 const readingTop=chatBody.scrollTop;
 appendReply('preserve-new-reply','2026-11-22T00:05:00Z');await pause(50);
 if(Math.abs(chatBody.scrollTop-readingTop)>1)throw Error('New reply moved the reader when Down was visible');
 const countsBack=chatArticle.querySelector('.engi-row > [data-command="session-back"]');
 const countsText=chatArticle.querySelector('[data-metric-counts]');
 if(!countsBack||countsBack.contains(countsText)||countsBack.getBoundingClientRect().right>chatTitle.getBoundingClientRect().left)throw Error('Back button is not before chat title');
 data.sessions[1].status='finished';window.engi.setSnapshot(data);await pause(50);
 if(chatArticle.querySelector('.engi-row > [data-command="session-back"]')!==countsBack)throw Error('Counter update replaced the Back button');
 countsBack.click();await pause(50);
 if(root.classList.contains('engi-session-mode'))throw Error('Header Back button did not return to sessions');
 return 'PASS: focused session, fixed header/composer, independent scrolling, stable draft, Stop, return and shared detached headings';
 """,arguments:["nativeCSS":try! String(contentsOf:root.appendingPathComponent("src/web/native.css"),encoding:.utf8),"touchCSS":try! String(contentsOf:root.appendingPathComponent("src/web/monitor.css"),encoding:.utf8).replacingOccurrences(of:"@media\\s*\\(\\s*pointer\\s*:\\s*coarse\\s*\\)",with:"@media all",options:.regularExpression)],in:nil,in:.page){result in
 switch result {case .success(let value): print(value);exit(0);case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+35){print("Timed out");exit(1)}
app.run()
