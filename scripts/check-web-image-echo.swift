// Image inputs and their text-only echoes render as one bubble without losing attachments.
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
        const root = document.getElementById('engi-ui-preview');
        const rich = '<p>Question</p><p><img src="/api/image/chat/one"></p>';
        const plain = '<p>Question</p>';
        const message = (id, html, time = '2026-12-03T08:12:33.931Z') => ({
          id,type:'message',role:'user',text:'Question',html,startedAt:time,
        });
        const mount = async (id, activities, saved = []) => {
          window.engi.destroy();
          window.engi = window.EngiMonitor.mount(root, () => true, {preview:true});
          const data = {sessions:[{id,title:'Images',status:'idle',authoritative:true,
            history:{messages:saved,exhausted:true},activities}],usage:[]};
          window.engi.setSnapshot(data);
          root.querySelector('[data-command="session"]').click();await pause();
          return data;
        };
        const bubbles = () => root.querySelectorAll('.engi-list .engi-user-card');
        const images = () => root.querySelectorAll('.engi-list .engi-user-card img');
        const saved = {...message('codex-db:'+JSON.stringify({item:'msg_image'}),rich),text:'Question'+String.fromCharCode(10)};
        await mount('saved-image',[message('rollout-message:msg_image',plain)],[saved]);
        assert(bubbles().length === 1 && images().length === 1, 'Saved image and text echo became separate bubbles or lost the image');
        const local = message('monitor-input:input-one',rich);
        const data = await mount('retained-image',[local]);
        assert(bubbles().length === 1 && images().length === 1, 'Initial image input is missing');
        data.sessions[0].activities = [{...message('rollout-message:msg_echo',plain,'2026-12-03T08:12:33.932Z'),text:'Question'+String.fromCharCode(10)}];
        window.engi.setSnapshot(data);await pause();
        assert(bubbles().length === 1 && images().length === 1, 'Retained acknowledgement duplicated its text-only provider echo');
        await mount('repeated-images',[
          message('rollout-message:msg_first',rich),
          message('rollout-message:msg_second',rich,'2026-12-03T08:12:34.931Z'),
        ]);
        assert(bubbles().length === 2 && images().length === 2, 'Intentionally repeated image inputs were collapsed');
        return 'PASS: image inputs appear once across saved/live/retained echoes; repeated inputs and attachments survive';
        """, arguments: [:], in: nil, in: .page) { result in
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
