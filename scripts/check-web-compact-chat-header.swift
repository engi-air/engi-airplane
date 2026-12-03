// Compact chat header: Back/title, right-aligned counters and shared live quota.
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
        window.engi.destroy();
        const nativeStyle = document.createElement('style');
        nativeStyle.textContent = nativeCSS;
        document.head.append(nativeStyle);
        root.classList.add('engi-preview-detached');
        const events = [];
        window.engi = window.EngiMonitor.mount(root, event => { events.push(event); return true; }, {live:true});
        const data = {sessions:[
          {id:'chat',title:'A long chat title that should leave room for Back and the toolbar',app:'Engi',appId:'engi',pullRequest:{pull_request:{number:3110,title:'Example PR',url:'https://github.com/example/repo/pull/3110',state:'open'}},status:'idle',directory:'/demo',authoritative:true,history:{messages:[],exhausted:true},activities:[]},
          {id:'working',title:'Working',status:'working',activities:[]},
        ],usage:[{label:'Weekly',remaining:60,reset:'Tomorrow'}],usageResets:{phase:'ready',generation:0,availableCount:0,credits:[]}};
        window.engi.setSnapshot(data);
        const quota = root.querySelector('.engi-usage-windows');
        root.querySelector('[data-session="chat"] [data-command="session"]').click();
        await pause();
        const chat = root.querySelector('.engi-session[data-session="chat"]');
        const row = chat.querySelector('.engi-row');
        const back = row.querySelector('[data-command="session-back"]');
        const robot = row.querySelector('.engi-group-marker');
        const title = row.querySelector('.engi-open');
        const metrics = row.querySelector('.engi-chat-overview');
        const counts = metrics.querySelector('[data-metric-counts]');
        const box = element => element.getBoundingClientRect();
        const center = element => box(element).top + box(element).height / 2;
        assert(back && box(back).right <= box(robot).left, 'Back is not before the robot');
        assert(Math.abs(center(back) - center(title)) <= 1, 'Back and title are on different baselines');
        assert(box(metrics).top >= box(title).bottom, 'Counters are not in the second row');
        const request = row.querySelector(':scope > .engi-header-pr-status');
        const geometry = {headingHeight:box(row).height, rows:getComputedStyle(row).gridTemplateRows, gap:getComputedStyle(row).rowGap};
        assert(geometry.gap === '0px' && box(title).height <= 24 && box(request).height <= 24, 'Chat heading rows retain extra vertical space');
        assert(request?.textContent.includes('#3110'), 'PR indicators are missing');
        assert(Math.abs(center(request) - center(metrics)) <= 1, 'PR indicators and metrics are not in the same row');
        assert(box(request).right <= box(metrics).left, 'PR indicators overlap metrics');
        assert(Math.abs(box(request).left - box(back).left) <= 1, 'PR indicators are not left-aligned');
        const context = chat.querySelector('.engi-session-context');
        const contextStyle = getComputedStyle(context);
        const leftEdge = box(context).left + parseFloat(contextStyle.paddingLeft);
        const rightEdge = box(context).right - parseFloat(contextStyle.paddingRight);
        const toolbar = row.querySelector('.engi-session-toolbar');
        assert(Math.abs(leftEdge - box(back).left) <= 1, 'Info block and heading rows have different left edges');
        assert(Math.abs(rightEdge - box(metrics).right) <= 1 && Math.abs(box(toolbar).right - rightEdge) <= 1, 'Heading rows have different right edges');
        assert(metrics.contains(quota) && quota.getClientRects().length, 'Chat quota is missing or duplicated');
        assert(Math.abs(center(counts) - center(quota)) <= 1, 'Counts and quota are not vertically aligned');
        assert(box(quota).left >= box(counts).right && box(quota).left - box(counts).right <= 8, 'Counts are not beside quota');
        assert(Math.abs(box(quota).right - box(metrics).right) <= 1, 'Quota is not right-aligned');
        assert(counts.textContent === '1', 'Chat counts are not compact');
        assert(!counts.closest('button'), 'Counters still act as Back');
        const group = counts.parentElement;
        assert(group === quota.parentElement && group.classList.contains('engi-header-metrics'), 'Counts and quota have separate render blocks');
        const percent = quota.querySelector('.engi-usage-percent');
        assert(Math.abs(box(percent).right - box(group).right) <= 1, 'Percentage has its own right padding');
        assert(box(percent).left - box(counts).right <= 5, 'Collapsed quota reserves an extra horizontal slot');
        for (const remaining of [100, 1, 60]) {
          data.usage[0].remaining = remaining;
          window.engi.setSnapshot(data);
          assert(box(percent).left - box(counts).right <= 5 && Math.abs(box(percent).right - box(group).right) <= 1, 'Quota value changed the shared spacing');
        }

        data.sessions[1].status = 'idle';
        window.engi.setSnapshot(data);
        assert(row.querySelector('[data-command="session-back"]') === back && root.querySelector('.engi-usage-windows') === quota && counts.parentElement === group, 'Update replaced Back or quota');
        quota.querySelector('[data-command="reset-credits"]').click();
        assert(events.at(-1).type === 'reset-credits', 'Chat quota cannot request resets');
        back.click(); await pause();
        assert(root.querySelector('.engi-brand-status').contains(group) && group.contains(quota) && quota.getClientRects().length, 'Returning to sessions lost quota');
        return 'PASS: Back before robot, PR left and counters/quota right in second row, live updates and quota restoration ' + JSON.stringify(geometry);
        """, arguments: ["nativeCSS": try! String(contentsOf: root.appendingPathComponent("src/web/native.css"), encoding: .utf8)], in: nil, in: .page) { result in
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
