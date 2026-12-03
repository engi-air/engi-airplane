// Local, hidden WebKit fixture. No network, live agents or monitor restart.
import AppKit
import WebKit
let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let web = WKWebView(frame: NSRect(x: 0, y: 0, width: 460, height: 800))
let window = NSWindow(contentRect: web.frame, styleMask: .borderless, backing: .buffered, defer: false)
window.contentView = web
final class Check: NSObject, WKNavigationDelegate {
    func webView(_ web: WKWebView, didFinish navigation: WKNavigation!) {
        web.callAsyncJavaScript("""
        const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
        const root=document.getElementById('engi-ui-preview');window.engi.destroy();
        const commands=[];window.engi=window.EngiMonitor.mount(root,event=>commands.push(event),{preview:true});
        const pr={base:'main',number:42,title:'Polish session history and review status',url:'https://github.com/example/project/pull/42',review:'approved',new_comments:true,local_changes:true,local_diff:{ahead:3,added:7,removed:2}};
        const status={checked_at:100,loading:false,error:null,local_error:null,pull_request:pr};
        const session={id:'pr-test',title:'Review footer',app:'Test',status:'idle',expanded:true,directory:'~/demo',branch:'feature/review',model:'Example model',pullRequest:status,activities:[{id:'message',type:'message',role:'agent',html:'<p>Implementation is ready for review.</p>'}]};
        const data={theme:'dark',sessions:[session],usage:[]};
        window.engi.setSnapshot(data);await pause(100);
        if(root.querySelectorAll('.engi-pr-indicator').length!==2||!root.querySelector('.engi-pr-diff')?.textContent.includes('+7−2')||root.querySelector('.engi-pr-ahead'))throw Error('Independent indicators missing');
        if(!root.querySelector('.engi-pr-title').textContent.includes('#42'))throw Error('PR identity missing');
        const header=root.querySelector('.engi-header-pr-status');
        const number=header.querySelector('.engi-pr-number');
        if(number?.textContent!=='#42'||number.href!==pr.url)throw Error('Header PR number or link missing');
        if(header.firstElementChild!==number||number.getBoundingClientRect().right>header.querySelector('.engi-pr-indicator').getBoundingClientRect().left)throw Error('PR number is not before statuses');
        if(root.querySelector('.engi-pr-title').textContent.includes('→'))throw Error('Target branch remains attached to PR');
        const meta=[...root.querySelectorAll('.engi-meta-line')].map(item=>item.textContent);
        if(meta.join('|')!=='feature/review → main|~/demo|Example model')throw Error('Branch target or metadata order is wrong: '+meta);
        if(root.querySelector('.engi-pr-refresh'))throw Error('Manual refresh is no longer part of session panels');
        pr.draft=true;window.engi.setSnapshot(data);await pause(50);
        const draft=header.querySelector('.is-draft');
        if(!draft?.querySelector('svg')||draft.textContent!==''||draft.getAttribute('aria-label')!=='Draft pull request')throw Error('Draft icon is missing');
        if(!header.querySelector('.is-approved')||!header.querySelector('.is-new'))throw Error('Draft hid independent review or comment indicators');
        pr.draft=false;window.engi.setSnapshot(data);await pause(50);
        if(header.querySelector('.is-draft')||!header.querySelector('.is-approved'))throw Error('Ready-for-review transition did not update badges');
        const before=root.querySelector('.engi-pr-title');status.loading=true;window.engi.setSnapshot(data);await pause(50);
        if(root.querySelector('.engi-pr-title')!==before)throw Error('Loading discarded cached title');
        status.loading=false;status.error='Network unavailable';window.engi.setSnapshot(data);await pause(50);
        if(root.querySelectorAll('.engi-pr-indicator').length!==3)throw Error('Cached error not marked');
        status.error=null;status.pull_request=null;window.engi.setSnapshot(data);await pause(50);
        if(root.querySelector('.engi-pr'))throw Error('Empty result remains visible');
        if(root.querySelector('.engi-pr-number'))throw Error('Stale header PR number remains visible');
        status.loading=true;window.engi.setSnapshot(data);await pause(50);
        if(!root.querySelector('.engi-pr').textContent.includes('Checking pull request'))throw Error('Initial loading missing');
        status.loading=false;status.pull_request=pr;window.engi.setSnapshot(data);await pause(50);
        return 'PASS: PR metadata order, independent flags, background refresh, stable cached loading, error and empty states';
        """, arguments: [:], in: nil, in: .page) { result in
            switch result {
            case .success(let value):
                print(value)
                web.takeSnapshot(with: nil) { image, error in
                    if let data = image?.tiffRepresentation, let bitmap = NSBitmapImageRep(data: data), let png = bitmap.representation(using: .png, properties: [:]) {
                        try? png.write(to: URL(fileURLWithPath: "/tmp/engi-pr-footer.png"))
                    }
                    exit(error == nil ? 0 : 1)
                }
            case .failure(let error): print(error); exit(1)
            }
        }
    }
}
let check = Check()
web.navigationDelegate = check
let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
web.loadFileURL(root.appendingPathComponent("src/web/index.html"), allowingReadAccessTo: root)
DispatchQueue.main.asyncAfter(deadline: .now()+20) { print("Timed out"); exit(1) }
app.run()
