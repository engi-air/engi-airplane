import AppKit
import SwiftUI

@MainActor final class SwiftUIHost: NSObject, NSWindowDelegate {
    let store: MonitorStore
    let view: NSView
    let window: NSWindow?
    let stopOnClose: Bool
    var closed = false
    var verification: (SessionModel, Int)?
    init(
        context: UnsafeMutableRawPointer?, emit: @escaping EmitCommand,
        message: @escaping ParseMarkdown,
        image: @escaping LoadImage, visible: Bool, embedded: Bool, assets: String,
        stopOnClose: Bool, initial: Snapshot
    ) {
        self.stopOnClose = stopOnClose
        MarkdownBridge.parse = message
        store = MonitorStore(context: context, emit: emit)
        store.imageLoader = image
        store.embedded = embedded
        store.fixture =
            stopOnClose || ProcessInfo.processInfo.environment["ENGI_AIRPLANE_SWIFTUI_TEST"] == "1"
        store.projectIcon = NSImage(contentsOfFile: assets + "/github.svg")
        // Initial rows, messages, requests and focus must exist before mounting.
        store.apply(initial)
        view = NSHostingView(
            rootView: RootView(
                store: store, mesh: NSImage(contentsOfFile: assets + "/monitor-mesh.png")))
        if embedded {
            window = nil
        } else {
            window = NSWindow(
                contentRect: NSRect(x: 0, y: 0, width: 560, height: 800),
                styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered,
                defer: false)
        }
        super.init()
        view.frame = NSRect(x: 0, y: 0, width: 560, height: 800)
        if let window {
            window.title = "Engi AIR plane"
            window.isReleasedWhenClosed = false
            window.contentView = view
            window.minSize = NSSize(width: 460, height: 200)
            window.center()
            window.delegate = self
            if visible {
                window.makeKeyAndOrderFront(nil)
                NSApp.activate(ignoringOtherApps: true)
            }
        }
    }

    func windowWillClose(_ notification: Notification) {
        closed = true
        store.send(["type": "closed"])
        window?.contentView = nil
        store.rows = []
        guard stopOnClose else { return }
        NSApp.stop(nil)
        NSApp.postEvent(
            NSEvent.otherEvent(
                with: .applicationDefined, location: .zero, modifierFlags: [], timestamp: 0,
                windowNumber: 0, context: nil, subtype: 0, data1: 0, data2: 0)!, atStart: false)
    }
}
