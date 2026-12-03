import AppKit
import SwiftUI

@MainActor func verifySessionChat(sample: SessionData) -> Bool {
    var data = sample
    data.status = "idle"
    data.request = nil
    data.canSend = true
    data.history = nil
    data.recentMessages = (0..<12).map {
        .init(id: "chat-\($0)", text: "Message \($0)", images: [])
    }
    let row = SessionModel(data)
    let store = MonitorStore(context: nil, emit: { _, _, _ in true })
    store.rows = [row]
    store.query = "Message"
    row.draft = "Unsent draft"
    let expanded = row.expanded
    store.enterChat(row)
    guard store.chat === row, row.expanded, row.showHistory, row.messageGroups.count == 6,
        row.recentStartID == "chat-6", store.query.isEmpty, store.summary.text == "1 idle"
    else { return chatVerificationFailure() }
    store.previousMessage(row)
    guard row.messageGroups.count == 11 else { return chatVerificationFailure() }
    store.leaveChat()
    guard store.chat == nil, !row.showHistory, row.messageGroups.count == 1,
        row.expanded == expanded, store.query == "Message", row.draft == "Unsent draft"
    else { return chatVerificationFailure() }
    // Existing list history and its boundary survive loading more inside chat.
    store.previousMessage(row)
    let boundary = row.recentStartID
    store.enterChat(row)
    store.previousMessage(row)
    store.leaveChat()
    guard row.showHistory, row.recentStartID == boundary else { return chatVerificationFailure() }
    // A page stays pending through an optimistic loading=false ACK and releases
    // only on new message IDs, exhaustion, error, or the timeout guard.
    var paged = data
    paged.recentMessages = [.init(id: "anchor", text: "Latest", images: [])]
    let pending = SessionModel(paged)
    store.previousMessage(pending)
    guard pending.historyPagePending else { return chatVerificationFailure() }
    let request = pending.pendingHistory?.id
    store.previousMessage(pending)
    guard pending.pendingHistory?.id == request else { return chatVerificationFailure() }
    paged.history = .init(messages: [], loading: false, exhausted: false, error: nil)
    pending.apply(paged)
    guard pending.historyPagePending else { return chatVerificationFailure() }
    paged.history?.messages = [.init(id: "older", text: "Older", images: [])]
    pending.apply(paged)
    guard !pending.historyPagePending, pending.messageGroups.count == 2 else {
        return chatVerificationFailure()
    }
    pending.beginHistoryPage()
    paged.history?.error = "Try again"
    pending.apply(paged)
    guard !pending.historyPagePending, pending.historyPageError == "Try again" else {
        return chatVerificationFailure()
    }
    // Exact scroll preservation uses document-height deltas, not estimates of
    // message height. This covers rich Markdown and late image measurements.
    let scroll = NSScrollView(frame: NSRect(x: 0, y: 0, width: 460, height: 400))
    let document = ChatVerificationDocument(frame: NSRect(x: 0, y: 0, width: 460, height: 1400))
    scroll.documentView = document
    let position = ChatScrollController()
    position.scrollView = scroll
    position.initialBottom = false
    scroll.contentView.scroll(to: NSPoint(x: 0, y: 200))
    position.beginPrepend()
    document.setFrameSize(NSSize(width: 460, height: 1700))
    position.documentChanged()
    guard abs(scroll.contentView.bounds.minY - 500) < 1 else { return chatVerificationFailure() }
    position.latest()
    guard abs(scroll.contentView.bounds.maxY - 1700) < 1, row.showHistory else {
        return chatVerificationFailure()
    }
    // Long headers remain compact; counters are part of the initial tree.
    data.title = String(repeating: "Long session title ", count: 15)
    row.apply(data)
    store.enterChat(row)
    let header = NSHostingController(
        rootView: VStack(spacing: 0) {
            SessionHeader(row: row, store: store, focus: store.focus, chat: true)
            SessionCounts(summary: store.summary).font(.system(size: 11))
        })
    let size = header.sizeThatFits(in: CGSize(width: 436, height: 1000))
    guard size.width <= 437, size.height <= 60 else { return chatVerificationFailure() }
    if let path = ProcessInfo.processInfo.environment["ENGI_AIRPLANE_SWIFTUI_SCREENSHOT"] {
        let preview = NSHostingController(
            rootView: SessionChatView(
                row: row, store: store,
                mesh: NSImage(contentsOfFile: "assets/monitor-mesh.png")
            ).preferredColorScheme(.dark))
        let view = preview.view
        view.frame = NSRect(x: 0, y: 0, width: 460, height: 620)
        view.layoutSubtreeIfNeeded()
        if let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds) {
            view.cacheDisplay(in: view.bounds, to: bitmap)
            try? bitmap.representation(using: .png, properties: [:])?.write(
                to: URL(fileURLWithPath: path + "-chat.png"))
        }
    }
    store.leaveChat()
    return true
}

private final class ChatVerificationDocument: NSView {
    override var isFlipped: Bool { true }
}

private func chatVerificationFailure(_ line: Int = #line) -> Bool {
    print("FAIL: session chat verification at line \(line)")
    return false
}
