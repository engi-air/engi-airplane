// Verify live asset revisions trigger a real page reload without pairing again.
import AppKit
import WebKit
let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let configuration = WKWebViewConfiguration()
configuration.websiteDataStore = .nonPersistent()
let web = WKWebView(frame: NSRect(x: 0, y: 0, width: 390, height: 844), configuration: configuration)
let window = NSWindow(contentRect: web.frame, styleMask: .borderless, backing: .buffered, defer: false)
window.contentView = web
let environment = ProcessInfo.processInfo.environment
let readyFile = URL(fileURLWithPath: environment["ENGI_AIRPLANE_WEB_READY_FILE"]!)
var initialVersion: String?
var checking = false
let timer = Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { _ in
    guard !checking else { return }
    checking = true
    web.evaluateJavaScript("""
        (() => {
            if (!document.querySelector('.engi-session')) return null;
            return {
                version: document.querySelector('meta[name="engi-assets-version"]')?.content,
                css: getComputedStyle(document.body).getPropertyValue('--engi-dev-reload-test').trim(),
                paired: !location.hash && document.getElementById('engi-remote-gate')?.hidden
            };
        })()
        """) { result, _ in
        checking = false
        guard let value = result as? [String: Any], let version = value["version"] as? String else { return }
        if initialVersion == nil {
            initialVersion = version
            do { try version.write(to: readyFile, atomically: true, encoding: .utf8) }
            catch { print("Cannot signal browser readiness: \(error)"); exit(1) }
        } else if version != initialVersion, value["css"] as? String == "refreshed", value["paired"] as? Bool == true {
            print("PASS: changed CSS triggered navigation and loaded the new revision without pairing again")
            exit(0)
        }
    }
}
web.load(URLRequest(url: URL(string: environment["ENGI_AIRPLANE_WEB_TEST_URL"]!)!))
DispatchQueue.main.asyncAfter(deadline: .now() + 30) { print("Timed out waiting for asset reload"); exit(1) }
app.run()
