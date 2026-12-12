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
        window.engi = window.EngiMonitor.mount(root, event => {
          commands.push(event);
          if (event.type === 'settings' && event.setting?.action === 'agent_models') return Promise.resolve({models:Array.from({length:12},(_,i)=>({id:`model${i}`,name:`Model ${i}`,default:i===0,defaultReasoning:'medium',reasoning:[{id:'medium'},{id:'high'}]}))});
          return Promise.resolve(event.type !== 'history' || event.session !== 'saved');
        }, {preview:true,observeChats:true});
        const session = (id, dir, text, time) => ({id, title:id, directory:dir, fullDirectory:dir, app:'Test', status:'idle', authoritative:true,
          history:{messages:[],exhausted:true}, activities:[{id:'same', type:'message',role:'agent',startedAt:time,updatedAt:time,html:`<p>${text}</p>`}]});
        const data = {sessions:[session('a','/same','First agent response '.repeat(500),'2026-01-01T10:00:00Z'),session('b','/same','Second agent response '.repeat(500),'2026-01-01T10:01:00Z'),session('c','/other','Other task response','2026-01-01T10:02:00Z')],repositoryEntries:[],usage:[]};
        data.sessions[0].model = 'GPT-6.1 Terra Medium'; data.sessions[1].model = 'GPT-6.1 Terra Medium';
        data.sessions[1].status = 'request';
        data.sessions[1].activities.push({id:'approval',type:'request',status:'pending',startedAt:'2026-01-01T10:02:00Z',request:{context:'approval',body:'Allow this operation?',enabled:true,actions:[{id:'allow',label:'Allow once',primary:true}],questions:[]}});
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
        const nameInput = dialog.querySelector('[data-agent-name-input]');
        const enter = new KeyboardEvent('keydown', {key:'Enter', bubbles:true, cancelable:true});
        nameInput.dispatchEvent(enter);
        if (enter.defaultPrevented) throw Error('Enter is intercepted before the rename form can submit');
        if (nameInput.getBoundingClientRect().width < dialog.querySelector('[data-agent-name-form]').getBoundingClientRect().width - 1) throw Error('Rename input does not fill the form');
        dialog.querySelector('[data-agent-name-input]').value = 'Ревьюер';
        dialog.querySelector('[data-agent-name-form]').requestSubmit();
        await new Promise(resolve => setTimeout(resolve, 50));
        const renamed = commands.findLast(command => command.type === 'name_agent');
        if (renamed?.session !== 'b' || renamed.name !== 'Ревьюер' || dialog.open) throw Error('Agent rename failed: ' + JSON.stringify(renamed));
        if (!task().querySelector('[data-agent-session="b"]').textContent.includes('Ревьюер')) throw Error('Own agent name not shown on task');
        if (!chat().textContent.includes('Ревьюер')) throw Error('Own agent name not shown in chat');
        data.sessions[1].activities.push({id:'sibling-update',type:'message',role:'agent',startedAt:'2026-01-01T10:03:00Z',updatedAt:'2026-01-01T10:03:00Z',html:'<p>New sibling reply</p>'});
        data.agentNames = {b:'Ревьюер'};
        window.engi.setSnapshot(data);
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
        body.querySelector('[data-agent-session="b"]').click();
        await new Promise(resolve => setTimeout(resolve, 100));
        body = chat();
        scroller = body.querySelector('.engi-session-body');
        const anchorAfter = [...scroller.querySelectorAll('.engi-message[data-render-key]')].find(item => item.dataset.renderKey === anchorKey);
        if (!anchorAfter || Math.abs(anchorAfter.getBoundingClientRect().top - scroller.getBoundingClientRect().top - anchorOffset) > 2) throw Error('Switching recipient lost the shared reading position');
        if (!task()?.classList.contains('is-current') || rail.querySelectorAll('.engi-session.is-current').length !== 1) throw Error('Task selection changed while switching agents');
        if (JSON.stringify(dimensions(task())) !== JSON.stringify(dimensions(selected))) throw Error('Card dimensions changed after switching agents');
        if (!body.textContent.includes('First agent response') || !body.textContent.includes('Second agent response')) throw Error('Switching recipient changed the shared history');
        data.sessions[1].status = 'idle'; data.sessions[1].activities = data.sessions[1].activities.filter(item => item.type !== 'request'); window.engi.setSnapshot(data);
        await new Promise(resolve => setTimeout(resolve, 50));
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
DispatchQueue.main.asyncAfter(deadline:.now()+20){print("Timed out");exit(1)}
app.run()
