// Hidden WebKit fixture: fixed session header/composer and independent content scrolling.
import AppKit
import WebKit
let app=NSApplication.shared;app.setActivationPolicy(.prohibited)
let web=WKWebView(frame:NSRect(x:0,y:0,width:1400,height:900))
let window=NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false);window.contentView=web
final class Check:NSObject,WKNavigationDelegate{
func webView(_ web:WKWebView,didFinish navigation:WKNavigation!){
web.callAsyncJavaScript("""
 const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
 const root=document.getElementById('engi-ui-preview');window.engi.destroy();
 const commands=[];
 let savedLoads=0,savedAnchor,savedAnchorTop;
 window.engi=window.EngiMonitor.mount(root,event=>{
   commands.push(event);
   if(event.type==='scripts')return Promise.resolve({directory:'/demo/scripts',files:[]});
   if(event.type==='sent_messages')return Promise.resolve({items:['Unloaded saved prompt'],cursor:null,exhausted:true});
   if(event.type!=='history'||event.session!=='saved'||event.count!==5)return;
   savedLoads++;
   const entry=data.repositoryEntries[0];entry.history.loading=true;window.engi.setSnapshot(data);
   return new Promise(resolve=>setTimeout(()=>{
     const body=root.querySelector('.engi-list [data-session="saved"] .engi-session-body');
     savedAnchor=[...body.querySelectorAll('.engi-message')].find(message=>message.getBoundingClientRect().bottom>body.getBoundingClientRect().top+1);
     savedAnchorTop=savedAnchor.getBoundingClientRect().top;
     entry.history.messages.unshift(...Array.from({length:5},(_,i)=>({id:'older-saved-'+i,role:i%2?'user':'agent',text:'Earlier saved message '+i,html:'<p>Earlier saved message '+i+'</p>'})));
     entry.history.loading=false;entry.history.exhausted=true;window.engi.setSnapshot(data);resolve(true);
   },150));
 }, {preview:true});
 const data={sessions:Array.from({length:15},(_,i)=>({id:'session-'+i,title:'Session '+i,app:'Test',status:'idle',authoritative:true,directory:'/demo/'+i,branch:'feature-'+i,history:{messages:[],exhausted:true},activities:[{id:'message-'+i,type:'message',role:'agent',startedAt:'2026-11-22T00:00:00Z',html:'<p>'+('Message '+i+' content. ').repeat(600)+'</p>'}]})),repositoryEntries:[{id:'saved',title:'Saved conversation',kind:'resume',directory:'/demo/saved',branch:'old',savedSession:{id:'saved-source'},worktree:{available:true},history:{messages:[{id:'saved-msg',role:'agent',html:'<p>Saved reply '+('History content. '.repeat(400))+'</p>'}],exhausted:false}}],usage:[]};
 data.sessions[0].pullRequest={pull_request:{number:3110,title:'Integrate AVM partitioned snapshots and prepare upgrade CI',url:'https://github.com/example/repo/pull/3110',base:'main',review:'approved',ci:'success',draft:true,new_comments:true,local_changes:true,local_diff:{added:1351,removed:263}}};
 data.sessions[0].model='gpt-6.1-sol Medium';
 data.repositoryEntries[0].pullRequests=[
   {number:3110,title:'Cached snapshot PR',url:'https://github.com/example/repo/pull/3110',branch:'feature-0',base:'main',state:'open',ci:'pending'},
   {number:42,title:'Remote-only improvement',url:'https://github.com/example/repo/pull/42',branch:'remote-branch',base:'main',state:'open',ci:'failure',details:{review:'changes',newComments:true}},
   {number:9,title:'Merged change',url:'https://github.com/example/repo/pull/9',branch:'merged',state:'merged'},
   {number:3110,title:'Another repository',url:'https://github.com/example/other/pull/3110',branch:'other',state:'open'},
 ];
 data.pullRequestDetails={'https://github.com/example/repo/pull/3110':{checkedAt:1,loading:false,error:null,data:{
   author:'author',createdAt:'2026-11-30T12:00:00Z',html:'<p><strong>PR description</strong></p><script>window.prInjected=true</script>'+'<p>Long description content for independent scrolling.</p>'.repeat(45),additions:20,deletions:3,changedFiles:2,
   comments:[{id:'review:1',kind:'review',author:'approver',createdAt:'2026-11-30T12:03:00Z',state:'APPROVED',html:'<p>Ready to merge</p>'},{id:'comment:1',kind:'comment',author:'reviewer',createdAt:'2026-11-30T12:01:00Z',url:'https://github.com/example/repo/pull/3110#issuecomment-1',html:'<p>Discussion comment</p>'},{id:'inline:1',kind:'inline',author:'reviewer',createdAt:'2026-11-30T12:02:00Z',html:'<p>Code review comment</p>',path:'src/main.rs',line:7,diff:'@@ -1 +1 @@\\n+code',resolved:true}]
 }}};
 window.engi.setSnapshot(data);await pause(150);
 if(!root.classList.contains('engi-split-mode'))throw Error('Split mode missing');
 const rail=root.querySelector('.engi-session-rail');
 const controls=root.querySelector('.engi-session-controls');
 if(root.querySelector('[data-command="github"]')||root.querySelector('.engi-tools [data-command="settings"],.engi-tools [data-command="quit"]'))throw Error('Old header actions remain');
 if(!controls.querySelector('[data-command="settings"]')||!controls.querySelector('[data-command="quit"]'))throw Error('Bottom actions missing');
 const controlsBox=controls.getBoundingClientRect();
 if(Math.abs(controlsBox.top-rail.getBoundingClientRect().bottom)>1||controlsBox.right>rail.getBoundingClientRect().right+1)throw Error('Actions are not beneath the session list');

 const visibleChat=()=>root.querySelector('.engi-list .engi-session:not([hidden])');
 if(rail.children.length!==16||rail.querySelector('textarea,.engi-message,.engi-composer'))throw Error('Rail is not a summary list');
 if(!visibleChat()||visibleChat().dataset.session!=='session-0')throw Error('First chat not selected');
 const railBox=rail.getBoundingClientRect(),listBox=root.querySelector('.engi-list').getBoundingClientRect();
 if(railBox.width<300||listBox.width<500||listBox.left<railBox.right-1)throw Error('Panes overlap: '+JSON.stringify({rail:railBox.toJSON(),list:listBox.toJSON()}));
 if(rail.scrollHeight<=rail.clientHeight)throw Error('Session index cannot scroll');
 const panel=root.querySelector('.engi-pull-request-panel');
 const cards=panel.querySelectorAll('.engi-pull-request-card');
 if(!panel.querySelector('[data-description] strong')||!panel.textContent.includes('Discussion comment')||!panel.textContent.includes('src/main.rs:7'))throw Error('PR description or review discussion missing');
 if(panel.querySelector('script')||window.prInjected)throw Error('PR content bypassed HTML sanitization');
 const fixedHeading=panel.querySelector('.engi-pull-request-panel-heading');
 const reviews=fixedHeading.querySelector('.engi-pr-reviews');
 if(!reviews||!reviews.textContent.includes('@approver')||!reviews.querySelector('[aria-label="Approved"] svg')||reviews.textContent.includes('Approved'))throw Error('Review status and author missing from fixed header');
 if(reviews.querySelector('details,summary,[data-comment-body]')||reviews.textContent.includes('Ready to merge'))throw Error('Review header still contains expandable details');
 if(!panel.querySelector('[data-discussion]').textContent.includes('Ready to merge'))throw Error('Submitted review body missing from discussion');
 if(fixedHeading.querySelector('.engi-header-pr-status [aria-label="Approved"]'))throw Error('Review status duplicated in top indicators');
 data.sessions[0].pullRequest.pull_request.review='waiting';
 data.pullRequestDetails['https://github.com/example/repo/pull/3110'].data.requestedReviewers=['approver'];
 window.engi.setSnapshot(data);
 if(reviews.children.length!==1||!reviews.querySelector('[aria-label="Review requested"]')||reviews.querySelector('[aria-label="Approved"]'))throw Error('Requested review did not replace previous submitted status for reviewer');
 const navigation=fixedHeading.querySelector('.engi-pr-panel-navigation');
 if(!navigation.contains(fixedHeading.querySelector('.engi-pr-panel-refresh')))throw Error('Refresh is separate from navigation');
 const tablist=panel.querySelector('[role="tablist"]');
 const prTab=tablist?.querySelector('[role="tab"][aria-selected="true"]');
 if(!prTab||prTab.textContent.trim()!=='#3110'||!prTab.querySelector('svg')||tablist.children.length!==2||!tablist.querySelector('[data-panel-tab="scripts"]'))throw Error('Missing PR or Scripts tab');
 if(prTab.getAttribute('aria-controls')!==panel.querySelector('[role="tabpanel"]').id)throw Error('PR tab is not connected to its content');
 const numberBounds=prTab.getBoundingClientRect();
 const draft=fixedHeading.querySelector('.engi-pr-panel-details [data-command="ready-pr"]');
 if(!draft||draft.textContent.trim()||draft.getBoundingClientRect().top<=numberBounds.top)throw Error('Icon-only draft is not in second header row');
 if(!fixedHeading.querySelector('.engi-pr-panel-details').contains(reviews))throw Error('Reviews are not in second header row');
 if(numberBounds.bottom>navigation.getBoundingClientRect().top)throw Error('Tabs are not above the PR navigation');
 const refreshBounds=navigation.querySelector('.engi-pr-panel-refresh').getBoundingClientRect();
 if(Math.abs(refreshBounds.top-navigation.querySelector('[data-pr-comments]').getBoundingClientRect().top)>1)throw Error('Navigation and refresh are on different rows');
 if(panel.querySelector('.engi-pull-request-branch,.engi-pull-request-repository'))throw Error('PR panel still displays branch or repository caption');
 const titleTop=fixedHeading.getBoundingClientRect().top;
 if(fixedHeading.querySelector('.engi-pull-request-title')||!panel.querySelector('[role="tab"]'))throw Error('PR header still contains title or lacks its number');
 if(!panel.querySelector('.engi-pull-request-list .engi-pull-request-title'))throw Error('PR title is not in content before description');
 const prScroller=panel.querySelector('.engi-pull-request-list');
 const topShortcut=panel.querySelector('[data-pr-top]');
 if(!topShortcut.hidden||fixedHeading.contains(topShortcut))throw Error('Top shortcut is not a hidden floating control');
 if(fixedHeading.querySelectorAll('[data-pr-comments]').length!==1)throw Error('Duplicate comment icons in PR header');
 panel.querySelector('[data-pr-comments]').click();await pause(450);
 if(prScroller.scrollTop<100)throw Error('Comments indicator did not scroll to discussion: '+JSON.stringify({top:prScroller.scrollTop,height:prScroller.clientHeight,scroll:prScroller.scrollHeight,url:panel.querySelector('[data-pr-comments]').dataset.prUrl,target:panel.querySelector('[data-discussion-heading]').getBoundingClientRect().toJSON(),bounds:prScroller.getBoundingClientRect().toJSON()}));
 if(topShortcut.hidden)throw Error('Top shortcut did not appear after scrolling away from top');
 if(Math.abs(fixedHeading.getBoundingClientRect().top-titleTop)>1)throw Error('PR controls scroll with content');
 const commentPosition=panel.querySelector('[data-pr-comment-position]');
 panel.querySelector('[data-pr-next-comment]').click();await pause(50);
 if(commentPosition.textContent!=='2 of 3')throw Error('Next-comment navigation did not advance');
 panel.querySelector('[data-pr-previous-comment]').click();await pause(50);
 if(commentPosition.textContent!=='1 of 3')throw Error('Previous-comment navigation did not return');
 panel.querySelector('[data-pr-top]').click();await pause(50);
 if(prScroller.scrollTop>1||!topShortcut.hidden)throw Error('Top button did not return to beginning and hide');
 const refresh=panel.querySelector('.engi-pr-panel-refresh');refresh.click();
 if(commands.at(-1)?.type!=='pull_request_details'||commands.at(-1)?.session!=='session-0'||commands.at(-1)?.force!==true)throw Error('Manual detail refresh did not bypass cache');
 if(cards.length!==1||panel.textContent.includes('Remote-only improvement')||panel.textContent.includes('Another repository'))throw Error('PR panel includes unrelated pull requests');
 const panelBox=panel.getBoundingClientRect();
 if(panelBox.width<270||panelBox.left<listBox.right-1||panelBox.right>innerWidth+1)throw Error('PR panel overlaps chat or viewport');
 if(!panel.querySelector('[aria-label="CI passed"]'))throw Error('PR panel missing current CI status');
 const prTitle=panel.querySelector('.engi-pr-panel-title');
 if(prTitle.closest('a')||prTitle.textContent.includes('#3110'))throw Error('PR title is still a numbered link');
 const sessionPRTitle=rail.firstElementChild.querySelector('.engi-session-context .engi-pr-title');
 if(!sessionPRTitle||sessionPRTitle.matches('a')||sessionPRTitle.textContent.includes('#3110'))throw Error('Session PR title is still a numbered link');
 if(visibleChat().querySelector('.engi-session-context').getClientRects().length||visibleChat().querySelector('.engi-row > .engi-header-pr-status').getClientRects().length)throw Error('Split chat still displays PR/context metadata');

 const previousScroll=prScroller.scrollTop,previousCommands=commands.length;
 prTab.click();
 if(prScroller.scrollTop!==previousScroll||commands.length!==previousCommands)throw Error('Clicking the active tab reset content or requested a refresh');
 panel.querySelector('.engi-pr-panel-github').click();
 if(commands.at(-1)?.type!=='link'||commands.at(-1)?.url!=='https://github.com/example/repo/pull/3110')throw Error('PR link did not open GitHub');
 data.sessions[0].pullRequest.pull_request.title='Updated PR title: Integrate AVM partitioned snapshots';window.engi.setSnapshot(data);
 if(panel.querySelector('.engi-pr-panel-title')!==prTitle||!prTitle.textContent.includes('Updated PR title'))throw Error('PR update replaced the card or left stale text');
 const divider=root.querySelector('[role="separator"]');
 const initialChat=visibleChat();
 divider.dispatchEvent(new KeyboardEvent('keydown',{key:'Home',bubbles:true,cancelable:true}));await pause(50);
 if(Math.abs(rail.getBoundingClientRect().width-320)>2)throw Error('Divider minimum failed');
 const minimumWidth=rail.getBoundingClientRect().width;
 divider.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',bubbles:true,cancelable:true}));await pause(50);
 if(Math.abs(rail.getBoundingClientRect().width-minimumWidth-20)>2||visibleChat()!==initialChat)throw Error('Divider did not resize without replacing chat');
 divider.dispatchEvent(new KeyboardEvent('keydown',{key:'End',bubbles:true,cancelable:true}));await pause(50);
 if(root.querySelector('.engi-list').getBoundingClientRect().width<399)throw Error('Divider squeezed chat below minimum width');
 // Synthetic pointer events exercise our drag handlers; capture itself requires a real pointer.
 const capturePointer=divider.setPointerCapture;
 divider.setPointerCapture=()=>{};
 divider.dispatchEvent(new PointerEvent('pointerdown',{pointerId:7,button:0,bubbles:true,cancelable:true}));
 const paneLeft=root.querySelector('.engi-menu').getBoundingClientRect().left;
 divider.dispatchEvent(new PointerEvent('pointermove',{pointerId:7,clientX:paneLeft+450,bubbles:true}));
 divider.dispatchEvent(new PointerEvent('pointerup',{pointerId:7,bubbles:true}));
 divider.setPointerCapture=capturePointer;await pause(50);
 if(Math.abs(rail.getBoundingClientRect().width-450)>2||root.classList.contains('engi-resizing-split'))throw Error('Pointer resize failed or remained active');
 divider.dispatchEvent(new MouseEvent('dblclick',{bubbles:true}));await pause(50);
 const prDivider=root.querySelector('[aria-label="Resize pull request panel"]');
 const originalPrWidth=panel.getBoundingClientRect().width;
 const originalLeftWidth=rail.getBoundingClientRect().width;
 prDivider.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowLeft',bubbles:true,cancelable:true}));await pause(50);
 if(Math.abs(panel.getBoundingClientRect().width-originalPrWidth-20)>2||Math.abs(rail.getBoundingClientRect().width-originalLeftWidth)>2)throw Error('PR divider did not resize independently');
 prDivider.dispatchEvent(new KeyboardEvent('keydown',{key:'Home',bubbles:true,cancelable:true}));await pause(50);
 if(root.querySelector('.engi-list').getBoundingClientRect().width<399)throw Error('PR divider squeezed chat below minimum');
 prDivider.dispatchEvent(new KeyboardEvent('keydown',{key:'End',bubbles:true,cancelable:true}));await pause(50);
 if(Math.abs(panel.getBoundingClientRect().width-240)>2)throw Error('PR minimum width failed');
 const prCapture=prDivider.setPointerCapture;prDivider.setPointerCapture=()=>{};
 prDivider.dispatchEvent(new PointerEvent('pointerdown',{pointerId:9,button:0,bubbles:true,cancelable:true}));
 prDivider.dispatchEvent(new PointerEvent('pointermove',{pointerId:9,clientX:root.querySelector('.engi-menu').getBoundingClientRect().right-320,bubbles:true}));
 prDivider.dispatchEvent(new PointerEvent('pointerup',{pointerId:9,bubbles:true}));
 prDivider.setPointerCapture=prCapture;await pause(50);
 if(Math.abs(panel.getBoundingClientRect().width-320)>2)throw Error('PR pointer resize failed');
 prDivider.dispatchEvent(new MouseEvent('dblclick',{bubbles:true}));await pause(50);
 if(Math.abs(panel.getBoundingClientRect().width-280)>2)throw Error('PR width reset failed');
 for(const marker of root.querySelectorAll('.engi-message-dot,.engi-user-marker,.engi-request-mark')) {
   if(getComputedStyle(marker).display!=='none')throw Error('Timeline icon remains in split');
 }
 for(const article of root.querySelectorAll('.engi-session')) {
   if(getComputedStyle(article,'::before').display!=='none')throw Error('Timeline remains in split');
 }
 const firstTitle=rail.querySelector('.engi-open');
 if(!rail.firstElementChild.textContent.includes('Integrate AVM')||!rail.firstElementChild.textContent.includes('gpt-6.1-sol'))throw Error('Summary lost PR/model metadata');
 const toolbar=visibleChat().querySelector('.engi-session-toolbar');
 const chatTitle=visibleChat().querySelector('.engi-open').getBoundingClientRect();
 if(!toolbar||Math.abs(toolbar.getBoundingClientRect().top+toolbar.getBoundingClientRect().height/2-chatTitle.top-chatTitle.height/2)>1||toolbar.getBoundingClientRect().left<chatTitle.right-1||visibleChat().querySelector('[data-session-menu-toggle]'))throw Error('Chat commands are not beside the title on the right');
 const input=visibleChat().querySelector('textarea');
 input.value='Keep draft';input.dispatchEvent(new Event('input',{bubbles:true}));
 if(!rail.firstElementChild.querySelector('[aria-label="Unsent draft"]'))throw Error('Unsent draft indicator missing in summary');
 input.value=' ';input.dispatchEvent(new Event('input',{bubbles:true}));
 if(rail.firstElementChild.querySelector('[aria-label="Unsent draft"]'))throw Error('Empty draft kept its indicator');
 input.value='Keep draft';input.dispatchEvent(new Event('input',{bubbles:true}));

 rail.querySelector('[data-session="session-1"] .engi-open').click();await pause(50);
 if(visibleChat()?.dataset.session!=='session-1')throw Error('Title did not select the chat');
 if(panel.querySelector('.engi-pull-request-card')||!panel.textContent.includes('No pull request for this session'))throw Error('Switching session left an unrelated PR visible');
 if(panel.querySelector('[data-panel-tab="pull-request"]')||!panel.querySelector('[data-panel-tab="scripts"][aria-selected="true"]'))throw Error('Session without a PR did not select Scripts');
 if(rail.querySelector('[aria-current="true"]').closest('[data-session]').dataset.session!=='session-1')throw Error('Selection marker did not move');
 firstTitle.click();await pause(50);
 if(visibleChat().querySelector('textarea').value!=='Keep draft')throw Error('Switch lost draft');
 const body=visibleChat().querySelector('.engi-session-body');
 if(body.clientHeight<100||body.scrollHeight<=body.clientHeight)throw Error('Chat body has no independent viewport: '+JSON.stringify({height:body.clientHeight,scroll:body.scrollHeight}));
 const headerTop=visibleChat().querySelector('.engi-row').getBoundingClientRect().top;
 rail.scrollTop=100;body.scrollTop=100;await pause(50);
 if(Math.abs(headerTop-visibleChat().querySelector('.engi-row').getBoundingClientRect().top)>1)throw Error('Scroll moved fixed header');
 const ids=[...root.querySelectorAll('[id]')].map(node=>node.id);if(new Set(ids).size!==ids.length)throw Error('Duplicate DOM IDs');
 data.sessions[0].title='Renamed session';window.engi.setSnapshot(data);
 if(rail.querySelector('.engi-open')!==firstTitle||!firstTitle.textContent.includes('Renamed'))throw Error('Update replaced summary or left old data');
 rail.querySelector('[data-session="saved"] .engi-open').click();await pause(50);
 if(visibleChat()?.dataset.session!=='saved'||!visibleChat().textContent.includes('Saved reply'))throw Error('Inactive conversation cannot open in right pane');
 const savedBody=visibleChat().querySelector('.engi-session-body');
 savedBody.scrollTop=0;savedBody.dispatchEvent(new WheelEvent('wheel',{deltaY:-80,bubbles:true}));
 savedBody.dispatchEvent(new Event('scroll'));savedBody.dispatchEvent(new Event('scroll'));await pause(250);
 if(savedLoads!==1||savedBody.querySelectorAll('.engi-message').length!==6)throw Error('Inactive history did not load exactly one five-message page');
 if(visibleChat().querySelector('.engi-message-controls,.engi-history-previous,.engi-only-latest'))throw Error('History controls remain in inactive chat');
 if(!savedAnchor.isConnected||Math.abs(savedAnchor.getBoundingClientRect().top-savedAnchorTop)>2)throw Error('Inactive history prepend moved the reading anchor');
 const savedShortcut=visibleChat().querySelector('.engi-scroll-latest');
 if(!savedShortcut||savedShortcut.hidden)throw Error('Inactive chat lacks its floating scroll-to-bottom button');
 savedShortcut.querySelector('button').click();await pause(50);
 if(savedBody.scrollHeight-savedBody.clientHeight-savedBody.scrollTop>1)throw Error('Inactive scroll-to-bottom did not reach latest message');
 savedBody.scrollTop=0;savedBody.dispatchEvent(new WheelEvent('wheel',{deltaY:-80,bubbles:true}));await pause(60);
 if(savedLoads!==1)throw Error('Exhausted inactive history keeps loading');
 const savedInput=visibleChat().querySelector('.engi-compose-input');savedInput.focus();
 savedInput.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowUp',bubbles:true,cancelable:true}));
 await pause(50);
 if(savedInput.value!=='Unloaded saved prompt')throw Error('Inactive chat cannot recall its sent messages');
 savedInput.value='';savedInput.dispatchEvent(new Event('input',{bubbles:true}));

 firstTitle.click();await pause(50);
 root.querySelector('[data-command="settings"]').click();await pause(50);
 const nativeStyles=document.createElement('link');nativeStyles.rel='stylesheet';nativeStyles.href='native.css';
 await new Promise(resolve=>{nativeStyles.onload=resolve;document.head.append(nativeStyles);});
 root.classList.add('engi-preview-detached');
 const settingsScreen=root.querySelector('.engi-settings-screen');
 if(!rail.getClientRects().length||!root.querySelector('.engi-brand').getClientRects().length||!settingsScreen.getClientRects().length)throw Error('Settings replaced split panes');
 const modalBox=settingsScreen.getBoundingClientRect();
 if(settingsScreen.getAttribute('aria-modal')!=='true'||!rail.inert||modalBox.width>641||modalBox.top<20||modalBox.bottom>880)throw Error('Settings modal geometry or isolation is wrong');
 const closeSettings=settingsScreen.querySelector('.engi-settings-close');
 if(!closeSettings.getClientRects().length)throw Error('Settings has no close button');
 if(settingsScreen.querySelector('.engi-settings-header').getBoundingClientRect().height>42)throw Error('Native traffic-light padding leaked into modal header');
 const settingsTitle=settingsScreen.querySelector('.engi-settings-header > span').getBoundingClientRect();
 if(closeSettings.getBoundingClientRect().right>settingsTitle.left)throw Error('Close is not left of Settings');
 const settingsTabs=settingsScreen.querySelector('.engi-settings-tabs'),settingsBody=settingsScreen.querySelector('.engi-settings-body');
 if(settingsTabs.getBoundingClientRect().right>settingsBody.getBoundingClientRect().left+1||settingsTabs.getAttribute('aria-orientation')!=='vertical')throw Error('Sections are not a left sidebar');
 if(settingsBody.getBoundingClientRect().top-settingsScreen.querySelector('.engi-settings-header').getBoundingClientRect().bottom>1)throw Error('Large top gap remains');

 closeSettings.click();await pause(30);
 root.classList.remove('engi-preview-detached');nativeStyles.remove();
 if(!settingsScreen.hidden||rail.inert)throw Error('Close did not restore split interaction');
 root.querySelector('[data-command="settings"]').click();await pause(30);
 window.engi.configure({settings:false});await pause(50);
 const style=document.createElement('style');style.textContent=nativeCSS;document.head.append(style);
 window.engi.configure({detached:true,windowControlsInset:78,windowControlsCenterY:22});await pause(50);
 if(visibleChat().querySelector('.engi-open').getBoundingClientRect().left-listBox.left>30)throw Error('Right chat reserves traffic light space');
 const pending={id:'approval',type:'request',status:'pending',startedAt:'2026-11-22T00:02:00Z',request:{context:'approval-context',body:'Allow changing the worktree?',enabled:true,actions:[{id:'allow',label:'Allow once',primary:true}],questions:[]}};
 body.scrollTop=100;await pause(50);
 data.sessions[0].status='request';data.sessions[0].activities.push(pending);window.engi.setSnapshot(data);
 await pause(100);
 if(body.scrollHeight-body.clientHeight-body.scrollTop>2)throw Error('New request did not scroll active chat to bottom');
 body.scrollTop=100;await pause(50);window.engi.setSnapshot(data);await pause(100);
 if(Math.abs(body.scrollTop-100)>2)throw Error('Unchanged request repeatedly forced chat to bottom');

 if(rail.firstElementChild.querySelector('[data-part="summary-request"]'))throw Error('Selected chat request duplicated in summary');
 if(!visibleChat().querySelector('[data-part="approval"]'))throw Error('Selected chat lost its request');
 rail.querySelector('[data-session="session-1"] .engi-open').click();await pause(50);
 const approval=rail.firstElementChild.querySelector('[data-part="summary-request"]');
 if(!approval?.textContent.includes('Allow changing the worktree?'))throw Error('Request did not appear in summary after switching chats');
 approval.querySelector('[data-response="allow"]').click();
 if(commands.at(-1)?.action!=='allow'||commands.at(-1)?.session!=='session-0'||visibleChat().dataset.session!=='session-1')throw Error('Summary confirmation did not submit independently');
 const otherBody=visibleChat().querySelector('.engi-session-body');otherBody.scrollTop=100;await pause(50);
 pending.request={context:'freeform-context',body:'Choose next step',enabled:true,actions:[],questions:[{id:'next-step',title:'What next?',freeform:true,choices:[]}]};window.engi.setSnapshot(data);
 await pause(100);if(Math.abs(otherBody.scrollTop-100)>2)throw Error('Request in another session moved active chat');
 const form=rail.firstElementChild.querySelector('.engi-question-form'),answer=form.querySelector('.engi-custom');
 answer.value='Run the tests';answer.dispatchEvent(new Event('input',{bubbles:true}));
 window.engi.setSnapshot(data);
 if(rail.firstElementChild.querySelector('.engi-custom')!==answer||answer.value!=='Run the tests')throw Error('Summary answer draft lost on refresh');
 form.requestSubmit();
 if(commands.at(-1)?.answers?.['next-step']?.[0]!=='Run the tests'||commands.at(-1)?.context!=='freeform-context')throw Error('Summary freeform answer did not submit');
 const idsAfterForms=[...root.querySelectorAll('[id]')].map(node=>node.id);
 if(new Set(idsAfterForms).size!==idsAfterForms.length)throw Error('Duplicate IDs after rendering request forms');
 pending.status='answered';data.sessions[0].status='idle';window.engi.setSnapshot(data);
 if(rail.querySelector('[data-part="summary-request"]'))throw Error('Answered request remains in summary');
 firstTitle.click();await pause(50);
 return 'wide';
 """,arguments:["nativeCSS":try! String(contentsOf:root.appendingPathComponent("src/web/native.css"),encoding:.utf8),"touchCSS":try! String(contentsOf:root.appendingPathComponent("src/web/monitor.css"),encoding:.utf8).replacingOccurrences(of:"@media\\s*\\(\\s*pointer\\s*:\\s*coarse\\s*\\)",with:"@media all",options:.regularExpression)],in:nil,in:.page){result in
 switch result {case .success:
   if ProcessInfo.processInfo.environment["ENGI_AIRPLANE_SPLIT_SCREENSHOT"] != nil {
     web.takeSnapshot(with:nil){image,_ in
       if let image=image,let tiff=image.tiffRepresentation,let bitmap=NSBitmapImageRep(data:tiff),let png=bitmap.representation(using:.png,properties:[:]){try? png.write(to:URL(fileURLWithPath:"/tmp/engi-split.png"))}
     }
   }
   web.frame.size.width=700
   web.evaluateJavaScript("window.engi.configure({});") {_,_ in
     DispatchQueue.main.asyncAfter(deadline:.now()+0.2){
       web.evaluateJavaScript("""
       (()=>{const root=document.getElementById('engi-ui-preview');if(root.classList.contains('engi-split-mode'))throw Error('Split remains on narrow screen');if(root.querySelector('.engi-session-rail').getClientRects().length)throw Error('Rail visible on narrow screen');if(root.querySelector('.engi-pull-request-panel').getClientRects().length)throw Error('PR panel visible on narrow screen');if(!root.classList.contains('engi-session-mode'))throw Error('Resize lost selected chat');const chat=root.querySelector('.engi-list .engi-session:not([hidden])');
       if(!chat.querySelector('.engi-session-context').getClientRects().length||!chat.querySelector('.engi-row > .engi-header-pr-status').getClientRects().length)throw Error('Compact chat lost PR/context metadata');

       if(chat.querySelector('[data-command="open-pr"]')?.getClientRects().length)throw Error('Removed PR icon remains visible');
       // Compact chat/tools paging is exercised through touch gestures in check-web-chat-swipes.swift.
       root.querySelector('.engi-list [data-command="session-back"]').click();if(root.classList.contains('engi-session-mode'))throw Error('Narrow Back failed');return 'PASS: wide split, summary metadata, selection, saved conversations, stable draft, independent scroll, responsive return';})()
       """){value,error in if let error=error{print(error);exit(1)};print(value!);exit(0)}
     }
   }case .failure(let error):print(error);exit(1)}
}
}}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+35){print("Timed out");exit(1)}
app.run()
