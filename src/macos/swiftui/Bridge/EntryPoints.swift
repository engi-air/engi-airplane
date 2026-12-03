import AppKit
import SwiftUI

@_cdecl("engi_swiftui_create")
@MainActor public func create(
    _ context: UnsafeMutableRawPointer?, _ emit: @escaping EmitCommand,
    _ message: @escaping ParseMarkdown,
    _ image: @escaping LoadImage, _ visible: Bool, _ stopOnClose: Bool, _ embedded: Bool,
    _ path: UnsafePointer<UInt8>?, _ count: Int,
    _ initialBytes: UnsafePointer<UInt8>?, _ initialCount: Int
) -> UnsafeMutableRawPointer? {
    precondition(Thread.isMainThread)
    guard let initialBytes, (0...64 * 1024 * 1024).contains(initialCount),
        let initial = try? JSONDecoder().decode(
            Snapshot.self, from: Data(bytes: initialBytes, count: initialCount))
    else { return nil }
    let assets =
        path.map { String(decoding: UnsafeBufferPointer(start: $0, count: count), as: UTF8.self) }
        ?? ""
    return Unmanaged.passRetained(
        SwiftUIHost(
            context: context, emit: emit, message: message, image: image, visible: visible,
            embedded: embedded, assets: assets, stopOnClose: stopOnClose, initial: initial)
    ).toOpaque()
}

@_cdecl("engi_swiftui_update")
@MainActor public func update(
    _ pointer: UnsafeMutableRawPointer?, _ bytes: UnsafePointer<UInt8>?, _ count: Int
) {
    precondition(Thread.isMainThread)
    guard let pointer, let bytes, count <= 64 * 1024 * 1024 else { return }
    let host = Unmanaged<SwiftUIHost>.fromOpaque(pointer).takeUnretainedValue()
    guard !host.closed else { return }
    do {
        let data = Data(bytes: bytes, count: count)
        if try JSONDecoder().decode(Envelope.self, from: data).delta == true {
            try host.store.applyDelta(JSONDecoder().decode([String: Field].self, from: data))
        } else {
            host.store.apply(try JSONDecoder().decode(Snapshot.self, from: data))
        }
    } catch {
        host.store.decodeFailures += 1
        host.store.error = "Could not decode monitor state: \(error)"
        if host.store.decodeFailures == 1 { host.store.send(["type": "resync"]) }
    }

}

// Synchronous local layout query, not a monitor command. The native menu needs
// its final dimensions before AppKit starts displaying/tracking the window.
@_cdecl("engi_swiftui_measure")
@MainActor public func measure(_ pointer: UnsafeMutableRawPointer?, _ width: Double) -> Double {
    guard let pointer, width.isFinite, width >= 460 else { return 0 }
    let host = Unmanaged<SwiftUIHost>.fromOpaque(pointer).takeUnretainedValue()
    let sizing = NSHostingController(
        rootView: VStack(spacing: 0) {
            MonitorDocument(store: host.store)
            UsageFooter(model: host.store.footer, store: host.store)
        }.fixedSize(horizontal: false, vertical: true).frame(width: width))
    sizing.view.appearance = host.view.effectiveAppearance
    let proposal = CGSize(width: width, height: .greatestFiniteMagnitude)
    let size = sizing.sizeThatFits(in: proposal)
    sizing.view.frame = CGRect(origin: .zero, size: size)
    sizing.view.layoutSubtreeIfNeeded()
    return sizing.sizeThatFits(in: proposal).height.rounded(.up)
}

@_cdecl("engi_swiftui_destroy")
@MainActor public func destroy(_ pointer: UnsafeMutableRawPointer?) {
    precondition(Thread.isMainThread)
    guard let pointer else { return }
    let host = Unmanaged<SwiftUIHost>.fromOpaque(pointer).takeRetainedValue()
    host.view.window?.endEditing(for: nil)
    host.view.window?.makeFirstResponder(nil)
    host.store.focus.clearRegisteredControls()
    host.store.emit = nil
    host.store.context = nil
    host.window?.delegate = nil
    host.window?.close()
    host.view.removeFromSuperview()
}

@_cdecl("engi_swiftui_view")
@MainActor public func hostingView(_ pointer: UnsafeMutableRawPointer?) -> UnsafeMutableRawPointer?
{
    guard let pointer else { return nil }
    return Unmanaged.passUnretained(
        Unmanaged<SwiftUIHost>.fromOpaque(pointer).takeUnretainedValue().view
    )
    .toOpaque()
}

@_cdecl("engi_swiftui_configure")
@MainActor public func configure(
    _ pointer: UnsafeMutableRawPointer?, _ bytes: UnsafePointer<UInt8>?, _ count: Int
) {
    guard let pointer, let bytes, count <= 1024 * 1024,
        let value = try? JSONSerialization.jsonObject(with: Data(bytes: bytes, count: count))
            as? [String: Any]
    else { return }
    let host = Unmanaged<SwiftUIHost>.fromOpaque(pointer).takeUnretainedValue()
    if value["resignEditing"] as? Bool == true {
        host.view.window?.endEditing(for: nil)
        host.store.focus.target = nil
    }
    if let tab = value["settingsTab"] as? Int, (0..<4).contains(tab) {
        host.store.settingsTab = tab
    }
    if host.store.fixture, let web = value["webFixture"],
        let data = try? JSONSerialization.data(withJSONObject: web),
        let report = try? JSONDecoder().decode(WebData.self, from: data)
    {
        host.store.web = report
    }
    if let settings = value["settings"] as? Bool {
        host.store.showSettings = settings
        host.store.focus.target = nil
    }
    if value["clearFocus"] as? Bool == true { host.store.focus.target = nil }
    if let detached = value["detached"] as? Bool, host.store.detached != detached {
        host.store.detached = detached
    }
    if let key = value["focusSession"] as? String { host.store.focusSession(key) }
    if let presentation = value["presentation"],
        let data = try? JSONSerialization.data(withJSONObject: presentation),
        let saved = try? JSONDecoder().decode(Presentation.self, from: data)
    {
        host.store.restore(saved)
    }
}

@_cdecl("engi_swiftui_save")
@MainActor public func save(
    _ pointer: UnsafeMutableRawPointer?, _ bytes: UnsafeMutablePointer<UInt8>?, _ capacity: Int
) -> Int {
    guard let pointer,
        let data = try? JSONEncoder().encode(
            Unmanaged<SwiftUIHost>.fromOpaque(pointer).takeUnretainedValue().store.save())
    else { return 0 }
    if let bytes, capacity >= data.count { data.copyBytes(to: bytes, count: data.count) }
    return data.count
}

@_cdecl("engi_swiftui_key")
@MainActor public func key(
    _ pointer: UnsafeMutableRawPointer?, _ code: UInt16, _ flags: UInt64,
    _ bytes: UnsafePointer<UInt8>?, _ count: Int
) -> Bool {
    guard let pointer, count <= 65536 else { return false }
    let text =
        bytes.map { String(decoding: UnsafeBufferPointer(start: $0, count: count), as: UTF8.self) }
        ?? ""
    let host = Unmanaged<SwiftUIHost>.fromOpaque(pointer).takeUnretainedValue()
    // A tracking NSMenu window need not be NSApp.keyWindow. Its own responder
    // is the authoritative editor for the hosted controls.
    let editor = host.view.window?.firstResponder as? NSTextView
    return host.store.key(code, flags, text, editor: editor)
}
