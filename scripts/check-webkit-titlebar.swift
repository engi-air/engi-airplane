// Unified native/web title row, using the production host and synthetic state.
import AppKit
import WebKit
import Darwin

let application = NSApplication.shared
application.setActivationPolicy(.prohibited)
typealias Emit = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> Bool
typealias Markdown = @convention(c) (UnsafePointer<UInt8>?, Int, UnsafeMutablePointer<UInt8>?, Int) -> Int
typealias Image = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> UnsafeMutableRawPointer?
typealias Create = @convention(c) (
    UnsafeMutableRawPointer?, Emit, Markdown, Image, Bool, Bool, Bool,
    UnsafePointer<UInt8>?, Int, UnsafePointer<UInt8>?, Int
) -> UnsafeMutableRawPointer?
typealias View = @convention(c) (UnsafeMutableRawPointer?) -> UnsafeMutableRawPointer?
typealias Configure = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> Void
typealias Measure = @convention(c) (UnsafeMutableRawPointer?, Double) -> Double
typealias Destroy = @convention(c) (UnsafeMutableRawPointer?) -> Void

let library = dlopen(CommandLine.arguments[1], RTLD_NOW | RTLD_LOCAL)!
func symbol<T>(_ name: String, _ type: T.Type) -> T { unsafeBitCast(dlsym(library, name)!, to: T.self) }
let create = symbol("engi_webkit_create", Create.self)
let view = symbol("engi_webkit_view", View.self)
let content = symbol("engi_webkit_content", View.self)
let configure = symbol("engi_webkit_configure", Configure.self)
let measure = symbol("engi_webkit_measure", Measure.self)
let destroy = symbol("engi_webkit_destroy", Destroy.self)
let directory = Array(CommandLine.arguments[2].utf8)
let state: [String: Any] = [
    "revision": 1, "version": "0.4.0+1906", "usage": [], "repositoryEntries": [],
    "settings": ["applications": [], "capabilities": [:]],
    "sessions": [["id": "fixture", "title": "Titlebar fixture", "app": "Test", "status": "idle",
                  "activities": [], "authoritative": true]],
]
let initial = try JSONSerialization.data(withJSONObject: state)
let emit: Emit = { _, _, _ in true }
let host = directory.withUnsafeBufferPointer { path in
    initial.withUnsafeBytes { bytes in
        create(nil, emit, { _, _, _, _ in 0 }, { _, _, _ in nil }, false, false, true,
               path.baseAddress, directory.count,
               bytes.bindMemory(to: UInt8.self).baseAddress, initial.count)
    }
}!
let surface = Unmanaged<NSView>.fromOpaque(view(host)!).takeUnretainedValue()
let web = Unmanaged<WKWebView>.fromOpaque(content(host)!).takeUnretainedValue()
let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 620, height: 650),
    styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
    backing: .buffered, defer: false)
window.isReleasedWhenClosed = false
window.isOpaque = true
window.backgroundColor = .windowBackgroundColor
window.titleVisibility = .hidden
window.titlebarAppearsTransparent = true
window.contentView = surface
func setDetached(_ detached: Bool) {
    let data = try! JSONSerialization.data(withJSONObject: ["detached": detached, "transient": false])
    data.withUnsafeBytes { configure(host, $0.bindMemory(to: UInt8.self).baseAddress, data.count) }
}
setDetached(true)
_ = measure(host, 620)

func check(_ script: String, arguments: [String: Any] = [:]) {
    var finished = false
    var failure: Error?
    web.callAsyncJavaScript(script, arguments: arguments, in: nil, in: .page) { result in
        if case .failure(let error) = result { failure = error }
        finished = true
    }
    let deadline = Date(timeIntervalSinceNow: 5)
    while !finished && Date() < deadline {
        _ = RunLoop.current.run(mode: .default, before: Date(timeIntervalSinceNow: 0.01))
    }
    precondition(finished, "WebKit evaluation timed out")
    if let failure { fatalError("\(failure)") }
}

for width in [620.0, 460.0] {
    window.setContentSize(NSSize(width: width, height: 650))
    window.contentView?.layoutSubtreeIfNeeded()
    surface.layoutSubtreeIfNeeded()
    let controls = [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton]
        .map { window.standardWindowButton($0)! }
    precondition(controls.allSatisfy { !$0.isHidden })
    let rectangles = controls.map { web.convert($0.bounds, from: $0) }
    check("""
    await new Promise(resolve => setTimeout(resolve, 120));
    const assert = (condition, message) => { if (!condition) throw new Error(message); };
    const root = document.getElementById('engi-ui-preview');
    const box = selector => root.querySelector(selector).getBoundingClientRect();
    const name = box('.engi-brand h1');
    const version = box('.engi-version');
    const tools = box('.engi-tools');
    assert(root.classList.contains('engi-preview-detached'), 'Detached mode was not configured');
    assert(!root.querySelector('.engi-brand-robot').getClientRects().length, 'Detached header still shows the robot');
    assert(name.left >= controlsRight + 8, 'Application header overlaps native window buttons');
    assert(Math.abs((name.top + name.bottom) / 2 - controlsCenterY) < 6,
      'Native buttons and application header are not on the same row');
    assert(Math.abs((tools.top + tools.bottom) / 2 - controlsCenterY) < 4,
      'Application actions are not on the native title row');
    assert(version.left >= name.right, 'Header identity order is incorrect');
    const overview = box('.engi-overview');
    assert(Math.abs(overview.left - 10) < 1, 'Counters do not start at the left content edge');
    assert(overview.top >= tools.bottom, 'Counters overlap the title row');
    assert(tools.left >= version.right, 'Version overlaps application actions');
    assert(tools.right <= innerWidth && root.scrollWidth <= root.clientWidth, 'Unified header overflows');
    assert(root.querySelector('[aria-label="Pin to menu bar"]')?.getClientRects().length,
      'Pin action is not available in the application toolbar');
    const pin = root.querySelector('.engi-preview-unpin');
    const pinBox = pin.getBoundingClientRect();
    const pinIcon = pin.querySelector('.engi-icon').getBoundingClientRect();
    const quitBox = root.querySelector('[data-command="quit"]').getBoundingClientRect();
    assert(Math.abs(pinBox.width - quitBox.width) < 1 && Math.abs(pinBox.height - quitBox.height) < 1,
      'Pin hover target differs from the other toolbar buttons');
    assert(Math.abs((pinIcon.left + pinIcon.right) / 2 - (pinBox.left + pinBox.right) / 2) < 1 &&
      Math.abs((pinIcon.top + pinIcon.bottom) / 2 - (pinBox.top + pinBox.bottom) / 2) < 1,
      'Pin icon is not centered in its hover target');
    """, arguments: ["controlsRight": rectangles.map(\.maxX).max()!, "controlsCenterY": rectangles[0].midY])
}

check("""
document.querySelector('[data-command="settings"]').click();
await new Promise(resolve => setTimeout(resolve, 80));
const back = document.querySelector('[data-live-action="back"]');
if (!back || back.getBoundingClientRect().left < controlsRight) throw new Error('Settings overlap native buttons');
back.click();
document.querySelector('[data-command="session"]').click();
await new Promise(resolve => setTimeout(resolve, 80));
if (document.querySelector('.engi-row .engi-open').getBoundingClientRect().left < controlsRight)
  throw new Error('Chat header overlaps native buttons');
document.querySelector('[data-command="session-back"]').click();
""", arguments: ["controlsRight": web.convert(window.standardWindowButton(.zoomButton)!.bounds,
                                                from: window.standardWindowButton(.zoomButton)!).maxX])
window.styleMask = .borderless
setDetached(false)
check("""
await new Promise(resolve => setTimeout(resolve, 80));
const root = document.getElementById('engi-ui-preview');
if (root.classList.contains('engi-preview-detached')) throw new Error('Pinned mode was not restored');
if (!root.querySelector('[aria-label="Detach window from menu bar"]')) throw new Error('Detach action was not restored');
if (root.querySelector('.engi-brand-robot').getBoundingClientRect().left > 30) throw new Error('Native controls inset leaked into pinned mode');
""")
destroy(host)
window.contentView = nil
window.close()
print("PASS: native controls, header and actions share a row at 460/620px; settings/chat stay clear; pin mode restores")
