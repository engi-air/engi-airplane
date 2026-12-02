import AppKit
import SwiftUI

// Only scroll plumbing uses AppKit. All content and controls remain SwiftUI.
// A document-height delta keeps the reading offset exact while prepending a page,
// including late image/markdown measurement on macOS 13.
@MainActor final class ChatScrollController: ObservableObject {
    weak var scrollView: NSScrollView?
    var nearTop: (() -> Void)?
    var initialBottom = true
    private var restoring = false
    private var anchor: (height: CGFloat, offset: CGFloat)?

    private var height: CGFloat { scrollView?.documentView?.frame.height ?? 0 }
    private var offset: CGFloat {
        guard let scrollView, let document = scrollView.documentView else { return 0 }
        let clip = scrollView.contentView
        return document.isFlipped
            ? clip.bounds.minY : height - clip.bounds.height - clip.bounds.minY
    }

    func beginPrepend() {
        if anchor == nil { anchor = (height, offset) }
    }

    func finishPrepend() {
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.documentChanged()
            self.anchor = nil
        }
    }

    func finishInitialLoad() {
        DispatchQueue.main.async { [weak self] in
            guard let self, self.initialBottom else { return }
            // The probe may attach, or Markdown/images may finish measuring,
            // after this turn of the run loop. Keep following the bottom until
            // the user actually starts navigating; a queue hop is not layout readiness.
            self.latest()
        }
    }

    func latest() {
        anchor = nil
        scroll(to: max(0, height - (scrollView?.contentView.bounds.height ?? 0)))
    }

    private func scroll(to distance: CGFloat) {
        guard let scrollView, let document = scrollView.documentView else { return }
        let clip = scrollView.contentView
        let distance = min(max(0, distance), max(0, height - clip.bounds.height))
        let y = document.isFlipped ? distance : height - clip.bounds.height - distance
        restoring = true
        clip.scroll(to: NSPoint(x: clip.bounds.minX, y: y))
        scrollView.reflectScrolledClipView(clip)
        restoring = false
    }

    func userNavigated() {
        initialBottom = false
    }

    func viewportChanged() {
        guard !restoring else { return }
        if initialBottom { latest() } else { scrolled() }
    }

    func documentChanged() {
        guard !restoring else { return }
        if initialBottom {
            latest()
        } else if let anchor {
            scroll(to: anchor.offset + height - anchor.height)
        }
    }

    func scrolled() {
        guard !restoring, !initialBottom, anchor == nil, offset <= 48 else { return }
        DispatchQueue.main.async { [weak self] in self?.nearTop?() }
    }
}

struct ChatScrollObserver: NSViewRepresentable {
    let controller: ChatScrollController
    func makeNSView(context: Context) -> Probe {
        let view = Probe()
        view.controller = controller
        return view
    }
    func updateNSView(_ view: Probe, context: Context) { view.controller = controller }
    static func dismantleNSView(_ view: Probe, coordinator: ()) { view.detach() }

    final class Probe: NSView {
        var controller: ChatScrollController?
        private var observations: [NSObjectProtocol] = []
        private var navigationMonitor: Any?
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            DispatchQueue.main.async { [weak self] in self?.attach() }
        }
        private func attach() {
            detach()
            guard window != nil, let scroll = enclosingScrollView,
                let document = scroll.documentView
            else { return }
            controller?.scrollView = scroll
            scroll.contentView.postsBoundsChangedNotifications = true
            document.postsFrameChangedNotifications = true
            observations.append(
                NotificationCenter.default.addObserver(
                    forName: NSView.boundsDidChangeNotification, object: scroll.contentView,
                    queue: .main
                ) { [weak self] _ in
                    MainActor.assumeIsolated { self?.controller?.viewportChanged() }
                })
            observations.append(
                NotificationCenter.default.addObserver(
                    forName: NSView.frameDidChangeNotification, object: document, queue: .main
                ) { [weak self] _ in
                    MainActor.assumeIsolated { self?.controller?.documentChanged() }
                })
            navigationMonitor = NSEvent.addLocalMonitorForEvents(matching: [
                .scrollWheel, .leftMouseDown, .keyDown,
            ]) {
                [weak self, weak scroll] event in
                MainActor.assumeIsolated {
                    guard let scroll, event.window === scroll.window else { return }
                    let inside = scroll.bounds.contains(
                        scroll.convert(event.locationInWindow, from: nil))
                    if event.type == .keyDown {
                        let responder = scroll.window?.firstResponder as? NSView
                        guard [115, 116, 119, 121, 125, 126].contains(event.keyCode),
                            responder === scroll || responder?.isDescendant(of: scroll) == true
                        else { return }
                    } else if !inside {
                        return
                    }
                    self?.controller?.userNavigated()
                    // Short pages may not move at all, so an upward gesture
                    // must still request history. Normal movement also reaches
                    // the same guarded path through the bounds notification.
                    if event.type == .scrollWheel && event.scrollingDeltaY > 0 {
                        self?.controller?.scrolled()
                    }
                }
                return event
            }
            controller?.documentChanged()
        }
        func detach() {
            for observation in observations {
                NotificationCenter.default.removeObserver(observation)
            }
            observations.removeAll()
            if let navigationMonitor { NSEvent.removeMonitor(navigationMonitor) }
            navigationMonitor = nil
        }
    }
}
