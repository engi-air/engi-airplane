import AppKit
import SwiftUI

@MainActor func verifySessionControls(sample: SessionData) -> Bool {
    guard verifyRepositorySessionPresentation() else { return false }
    let quota = NSHostingController(
        rootView: UpwardQuotaCard {
            Text("Codex Weekly").frame(height: 30)
        })
    let expandedQuota = NSHostingController(
        rootView: UpwardQuotaCard {
            Text("Usage limit resets\n3 available\nFull reset").padding(12)
            Text("Codex Weekly").frame(height: 30)
        })
    let quotaProposal = CGSize(width: 284, height: 2000)
    guard abs(quota.sizeThatFits(in: quotaProposal).height - 30) < 0.5,
        abs(expandedQuota.sizeThatFits(in: quotaProposal).height - 30) < 0.5
    else { return false }
    var live = sample
    live.history = nil
    live.recentMessages = [.init(id: "live-1", text: "First", images: [])]
    let latestMode = SessionModel(live)
    let modeCommands = MonitorStore(context: nil, emit: { _, _, _ in true })
    live.recentMessages?.append(.init(id: "live-2", text: "Second", images: []))
    latestMode.apply(live)
    guard latestMode.messageGroups.map(\.text) == ["Second"] else { return false }
    modeCommands.previousMessage(latestMode)
    live.recentMessages?.append(.init(id: "live-3", text: "Third", images: []))
    latestMode.apply(live)
    guard latestMode.messageGroups.map(\.text) == ["First", "Second", "Third"] else { return false }
    modeCommands.latestMessage(latestMode)
    live.recentMessages?.append(.init(id: "live-4", text: "Fourth", images: []))
    latestMode.apply(live)
    guard latestMode.messageGroups.map(\.text) == ["Fourth"] else { return false }
    live.recentMessages = [.init(id: "boundary-1", text: "Visible before loading", images: [])]
    let loadingMode = SessionModel(live)
    modeCommands.previousMessage(loadingMode)
    live.recentMessages?.append(.init(id: "boundary-2", text: "Arrived during loading", images: []))
    loadingMode.apply(live)
    guard loadingMode.messageGroups.count == 2 else { return false }
    var data = sample
    data.recentMessages = nil
    data.message = "Latest message"
    data.history = HistoryData(
        messages: [.init(id: "older", text: "Older message", images: [])],
        loading: false, exhausted: true, error: nil)
    let row = SessionModel(data)
    row.draft = "Keep this draft"
    row.custom = ["own": "Keep this answer"]
    row.showHistory = false
    row.resettingHistory = true
    guard row.messageGroups.count == 1, row.messageGroups[0].text == data.message else {
        return false
    }
    data.history = HistoryData(messages: [], loading: false, exhausted: false, error: nil)
    row.apply(data)
    guard !row.resettingHistory, row.draft == "Keep this draft",
        row.custom["own"] == "Keep this answer"
    else { return false }
    row.responseTarget = .action(row.id, "allow")
    guard row.requestBusy else { return false }
    if data.request != nil {
        data.request?.busy = true
        row.apply(data)
        guard row.responseTarget == .action(row.id, "allow") else { return false }
        data.request?.busy = false
        data.request?.error = "Delivery failed"
        row.apply(data)
        guard !row.requestBusy, row.responseTarget == nil else { return false }
    }
    row.sendID = "test-send"
    guard row.messageSending else { return false }
    data.sends["test-send"] = SendData(phase: "failed", error: "Try again")
    row.apply(data)
    guard !row.messageSending, row.draft == "Keep this draft" else { return false }
    data.sends["test-send"] = SendData(phase: "sent", error: nil)
    row.apply(data)
    guard row.sendID == nil && row.draft.isEmpty else { return false }
    data.history = nil
    data.recentMessages = [
        .init(id: "agent-before", text: "Question from agent", images: []),
        .init(id: "user-answer", text: "My answer", images: [], role: "user"),
        .init(id: "agent-after", text: "Agent continued", images: []),
    ]
    data.recentMessages?[1].questionReplies = [
        .init(question: "Question from agent", answer: "My answer")
    ]
    let conversation = SessionModel(data)
    let commands = MonitorStore(context: nil, emit: { _, _, _ in true })
    commands.previousMessage(conversation)
    guard conversation.messageGroups.map(\.role) == ["agent", "user", "agent"],
        commands.error == nil
    else { return false }
    guard conversation.messageGroups[1].questionReplies.first?.answer == "My answer" else {
        return false
    }
    conversation.showHistory = false
    guard conversation.messageGroups.map(\.text) == ["Agent continued"] else { return false }
    data.recentMessages = (0..<12).map {
        HistoryMessage(id: "cached-\($0)", text: "Cached message \($0)", images: [])
    }
    let cached = SessionModel(data)
    commands.previousMessage(cached)
    guard cached.recentStart == 6, cached.messageGroups.count == 6 else { return false }
    commands.previousMessage(cached)
    guard cached.recentStart == 1, cached.messageGroups.count == 11 else { return false }
    commands.previousMessage(cached)
    guard cached.recentStart == 0 && cached.messageGroups.count == 12 else { return false }
    data.status = "idle"
    data.canSend = true
    data.request = nil
    let sending = SessionModel(data)
    sending.showHistory = false
    sending.draft = "Continue"
    commands.sendMessage(sending)
    guard !sending.showHistory, sending.recentStartID == nil, sending.sendID != nil else {
        return false
    }
    data.recentMessages?.append(.init(id: "sent-user", text: "Continue", images: [], role: "user"))
    data.recentMessages?.append(.init(id: "reply", text: "Continued", images: []))
    sending.apply(data)
    guard sending.messageGroups.map(\.text) == ["Continued"] else {
        return false
    }
    let boundary = sending.recentStartID
    sending.sendID = nil
    commands.sendMessage(sending)
    return sending.recentStartID == boundary

}

@MainActor func captureHeaderPreview(_ path: String, store: MonitorStore) {
    for (label, scheme) in [("dark", ColorScheme.dark), ("light", ColorScheme.light)] {
        let mesh = NSImage(contentsOfFile: "assets/monitor-mesh.png")
        let controller = NSHostingController(
            rootView:
                VStack(spacing: 0) {
                    Header(summary: store.summary, store: store)
                    Spacer(minLength: 0)
                }.frame(width: 460, height: 150)
                .background { if let mesh { MeshBackdrop(image: mesh) } }
                .preferredColorScheme(scheme))
        let view = controller.view
        view.frame = NSRect(x: 0, y: 0, width: 460, height: 150)
        view.layoutSubtreeIfNeeded()
        if let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds) {
            view.cacheDisplay(in: view.bounds, to: bitmap)
            try? bitmap.representation(using: .png, properties: [:])?.write(
                to: URL(fileURLWithPath: path + "-header-" + label + ".png"))
        }
    }
}
