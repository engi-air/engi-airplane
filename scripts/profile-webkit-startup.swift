// Measure the production WKWebView host without connecting it to live agent commands.
// Usage: swift scripts/profile-webkit-startup.swift library.dylib src/web snapshot.json [native-icons]
import AppKit
import WebKit
import Darwin

let application = NSApplication.shared
application.setActivationPolicy(.prohibited)

typealias Emit = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> Bool
typealias ParseMarkdown = @convention(c) (UnsafePointer<UInt8>?, Int, UnsafeMutablePointer<UInt8>?, Int) -> Int
typealias LoadImage = @convention(c) (UnsafeMutableRawPointer?, UnsafePointer<UInt8>?, Int) -> UnsafeMutableRawPointer?
typealias Create = @convention(c) (
    UnsafeMutableRawPointer?, Emit, ParseMarkdown, LoadImage, Bool, Bool, Bool,
    UnsafePointer<UInt8>?, Int, UnsafePointer<UInt8>?, Int
) -> UnsafeMutableRawPointer?
typealias View = @convention(c) (UnsafeMutableRawPointer?) -> UnsafeMutableRawPointer?
typealias Measure = @convention(c) (UnsafeMutableRawPointer?, Double) -> Double
typealias Destroy = @convention(c) (UnsafeMutableRawPointer?) -> Void

func now() -> Double { ProcessInfo.processInfo.systemUptime * 1000 }
let libraryStart = now()
guard [4, 5].contains(CommandLine.arguments.count),
      let library = dlopen(CommandLine.arguments[1], RTLD_NOW | RTLD_LOCAL) else {
    fatalError("Expected library.dylib, frontend directory and snapshot.json")
}
let libraryMilliseconds = now() - libraryStart
func symbol<T>(_ name: String, _ type: T.Type) -> T {
    guard let address = dlsym(library, name) else { fatalError("Missing symbol: \(name)") }
    return unsafeBitCast(address, to: T.self)
}
let create = symbol("engi_webkit_create", Create.self)
let content = symbol("engi_webkit_content", View.self)
let measure = symbol("engi_webkit_measure", Measure.self)
let destroy = symbol("engi_webkit_destroy", Destroy.self)
let directory = Array(CommandLine.arguments[2].utf8)
let source = try JSONSerialization.jsonObject(with: Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[3]))) as! [String: Any]

// Installed before the first navigation is processed. This records only timing,
// never session text or agent commands. The public component API stays unchanged.
let instrumentation = """
(() => {
  const timing = window.__startupTiming = {snapshots: [], tasks: []};
  let monitor;
  Object.defineProperty(window, 'EngiMonitor', {
    configurable: true,
    get() { return monitor; },
    set(value) {
      monitor = value;
      const mount = value.mount;
      value.mount = function(...arguments) {
        timing.mountStart = performance.now();
        const result = mount.apply(this, arguments);
        timing.mountEnd = performance.now();
        const setSnapshot = result.setSnapshot;
        result.setSnapshot = function(...arguments) {
          const start = performance.now();
          try { return setSnapshot.apply(this, arguments); }
          finally { timing.snapshots.push({start, end: performance.now()}); }
        };
        return result;
      };
    },
  });
  const microtask = window.queueMicrotask.bind(window);
  window.queueMicrotask = callback => microtask(() => {
    const start = performance.now();
    try { callback(); }
    finally { timing.tasks.push({kind: 'microtask', start, end: performance.now()}); }
  });
  const frame = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = callback => frame(timestamp => {
    const start = performance.now();
    try { callback(timestamp); }
    finally { timing.tasks.push({kind: 'frame', start, end: performance.now()}); }
  });
})();
"""

var sizeReceivedAt: Double?
let emit: Emit = { _, bytes, count in
    guard let bytes,
          let value = try? JSONSerialization.jsonObject(with: Data(bytes: bytes, count: count)) as? [String: Any] else { return false }
    if let event = value["event"] as? [String: Any], event["type"] as? String == "size",
       event["ready"] as? Bool == true, sizeReceivedAt == nil {
        sizeReceivedAt = now()
    }
    return true
}

let includeNativeIcons = CommandLine.arguments.dropFirst(4).contains("native-icons")
var applicationIconLoads = 0
let nativeImage: LoadImage = { _, bytes, count in
    guard let bytes,
          let query = try? JSONSerialization.jsonObject(with: Data(bytes: bytes, count: count)) as? [String: String],
          let application = query["application"] else { return nil }
    let path: String
    switch application {
    case "com.microsoft.VSCode": path = "/Applications/Visual Studio Code.app"
    case "terminal": path = "/System/Applications/Utilities/Terminal.app"
    default: return nil
    }
    applicationIconLoads += 1
    return Unmanaged.passRetained(NSWorkspace.shared.icon(forFile: path)).toOpaque()
}

var reports = [[String: Any]]()
let cases = includeNativeIcons ? ["native-icons", "current", "sessions-only", "empty"] : ["current", "sessions-only", "empty"]
for kind in cases {
    for run in 1...3 {
        var snapshot = source
        if !["current", "native-icons"].contains(kind) { snapshot["repositoryEntries"] = [] }
        if kind == "native-icons", var sessions = snapshot["sessions"] as? [[String: Any]] {
            for index in sessions.indices {
                let application = sessions[index]["appId"] as? String ?? ""
                let encoded = Data(application.utf8).base64EncodedString()
                    .replacingOccurrences(of: "+", with: "-")
                    .replacingOccurrences(of: "/", with: "_")
                    .replacingOccurrences(of: "=", with: "")
                sessions[index]["icon"] = "/api/application/" + encoded
            }
            snapshot["sessions"] = sessions
        }
        if kind == "empty" { snapshot["sessions"] = [] }
        snapshot["native"] = true
        snapshot["remote"] = false
        let initial = try JSONSerialization.data(withJSONObject: snapshot)
        sizeReceivedAt = nil
        let iconLoadsBefore = applicationIconLoads
        let started = now()
        let host = directory.withUnsafeBufferPointer { path in
            initial.withUnsafeBytes { bytes in
                create(nil, emit, { _, _, _, _ in 0 }, nativeImage, false, false, true,
                       path.baseAddress, directory.count,
                       bytes.bindMemory(to: UInt8.self).baseAddress, initial.count)
            }
        }
        guard let host, let webPointer = content(host) else { fatalError("Host creation failed") }
        let created = now()
        let web = Unmanaged<WKWebView>.fromOpaque(webPointer).takeUnretainedValue()
        web.configuration.userContentController.addUserScript(WKUserScript(
            source: instrumentation, injectionTime: .atDocumentStart, forMainFrameOnly: true))
        let measuredHeight = measure(host, 460)
        let measured = now()
        var browserTiming: [String: Any]?
        var evaluationFinished = false
        web.evaluateJavaScript("""
        (() => ({
          ...window.__startupTiming,
          navigation: performance.getEntriesByType('navigation').map(entry => ({
            responseEnd: entry.responseEnd, domInteractive: entry.domInteractive,
            domContentLoaded: entry.domContentLoadedEventEnd, loadEnd: entry.loadEventEnd,
          })),
          resourceCount: performance.getEntriesByType('resource').length,
          applicationImages: Array.from(document.images)
            .filter(image => image.getAttribute('src').startsWith('/api/application/'))
            .map(image => ({width: image.naturalWidth, height: image.naturalHeight})),
          elements: document.querySelectorAll('*').length,
          cards: document.querySelectorAll('.engi-session').length,
        }))()
        """) { value, error in
            browserTiming = value as? [String: Any]
            evaluationFinished = true
        }
        let deadline = Date(timeIntervalSinceNow: 5)
        while !evaluationFinished && Date() < deadline {
            _ = RunLoop.current.run(mode: .default, before: Date(timeIntervalSinceNow: 0.01))
        }
        var report: [String: Any] = [
            "case": kind, "run": run,
            "create_ms": created - started,
            "wait_for_size_ms": measured - created,
            "create_to_sized_ms": measured - started,
            "height": measuredHeight,
            "application_icon_loads": applicationIconLoads - iconLoadsBefore,
            "browser": browserTiming ?? [:],
        ]
        if let sizeReceivedAt { report["first_size_ms"] = sizeReceivedAt - started }
        reports.append(report)
        let output = try JSONSerialization.data(withJSONObject: report, options: [.sortedKeys])
        print(String(decoding: output, as: UTF8.self))
        destroy(host)
        let cooldown = Date(timeIntervalSinceNow: 0.1)
        while Date() < cooldown {
            _ = RunLoop.current.run(mode: .default, before: Date(timeIntervalSinceNow: 0.01))
        }
    }
}
print("dlopen_ms=\(libraryMilliseconds)")
let output = try JSONSerialization.data(withJSONObject: reports, options: [.prettyPrinted, .sortedKeys])
try output.write(to: URL(fileURLWithPath: "/tmp/engi-startup-profile.json"))
