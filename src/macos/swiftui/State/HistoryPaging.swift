import Foundation

struct PendingHistoryPage {
    let id = UUID()
    let messages: [String]
    let exhausted: Bool
    let error: String?
    var clearedError = false
}

extension SessionModel {
    func beginHistoryPage() {
        let page = PendingHistoryPage(
            messages: data.history?.messages.map(\.id) ?? [],
            exhausted: data.history?.exhausted ?? false, error: data.history?.error)
        pendingHistory = page
        historyPagePending = true
        historyPageError = nil
        historyTimeout?.cancel()
        historyTimeout = Task { [weak self] in
            do { try await Task.sleep(for: .seconds(15)) } catch { return }
            guard let self, self.pendingHistory?.id == page.id else { return }
            self.finishHistoryPage(error: "Could not load earlier messages. Try again.")
        }
    }

    func reconcileHistoryPage(_ next: SessionData) {
        guard var page = pendingHistory else { return }
        if next.history?.error == nil { page.clearedError = true }
        pendingHistory = page
        let changed =
            (next.history?.messages.map(\.id) ?? []) != page.messages
            || (next.history?.exhausted ?? false) != page.exhausted
        let failure =
            next.history?.error != nil
            && (page.clearedError || next.history?.error != page.error)
        if next.history?.loading != true && (changed || failure) {
            finishHistoryPage(error: next.history?.error)
        }
    }

    func finishHistoryPage(error: String? = nil) {
        historyTimeout?.cancel()
        historyTimeout = nil
        pendingHistory = nil
        historyPagePending = false
        historyPageError = error
    }
}
