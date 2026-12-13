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
        const session = (id, dir, text, time) => ({id, title:id, directory:dir, fullDirectory:dir, app:'Test', status:'idle', authoritative:true,
          history:{messages:[],exhausted:true}, activities:[{id:'same', type:'message',role:'agent',startedAt:time,updatedAt:time,html:`<p>${text}</p>`}]});
        for (const kind of ['resume_session','start']) {
          window.engi.destroy();
          let failLaunch = true;
          const launches = [];
          window.engi = window.EngiMonitor.mount(root, event => {
            if (event.type === 'repository-action' && ['start','resume_session'].includes(event.request.action)) {
              launches.push(event.request);
              return failLaunch ? Promise.reject(new Error('Launch network failure')) : Promise.resolve(true);
            }
            return Promise.resolve(true);
          }, {live:true});
          const sender = session('forward-source','/forward','Message to forward','2026-01-01T10:00:00Z');
          const recipient = kind==='resume_session' ? {...session('forward-recipient','/forward','Earlier response','2026-01-01T10:01:00Z'),authoritative:false,failure:'stopped'} : {id:'forward-recipient',kind:'resume',title:'Saved agent',directory:'/forward',savedSession:{id:'saved-thread'},worktree:{available:true},history:{messages:[],exhausted:true}};
          const state = {sessions:kind==='resume_session'?[sender,recipient]:[sender],repositoryEntries:kind==='start'?[recipient]:[],usage:[]};
          window.engi.setSnapshot(state);
          const attachment='data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jf0kAAAAASUVORK5CYII=';
          window.engi.restorePresentation({expanded:[],selectedSession:sender.id,drafts:[[recipient.id,'Keep this draft']],repositoryDrafts:[[recipient.id,'Keep this draft']],imageDrafts:[[recipient.id,[attachment]]]});
          await new Promise(resolve => setTimeout(resolve, 100));
          const openForward = () => {
            const message=[...root.querySelectorAll('.engi-list .engi-message')].find(node=>node._engiForwardAuthor===sender.id);
            if (!message) throw Error('Forward source is missing');
            message.querySelector('[data-message-menu]').click();
            const menu=root.querySelector('.engi-forward-menu:popover-open');
            if (!menu?.querySelector(`[data-forward-agent="${recipient.id}"]`)) throw Error('Inactive recipient missing from forward menu');
            return menu;
          };
          let inactiveMenu=openForward();
          inactiveMenu.querySelector(`[data-forward-agent="${recipient.id}"]`).click();
          await new Promise(resolve => setTimeout(resolve, 100));
          if (!inactiveMenu.matches(':popover-open') || !inactiveMenu.querySelector('[data-forward-error]').textContent.includes('Launch network failure') || inactiveMenu.querySelector(`[data-forward-agent="${recipient.id}"]`).disabled) throw Error(`Failed launch: open=${inactiveMenu.matches(':popover-open')} error=${inactiveMenu.querySelector('[data-forward-error]').textContent} disabled=${inactiveMenu.querySelector(`[data-forward-agent="${recipient.id}"]`).disabled} launches=${launches.length}`);
          failLaunch=false;
          inactiveMenu.querySelector(`[data-forward-agent="${recipient.id}"]`).click();
          await new Promise(resolve => setTimeout(resolve, 100));
          if (launches.length!==2 || launches[1].action!==kind) throw Error('Forward retry did not resume recipient: '+JSON.stringify(launches));
          window.engi.setSnapshot({...state,repositoryAction:{phase:'opening'}});
          window.engi.setSnapshot({...state,repositoryAction:{phase:'done'}});
          const saved=window.engi.presentation();
          if (!(kind==='start'?saved.repositoryDrafts:saved.drafts).some(([id,text])=>id===recipient.id&&text==='Keep this draft') || !saved.imageDrafts.some(([id,images])=>id===recipient.id&&images[0]===attachment)) throw Error('Forward launch removed recipient draft or attachment');
        }
        return 'PASS: forwarding to inactive agents';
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
