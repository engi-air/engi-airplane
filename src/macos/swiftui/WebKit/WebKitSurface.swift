import AppKit

/// Native shell anchor. Both pinned panels and detached windows host WebKit
/// inline so ordinary AppKit mouse and keyboard delivery reaches its content.
@MainActor final class WebKitSurface: NSView {
    weak var host: WebKitHost?
    // A menu starts on this neutral responder. Letting AppKit search the web
    // subtree for its initial responder can activate the first message editor.
    override var acceptsFirstResponder: Bool { true }
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        host?.syncSurface()
    }
    override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        host?.syncSurface()
    }
    override func setFrameOrigin(_ newOrigin: NSPoint) {
        super.setFrameOrigin(newOrigin)
        host?.syncSurface()
    }
    override func layout() {
        super.layout()
        host?.syncSurface()
    }
}
