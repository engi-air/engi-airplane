// Verify non-live repository rows remain separate from live session controls/counters.
import AppKit
import WebKit
let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let width = Double(ProcessInfo.processInfo.environment["ENGI_AIRPLANE_PREVIEW_WIDTH"] ?? "460")!
let web = WKWebView(frame: NSRect(x: 0,y: 0,width: width,height: 844))
let window = NSWindow(contentRect: web.frame,styleMask: .borderless,backing: .buffered,defer: false)
window.contentView = web
final class Check: NSObject,WKNavigationDelegate {
    func webView(_ web: WKWebView,didFinish navigation: WKNavigation!) {
        web.callAsyncJavaScript("""
        const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
        const root=document.getElementById('engi-ui-preview');window.engi.destroy();
        const events=[];window.engi=window.EngiMonitor.mount(root,e=>events.push(e),{live:true});
        const base={repository:'/demo',repositoryName:'Demo',error:null,pullRequests:[]};
        const entries=[{...base,id:'resume:1',kind:'resume',savedSession:{id:'saved'},history:{messages:[{id:'latest',role:'agent',html:'<p>Saved response.</p>'}],loading:false,exhausted:false,error:null},worktree:{local:{dirty:true,ahead:3,added:7,removed:2}},pullRequests:[{number:4,title:'Review',url:'https://github.com/example/demo/pull/4',base:'main',state:'open',details:{review:'waiting',newComments:true}}],title:'Saved task',directory:'/demo/feature',branch:'feature'},{...base,id:'worktree:2',kind:'worktree',title:'New branch',directory:'/demo/new',branch:'new'},{...base,id:'pr:3',kind:'pull_request',title:'Remote change',directory:null,branch:'remote',pullRequests:[{number:3,title:'Remote change',url:'https://github.com/example/demo/pull/3',base:'main',draft:true}]}];
        const snapshot={animate:false,sessions:[{id:'live',title:'Live session',app:'Test',status:'idle',directory:'/demo/main',activities:[]}],repositoryEntries:entries,usage:[]};
        window.engi.setSnapshot(snapshot);await pause(60);
        const container=root.querySelector('.engi-repository-entries');
        for (const exhausted of [false, true]) {
            const unloaded = {...entries[0], id: 'resume:cold:' + exhausted,
                history: {messages: [], loading: false, exhausted, error: null}};
            const coldSnapshot = {...snapshot, repositoryEntries: [unloaded, ...entries.slice(1)]};
            window.engi.setSnapshot(coldSnapshot);
            const beforeLoad = events.length;
            container.firstElementChild.querySelector('[data-repository-toggle]').click();
            await pause(20);
            const requests = () => events.slice(beforeLoad).filter(event => event.type === 'history' && event.session === unloaded.id);
            if (requests().length !== 1 || requests()[0].count !== 1)
                throw Error('Empty history state suppressed initial saved-message loading');
            window.engi.setSnapshot(coldSnapshot);
            await pause(20);
            if (requests().length !== 1) throw Error('Snapshot repeated the initial history request');
            container.firstElementChild.querySelector('[data-repository-toggle]').click();
            container.firstElementChild.querySelector('[data-repository-toggle]').click();
            if (requests().length !== 2) throw Error('Explicit reopening did not retry empty saved history');
            window.engi.setSnapshot({...snapshot, repositoryEntries: [{...unloaded, history: entries[0].history}, ...entries.slice(1)]});
            if (!container.firstElementChild.textContent.includes('Saved response.'))
                throw Error('Initial saved-message result did not render');
            container.firstElementChild.querySelector('[data-repository-toggle]').click();
        }
        window.engi.setSnapshot(snapshot);
        if(container.children.length!==3||container.previousElementSibling!==root.querySelector('.engi-session-groups'))throw Error('Candidates must follow live rows');
        const live = root.querySelector('[data-session="live"]');
        for (const selector of ['.engi-row', '.engi-open', '.engi-group-marker', '.engi-open-title']) {
            const expected = live.querySelector(selector).getBoundingClientRect().left;
            for (const entry of container.children) {
                const actual = entry.querySelector(selector).getBoundingClientRect().left;
                if (Math.abs(actual - expected) > 0.5) throw Error('Inactive row is shifted: ' + selector + ' ' + JSON.stringify({expected, actual}));
            }
        }
        if(root.querySelector('.engi-overview').textContent!=='1 idle')throw Error('Candidates changed live counters');
        if(container.querySelector('.engi-detail textarea,.engi-detail [data-command],.engi-detail .engi-composer'))throw Error('Candidate row exposed live or launch actions');
        const destinations=container.firstElementChild.querySelectorAll('.engi-row [data-target="vscode"],.engi-row [data-target="terminal"]');
        if(destinations.length!==2||destinations[0].querySelector('.engi-app-divider'))throw Error('Standalone application icons missing');
        destinations[0].click();
        if(events.at(-1)?.request?.target!=='vscode'||container.firstElementChild.querySelector('[data-repository-toggle]').getAttribute('aria-expanded')!=='false')throw Error('Application icon toggled row instead of opening folder');
        const existing=container.children[1];
        if(existing.querySelectorAll('[data-target="vscode"],[data-target="terminal"]').length!==2)throw Error('Existing worktree application icons missing');
        window.engi.setSnapshot({...snapshot,repositoryEntries:entries.map((entry,index)=>index===1?{...entry,worktree:{available:false}}:entry)});
        if(container.children[1].querySelector('[data-repository-action="open"],.engi-managed-session-placeholder'))throw Error('Missing worktree must hide all launch destinations');
        window.engi.setSnapshot(snapshot);
        const sleeping=container.firstElementChild.querySelector('.engi-sleeping-robot');
        const idle=root.querySelector('.engi-session-mark');
        if(!sleeping||sleeping.getBoundingClientRect().width!==idle.getBoundingClientRect().width||sleeping.getBoundingClientRect().height!==idle.getBoundingClientRect().height)throw Error('Resumable robot must match idle size');
        const disclosure=container.firstElementChild.querySelector('[data-repository-toggle]');
        const detail=container.firstElementChild.querySelector('[id^="repository-detail-"]');
        if(disclosure.getAttribute('aria-expanded')!=='false'||container.firstElementChild.classList.contains('is-expanded'))throw Error('Candidates must start collapsed');
        if([...container.children].some(row=>row.querySelector('.engi-detail').childElementCount))throw Error('Collapsed candidates eagerly mounted content');
        if(!container.firstElementChild.querySelector('.engi-header-pr-status .is-review-waiting')||!container.firstElementChild.querySelector('.engi-pr-ahead'))throw Error('Collapsed header lost review/local status');
        disclosure.click();await pause(20);
        if(!container.firstElementChild.classList.contains('is-expanded'))throw Error('Disclosure did not expand');
        if(!container.firstElementChild.querySelector('.engi-session-context .engi-meta')||container.firstElementChild.querySelector('.engi-session-body .engi-meta'))throw Error('Saved session metadata is not in header');
        if(!container.firstElementChild.querySelector('.engi-session-context .engi-pr'))throw Error('PR details did not move to header');
        for(const icon of container.firstElementChild.querySelectorAll('.engi-repository-destination .engi-icon')) {
            if(getComputedStyle(icon).transform!=='none')throw Error('Application icon rotated when row expanded');
        }
        existing.querySelector('[data-repository-toggle]').click();
        if(!container.querySelector('[data-repository-action="plan"]'))throw Error('Worktree controls missing after disclosure');
        const renameSaved=container.firstElementChild.querySelector('[data-command="rename"]');
        if(!renameSaved||existing.querySelector('[data-command="rename"]'))throw Error('Rename must apply only to saved conversations');
        renameSaved.click();
        const renameDialog=root.querySelector('.engi-repository-operation');
        if(!renameDialog.open||renameDialog.querySelector('[data-rename-name]').value!=='Saved task')throw Error('Saved conversation rename missing');
        renameDialog.querySelector('[data-rename-cancel]').click();
        const resumeInEngi=container.firstElementChild.querySelector('[data-target="monitor"]');
        const startInEngi=existing.querySelector('[data-target="monitor"]');
        if(resumeInEngi?.textContent!=='Resume'||startInEngi?.textContent!=='Start')throw Error('Engi conversation actions missing');
        if(container.firstElementChild.querySelector('.engi-session-menu-item')!==resumeInEngi)throw Error('Resume is not first');
        if(container.querySelector('.engi-session-menu-item:disabled'))throw Error('Unavailable commands remain in menu');
        if(existing.querySelector('[data-operation="commit"],[data-operation="discard"]'))throw Error('Clean worktree exposes unavailable commands');

        resumeInEngi.click();
        if(events.at(-1)?.request?.action!=='open'||events.at(-1)?.request?.target!=='monitor'||events.at(-1)?.request?.candidate!=='resume:1')throw Error('Engi resume did not use repository action');

        if(!container.textContent.includes('Saved response.')||!container.textContent.includes('No messages yet'))throw Error('Inactive conversation missing after disclosure');
        window.engi.setSnapshot(snapshot);
        if(!container.firstElementChild.classList.contains('is-expanded'))throw Error('Update reset disclosure');
        for(const [state,review,selector] of [['open','approved','.is-approved'],['open','changes','.is-review-changes'],['merged','approved','.is-pr-merged'],['closed','approved','.is-pr-closed']]) {
            const changed=entries.map((entry,index)=>index?entry:{...entry,pullRequests:[{...entry.pullRequests[0],state,details:{review}}]});
            window.engi.setSnapshot({...snapshot,repositoryEntries:changed});
            const header=container.firstElementChild.querySelector('.engi-header-pr-status');
            if(!header.querySelector(selector))throw Error('Wrong lifecycle/review indicator: '+state+'/'+review);
            if(state!=='open'&&header.querySelector('.is-approved'))throw Error('Lifecycle must override review');
        }
        window.engi.setSnapshot(snapshot);
        root.querySelector('[data-session="live"] .engi-open').click();
        const inactive=container.firstElementChild;
        for(const part of ['.engi-row','.engi-detail','.engi-clip','.engi-detail-content','.engi-session-body','.engi-messages','.engi-meta']) {
            if(!inactive.querySelector(part)||!root.querySelector('[data-session="live"]').querySelector(part))throw Error('Panel structure diverged: '+part);
        }
        inactive.querySelector('[data-repository-history="previous"]').click();
        if(events.at(-1)?.type!=='history'||events.at(-1).count!==5)throw Error('Inactive paging did not request five');
        const older=entries.map((entry,index)=>index?entry:{...entry,history:{...entry.history,messages:[{id:'user-old',role:'user',html:'<p>Earlier instruction.</p>'},...entry.history.messages]}});
        window.engi.setSnapshot({...snapshot,repositoryEntries:older});
        if(container.firstElementChild.querySelectorAll('.engi-message').length!==2)throw Error('History response was not rendered');
        container.firstElementChild.querySelector('[data-repository-history="latest"]').click();
        if(container.firstElementChild.querySelectorAll('.engi-message').length!==1)throw Error('Latest-only did not hide history');
        let mode=container.firstElementChild.querySelector('[data-repository-history="latest"]');
        if(mode.checked!==true)throw Error('Saved latest-only mode is not checked');
        mode.click();
        mode=container.firstElementChild.querySelector('[data-repository-history="latest"]');
        if(mode.checked!==false||container.firstElementChild.querySelectorAll('.engi-message').length!==1)throw Error('Unchecking saved Last revealed old messages');
        container.firstElementChild.querySelector('[data-repository-history="previous"]').click();
        if(container.firstElementChild.querySelectorAll('.engi-message').length!==2)throw Error('Previous did not reveal cached saved messages');
        container.firstElementChild.querySelector('[data-repository-history="latest"]').click();

        if(container.querySelector('[data-command="refresh-pr"],[data-repository-action="refresh"]'))throw Error('Inactive panel exposed manual refresh');
        window.engi.setSnapshot(snapshot);
        const first=container.firstElementChild;window.engi.setSnapshot(snapshot);
        if(container.firstElementChild!==first)throw Error('Unchanged candidates rebuilt');
        root.querySelector('[data-session="live"] [data-command="session"]').click();await pause(50);if(!container.hidden)throw Error('Candidates visible inside a chat');
        window.engi.setSnapshot({...snapshot,sessions:[],repositoryEntries:entries});await pause(40);
        if(!root.querySelector('.engi-filter-empty').hidden)throw Error('Empty live list concealed repository opportunities');
        root.querySelector('.engi-product').focus();for(const key of 'remote')root.querySelector('.engi-product').dispatchEvent(new KeyboardEvent('keydown',{key,bubbles:true}));
        if(container.children.length!==1||!container.textContent.includes('Remote change'))throw Error('Candidate title filter failed');
        root.querySelector('.engi-product').focus();root.querySelector('.engi-product').dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}));
        window.engi.setSnapshot({...snapshot,sessions:[]});
        const savedConversation=[...container.children].find(row=>row.dataset.session==='resume:1');
        if(!savedConversation.classList.contains('is-expanded'))savedConversation.querySelector('[data-repository-toggle]').click();
        const resumeForm=savedConversation.querySelector('.engi-composer');
        if(!resumeForm)throw Error('Saved conversation has no message field');
        const resumeInput=resumeForm.querySelector('textarea');resumeInput.value='Continue this saved task';resumeInput.dispatchEvent(new Event('input',{bubbles:true}));
        resumeForm.requestSubmit();
        if(events.at(-1)?.request?.action!=='start'||events.at(-1).request.candidate!=='resume:1'||events.at(-1).request.message!=='Continue this saved task')throw Error('Saved message did not request resume-and-send');
        if(!resumeInput.disabled)throw Error('Duplicate resume-and-send is enabled');
        window.engi.setSnapshot({...snapshot,sessions:[],repositoryAction:{phase:'done',error:'Synthetic resume failure'}});
        if(savedConversation.querySelector('textarea').value!=='Continue this saved task'||savedConversation.querySelector('textarea').disabled)throw Error('Failed resume lost its message draft');
        const newConversation=[...container.children].find(row=>row.dataset.session==='worktree:2');
        newConversation.querySelector('[data-repository-toggle]').click();
        if(!newConversation.classList.contains('is-expanded'))newConversation.querySelector('[data-repository-toggle]').click();
        const composer=newConversation.querySelector('.engi-composer');
        if(!composer)throw Error('Inactive worktree requires a Start click before composing');
        const input=composer.querySelector('textarea');input.value='First task';input.dispatchEvent(new Event('input',{bubbles:true}));
        composer.requestSubmit();
        if(events.at(-1)?.request?.action!=='start'||events.at(-1).request.message!=='First task'||events.at(-1).request.candidate!=='worktree:2')throw Error('First message did not start the conversation');
        if(!composer.querySelector('button').disabled)throw Error('Duplicate first message remains enabled');
        window.engi.setSnapshot({...snapshot,sessions:[],repositoryAction:{phase:'done',error:'Synthetic failure'}});
        if(newConversation.querySelector('textarea').value!=='First task'||newConversation.querySelector('textarea').disabled)throw Error('Failed start lost draft or prevented retry');
        return 'PASS: repository rows, Engi resume, first-message launch, duplicate prevention and retry draft';
        """,arguments: [:],in: nil,in: .page) {result in
            switch result {case .success(let v):print(v);exit(0);case .failure(let e):print("FAIL \(e)");exit(1)}
        }
    }
}
let check=Check();web.navigationDelegate=check
let root=URL(fileURLWithPath:FileManager.default.currentDirectoryPath,isDirectory:true)
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline: .now()+20) { print("Timed out");exit(1) }
app.run()
