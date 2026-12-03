// Component lifecycle and targeted mutations in a hidden WebKit view, using synthetic data.
import AppKit
import WebKit

let application = NSApplication.shared
application.setActivationPolicy(.prohibited)
let configuration = WKWebViewConfiguration()
configuration.websiteDataStore = .nonPersistent()
let webView = WKWebView(frame: NSRect(x: 0, y: 0, width: 460, height: 844), configuration: configuration)
let window = NSWindow(contentRect: webView.frame, styleMask: .borderless, backing: .buffered, defer: false)
window.contentView = webView

final class Check: NSObject, WKNavigationDelegate {
    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        webView.callAsyncJavaScript("""
        const pause = () => new Promise(resolve => setTimeout(resolve, 80));
        const assert = (condition, message) => { if (!condition) throw new Error(message); };
        const root = document.getElementById('engi-ui-preview');
        window.engi.destroy();
        const events = [];
        let rejectSeen = false;
        window.engi = window.EngiMonitor.mount(root, event => {
          events.push(event);
          return !(rejectSeen && event.type === 'seen');
        }, {live: true, settings: false});

        // Never-opened rows must not construct or parse their hidden content.
        const lazy = {
          id:'lazy',title:'Collapsed session',app:'Test',status:'idle',expanded:false,
          authoritative:true,history:{messages:[],exhausted:true},
          activities:[{id:'lazy-message',type:'message',role:'agent',html:'<p>Initial hidden text</p>'}],
        };
        const lazyData={sessions:[lazy],usage:[]};
        window.engi.setSnapshot(lazyData);
        const lazyRow=root.querySelector('.engi-session');
        assert(lazyRow.querySelector('.engi-detail').childElementCount===0,'Collapsed row eagerly mounted its body');
        assert(!lazyRow.querySelector('.engi-message,.engi-compose-input,.engi-question'),'Collapsed content exists before opening');
        lazy.activities[0].html='<p>Latest hidden text</p>';
        window.engi.setSnapshot(lazyData);
        assert(lazyRow.querySelector('.engi-detail').childElementCount===0,'A hidden update hydrated the row');
        lazyRow.querySelector('.engi-open').click();await pause();
        assert(lazyRow.querySelector('.engi-message').textContent.includes('Latest hidden text'),'First disclosure did not render the latest state');
        const lazyEditor=lazyRow.querySelector('.engi-compose-input');
        lazyEditor.value='Lazy draft';lazyEditor.dispatchEvent(new Event('input',{bubbles:true}));
        lazyRow.querySelector('.engi-open').click();await pause();
        assert(!lazyRow.classList.contains('is-expanded')&&lazyEditor.isConnected,'Collapse destroyed mounted content');
        lazyRow.querySelector('.engi-open').click();await pause();
        assert(lazyRow.querySelector('.engi-compose-input')===lazyEditor&&lazyEditor.value==='Lazy draft','Reopening replaced the editor or lost its draft');
        const revealed={...lazy,id:'reveal-only'};
        window.engi.setSnapshot({sessions:[revealed],usage:[]});
        assert(!root.querySelector('.engi-session-body'),'Unopened revealed row was mounted early');
        window.engi.reveal(revealed.id);await pause();
        assert(root.querySelector('.engi-session-body'),'Programmatic reveal did not hydrate content');
        const chatted={...lazy,id:'chat-only'};
        window.engi.setSnapshot({sessions:[chatted],usage:[]});
        root.querySelector('[data-command="session"]').click();await pause();
        assert(root.classList.contains('engi-session-mode')&&root.querySelector('.engi-session-body'),'Direct chat entry did not hydrate content');
        root.querySelector('[data-command="session-back"]').click();await pause();

        const session = {
          id: 'component-test', title: 'Original title', app: 'Test', status: 'idle', directory:'/demo', model:'Codex', branch:'main',
          expanded: true, authoritative: true,
          activities: [{id: 'message:1', type: 'message', role: 'agent', html: '<p>Original message</p>'}],
          history: {messages: []},
        };
        const data = {sessions: [session], usage: [{label: 'weekly', remaining: 80, reset: 'Tomorrow'}]};
        window.engi.setSnapshot(data);
        await pause();

        const article = root.querySelector('.engi-session');
        const title = article.querySelector('.engi-open-title');
        const message = article.querySelector('.engi-latest');
        const content = message.querySelector('[data-bind="content"]');
        const input = article.querySelector('.engi-compose-input');
        const metadata=article.querySelector('.engi-session-context .engi-meta');
        assert(metadata&&!article.querySelector('.engi-session-body .engi-meta'),'Metadata did not move from footer to header');
        assert(metadata.getBoundingClientRect().bottom<=message.getBoundingClientRect().top,'Session metadata is below messages');

        const quota = root.querySelector('.engi-usage');
        input.value = 'Keep my draft';
        input.dispatchEvent(new Event('input', {bubbles: true}));
        input.focus();
        input.setSelectionRange(3, 7);
        await pause();

        let titleWrites = 0;
        let messageWrites = 0;
        const titleObserver = new MutationObserver(records => titleWrites += records.length);
        const messageObserver = new MutationObserver(records => messageWrites += records.length);
        titleObserver.observe(title, {childList: true, characterData: true, subtree: true});
        messageObserver.observe(content, {childList: true, characterData: true, subtree: true});

        // Mutating a host snapshot must not mutate the retained previous view model.
        session.title = 'Changed title';
        window.engi.setSnapshot(data);
        await pause();
        assert(titleWrites === 1, `Title changed ${titleWrites} times instead of once`);
        assert(messageWrites === 0, 'Changing a title touched message content');
        assert(article.querySelector('.engi-compose-input') === input, 'Title change replaced the editor');
        assert(input.value === 'Keep my draft', 'Title change lost the draft');
        assert(document.activeElement === input && input.selectionStart === 3 && input.selectionEnd === 7,
          'Title change lost editor focus or selection');

        session.activities[0].html = '<p>Changed message</p>';
        window.engi.setSnapshot(data);
        await pause();
        assert(messageWrites === 1, `Message content changed ${messageWrites} times instead of once`);
        assert(article.querySelector('.engi-latest') === message, 'Content change replaced the message root');
        assert(titleWrites === 1, 'Message change rewrote the title');

        window.engi.setSnapshot(data);
        await pause();
        assert(titleWrites === 1 && messageWrites === 1, 'Identical snapshot rewrote content');
        assert(root.querySelector('.engi-usage') === quota, 'Identical snapshot replaced the quota');
        titleObserver.disconnect();
        messageObserver.disconnect();
        window.engi.messageResult(session.id, 'Keep my draft', true);
        assert(input.value === '', 'Confirmed delivery did not clear the draft');
        window.engi.messageResult(session.id, 'Retry this message', false);
        assert(input.value === 'Retry this message', 'Failed delivery did not retain its draft');
        input.setSelectionRange(3, 7);


        const second = {...session, id: 'second', title: 'Second', activities: []};
        data.sessions = [second, session];
        window.engi.setSnapshot(data);
        await pause();
        assert(root.querySelectorAll('.engi-session')[1] === article, 'Reordering replaced the session');
        assert(document.activeElement === input && input.selectionStart === 3, 'Reordering lost editor selection');
        data.sessions = [second];
        window.engi.setSnapshot(data);
        assert(!article.isConnected, 'Deleted session remains connected');
        data.sessions = [session];
        window.engi.setSnapshot(data);
        assert(root.querySelector('.engi-session') !== article, 'Reinserted session reused a removed component');

        const list = document.createElement('div');
        const updateItem = (element, model) => { element.textContent = model.title; };
        const first = [{_key: '__proto__', title: 'Safe'}, {_key: 'b', title: 'Second'}];
        window.EngiViews.core.updateList(list, first, null, updateItem);
        const retained = list.firstElementChild;
        window.EngiViews.core.updateList(list, [first[1], first[0]], first, updateItem);
        assert(list.lastElementChild === retained, 'Keyed list lost identity');
        let rejected = false;
        try {
          window.EngiViews.core.updateList(list, [first[0], first[0]], first, updateItem);
        } catch { rejected = true; }
        assert(rejected && list.children.length === 2, 'Duplicate keys changed the DOM');

        const draftSession = {...session, id:'draft-pr-test',pullRequest:{pull_request:{number:42,title:'Draft feature',url:'https://github.com/example/demo/pull/42',draft:true}}};
        const draftData = {sessions:[draftSession],usage:[]};
        window.engi.setSnapshot(draftData);await pause();
        const draftButton = root.querySelector('[data-command="ready-pr"]');
        assert(draftButton?.tagName==='BUTTON','Draft indicator is not a button');
        const beforeReady = events.length;
        draftButton.click();
        const readyDialog=root.querySelector('.engi-repository-operation:not(.engi-new-conversation)');
        assert(readyDialog.open&&readyDialog.textContent.includes('/pull/42'),'Draft confirmation is missing the PR identity');
        assert(events.length===beforeReady,'Opening draft confirmation already sent a command');
        readyDialog.querySelector('[data-ready-cancel]').click();
        assert(!readyDialog.open&&!events.some(event=>event.request?.action==='ready_pull_request'),'Cancel changed draft status');
        draftButton.click();readyDialog.querySelector('[data-ready-confirm]').click();
        const readyRequest=events.at(-1).request;
        assert(readyRequest.action==='ready_pull_request'&&readyRequest.url===draftSession.pullRequest.pull_request.url,'Ready action sent the wrong pull request');
        assert(readyDialog.querySelector('[data-ready-confirm]').disabled,'Ready action permits duplicate submission');
        window.engi.setSnapshot({...draftData,repositoryAction:{phase:'done',operationId:readyRequest.id,error:'Synthetic GitHub failure'}});
        assert(readyDialog.open&&!readyDialog.querySelector('[data-ready-confirm]').disabled&&readyDialog.textContent.includes('Synthetic GitHub failure'),'Ready error is not retryable');
        readyDialog.querySelector('[data-ready-confirm]').click();
        const retriedReady=events.at(-1).request;
        window.engi.setSnapshot({...draftData,sessions:[{...draftSession,pullRequest:{pull_request:{...draftSession.pullRequest.pull_request,draft:false}}}],repositoryAction:{phase:'ready',operationId:retriedReady.id}});
        assert(!readyDialog.open&&!root.querySelector('[data-command="ready-pr"]'),'Ready success did not remove Draft and close the confirmation');

        for (const [ci, label] of [['pending','CI running'],['success','CI passed'],['failure','CI failed'],['error','CI error'],['expected','CI expected']]) {
          window.engi.setSnapshot({...draftData,sessions:[{...draftSession,pullRequest:{pull_request:{...draftSession.pullRequest.pull_request,draft:false,ci}}}]});
          const indicator=root.querySelector('.engi-pr-indicator.is-ci');
          assert(indicator?.getAttribute('aria-label')===label&&indicator.querySelector('svg'),'CI status is missing or incorrect: '+ci);
        }
        window.engi.setSnapshot({...draftData,sessions:[{...draftSession,pullRequest:{pull_request:{...draftSession.pullRequest.pull_request,draft:false,ci:null}}}]});
        assert(!root.querySelector('.engi-pr-indicator.is-ci'),'Missing checks were shown as successful CI');

        for (const state of ['merged','closed']) {
          window.engi.setSnapshot({...draftData,sessions:[{...draftSession,pullRequest:{pull_request:{...draftSession.pullRequest.pull_request,state,draft:true,ci:'success'}}}]});
          assert(root.querySelector('.engi-pr-number')?.textContent==='#42','Closed PR lost its link');
          assert(root.querySelector('.is-pr-'+state),'PR lifecycle status is missing: '+state);
          assert(!root.querySelector('[data-command="ready-pr"]'),'Closed PR still offers to remove Draft');
        }

        const renameSession = {id:'rename-test',title:'Before',canRename:true,app:'Terminal',status:'idle',expanded:true,authoritative:true,activities:[],history:{messages:[]}};
        const renameData = {sessions:[renameSession],usage:[],repositoryAction:{phase:'renamed',operationId:'old-operation'}};
        window.engi.setSnapshot(renameData);await pause();
        root.querySelector('[data-command="rename"]').click();
        const dialog=root.querySelector('.engi-repository-operation:not(.engi-new-conversation)');
        let name=dialog.querySelector('[data-rename-name]');
        assert(dialog.open&&name.value==='Before','Rename dialog did not preload current name');
        name.value='New <name> & title';name.dispatchEvent(new Event('input',{bubbles:true}));
        dialog.querySelector('form').requestSubmit();
        let request=events.at(-1).request;
        assert(request.action==='rename'&&request.session==='rename-test'&&request.name==='New <name> & title','Rename payload is incorrect');
        assert(dialog.open,'Old rename result closed a new operation');
        window.engi.setSnapshot({...renameData,sessions:[{...renameSession,title:request.name}],repositoryAction:{phase:'renamed',operationId:request.id}});
        assert(!dialog.open&&root.querySelector('.engi-open-title').textContent===request.name,'Successful rename did not update title and close dialog');
        root.querySelector('[data-command="rename"]').click();
        name=dialog.querySelector('[data-rename-name]');name.value='Retry draft';name.dispatchEvent(new Event('input',{bubbles:true}));
        dialog.querySelector('form').requestSubmit();request=events.at(-1).request;
        window.engi.setSnapshot({...renameData,repositoryAction:{phase:'done',operationId:request.id,error:'Synthetic rename failure'}});
        assert(dialog.open&&!dialog.querySelector('[data-rename-name]').disabled&&dialog.querySelector('[data-rename-name]').value==='Retry draft','Rename error lost editable draft');
        assert(dialog.textContent.includes('Synthetic rename failure'),'Rename error was not shown');
        dialog.querySelector('[data-rename-cancel]').click();assert(!dialog.open,'Rename cancel failed');
        const menuSession={...renameSession,id:'menu-test',status:'working',canInterrupt:true,app:'Terminal'};
        const menuData={sessions:[menuSession,{...renameSession,id:'other-menu',title:'Other'}],usage:[]};
        window.engi.setSnapshot(menuData);await pause();
        const menuRow=root.querySelector('[data-session="menu-test"]');
        const trigger=menuRow.querySelector('[data-session-menu-toggle]');
        const menu=menuRow.querySelector('[popover]');
        const visibleHeaderCommands=[...menuRow.querySelectorAll('.engi-row [data-command]')].filter(button=>button.getClientRects().length).map(button=>button.dataset.command);
        assert(visibleHeaderCommands.every(command=>['toggle','history','latest'].includes(command)),'Commands leaked outside overflow menu');
        assert(!menuRow.querySelector('.engi-message-controls,.engi-history-previous,.engi-only-latest'),'History controls remain in the session list');

        assert(!menu.matches(':popover-open')&&!menu.querySelector('button').getClientRects().length,'Closed menu is visible');
        trigger.click();await pause();
        assert(menu.matches(':popover-open')&&trigger.getAttribute('aria-expanded')==='true','Commands menu did not open');
        for(const command of ['session','activate-application','rename'])assert(menu.querySelector(`[data-command="${command}"]`),'Missing command '+command);
        assert(!menu.querySelector('[data-command="interrupt"]'),'Stop remained in the menu');
        assert(!menu.querySelector('[data-command="open"]'),'Terminal action is duplicated');
        assert([...menu.querySelectorAll('.engi-session-menu-item')].every(item=>item.querySelector('[data-menu-icon] svg')),'A menu command has no icon');

        const close=menu.querySelector('[data-session-menu-close]');
        const anchor=trigger.getBoundingClientRect(),closeBounds=close.getBoundingClientRect();
        const firstItem=menu.querySelector('.engi-session-menu-item').getBoundingClientRect();
        assert(!menu.querySelector('.engi-session-menu-header')&&closeBounds.top<firstItem.bottom&&closeBounds.bottom>firstItem.top,'Close dots occupy an extra row');
        assert(Math.abs((closeBounds.top+closeBounds.bottom-firstItem.top-firstItem.bottom)/2)<1,'Close dots are not centered on first command');
        assert(getComputedStyle(close).borderRadius==='50%'&&getComputedStyle(close).backgroundImage!=='none','Close dots lack circular background');
        close.focus();
        const focusedClose=close.getBoundingClientRect();
        assert(!close.classList.contains('engi-toggle')&&getComputedStyle(close).position==='absolute'&&Math.abs(focusedClose.width-focusedClose.height)<1,'Shared hover/focus styles distort the close button');
        menu.querySelector('.engi-session-menu-item').focus();



        assert(Math.abs(anchor.top-closeBounds.top)<1&&Math.abs(anchor.right-closeBounds.right)<1,'Menu close dots do not coincide with trigger');
        const bounds=menu.getBoundingClientRect();
        assert(bounds.width<248&&getComputedStyle(menu).width!=='248px','Menu retained a fixed width');
        assert(bounds.left>=0&&bounds.right<=innerWidth&&bounds.top>=0&&bounds.bottom<=innerHeight,'Commands menu escaped viewport');
        const press=key=>document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key,bubbles:true,cancelable:true}));
        press('End');assert(document.activeElement===menu.querySelector('[data-command="rename"]'),'Menu End did not select last command');
        press('Home');assert(document.activeElement===menu.querySelector('[data-command="session"]'),'Menu Home did not select first command');
        press('Escape');await pause();
        assert(!menu.matches(':popover-open')&&document.activeElement===trigger,'Escape did not close menu and restore focus');
        for (const key of ['ArrowLeft','ArrowRight','ArrowUp','ArrowDown']) {
          trigger.focus();press(key);
          assert(!menu.matches(':popover-open')&&trigger.getAttribute('aria-expanded')==='false','Arrow navigation opened the commands menu: '+key);
        }
        for (const key of ['Enter',' ']) {
          trigger.focus();press(key);
          assert(menu.matches(':popover-open')&&menu.contains(document.activeElement),'Explicit keyboard activation did not open the menu');
          press('Escape');
        }
        trigger.click();root.querySelector('[data-session="other-menu"] [data-session-menu-toggle]').click();await pause();
        assert(root.querySelectorAll(':popover-open').length===1&&!menu.matches(':popover-open'),'Two command menus stayed open');
        root.querySelector('.engi-list').click();await pause();assert(!root.querySelector(':popover-open'),'Outside click did not dismiss menu');
        trigger.click();const beforeClose=events.length;menu.querySelector('[data-session-menu-close]').click();
        assert(!menu.matches(':popover-open')&&events.length===beforeClose,'Close dots did more than dismiss the menu');
        for(const downTarget of [trigger, close]) {
          trigger.click();
          downTarget.dispatchEvent(new PointerEvent('pointerdown',{bubbles:true,pointerId:7,pointerType:'touch'}));
          menu.hidePopover();
          trigger.dispatchEvent(new MouseEvent('click',{bubbles:true,cancelable:true,detail:1}));
          assert(!menu.matches(':popover-open'),'The same tap reopened a light-dismissed menu');
        }

        const stop=menuRow.querySelector('.engi-composer [data-command="interrupt"]');
        assert(stop&&!stop.disabled&&!stop.textContent.trim()&&stop.querySelector('.engi-stop-mark'),'Stop is not an icon-only progress control');
        const workingEditor=menuRow.querySelector('.engi-compose-input');
        assert(workingEditor&&!workingEditor.disabled&&workingEditor.getClientRects().length,'Working session list hides or disables its editor');
        workingEditor.value='Draft during work';workingEditor.dispatchEvent(new Event('input',{bubbles:true}));
        const sentBefore=events.filter(event=>event.type==='message').length;
        workingEditor.closest('form').requestSubmit();
        assert(events.filter(event=>event.type==='message').length===sentBefore,'Working session list sent a message');
        assert(!menuRow.querySelector('.engi-preview-work-row .engi-work-stop'),'Stop remained beside progress');
        stop.click();assert(events.at(-1).type==='interrupt','Progress Stop did not dispatch');
        trigger.click();window.dispatchEvent(new Event('resize'));assert(!menu.matches(':popover-open'),'Viewport resize left a misplaced menu open');
        trigger.click();menu.querySelector('[data-command="session"]').click();await pause();
        const toolbar=menuRow.querySelector('.engi-session-toolbar');
        assert(toolbar?.getAttribute('role')==='toolbar'&&!menuRow.querySelector('[data-session-menu-toggle]'),'Chat still has overflow dots instead of command buttons');
        const renameButton=toolbar.querySelector('[data-command="rename"]');
        assert(renameButton?.title==='Rename…'&&renameButton.getAttribute('aria-label')==='Rename…','Toolbar command lacks tooltip or accessible name');

        window.engi.setSnapshot({sessions:[{...menuSession,status:'idle'}],usage:[]});await pause();
        assert(menuRow.querySelector('.engi-compose-input')===workingEditor&&workingEditor.value==='Draft during work','Completion replaced the editor or lost the working draft');
        assert(menuRow.querySelector('[data-focus="compose-send"]')===stop&&stop.type==='submit'&&!stop.disabled&&!stop.hasAttribute('data-command'),'Stop did not become Send in place');

        const quotaData={sessions:[],usage:[{label:'weekly',remaining:80,reset:'Tomorrow',resetsAt:1800000000}],usageResets:{phase:'ready',generation:0,availableCount:1,credits:[{title:'Full reset',expiresAt:1800000000}]}};
        window.engi.setSnapshot(quotaData);await pause();
        const capsule=root.querySelector('.engi-usage'),quotaSlot=root.querySelector('.engi-usage-slot');
        const footerHeight=root.querySelector('.engi-footer').getBoundingClientRect().height;
        const slotHeight=quotaSlot.getBoundingClientRect().height;
        const brand=root.querySelector('.engi-brand'),tools=brand.querySelector('.engi-tools');
        assert(brand.contains(quotaSlot),'Usage is not in the header');
        const usageBounds=root.querySelector('.engi-usage-windows').getBoundingClientRect(),toolsBounds=tools.getBoundingClientRect();
        const brandBounds=brand.getBoundingClientRect();
        assert(usageBounds.top>=brandBounds.top+24&&Math.abs(brandBounds.right-usageBounds.right-12)<2,
          'Usage is not in the second header row with the shared right inset');

        assert(capsule.getBoundingClientRect().width<100&&capsule.querySelector('.engi-usage-percent').textContent==='80%','Quota did not collapse to percentage');
        assert(getComputedStyle(capsule).backgroundImage==='none'&&getComputedStyle(capsule).backgroundColor==='rgba(0, 0, 0, 0)'&&getComputedStyle(capsule).borderTopWidth==='0px','Compact percentages have a surface');
        assert(getComputedStyle(capsule.querySelector('.engi-usage-name')).display==='none'&&getComputedStyle(capsule.querySelector('.engi-usage-date')).display==='none','Collapsed quota exposes details');
        const resetTrigger=capsule.querySelector('[data-command="reset-credits"]');
        resetTrigger.click();
        assert(events.at(-1).type==='reset-credits'&&capsule.classList.contains('is-showing-resets'),'Quota click did not request resets');
        window.engi.setSnapshot({...quotaData,usageResets:{...quotaData.usageResets,generation:1}});await pause();
        assert(!capsule.querySelector('.engi-reset-list').hidden&&capsule.getBoundingClientRect().width>200&&getComputedStyle(capsule.querySelector('.engi-usage-name')).display!=='none'&&getComputedStyle(capsule.querySelector('.engi-usage-date')).display!=='none','Reset disclosure is not full width with details');
        assert(/[0-9]{1,2} [A-Za-z]+(?:,| at) [0-9]{2}:[0-9]{2}/.test(capsule.querySelector('.engi-usage-date').textContent),'Full quota is missing reset date and time: '+capsule.querySelector('.engi-usage-date').textContent);
        resetTrigger.click();root.querySelector('.engi-product').focus();await pause();
        assert(capsule.getBoundingClientRect().width<100,'Closing resets did not restore compact quota');
        assert(Math.abs(root.querySelector('.engi-footer').getBoundingClientRect().height-footerHeight)<1&&Math.abs(quotaSlot.getBoundingClientRect().height-slotHeight)<1,'Quota disclosure moved the footer');
        const finishedSession={...session,id:'seen-test',status:'finished',completion:42,appId:'engi',app:'Engi',directory:'/work'};
        const finishedData={sessions:[finishedSession],usage:[]};
        window.engi.setSnapshot(finishedData);
        const seenRow=root.querySelector('[data-session="seen-test"]');
        for(const [command,target] of [['open-vscode','vscode'],['open-terminal','terminal']]) {
          const button=seenRow.querySelector(`[data-command="${command}"]`);
          assert(button?.querySelector('svg'), 'Engi destination command or icon is missing');
          button.click();
          assert(events.at(-1).type==='repository-action'&&events.at(-1).request.action==='open_session'&&events.at(-1).request.session==='seen-test'&&events.at(-1).request.target===target,'Engi destination was not sent with exact session and application');
        }
        assert(!seenRow.querySelector('.engi-row button[data-command="seen"]'),'Finished badge returned');
        seenRow.querySelector('[data-command="leave-session"]').click();
        assert(events.at(-1).type==='repository-action'&&events.at(-1).request.action==='leave'&&events.at(-1).request.session==='seen-test','Leave Engi session was not dispatched');
        const toggleSession={id:'toggle-mode',title:'Mode test',app:'Test',status:'idle',expanded:true,authoritative:true,history:{messages:[],exhausted:false},activities:[
          {id:'older-mode',type:'message',role:'agent',startedAt:'2026-11-29T10:00:00Z',html:'<p>Older</p>'},
          {id:'latest-mode',type:'message',role:'agent',startedAt:'2026-11-29T10:00:01Z',html:'<p>Latest</p>'},
        ]};
        window.engi.setSnapshot({sessions:[toggleSession],usage:[]});await pause();
        const messageBlock=root.querySelector('.engi-messages');
        assert(!messageBlock.querySelector('.engi-message-controls,.engi-only-latest')&&messageBlock.querySelectorAll('.engi-message').length===1,'List is not latest-only');
        const historyRequests=()=>events.filter(event=>event.type==='history').length;
        const before=historyRequests();
        toggleSession.activities.push({id:'next-mode',type:'message',role:'agent',startedAt:'2026-11-29T10:00:02Z',html:'<p>Next</p>'});
        window.engi.setSnapshot({sessions:[toggleSession],usage:[]});
        assert(messageBlock.querySelectorAll('.engi-message').length===1&&messageBlock.textContent.includes('Next'),'Latest update did not replace the list message');
        toggleSession.activities=toggleSession.activities.slice(-1);
        window.engi.setSnapshot({sessions:[toggleSession],usage:[]});
        assert(messageBlock.querySelectorAll('.engi-message').length===1,'Snapshot eviction changed latest-only presentation');
        assert(historyRequests()===before,'Latest-only list fetched earlier history');
        const imageUrl='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jf0kAAAAASUVORK5CYII=';
        const imageSession={...session,id:'image-test',status:'idle',expanded:true,history:{messages:[]}};
        window.engi.setSnapshot({sessions:[imageSession],usage:[]});await pause();
        const imageForm=root.querySelector('.engi-composer');
        const imageInput=imageForm.querySelector('textarea');
        const pasteImage=async()=>{
          const transfer=new DataTransfer();
          transfer.items.add(new File([Uint8Array.from(atob(imageUrl.split(',')[1]),c=>c.charCodeAt(0))],'clipboard.png',{type:'image/png'}));
          const event=new Event('paste',{bubbles:true,cancelable:true});
          Object.defineProperty(event,'clipboardData',{value:transfer});
          imageInput.dispatchEvent(event);await pause();
        };
        await pasteImage();
        const thumbnail=imageForm.querySelector('.engi-attachment img');
        assert(thumbnail&&thumbnail.complete&&thumbnail.naturalWidth===1,'Pasted image preview did not load');
        assert(!imageForm.querySelector('[type="submit"]').disabled&&imageForm.classList.contains('has-draft'),'Image-only message cannot be sent');
        imageForm.requestSubmit();
        let imageSend=events.at(-1);
        assert(imageSend.type==='message'&&imageSend.text===''&&imageSend.images[0]===imageUrl,'Pasted image was not sent as an attachment');
        window.engi.messageResult('image-test','',false,imageSend.images);
        assert(imageForm.querySelectorAll('.engi-attachment').length===1,'Failed delivery lost the image draft');
        const savedImages=window.engi.presentation();
        window.engi.restorePresentation(savedImages);await pause();
        assert(imageForm.querySelector('.engi-attachment img')?.naturalWidth===1,'Reloading presentation lost the image');
        window.engi.messageResult('image-test','',true,imageSend.images);
        assert(!imageForm.querySelector('.engi-attachment')&&imageForm.querySelector('[type="submit"]').disabled,'Successful delivery did not clear attachments');
        await pasteImage();imageForm.querySelector('[data-remove-image]').click();
        assert(!imageForm.querySelector('.engi-attachment'),'Remove image did not remove the attachment');
        imageInput.value='Caption';imageInput.dispatchEvent(new Event('input',{bubbles:true}));
        await pasteImage();imageForm.requestSubmit();imageSend=events.at(-1);
        assert(imageSend.text==='Caption'&&imageSend.images.length===1,'Text and image were not sent together');
        const imageFieldBox=imageInput.getBoundingClientRect(),imageSendBox=imageForm.querySelector('[type="submit"]').getBoundingClientRect();
        assert(imageSendBox.top>=imageFieldBox.top&&imageSendBox.bottom<=imageFieldBox.bottom,'Attachment preview moved Send outside the text field');
        return 'PASS: components, menus, quota, corner controls and latest-only summaries';
        """, arguments: [:], in: nil, in: .page) { result in
            switch result {
            case .success(let value): print(value); exit(0)
            case .failure(let error): print(error); exit(1)
            }
        }
    }
}

let check = Check()
webView.navigationDelegate = check
let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
webView.loadFileURL(root.appendingPathComponent("src/web/index.html"), allowingReadAccessTo: root)
DispatchQueue.main.asyncAfter(deadline: .now() + 25) { print("Timed out"); exit(1) }
application.run()
