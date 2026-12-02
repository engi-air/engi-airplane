// Compile alongside Views/SessionChatScroll.swift; exercises native scroll geometry.
import AppKit
import SwiftUI

@main enum ChatScrollCheck {
    @MainActor static func main() {
        _ = NSApplication.shared
        let controller = ChatScrollController()
        // Initial history can finish before NSViewRepresentable attaches its probe.
        controller.finishInitialLoad()
        DispatchQueue.main.async {
            let scroll = NSScrollView(frame: NSRect(x: 0, y: 0, width: 460, height: 500))
            scroll.hasVerticalScroller = true
            let document = FlippedDocument(frame: NSRect(x: 0, y: 0, width: 440, height: 900))
            scroll.documentView = document
            controller.scrollView = scroll
            controller.documentChanged()
            checkBottom(scroll, "late probe attachment")
            document.setFrameSize(NSSize(width: 440, height: 1600))
            controller.documentChanged()
            checkBottom(scroll, "late message measurement")
            scroll.setFrameSize(NSSize(width: 460, height: 650))
            controller.viewportChanged()
            checkBottom(scroll, "viewport growth")
            controller.userNavigated()
            scroll.contentView.scroll(to: NSPoint(x: 0, y: 200))
            controller.viewportChanged()
            document.setFrameSize(NSSize(width: 440, height: 1800))
            controller.documentChanged()
            precondition(abs(scroll.contentView.bounds.minY - 200) < 1, "Layout stole the user's reading position")
            controller.beginPrepend()
            document.setFrameSize(NSSize(width: 440, height: 2100))
            controller.documentChanged()
            precondition(abs(scroll.contentView.bounds.minY - 500) < 1, "Prepending did not preserve the reading position")
            controller.finishPrepend()
            DispatchQueue.main.async {
                controller.latest()
                checkBottom(scroll, "explicit latest")
                print("PASS: late attachment, late content/viewport layout, user navigation, prepend anchor, latest")
                exit(0)
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 10) { fatalError("Timed out") }
        NSApplication.shared.run()
    }
    @MainActor static func checkBottom(_ scroll: NSScrollView, _ step: String) {
        let end = max(0, (scroll.documentView?.frame.height ?? 0) - scroll.contentView.bounds.height)
        precondition(abs(scroll.contentView.bounds.minY - end) < 1, "Bottom alignment failed: \(step)")
    }
    final class FlippedDocument: NSView {
        override var isFlipped: Bool { true }
    }
}
