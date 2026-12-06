// Isolated in-process WKWebView window bridge check. No resident or user data.
import AppKit
import Darwin
import WebKit

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
typealias Emit = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> Bool
typealias Markdown =
  @convention(c) (UnsafePointer<UInt8>?, Int, UnsafeMutablePointer<UInt8>?, Int) -> Int
typealias Image =
  @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> UnsafeMutableRawPointer?
typealias Create =
  @convention(c) (
    UnsafeMutableRawPointer?, Emit, Markdown, Image, Bool, Bool, Bool, UnsafePointer<UInt8>?, Int,
    UnsafePointer<UInt8>?, Int
  ) -> UnsafeMutableRawPointer?
typealias View = @convention(c) (UnsafeMutableRawPointer?) -> UnsafeMutableRawPointer?
typealias Update = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> Void
typealias Destroy = @convention(c) (UnsafeMutableRawPointer?) -> Void
let image = dlopen(CommandLine.arguments[1], RTLD_NOW | RTLD_LOCAL)!
func symbol<T>(_ name: String, _: T.Type) -> T { unsafeBitCast(dlsym(image, name)!, to: T.self) }
let create = symbol("engi_webkit_create", Create.self)
let view = symbol("engi_webkit_view", View.self)
let update = symbol("engi_webkit_update", Update.self)
let destroy = symbol("engi_webkit_destroy", Destroy.self)
let fixtureDirectory = FileManager.default.temporaryDirectory.appendingPathComponent(
  "engi-wk-reload-" + UUID().uuidString)
try FileManager.default.createDirectory(at: fixtureDirectory, withIntermediateDirectories: true)
for name in [
  "index.html", "monitor.css", "monitor.js", "settings.js", "remote.css", "native.css", "native.js",
  "components/core.js",
  "components/model.js",
  "components/message.js",
  "components/composer.js",
  "components/approval.js",
  "components/pull-request.js",
  "components/overview.js",
  "components/repository.js",
  "components/session-header.js",
  "components/session-content.js",
  "components/chat.js",
  "components/session-summary.js",
  "components/pull-request-view.js",
  "components/run.js",
  "components/agent.js",
  "components/right-panel.js",
  "components/script-options.js",
  "components/terminal.js",
  "vendor/xterm.js",
  "vendor/xterm.css",
  "vendor/addon-fit.js",
  "components/session.js",
  "components/usage.js",
] {
  try FileManager.default.createDirectory(
    at: fixtureDirectory.appendingPathComponent(name).deletingLastPathComponent(),
    withIntermediateDirectories: true)
  try FileManager.default.copyItem(
    at: URL(fileURLWithPath: CommandLine.arguments[2]).appendingPathComponent(name),
    to: fixtureDirectory.appendingPathComponent(name))
}
var host: UnsafeMutableRawPointer?
var received = [[String: Any]]()
let emit: Emit = { _, bytes, count in
  guard let bytes,
    let value = (try? JSONSerialization.jsonObject(with: Data(bytes: bytes, count: count)))
      as? [String: Any]
  else { return false }
  received.append(value)
  DispatchQueue.main.async {
    guard let host, let id = value["id"] else { return }
    let reply = try! JSONSerialization.data(withJSONObject: ["reply": id, "value": true])
    reply.withUnsafeBytes { update(host, $0.bindMemory(to: UInt8.self).baseAddress, reply.count) }
  }
  return true
}
let state: [String: Any] = [
  "revision": 1,
  "sessions": [
    [
      "id": "fixture", "title": "WebKit fixture", "app": "VS Code", "status": "idle",
      "authoritative": true,
      "activities": [
        [
          "id": "message", "type": "message", "role": "agent", "html": "<p>Fixture message</p>",
          "startedAt": "2026-01-01T00:00:00Z",
        ]
      ],
    ]
  ], "usage": [], "repositoryEntries": [], "version": "0.4.0", "animate": true,
  "settings": ["applications": [], "capabilities": [:]],
]
let initial = try! JSONSerialization.data(withJSONObject: state)
let directory = Array(fixtureDirectory.path.utf8)
host = directory.withUnsafeBufferPointer { path in
  initial.withUnsafeBytes {
    create(
      nil, emit, { _, _, _, _ in 0 }, { _, _, _ in nil }, false, false, true, path.baseAddress,
      directory.count, $0.bindMemory(to: UInt8.self).baseAddress, initial.count)
  }
}
let surface = Unmanaged<NSView>.fromOpaque(view(host)!).takeUnretainedValue()
let content = symbol("engi_webkit_content", View.self)
let web = Unmanaged<WKWebView>.fromOpaque(content(host)!).takeUnretainedValue()

final class FixturePanel: NSPanel { override var canBecomeKey: Bool { true } }
let window = FixturePanel(
  contentRect: NSRect(x: 0, y: 0, width: 620, height: 650),
  styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
window.isReleasedWhenClosed = false
window.becomesKeyOnlyIfNeeded = true
window.acceptsMouseMovedEvents = true
window.contentView = surface
window.center()
window.makeKeyAndOrderFront(nil)
app.activate(ignoringOtherApps: true)
let configure = symbol("engi_webkit_configure", Update.self)
let flags = try! JSONSerialization.data(withJSONObject: ["transient": true])
flags.withUnsafeBytes { configure(host, $0.bindMemory(to: UInt8.self).baseAddress, flags.count) }
let key = symbol(
  "engi_webkit_key",
  (@convention(c) (UnsafeMutableRawPointer?, UInt16, UInt64, UnsafePointer<UInt8>?, Int) -> Bool)
    .self)

var started = false
func finish(_ ok: Bool, _ message: String) {
  destroy(host)
  window.contentView = nil
  window.close()
  try? FileManager.default.removeItem(at: fixtureDirectory)
  print((ok ? "PASS: " : "FAIL: ") + message)
  exit(ok ? 0 : 1)
}
func nativeKey(_ code: UInt16, _ text: String) {
  for type in [NSEvent.EventType.keyDown, .keyUp] {
    window.sendEvent(
      NSEvent.keyEvent(
        with: type, location: .zero, modifierFlags: [],
        timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
        context: nil, characters: text, charactersIgnoringModifiers: text, isARepeat: false,
        keyCode: code)!)
  }
}
let timer = Timer.scheduledTimer(withTimeInterval: 0.1, repeats: true) { _ in
  guard !started, window.isKeyWindow else { return }
  web.evaluateJavaScript(
    "(()=>{const button=document.querySelector('.engi-open');if(!button)return null;button.focus();const rect=button.getBoundingClientRect();return {x:rect.x+rect.width/2,y:rect.y+rect.height/2,cursor:getComputedStyle(button).cursor}})()"
  ) { value, error in
    guard !started, let rect = value as? [String: Any], let x = rect["x"] as? Double,
      let y = rect["y"] as? Double
    else { return }
    started = true
    let point = web.convert(NSPoint(x: x, y: web.isFlipped ? y : web.bounds.height - y), to: nil)
    guard let hit = window.contentView?.hitTest(point), hit === web || hit.isDescendant(of: web),
      rect["cursor"] as? String == "pointer"
    else {
      finish(false, "pointer hit testing does not reach WebKit")
      return
    }
    // Focus is fixture setup only. Activation and text entry use native events.
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { nativeKey(36, "\r") }
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) {
      web.evaluateJavaScript(
        "(()=>{if(!document.querySelector('.engi-session').classList.contains('is-expanded'))return false;document.querySelector('.engi-compose-input').focus();return true})()"
      ) { value, error in
        guard value as? Bool == true else {
          finish(false, "native Enter did not activate the session control")
          return
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) { nativeKey(0, "a") }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
          let letter = Array("b".utf8)
          _ = letter.withUnsafeBufferPointer { key(host, 11, 0, $0.baseAddress, letter.count) }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
          web.evaluateJavaScript(
            "!document.hidden&&document.querySelector('.engi-compose-input').value==='ab'"
          ) { value, error in
            finish(
              value as? Bool == true,
              "panel visibility, native pointer hit testing, Enter activation, ordinary typing and native key bridge"
            )
          }
        }
      }
    }
  }
}
DispatchQueue.main.asyncAfter(deadline: .now() + 15) {
  finish(false, "native panel did not become ready")
}
app.run()
