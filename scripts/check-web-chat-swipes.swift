// Compact chat touch navigation without stealing scrolling, editing or selection.
import AppKit
import WebKit

let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let web = WKWebView(frame: NSRect(x: 0, y: 0, width: 460, height: 844))
let window = NSWindow(contentRect: web.frame, styleMask: .borderless, backing: .buffered, defer: false)
window.contentView = web

final class Check: NSObject, WKNavigationDelegate {
    func webView(_ web: WKWebView, didFinish navigation: WKNavigation!) {
        web.callAsyncJavaScript("""
        const pause = () => new Promise(resolve => setTimeout(resolve, 80));
        const assert = (condition, message) => { if (!condition) throw Error(message); };
        const errors = [];
        window.addEventListener('unhandledrejection', event => errors.push(String(event.reason)));
        const fixtureStyle = document.createElement('style');
        fixtureStyle.textContent = frontendCSS;
        document.head.append(fixtureStyle);
        const root = document.getElementById('engi-ui-preview');
        window.engi.destroy();
        const commands = [];
        window.engi = window.EngiMonitor.mount(root, event => {
          commands.push(event.type);
          return event.type === 'scripts' ? Promise.resolve({directory:'/demo',files:[]}) : true;
        }, {preview:true});
        const data = {sessions:[{id:'chat',title:'Chat',status:'idle',directory:'/demo',authoritative:true,
          history:{messages:[],exhausted:true},activities:[{id:'one',type:'message',role:'agent',
          html:'<p>Message</p><pre style="width:100px;overflow-x:auto"><code>'+('code '.repeat(200))+'</code></pre>'}]}],usage:[]};
        data.sessions.push(...Array.from({length:24}, (_, index) => ({
          id:'other-'+index,title:'Other session '+index,status:'idle',activities:[],
        })));
        window.engi.setSnapshot(data);
        window.engi.restorePresentation({...window.engi.presentation(),expanded:data.sessions.map(session=>session.id)});
        await pause();
        root.querySelector('.engi-list').scrollTop = 140;
        const initialListScroll = root.querySelector('.engi-list').scrollTop;
        assert(initialListScroll > 0, 'Initial list cannot scroll: ' + JSON.stringify({height:root.querySelector('.engi-list').scrollHeight,viewport:root.querySelector('.engi-list').clientHeight}));
        const finishPaging = async () => {
          for (let attempt = 0; attempt < 100 && root.classList.contains('engi-page-turning'); attempt++) await new Promise(resolve => setTimeout(resolve, 20));
          assert(!root.classList.contains('engi-page-turning'), 'Page animation did not finish');
          await pause();
        };
        const backdropGeometry = scene => {
          const backdrop = scene.querySelector('.engi-backdrop');
          const style = getComputedStyle(backdrop);
          const mesh = backdrop.querySelector('.engi-mesh-raster,.engi-mesh');
          return {height:style.height,transform:style.transform,background:style.backgroundImage,
            meshImage:mesh?.style.backgroundImage || '',viewBox:mesh?.getAttribute('viewBox') || null};
        };
        const sameBackdrop = (expected, label) => {
          const actual = backdropGeometry(root.querySelector('.engi-product'));
          assert(JSON.stringify(expected) === JSON.stringify(actual), label + ' backdrop changed at commit: '
            + JSON.stringify({before:{height:expected.height,transform:expected.transform},after:{height:actual.height,transform:actual.transform}}));
        };
        const open = async () => { root.querySelector('[data-session="chat"] [data-command="session"]').click(); await pause(); };
        const touch = (target, type, x, y, count = 1) => {
          const point = {identifier:1,clientX:x,clientY:y};
          const event = new Event(type, {bubbles:true,cancelable:true});
          Object.defineProperties(event, {
            touches:{value:type === 'touchend' || type === 'touchcancel' ? [] : Array(count).fill(point)},
            changedTouches:{value:[point]},
          });
          target.dispatchEvent(event);
        };
        const swipe = (target, x, y) => {
          touch(target,'touchstart',180,200);
          touch(target,'touchmove',180+x,200+y);
          touch(target,'touchend',180+x,200+y);
        };
        await open();
        const body = root.querySelector('.engi-session-body');
        const input = root.querySelector('.engi-compose-input');
        const draftText = ['Keep draft','Second line','Third line'].join(String.fromCharCode(10));
        input.value = draftText; input.dispatchEvent(new Event('input',{bubbles:true}));
        swipe(body,-100,150);
        assert(root.classList.contains('engi-session-mode'), 'Vertical scrolling navigated away');
        swipe(body,-25,0);await finishPaging();
        assert(root.classList.contains('engi-session-mode'), 'Short drag navigated away');
        swipe(input,-100,0);
        assert(root.classList.contains('engi-session-mode'), 'Composer swipe navigated away');
        swipe(body.querySelector('pre'),-100,0);
        assert(root.classList.contains('engi-session-mode'), 'Code scrolling navigated away');
        touch(body,'touchstart',180,200);touch(body,'touchcancel',80,200);touch(body,'touchend',80,200);
        assert(root.classList.contains('engi-session-mode'), 'Cancelled gesture navigated away');
        touch(body,'touchstart',180,200,2);touch(body,'touchend',80,200);
        assert(root.classList.contains('engi-session-mode'), 'Multitouch navigated away');
        touch(body,'touchstart',180,200);touch(body,'touchmove',280,200);
        const listPreview = root.querySelector('.engi-page-preview').shadowRoot;
        const listBackdrop = backdropGeometry(listPreview.querySelector('.engi-product'));
        const listCardHeights = [...listPreview.querySelectorAll('.engi-list .engi-session')].map(card => [card.dataset.session, card.getBoundingClientRect().height]);
        assert(listPreview.querySelector('.engi-list').scrollTop > 0, 'Scrolled list fixture was not restored: ' + JSON.stringify({initialListScroll,height:listPreview.querySelector('.engi-list').scrollHeight,viewport:listPreview.querySelector('.engi-list').clientHeight,cards:listPreview.querySelectorAll('.engi-session').length,menuHeight:listPreview.querySelector('.engi-menu').clientHeight,menuDisplay:getComputedStyle(listPreview.querySelector('.engi-menu')).display,menuMax:getComputedStyle(listPreview.querySelector('.engi-menu')).maxHeight,listFlex:getComputedStyle(listPreview.querySelector('.engi-list')).flex,listMin:getComputedStyle(listPreview.querySelector('.engi-list')).minHeight}));
        touch(body,'touchend',280,200);await finishPaging();
        sameBackdrop(listBackdrop, 'Sessions');
        for (const [id, height] of listCardHeights) {
          const liveHeight=root.querySelector('.engi-list .engi-session[data-session="'+id+'"]').getBoundingClientRect().height;
          assert(Math.abs(liveHeight-height)<1, 'Session spacing changes at swipe completion: '+JSON.stringify({id,preview:height,live:liveHeight}));
        }
        assert(!root.classList.contains('engi-session-mode'), 'Right swipe did not return to sessions');
        const card = root.querySelector('.engi-session[data-session="chat"]');
        touch(card,'touchstart',180,200);touch(card,'touchmove',80,200);
        const chatPreview = root.querySelector('.engi-page-preview')?.shadowRoot;
        assert(chatPreview?.querySelector('.engi-session-body')?.textContent.includes('Message'), 'Neighboring chat content is missing during drag');
        assert(chatPreview.querySelector('.engi-compose-input').value === draftText, 'Neighboring chat has the wrong draft');
        const chatBackdrop = backdropGeometry(chatPreview.querySelector('.engi-product'));
        const previewComposerHeight=chatPreview.querySelector('.engi-composer').getBoundingClientRect().height;
        assert(chatPreview.querySelector('.engi-session-body').style.clipPath, 'Chat preview lacks composer clipping');
        assert(!root.classList.contains('engi-session-mode'), 'Preview selected the chat before release');
        touch(card,'touchend',80,200);await finishPaging();
        assert(!root.querySelector('.engi-page-preview'), 'Preview survived the page turn');
        sameBackdrop(chatBackdrop, 'Chat');
        assert(Math.abs(root.querySelector('.engi-list .engi-composer').getBoundingClientRect().height-previewComposerHeight)<1, 'Composer height jumps when the chat preview becomes live');
        assert(root.classList.contains('engi-session-mode'), 'Left swipe on session card did not open its chat');
        assert(root.querySelector('.engi-compose-input') === input && input.value === draftText, 'Swipe lost draft');
        const commandsBeforePreview = commands.length;
        touch(body,'touchstart',180,200);touch(body,'touchmove',80,200);
        assert(commands.length === commandsBeforePreview, 'Preview issued backend commands');
        assert(root.classList.contains('engi-page-dragging') && root.querySelector('.engi-product').style.translate.startsWith('-100px'), 'Page does not follow the finger');
        const panelPreview = root.querySelector('.engi-page-preview')?.shadowRoot;
        const runPreview = panelPreview?.querySelector('.engi-run-view');
        assert(runPreview?.getClientRects().length && panelPreview.querySelector('[data-panel-tab="scripts"]').textContent === 'Run', 'Neighboring tools are missing during drag');
        const previewBounds = runPreview.getBoundingClientRect(), viewport = root.getBoundingClientRect();
        assert(previewBounds.left < viewport.right && previewBounds.right > viewport.right, 'Neighboring screen is not partially visible');
        assert(!root.classList.contains('engi-pr-mode'), 'Preview opened tools before release');
        const panelBackdrop = backdropGeometry(panelPreview.querySelector('.engi-product'));
        const previewHost = root.querySelector('.engi-page-preview');
        const product = root.querySelector('.engi-product');
        const previewScreen = previewHost.shadowRoot.querySelector('style').nextElementSibling;
        const previewOffset = parseFloat(previewScreen.style.translate);
        touch(body,'touchend',80,200);
        const outgoing = product.getAnimations().find(animation => animation.effect.target === product);
        const incoming = previewScreen.getAnimations().find(animation => animation.effect.target === previewScreen);
        assert(previewHost.isConnected && root.querySelector('.engi-page-preview') === previewHost, 'Release rebuilt or removed the neighboring screen');
        assert(outgoing && parseFloat(outgoing.effect.getKeyframes()[0].translate) === -100, 'Outgoing page restarted from a different position');
        assert(incoming && parseFloat(incoming.effect.getKeyframes()[0].translate) === previewOffset, 'Incoming page restarted from the edge');
        assert(outgoing.effect.getTiming().duration < 220, 'Release repeated a full-length slide');
        assert(!root.classList.contains('engi-pr-mode'), 'Live destination replaced the drag before completion');
        await finishPaging();
        sameBackdrop(panelBackdrop, 'Tools');
        assert(root.classList.contains('engi-pr-mode') && root.querySelector('.engi-run-view').getClientRects().length,
          'Left swipe did not open Run for a session without PR');
        swipe(root.querySelector('.engi-right-panel-view:not([hidden])'),100,0);await finishPaging();
        assert(!root.classList.contains('engi-pr-mode') && input.value === draftText, 'Panel Back lost chat');
        const startViewTransition = document.startViewTransition;
        document.startViewTransition = undefined;
        swipe(body,100,0);await finishPaging();
        assert(!root.classList.contains('engi-session-mode'), 'Page animation without View Transitions did not return to sessions');
        swipe(root.querySelector('.engi-session[data-session="chat"]'),-100,0);await finishPaging();
        assert(root.classList.contains('engi-session-mode'), 'Page animation without View Transitions did not open chat');
        document.startViewTransition = startViewTransition;
        assert(!errors.length, 'Paging raised an unhandled error: ' + errors.join(', '));
        return 'PASS: matching preview/live backgrounds with scrolled lists, continuous release from drag offsets, visible neighbors, no preview side effects, session/chat/tools paging, finger tracking, Run fallback, preserved drafts, vertical/code/editor gestures, cancel and multitouch';
        """, arguments: ["frontendCSS": try! String(contentsOf: root.appendingPathComponent("src/web/monitor.css"), encoding: .utf8)], in: nil, in: .page) { result in
            switch result {
            case .success(let value): print(value); exit(0)
            case .failure(let error): print(error); exit(1)
            }
        }
    }
}
let check = Check()
web.navigationDelegate = check
let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"), allowingReadAccessTo: root)
DispatchQueue.main.asyncAfter(deadline: .now() + 25) { print("Timed out"); exit(1) }
app.run()
