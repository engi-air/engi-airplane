import SwiftUI

extension MonitorStore {
    func toggleSession(_ row: SessionModel) {
        seen(row)
        withAnimation(.easeInOut(duration: 0.18)) { row.expanded.toggle() }
    }

    func activateApplication(_ row: SessionModel) {
        send(["type": "activateApplication", "session": row.id])
    }

    func openSession(_ row: SessionModel) {
        seen(row)
        send(["type": "open", "session": row.id])
    }

    func previousMessage(_ row: SessionModel) {
        guard !row.resettingHistory, !row.historyPagePending, row.data.history?.loading != true
        else { return }
        seen(row)
        row.historyPageError = nil
        let visibleBoundary = row.conversation[row.recentStart].id
        var remaining = 5
        if row.recentStart > 0, row.data.history?.messages.isEmpty != false {
            let count = min(remaining, row.recentStart)
            row.recentStartID = row.conversation[row.recentStart - count].id
            row.showHistory = true
            remaining -= count
        }
        guard remaining > 0, row.data.history?.exhausted != true else { return }
        var command: [String: Any] = ["type": "history", "session": row.id, "count": remaining]
        if row.data.recentMessages != nil,
            let first = row.conversation.first(where: { !$0.id.hasPrefix("monitor-") })
        {
            command["anchor"] = first.id
        }
        if send(command) {
            row.beginHistoryPage()
            if row.recentStartID == nil { row.recentStartID = visibleBoundary }
            row.showHistory = true
            if row.anchor == nil {
                row.anchor = HistoryMessage(
                    id: "anchor", text: row.data.message, images: row.data.images)
            }
        } else {
            row.historyPageError = "Could not load earlier messages. Try again."
        }
    }

    func latestMessage(_ row: SessionModel) {
        seen(row)
        if send(["type": "latest", "session": row.id]) {
            row.finishHistoryPage()
            row.showHistory = false
            row.resettingHistory = true
            row.anchor = nil
            row.recentStartID = nil
        }
    }

    func respond(_ row: SessionModel, action: String) {
        guard let request = row.data.request, !row.requestBusy, row.data.live else { return }
        let command: [String: Any] =
            row.autoAllow && action == "allow" && row.data.canAutoAllow == true
                && request.autoAllowContext != nil
            ? [
                "type": "rememberAutoAllow", "session": row.id,
                "context": request.autoAllowContext!,
            ]
            : ["type": "respond", "session": row.id, "context": request.context, "action": action]
        if send(command) {
            row.responseTarget = .action(row.id, action)
        }
    }

    func submitAnswers(_ row: SessionModel, target: FocusTarget? = nil) {
        guard let request = row.data.request, !row.requestBusy, row.data.live,
            request.interaction.questions.allSatisfy({
                !(row.answers[$0.id] ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            })
        else { return }
        if send([
            "type": "answers", "session": row.id, "context": request.context,
            "answers": row.answers.mapValues { [$0] },
        ]) {
            row.responseTarget = target ?? .submit(row.id)
        }
    }

    func sendMessage(_ row: SessionModel) {
        guard !row.messageSending, row.data.canSend, row.data.request == nil,
            row.data.status == "idle" || row.data.status == "finished",
            !row.draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        else { return }
        let id = UUID().uuidString
        if send(["type": "message", "session": row.id, "id": id, "text": row.draft]) {
            row.sendID = id
        }
    }
}
