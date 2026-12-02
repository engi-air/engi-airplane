import AppKit
import SwiftUI

@MainActor final class SessionModel: ObservableObject, Identifiable {
    let id: String
    @Published var data: SessionData
    @Published var expanded: Bool
    @Published var autoAllow = false
    @Published var autoAllowSettings = false
    @Published var draft = ""
    @Published var answers: [String: String] = [:]
    @Published var custom: [String: String] = [:]
    @Published var messageNote: String?
    @Published var anchor: HistoryMessage?
    @Published var details: Set<String> = []
    @Published var sendID: String?
    @Published var responseTarget: FocusTarget?
    @Published var historyPagePending = false
    @Published var historyPageError: String?
    var pendingHistory: PendingHistoryPage?
    var historyTimeout: Task<Void, Never>?
    @Published var showHistory = false
    @Published var resettingHistory = false
    @Published var recentStartID: String?
    var requestBusy: Bool { data.request?.busy == true || responseTarget != nil }
    var messageSending: Bool {
        guard let sendID else { return false }
        return data.sends[sendID]?.phase != "failed" && data.sends[sendID]?.phase != "sent"
    }
    private(set) var updates = 0
    var conversation: [HistoryMessage] {
        let recent = (data.recentMessages ?? []).filter {
            !$0.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || !$0.images.isEmpty
        }
        return recent.isEmpty
            ? [.init(id: "latest:\(id)", text: data.message, images: data.images)] : recent
    }
    var recentStart: Int {
        let recent = conversation
        if !showHistory { return max(0, recent.count - 1) }
        if let recentStartID { return recent.firstIndex(where: { $0.id == recentStartID }) ?? 0 }
        return recent.lastIndex(where: { !$0.isUser }) ?? max(0, recent.count - 1)
    }
    var hasDisplayedHistory: Bool {
        showHistory
            && (!(data.history?.messages.isEmpty ?? true) || conversation.count - recentStart > 1)
    }
    var messageGroups: [MessageGroup] {
        var messages = showHistory ? data.history?.messages ?? [] : []
        if data.recentMessages == nil, let anchor, !messages.isEmpty,
            anchor.text != data.message || anchor.images != data.images
        {
            messages.append(anchor)
        }
        let recent = Array(conversation.dropFirst(recentStart))
        // The oldest recent message is the provider anchor and excluded from file pages.
        messages.append(contentsOf: recent)
        return MessageGroup.consecutiveImages(messages)
    }
    init(_ data: SessionData) {
        id = data.id
        self.data = data
        expanded = data.status == "working" || data.status == "waiting"
        showHistory =
            data.history.map {
                !$0.messages.isEmpty || $0.loading || $0.exhausted || $0.error != nil
            } ?? false
        if showHistory { recentStartID = conversation.first?.id }
        resetAnswers()
    }

    private func resetAnswers() {
        answers = Dictionary(
            uniqueKeysWithValues: (data.request?.interaction.questions ?? []).compactMap { q in
                q.secret ? nil : q.choices.first.map { (q.id, $0.label) }
            })
    }

    func apply(_ data: SessionData) {
        reconcileHistoryPage(data)
        guard self.data != data else {
            reconcileSend()
            return
        }
        let changedRequest =
            self.data.request?.context != data.request?.context
            || self.data.request?.body != data.request?.body
            || self.data.request?.interaction != data.request?.interaction
        if changedRequest || data.request?.error != nil
            || (self.data.request?.busy == true && data.request?.busy != true)
        {
            responseTarget = nil
        }
        if resettingHistory && data.history?.loading != true
            && data.history?.messages.isEmpty == true
        {
            resettingHistory = false
        }
        self.data = data
        updates += 1
        if changedRequest {
            autoAllow = false
            resetAnswers()
            custom = [:]
            details = []
            if data.request != nil { expanded = true }
        }
        reconcileSend()
    }

    func reconcileSend() {
        if let id = sendID, data.sends[id]?.phase == "sent" {
            draft = ""
            sendID = nil
            messageNote = nil
        }
    }

    func restore(_ presentation: Presentation) {
        draft = presentation.drafts[id] ?? ""
        if data.request?.context == presentation.contexts[id] {
            answers = presentation.answers[id] ?? answers
            custom = presentation.custom?[id] ?? [:]
        }
        sendID = presentation.sendIDs?[id]
        if let sendID, data.sends[sendID] == nil {
            self.sendID = nil
            messageNote = "Could not confirm delivery. Check the agent before sending again."
        }
        reconcileSend()
    }
}
