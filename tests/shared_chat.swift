import AppKit
import WebKit

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let web = WKWebView(frame:NSRect(x:0,y:0,width:1400,height:900))
let window = NSWindow(contentRect:web.frame,styleMask:.borderless,backing:.buffered,defer:false)
window.contentView = web
final class Check: NSObject, WKNavigationDelegate {
    func webView(_ web: WKWebView, didFinish navigation: WKNavigation!) {
        web.callAsyncJavaScript("""
        const root = document.getElementById('engi-ui-preview');
        window.engi.destroy();
        Object.defineProperty(document, 'hidden', {value:false, configurable:true});
        const commands = [];
        let activityCount = 1;
        let resolveFirstModels;
        let delayFirstModels = true;
        window.engi = window.EngiMonitor.mount(root, event => {
          commands.push(event);
          if (event.type === 'settings' && event.setting?.action === 'agent_models') {
            const result = {models:Array.from({length:12},(_,i)=>({id:`model${i}`,name:`Model ${i}`,default:i===0,defaultReasoning:'medium',reasoning:[{id:'medium'},{id:'high'}]}))};
            if (delayFirstModels) { delayFirstModels=false; return new Promise(resolve => { resolveFirstModels=()=>resolve(result); }); }
            return Promise.resolve(result);
          }
          if (event.type === 'agent_activity') return Promise.resolve({cursor:String(activityCount),reset:event.cursor !== String(activityCount),retained:Array.from({length:activityCount},(_,i)=>`run${i}`),items:Array.from({length:activityCount},(_,i)=>({id:`run${i}`,kind:'commandExecution',title:'Run rg example',status:'running',startedAt:'2026-01-01T10:05:00Z'}))});
          return Promise.resolve(event.type !== 'history' || event.session !== 'saved');
        }, {preview:true,observeChats:true});
        const session = (id, dir, text, time) => ({id, title:id, directory:dir, fullDirectory:dir, app:'Test', status:'idle', authoritative:true,
          history:{messages:[],exhausted:true}, activities:[{id:'same', type:'message',role:'agent',startedAt:time,updatedAt:time,html:`<p>${text}</p>`}]});
        const data = {sessions:[session('a','/same','First agent response '.repeat(500),'2026-01-01T10:00:00Z'),session('b','/same','Second agent response '.repeat(500),'2026-01-01T10:01:00Z'),session('c','/other','Other task response','2026-01-01T10:02:00Z')],repositoryEntries:[],usage:[]};
        data.sessions[0].activities[0].text = '**Exact text**\\nline two';
        data.agentColors = {a:'#72cdd4', b:'#c5a5f2'};
        data.sessions[0].model = 'GPT-6.1 Terra Medium'; data.sessions[1].model = 'GPT-6.1 Terra Medium';
        data.sessions[1].canConfigureAgent = true; data.sessions[1].modelId = 'model0'; data.sessions[1].reasoningEffort = 'medium';
        data.sessions[1].status = 'request';
        data.sessions[1].activities.push({id:'approval',type:'request',status:'pending',startedAt:'2026-01-01T10:02:00Z',request:{context:'approval',body:'Разрешить проверить сохранение всех полей агента после уточнения ошибок?',enabled:true,actions:[{id:'allow',label:'Allow once',primary:true,detail:'scope'},{id:'similar',label:'Allow similar',detail:'scope'},{id:'deny',label:'Deny'}],questions:[]}});
        window.engi.setSnapshot(data);
        await new Promise(resolve => setTimeout(resolve, 100));
        const chat = () => root.querySelector('.engi-list .engi-session:not([hidden])');
        let body = chat();
        const footerStyle = getComputedStyle(body.querySelector('.engi-session-footer'));
        if (parseFloat(footerStyle.paddingTop) > 6 || parseFloat(footerStyle.paddingBottom) !== 6 || parseFloat(footerStyle.rowGap) !== 6) throw Error('Chat footer spacing is incorrect');
        const footer = body.querySelector('.engi-session-footer'), composer = footer.querySelector('.engi-composer'), agents = footer.querySelector('.engi-agent-chips');
        const upperGap = agents.getBoundingClientRect().top - composer.getBoundingClientRect().bottom;
        const lowerGap = footer.getBoundingClientRect().bottom - agents.getBoundingClientRect().bottom;
        if (Math.abs(upperGap - lowerGap) > 1) throw Error(`Agent list is not vertically centered: ${upperGap}, ${lowerGap}`);
        const selectedChip = body.querySelector('.engi-session-footer .engi-agent-chip[aria-pressed="true"]');
        const highlight = getComputedStyle(selectedChip, '::after');
        if (highlight.content === 'none' || parseFloat(highlight.top) !== 3 || parseFloat(highlight.bottom) !== 3 || selectedChip.getBoundingClientRect().height < 24) throw Error('Selected agent highlight is not compact or reduced its hit target');
        const rail = root.querySelector('.engi-session-rail');
        const task = () => [...rail.children].find(card => card.querySelector('[data-agent-session="a"]'));
        const selected = task();
        const heading = selected.querySelectorAll('.engi-agent-row-heading')[1];
        const chip = heading.querySelector('.engi-agent-chip'), dot = heading.querySelector('.engi-agent-status');
        const originalLabel = chip.textContent, originalPressed = chip.getAttribute('aria-pressed'), originalStatus = dot.dataset.status;
        chip.textContent = 'жуниор'; chip.setAttribute('aria-pressed','true'); dot.dataset.status = 'working';
        for (const element of [chip, heading.querySelector('.engi-agent-model')]) {
          const style = getComputedStyle(element);
          if (Math.abs(parseFloat(style.lineHeight) - parseFloat(style.fontSize)) > .1) throw Error('Agent text line heights differ from font size');
        }
        const aligned = () => {
          const center = element => { const rect = element.getBoundingClientRect(); return (rect.top + rect.bottom) / 2; };
          const middle = center(chip);
          return [...heading.children].filter(element => !element.hidden).every(element => Math.abs(center(element) - middle) < .5);
        };
        if (!aligned()) throw Error('Selected agent row is not centered vertically');
        chip.setAttribute('aria-pressed','false');
        dot.dataset.status = 'idle';
        if (!aligned()) throw Error('Unselected agent row is not centered vertically');
        const headings = selected.querySelectorAll('.engi-agent-row-heading');
        const modelPositions = [...headings].map(row => row.querySelector('[data-agent-model-label]').getBoundingClientRect().left);
        if (modelPositions[1] <= modelPositions[0] + 10) throw Error('Agent rows still share horizontal columns');
        chip.textContent = originalLabel; chip.setAttribute('aria-pressed',originalPressed); dot.dataset.status = originalStatus;
        const observed = commands.findLast(command => command.type === 'observe_chats');
        if (!observed?.sessions.includes('a') || !observed.sessions.includes('b')) throw Error('Open task agents are not all observed');
        const other = [...rail.children].find(card => card.dataset.session === 'c');
        if ([...selected.querySelectorAll('.engi-agent-rename')].some(button => getComputedStyle(button).visibility !== 'visible') ||
            [...other.querySelectorAll('.engi-agent-rename')].some(button => getComputedStyle(button).visibility !== 'hidden')) throw Error('Agent rename buttons do not follow the selected task');
        const dimensions = element => { const style = getComputedStyle(element); return [element.getBoundingClientRect().width,style.paddingLeft,style.paddingRight]; };
        if (!selected?.classList.contains('is-current')) throw Error('Task is not selected');
        const shape = selected.querySelector(':scope > .engi-card-selection .engi-card-shape');
        if (!shape || !shape.getAttribute('d') || !shape.getAttribute('filter') || getComputedStyle(shape).stroke === 'none') throw Error('Selected task SVG lacks its shape, outline or shadow');
        if (JSON.stringify(dimensions(selected)) !== JSON.stringify(dimensions(other))) throw Error('Selected task changes card width or padding');
        if (getComputedStyle(selected).clipPath !== 'none') throw Error('Selected card clips its contents');
        const request = selected.querySelector('.engi-question');
        if (!request || getComputedStyle(request).boxShadow === 'none') throw Error('Sibling request or its shadow is missing');
        if (request.querySelector('.engi-request-agent')?.textContent.trim() !== selected.querySelector('[data-agent-session="b"]').textContent.trim()) throw Error('Sibling approval does not identify its agent');
        const rowButtons = selected.querySelectorAll('.engi-agent-row-heading > .engi-agent-chip');
        if (rowButtons[1].getBoundingClientRect().top <= rowButtons[0].getBoundingClientRect().top || request.getBoundingClientRect().top < rowButtons[1].getBoundingClientRect().bottom) throw Error('Agent rows or request overlap');
        for (let parent = request.parentElement; parent && parent !== rail; parent = parent.parentElement) {
          if (getComputedStyle(parent).clipPath !== 'none' || getComputedStyle(parent).overflowX === 'hidden') throw Error('Request shadow is clipped by ' + parent.className);
        }
        if (!body.textContent.includes('First agent response') || !body.textContent.includes('Second agent response') || body.textContent.includes('Other task response')) throw Error('Wrong consolidated messages: ' + body.textContent);
        if (body.querySelectorAll('.engi-message-agent').length !== 2) throw Error('Agent labels missing');
        selected.querySelector('[data-rename-agent="b"]').click();
        const dialog = root.querySelector('dialog:has([data-agent-name-form])');
        if (!dialog?.open) throw Error('Agent rename dialog did not open');
        for (const name of ['model','reasoning']) {
          const section=dialog.querySelector(`[data-edit-${name}-section]`), picker=dialog.querySelector(`[data-edit-${name}-picker]`);
          if (section.hidden || !picker.inert || picker.getAttribute('aria-disabled')!=='true' || dialog.querySelector(`[data-edit-${name}-spinner]`).hidden) throw Error(`${name} is not visible and disabled while models load`);
        }
        const loadingHeight=dialog.getBoundingClientRect().height;
        resolveFirstModels();
        await new Promise(resolve => setTimeout(resolve, 50));
        for (const name of ['model','reasoning']) if (dialog.querySelector(`[data-edit-${name}-picker]`).inert || !dialog.querySelector(`[data-edit-${name}-spinner]`).hidden) throw Error(`${name} did not become available after loading`);
        if (Math.abs(dialog.getBoundingClientRect().height-loadingHeight)>1) throw Error('Edit agent dialog changed height after loading models');
        const nameInput = dialog.querySelector('[data-agent-name-input]');
        const enter = new KeyboardEvent('keydown', {key:'Enter', bubbles:true, cancelable:true});
        nameInput.dispatchEvent(enter);
        if (enter.defaultPrevented) throw Error('Enter is intercepted before the rename form can submit');
        if (nameInput.getBoundingClientRect().width < dialog.querySelector('[data-agent-name-form]').getBoundingClientRect().width - 1) throw Error('Rename input does not fill the form');
        dialog.querySelector('[data-agent-name-input]').value = 'Ревьюер';
        const swatch = dialog.querySelector('[data-agent-swatch="#e9a47f"]');
        swatch.click();
        if (swatch.getAttribute('aria-pressed') !== 'true' || dialog.querySelector('[data-agent-name-color]').value !== '#e9a47f') throw Error('Palette selection did not update agent color');
        await new Promise(resolve => setTimeout(resolve, 50));
        if (dialog.querySelector('[data-edit-model-section]').hidden || dialog.querySelector('[data-edit-model-caption]').textContent !== 'Model 0') throw Error('Current agent model was not loaded');
        dialog.querySelector('[data-edit-model-picker]').open = true;
        await new Promise(resolve => setTimeout(resolve, 50));
        const editModels = dialog.querySelector('[data-edit-models]');
        if (!editModels.matches(':popover-open') || getComputedStyle(editModels).backgroundColor === 'rgba(0, 0, 0, 0)') throw Error('Edit model menu is not an opaque popover');
        editModels.querySelector('[data-edit-agent-model="model1"]').click();
        dialog.querySelector('[data-edit-reasoning-picker]').open = true;
        await new Promise(resolve => setTimeout(resolve, 50));
        dialog.querySelector('[data-edit-agent-reasoning="high"]').click();
        dialog.querySelector('[data-agent-name-form]').requestSubmit();
        await new Promise(resolve => setTimeout(resolve, 50));
        const renamed = commands.findLast(command => command.type === 'name_agent');
        const colored = commands.findLast(command => command.type === 'color_agent');
        const configured = commands.findLast(command => command.type === 'configure_agent');
        if (configured?.session !== 'b' || configured.model !== 'model1' || configured.effort !== 'high') throw Error('Model settings were not sent for the selected agent');
        if (colored?.session !== 'b' || colored.color !== '#e9a47f') throw Error('Agent color was not sent to monitor');
        if (renamed?.session !== 'b' || renamed.name !== 'Ревьюер' || dialog.open) throw Error('Agent rename failed: ' + JSON.stringify(renamed));
        if (!task().querySelector('[data-agent-session="b"]').textContent.includes('Ревьюер')) throw Error('Own agent name not shown on task');
        if (!chat().textContent.includes('Ревьюер')) throw Error('Own agent name not shown in chat');
        const coloredName = [...chat().querySelectorAll('.engi-message-agent > span')].find(node => node.textContent === 'Ревьюер');
        if (!coloredName || coloredName.style.color !== 'rgb(233, 164, 127)') throw Error('Agent color not applied to chat name');
        data.sessions[1].activities.push({id:'sibling-update',type:'message',role:'agent',startedAt:'2026-01-01T10:03:00Z',updatedAt:'2026-01-01T10:03:00Z',html:'<p>New sibling reply</p>'});
        data.agentNames = {b:'Ревьюер'};
        window.engi.setSnapshot(data);
        if (selected.querySelector('.engi-question .engi-request-agent')?.textContent.trim() !== 'Ревьюер') throw Error('Approval agent label did not update after rename');
        if (task().querySelector('.engi-session-unread')) throw Error('Visible sibling message was marked unread');
        data.sessions[1].activities = data.sessions[1].activities.filter(item => item.id !== 'sibling-update');
        data.sessions[1].history = {messages:[],exhausted:false,error:'History unavailable'};
        window.engi.setSnapshot(data);
        body = chat();
        if (!body.textContent.includes('New sibling reply')) throw Error('A stale sibling snapshot lost a displayed reply');
        const retry = body.querySelector('[data-history-session="b"]');
        if (!retry || !body.textContent.includes('History unavailable')) throw Error('Sibling history error or retry missing');
        retry.click();
        if (!commands.some(command => command.type === 'history' && command.session === 'b')) throw Error('Retry did not request sibling history');
        data.repositoryEntries.push({id:'saved',kind:'resume',title:'Saved agent',directory:'/same',savedSession:{id:'saved-thread'},worktree:{available:true},history:{messages:[],exhausted:false,error:'Saved history unavailable'}});
        window.engi.setSnapshot(data);
        let savedRetry = chat().querySelector('[data-history-session="saved"]');
        if (!savedRetry) throw Error('Saved sibling history error or retry missing');
        savedRetry.click();
        await new Promise(resolve => setTimeout(resolve, 50));
        savedRetry = chat().querySelector('[data-history-session="saved"]');
        if (!savedRetry || !chat().textContent.includes('Could not load saved messages')) throw Error('Saved sibling retry failure disappeared');
        data.repositoryEntries = [];
        data.sessions[1].history = {messages:[],exhausted:true};
        window.engi.setSnapshot(data);
        await new Promise(resolve => setTimeout(resolve, 50));
        body = chat();
        let scroller = body.querySelector('.engi-session-body');
        scroller.scrollTop = 100;
        scroller.dispatchEvent(new Event('scroll'));
        const anchorBefore = [...scroller.querySelectorAll('.engi-message[data-render-key]')].find(item => item.getBoundingClientRect().bottom > scroller.getBoundingClientRect().top + 1);
        const anchorKey = anchorBefore?.dataset.renderKey, anchorOffset = anchorBefore?.getBoundingClientRect().top - scroller.getBoundingClientRect().top;
        data.sessions.splice(1, 0, data.sessions.pop());
        window.engi.setSnapshot(data);
        await new Promise(resolve => setTimeout(resolve, 50));
        const selectedCard = task(), positionBefore = [...rail.children].indexOf(selectedCard);
        const focusedComposer = body.querySelector('.engi-compose-input');
        focusedComposer.focus();
        await new Promise(resolve => setTimeout(resolve, 50));
        const targetChip = body.querySelector('.engi-session-footer [data-agent-session="b"]');
        const mouseDown = new MouseEvent('mousedown', {bubbles:true, cancelable:true, button:0});
        targetChip.dispatchEvent(mouseDown);
        if (!mouseDown.defaultPrevented || document.activeElement !== focusedComposer) throw Error('Clicking the agent chip prematurely blurs the composer');
        await Promise.resolve();
        if (!targetChip.isConnected || body.querySelector('.engi-session-footer [data-agent-session="b"]') !== targetChip) throw Error('Agent chip was replaced between mouse down and click');
        targetChip.dispatchEvent(new MouseEvent('mouseup', {bubbles:true, button:0}));
        targetChip.click();
        await new Promise(resolve => setTimeout(resolve, 100));
        body = chat();
        const approvalAgent = body.querySelector('.engi-question-title > .engi-request-agent');
        if (approvalAgent?.textContent.trim() !== 'Ревьюер' || approvalAgent.style.color !== 'rgb(197, 165, 242)') throw Error('Selected approval is missing the agent name or color');
        const tempBody = body.querySelector('.engi-session-body'); tempBody.style.width = '850px';
        window.engi.setSnapshot(data); await new Promise(resolve => setTimeout(resolve, 150));
        const tempTitle = body.querySelector('.engi-question-title'), tempCard = tempTitle.closest('.engi-question');
        const tempRange = document.createRange(); tempRange.selectNodeContents(tempTitle);
        const lineTops = new Set([...tempRange.getClientRects()].filter(rect => rect.width).map(rect => Math.round(rect.top)));
        if (lineTops.size !== 2 || tempCard.getBoundingClientRect().width > 400) throw Error('Approval card did not fit its balanced title: ' + JSON.stringify([tempCard.getBoundingClientRect().width, lineTops.size]));
        tempBody.style.width = ''; window.engi.setSnapshot(data);
        await new Promise(resolve => setTimeout(resolve, 50));
        scroller = body.querySelector('.engi-session-body');
        const anchorAfter = [...scroller.querySelectorAll('.engi-message[data-render-key]')].find(item => item.dataset.renderKey === anchorKey);
        if (!anchorAfter || Math.abs(anchorAfter.getBoundingClientRect().top - scroller.getBoundingClientRect().top - anchorOffset) > 2) throw Error('Switching recipient lost the shared reading position');
        if (!task()?.classList.contains('is-current') || rail.querySelectorAll('.engi-session.is-current').length !== 1) throw Error('Task selection changed while switching agents');
        if (task() !== selectedCard || [...rail.children].indexOf(task()) !== positionBefore) throw Error('Task card moved when switching agents');
        if (JSON.stringify(dimensions(task())) !== JSON.stringify(dimensions(selected))) throw Error('Card dimensions changed after switching agents');
        if (!body.textContent.includes('First agent response') || !body.textContent.includes('Second agent response')) throw Error('Switching recipient changed the shared history');
        data.sessions.splice(1, 0, data.sessions.pop());
        data.sessions[1].status = 'idle'; data.sessions[1].activities = data.sessions[1].activities.filter(item => item.type !== 'request'); window.engi.setSnapshot(data);
        await new Promise(resolve => setTimeout(resolve, 50));
        data.agentNames = {a:'mentor', b:'coder'};
        data.sessions[0].status = data.sessions[1].status = 'working';
        data.sessions[1].activities.push({id:'run',type:'action',status:'running',current:true,text:'Run rg example',startedAt:'2026-01-01T10:05:00Z'});
        window.engi.setSnapshot(data);
        await new Promise(resolve => setTimeout(resolve, 50));
        const progressRows = () => [...chat().querySelectorAll('.engi-agent-work-status')].map(row => row.textContent);
        if (JSON.stringify(progressRows()) !== JSON.stringify(['mentorThinking…', 'coderRun rg example'])) throw Error('Missing agent progress: ' + JSON.stringify(progressRows()));
        const workingMessage = [...chat().querySelectorAll('.engi-message')].find(node => node._engiForwardAuthor === 'a');
        workingMessage.querySelector('[data-message-menu]').click();
        const busyMenu = root.querySelector('.engi-forward-menu:popover-open');
        if (!busyMenu.querySelector('[data-forward-agent="b"]')?.disabled) throw Error('Busy recipient should not accept a forwarded message');
        busyMenu.hidePopover();
        root.querySelector('[data-panel-tab="agent"]').click();
        await new Promise(resolve => setTimeout(resolve, 100));
        const agentGroups = () => [...root.querySelectorAll('.engi-agent-group')];
        if (agentGroups().map(group => group.querySelector('h3').textContent).join(',') !== 'mentor,coder') throw Error('Agent tab does not list the task agents');
        if (!agentGroups().every(group => group.textContent.includes('Run rg example'))) throw Error('Agent activity not loaded for each active agent');
        const agentScroller = root.querySelector('.engi-agent-group-list');
        agentScroller.style.maxHeight = '120px';
        agentScroller.scrollTop = agentScroller.scrollHeight;
        await new Promise(resolve => setTimeout(resolve, 50));
        activityCount = 8;
        for (let i = 0; i < 30 && (agentGroups().some(group => group.querySelectorAll('.engi-agent-item').length !== 8) ||
          agentScroller.scrollHeight - agentScroller.clientHeight - agentScroller.scrollTop > 5); i++) await new Promise(resolve => setTimeout(resolve, 200));
        if (agentScroller.scrollHeight - agentScroller.clientHeight - agentScroller.scrollTop > 5) throw Error('Agent activity did not follow new output: '+JSON.stringify([agentScroller.scrollTop,agentScroller.clientHeight,agentScroller.scrollHeight,commands.filter(x=>x.type==='agent_activity').length,agentGroups().map(g=>g.querySelectorAll('.engi-agent-item').length)]));
        agentScroller.dispatchEvent(new WheelEvent('wheel', {bubbles:true, deltaY:-120}));
        agentScroller.scrollTop = 0;
        await new Promise(resolve => setTimeout(resolve, 50));
        activityCount = 9;
        for (let i = 0; i < 30 && agentGroups().some(group => group.querySelectorAll('.engi-agent-item').length !== 9); i++) await new Promise(resolve => setTimeout(resolve, 200));
        await new Promise(resolve => setTimeout(resolve, 100));
        if (agentScroller.scrollTop > 5) throw Error('Agent activity scrolled away from the reader');
        agentScroller.style.maxHeight = '';
        chat().querySelector('.engi-session-footer [data-agent-session="a"]').click();
        await new Promise(resolve => setTimeout(resolve, 50));
        if (progressRows().length !== 2) throw Error('Agent progress changed on recipient switch');
        chat().querySelector('.engi-session-footer [data-agent-session="b"]').click();
        data.sessions[0].status = data.sessions[1].status = 'idle';
        data.sessions[1].activities = data.sessions[1].activities.filter(item => item.id !== 'run');
        window.engi.setSnapshot(data);
        await new Promise(resolve => setTimeout(resolve, 50));
        if (progressRows().length) throw Error('Finished agent progress remains visible');
        if (!agentGroups().every(group => group.textContent.includes('Idle'))) throw Error('Idle agents are not shown in the Agent tab');
        const firstMessage = [...chat().querySelectorAll('.engi-message')].find(node => node._engiForwardAuthor === 'a');
        firstMessage.querySelector('[data-message-menu]').click();
        const forwardMenu = root.querySelector('.engi-forward-menu:popover-open');
        if (!forwardMenu || forwardMenu.querySelector('[data-forward-agent="a"]') || !forwardMenu.querySelector('[data-forward-agent="b"]')) throw Error('Wrong forward recipients');
        forwardMenu.querySelector('[data-forward-agent="b"]').click();
        await new Promise(resolve => setTimeout(resolve, 50));
        const forwarded = commands.findLast(command => command.type === 'message');
        if (forwarded?.session !== 'b' || forwarded.text !== '**Exact text**\\nline two' || forwarded.images.length) throw Error('Forward did not send the original message to the selected agent');
        const image = document.createElement('img');
        image.src = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jf0kAAAAASUVORK5CYII=';
        firstMessage.querySelector('[data-bind="content"]').append(image);
        firstMessage.querySelector('[data-message-menu]').click();
        root.querySelector('.engi-forward-menu:popover-open [data-forward-agent="b"]').click();
        await new Promise(resolve => setTimeout(resolve, 100));
        const withImage = commands.findLast(command => command.type === 'message');
        if (withImage?.images?.[0] !== image.src) throw Error('Forward omitted the message image: '+JSON.stringify([withImage?.images,root.querySelector('[data-forward-error]')?.textContent]));
        const imageData = Uint8Array.from(atob(image.src.split(',')[1]), character => character.charCodeAt(0));
        const imageURL = URL.createObjectURL(new Blob([imageData], {type:'image/png'}));
        image.src = imageURL;
        await image.decode();
        const originalFetch = window.fetch;
        window.fetch = () => Promise.reject(new Error('Scheme unavailable to fetch'));
        firstMessage.querySelector('[data-message-menu]').click();
        root.querySelector('.engi-forward-menu:popover-open [data-forward-agent="b"]').click();
        await new Promise(resolve => setTimeout(resolve, 100));
        window.fetch = originalFetch;
        if (!commands.findLast(command => command.type === 'message')?.images?.[0]?.startsWith('data:image/png;base64,')) throw Error('Forward could not recover a loaded image when fetch is unavailable');
        URL.revokeObjectURL(imageURL);
        image.remove();
        data.sessions[0].activities.push({id:'user-forward', type:'message', role:'user', text:'My message', html:'<p>My message</p>', startedAt:'2026-01-01T10:06:00Z', updatedAt:'2026-01-01T10:06:00Z'});
        window.engi.setSnapshot(data);
        await new Promise(resolve => setTimeout(resolve, 50));
        const userMessage = [...chat().querySelectorAll('.engi-user-message')].find(node => node._engiForwardText === 'My message');
        const userBubble = userMessage.querySelector('.engi-user-card').getBoundingClientRect();
        const recipient = userMessage.querySelector('.engi-message-agent');
        const recipientRange = document.createRange(); recipientRange.selectNodeContents(recipient);
        if (Math.abs(userBubble.right - recipientRange.getBoundingClientRect().right - 22) > 1) throw Error('Recipient label is not aligned with the bubble corner');
        const userActions = userMessage.querySelector('.engi-message-actions').getBoundingClientRect();
        if (userActions.top < userBubble.bottom - 1) throw Error('User message actions overlap the bubble');
        userMessage.querySelector('[data-message-menu]').click();
        const userForwardMenu = root.querySelector('.engi-forward-menu:popover-open');
        const menuBounds = userForwardMenu.getBoundingClientRect();
        const expectedTop = Math.max(8, Math.min(userActions.top, innerHeight - menuBounds.height - 8));
        if (Math.abs(menuBounds.top - expectedTop) > 1) throw Error('Forward menu is not aligned with message actions');
        if (!userForwardMenu.querySelector('[data-forward-agent="a"]') || !userForwardMenu.querySelector('[data-forward-agent="b"]')) throw Error('User message must offer all agents');
        userForwardMenu.hidePopover();
        body = chat();
        const input = body.querySelector('.engi-compose-input');
        input.value = 'hello second agent'; input.dispatchEvent(new Event('input',{bubbles:true}));
        body.querySelector('.engi-composer').requestSubmit();
        const sent = commands.findLast(command => command.type === 'message');
        if (!sent || sent.session !== 'b' || sent.text !== 'hello second agent') throw Error('Message sent to wrong agent: ' + JSON.stringify(sent));
        const measure = card => ({box:dimensions(card), title:card.querySelector('.engi-open').getBoundingClientRect().width,
          context:card.querySelector('.engi-session-context').getBoundingClientRect().width});
        const before = measure(task());
        other.querySelector('.engi-open').click();
        await new Promise(resolve => setTimeout(resolve, 50));
        if (task().classList.contains('is-current')) throw Error('Previous task still selected');
        if ([...task().querySelectorAll('.engi-agent-rename')].some(button => getComputedStyle(button).visibility !== 'hidden') ||
            [...other.querySelectorAll('.engi-agent-rename')].some(button => getComputedStyle(button).visibility !== 'visible')) throw Error('Agent rename buttons did not move to the selected task');
        if (task().querySelector('.engi-session-unread')) throw Error('Previously visible sibling message remained unread after leaving the task');
        if (JSON.stringify(measure(task())) !== JSON.stringify(before)) throw Error('Card content width changed when deselected');
        task().querySelector('.engi-open').click();
        await new Promise(resolve => setTimeout(resolve, 50));
        if (!task().classList.contains('is-current') || JSON.stringify(measure(task())) !== JSON.stringify(before)) throw Error('Card content width changed when reselected');
        chat().querySelector('[data-command="new-folder-agent"]').click();
        await new Promise(resolve => setTimeout(resolve, 50));
        const dialogNew = root.querySelector('.engi-new-conversation');
        const [startButton, cancelButton] = dialogNew.querySelectorAll('.engi-repository-confirm-choices button');
        const startRect = startButton.getBoundingClientRect(), cancelRect = cancelButton.getBoundingClientRect();
        if (Math.abs(startRect.top - cancelRect.top) > 1 || cancelRect.left < startRect.right) throw Error('New agent buttons are not arranged left to right');
        dialogNew.style.maxHeight = '280px';
        for (const scheme of ['light','dark']) {
          root.style.colorScheme = scheme;
          const dialogStyle = getComputedStyle(dialogNew);
          const input = dialogNew.querySelector('[data-new-agent-name]');
          const inputStyle = getComputedStyle(input);
          const buttonStyle = getComputedStyle(startButton);
          if (scheme === 'dark' && (dialogStyle.backgroundColor !== 'rgb(48, 43, 62)' || dialogStyle.borderTopColor !== 'rgb(80, 70, 95)' || inputStyle.backgroundColor !== 'rgb(36, 32, 47)')) throw Error('Dialog depth colors are incorrect');
          if (buttonStyle.backgroundImage !== 'none' || buttonStyle.boxShadow !== 'none') throw Error('Dialog buttons are not matte');
          input.focus();
          const expectedFocus = scheme === 'dark' ? 'rgb(187, 163, 237)' : 'rgb(118, 89, 175)';
          if (input.matches(':focus') && getComputedStyle(input).outlineColor !== expectedFocus) throw Error('Dialog input focus is not lavender');
          for (const [picker, list] of [['[data-new-model-picker]','[data-new-models]'],['[data-new-reasoning-picker]','[data-new-reasoning-options]']]) {
            dialogNew.querySelector(picker).open = true;
            await new Promise(resolve => setTimeout(resolve, 50));
            const menu = dialogNew.querySelector(list), color = getComputedStyle(menu).backgroundColor;
            if (!menu.getClientRects().length || color === 'rgba(0, 0, 0, 0)' || color === 'transparent') throw Error(`${scheme} ${list} has no opaque background: ${color}`);
            if (scheme === 'dark' && color !== 'rgb(60, 53, 75)') throw Error('Menu is not above the dialog in the depth scale: ' + color);
            const menuRect = menu.getBoundingClientRect(), dialogRect = dialogNew.getBoundingClientRect();
            if (!menu.matches(':popover-open') || menuRect.top < 0 || menuRect.bottom > innerHeight + 1) throw Error(`${scheme} ${list} is not a visible viewport-contained popover`);
            if (list === '[data-new-models]') {
              if (menuRect.top >= dialogRect.top && menuRect.bottom <= dialogRect.bottom) throw Error('Model menu does not extend outside the dialog');
              const x = menuRect.left + menuRect.width / 2;
              const y = menuRect.bottom > dialogRect.bottom + 2 ? dialogRect.bottom + 2 : dialogRect.top - 2;
              if (!menu.contains(document.elementFromPoint(x,y))) throw Error('Model menu is clipped outside the dialog');
              if (menu.scrollHeight <= menu.clientHeight) throw Error('Long model list does not scroll');
              menu.scrollTop = menu.scrollHeight;
              if (menu.lastElementChild.getBoundingClientRect().bottom > menu.getBoundingClientRect().bottom + 1) throw Error('Last model cannot be reached');
            }
            dialogNew.querySelector(picker).open = false;
          }
        }
        dialogNew.style.margin = '0';
        dialogNew.style.top = `${innerHeight - dialogNew.getBoundingClientRect().height - 8}px`;
        dialogNew.style.bottom = 'auto';
        dialogNew.querySelector('[data-new-model-picker]').open = true;
        await new Promise(resolve => setTimeout(resolve, 50));
        const lowPicker = dialogNew.querySelector('[data-new-model-picker]');
        const lowMenu = dialogNew.querySelector('[data-new-models]').getBoundingClientRect();
        if (lowMenu.bottom > lowPicker.querySelector('summary').getBoundingClientRect().top || lowMenu.top < 0) throw Error('Menu did not open above when space below was limited');
        lowPicker.open = false;
        await new Promise(resolve => setTimeout(resolve, 50));
        dialogNew.querySelector('[data-new-model-picker]').open = true;
        await new Promise(resolve => setTimeout(resolve, 50));
        dialogNew.querySelector('[data-new-models]').lastElementChild.click();
        if (dialogNew.querySelector('[data-new-model-caption]').textContent !== 'Model 11') throw Error('Last model could not be selected');
        dialogNew.querySelector('[data-new-reasoning-picker]').open = true;
        await new Promise(resolve => setTimeout(resolve, 50));
        dialogNew.querySelector('[data-new-reasoning-options]').lastElementChild.click();
        if (dialogNew.querySelector('[data-new-reasoning-caption]').textContent !== 'High') throw Error('Reasoning could not be selected');
        if (!captureDialog || captureCard) dialogNew.close();
        else { dialogNew.style.maxHeight = ''; dialogNew.style.margin = ''; dialogNew.style.top = ''; dialogNew.style.bottom = ''; dialogNew.scrollTop = 0; }
        return 'PASS: shared chat and opaque model/reasoning menus';
        """, arguments:["captureDialog":ProcessInfo.processInfo.environment["ENGI_DIALOG_SCREENSHOT"] != nil, "captureCard":ProcessInfo.processInfo.environment["ENGI_CARD_SCREENSHOT"] != nil], in:nil, in:.page) { result in
            switch result {
            case .success(let value):
                print(value)
                if let path = ProcessInfo.processInfo.environment["ENGI_DIALOG_SCREENSHOT"] {
                    web.takeSnapshot(with:nil) { image, error in
                        guard let image, let tiff = image.tiffRepresentation, let bitmap = NSBitmapImageRep(data:tiff),
                              let png = bitmap.representation(using:.png, properties:[:]) else { print(error as Any); exit(1) }
                        do { try png.write(to:URL(fileURLWithPath:path)); exit(0) } catch { print(error); exit(1) }
                    }
                } else { exit(0) }
            case .failure(let error): print(error); exit(1)
            }
        }
    }
}
let check = Check()
web.navigationDelegate = check
let root = URL(fileURLWithPath:#filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"),allowingReadAccessTo:root)
DispatchQueue.main.asyncAfter(deadline:.now()+45){print("Timed out");exit(1)}
app.run()
