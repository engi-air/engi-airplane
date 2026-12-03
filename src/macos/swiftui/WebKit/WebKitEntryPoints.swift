import AppKit
import WebKit

@MainActor private func webHost(_ pointer: UnsafeMutableRawPointer?) -> WebKitHost? {
    pointer.map { Unmanaged<WebKitHost>.fromOpaque($0).takeUnretainedValue() }
}
@MainActor private func webJSON(_ bytes: UnsafePointer<UInt8>?, _ count: Int) -> [String: Any]? {
    guard let bytes, (0...64 * 1024 * 1024).contains(count) else { return nil }
    return (try? JSONSerialization.jsonObject(with: Data(bytes: bytes, count: count)))
        as? [String: Any]
}
@_cdecl("engi_webkit_create")
@MainActor public func webCreate(
    _ context: UnsafeMutableRawPointer?, _ emit: @escaping EmitCommand,
    _ message: @escaping ParseMarkdown, _ image: @escaping LoadImage,
    _ visible: Bool, _ stopOnClose: Bool, _ embedded: Bool,
    _ path: UnsafePointer<UInt8>?, _ count: Int, _ initial: UnsafePointer<UInt8>?,
    _ initialCount: Int
) -> UnsafeMutableRawPointer? {
    guard let path, let snapshot = webJSON(initial, initialCount) else { return nil }
    let directory = String(decoding: UnsafeBufferPointer(start: path, count: count), as: UTF8.self)
    return Unmanaged.passRetained(
        WebKitHost(
            context: context, emit: emit, image: image, directory: directory, initial: snapshot)
    ).toOpaque()
}
@_cdecl("engi_webkit_view")
@MainActor public func webView(_ pointer: UnsafeMutableRawPointer?) -> UnsafeMutableRawPointer? {
    webHost(pointer).map { Unmanaged.passUnretained($0.view).toOpaque() }
}
@_cdecl("engi_webkit_update")
@MainActor public func webUpdate(
    _ pointer: UnsafeMutableRawPointer?, _ bytes: UnsafePointer<UInt8>?, _ count: Int
) {
    if let value = webJSON(bytes, count) { webHost(pointer)?.update(value) }
}
@_cdecl("engi_webkit_configure")
@MainActor public func webConfigure(
    _ pointer: UnsafeMutableRawPointer?, _ bytes: UnsafePointer<UInt8>?, _ count: Int
) {
    if let value = webJSON(bytes, count) { webHost(pointer)?.configure(value) }
}
@_cdecl("engi_webkit_save")
@MainActor public func webSave(
    _ pointer: UnsafeMutableRawPointer?, _ output: UnsafeMutablePointer<UInt8>?, _ capacity: Int
) -> Int {
    guard let host = webHost(pointer),
        let data = try? JSONSerialization.data(withJSONObject: host.presentation)
    else { return 0 }
    if let output, capacity >= data.count { data.copyBytes(to: output, count: data.count) }
    return data.count
}
@_cdecl("engi_webkit_measure")
@MainActor public func webMeasure(_ pointer: UnsafeMutableRawPointer?, _ width: Double) -> Double {
    guard let host = webHost(pointer), width.isFinite, width >= 460 else { return 0 }
    host.view.setFrameSize(NSSize(width: width, height: host.view.frame.height))
    let deadline = Date(timeIntervalSinceNow: 3)
    while (!host.ready || !host.sized) && Date() < deadline {
        _ = RunLoop.current.run(mode: .default, before: Date(timeIntervalSinceNow: 0.01))
    }
    return host.height
}
@_cdecl("engi_webkit_key")
@MainActor public func webKey(
    _ pointer: UnsafeMutableRawPointer?, _ code: UInt16, _ flags: UInt64,
    _ bytes: UnsafePointer<UInt8>?, _ count: Int
) -> Bool {
    guard let host = webHost(pointer), host.ready, !host.closed else { return false }
    let text =
        bytes.map { String(decoding: UnsafeBufferPointer(start: $0, count: count), as: UTF8.self) }
        ?? ""
    let modifiers = NSEvent.ModifierFlags(rawValue: UInt(flags))
    if host.recordingShortcut {
        host.recordingShortcut = false
        if code != 53 {
            host.send([
                "id": UUID().uuidString,
                "event": [
                    "type": "preference", "name": "shortcut", "key_code": Int(code),
                    "modifiers": flags, "characters": text,
                ],
            ])
        }
        return true
    }
    if code == 53 {
        host.javascript("escape", [:])
        return true
    }
    guard let window = host.web.window else { return false }
    if let first = window.firstResponder as? NSView,
        first === host.web || first.isDescendant(of: host.web)
    {
        // Preserve the focused WKContentView/editor.
    } else {
        window.makeFirstResponder(host.web)
    }
    guard let responder = window.firstResponder ?? host.web else { return false }
    if modifiers.contains(.command) {
        let selectors: [String: Selector] = [
            "v": NSSelectorFromString("paste:"), "c": NSSelectorFromString("copy:"),
            "x": NSSelectorFromString("cut:"), "a": NSSelectorFromString("selectAll:"),
        ]
        if let selector = selectors[text.lowercased()] {
            return NSApp.sendAction(selector, to: responder, from: nil)
        }
    }
    guard
        let event = NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: modifiers,
            timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
            context: nil, characters: text, charactersIgnoringModifiers: text, isARepeat: false,
            keyCode: code)
    else { return false }
    responder.keyDown(with: event)
    return true
}
@_cdecl("engi_webkit_verify")
@MainActor public func webVerify(_ pointer: UnsafeMutableRawPointer?) -> Bool {
    webHost(pointer)?.ready == true
}
@_cdecl("engi_webkit_destroy")
@MainActor public func webDestroy(_ pointer: UnsafeMutableRawPointer?) {
    guard let pointer else { return }
    Unmanaged<WebKitHost>.fromOpaque(pointer).takeRetainedValue().dispose()
}

// The shell anchor and WebKit rendering surface are intentionally distinct.
@_cdecl("engi_webkit_content")
@MainActor public func webContent(_ pointer: UnsafeMutableRawPointer?) -> UnsafeMutableRawPointer? {
    webHost(pointer).map { Unmanaged.passUnretained($0.web).toOpaque() }
}
