import AppKit
import SwiftUI

@MainActor func verifyRepositorySessionPresentation() -> Bool {
    let json = #"""
        {"id":"worktree:fixture","kind":"resume","title":"Saved task","repository":"/demo","repositoryName":"Demo",
         "directory":"/demo-feature","branch":"feature","savedSession":{"id":"saved","title":"Saved task","directory":"/demo-feature","branch":"feature","updatedAt":1},
         "worktree":null,"pullRequests":[],"error":null,
         "history":{"messages":[{"id":"user","text":"Earlier instruction","images":[],"role":"user"},{"id":"agent","text":"Saved result","images":[],"role":"agent"}],"loading":false,"exhausted":true,"error":null}}
        """#
    guard let entry = try? JSONDecoder().decode(RepositoryEntry.self, from: Data(json.utf8)) else {
        return false
    }
    let data = entry.sessionPresentation
    guard !data.live, !data.canSend, !data.canStop, data.request == nil,
        data.history?.messages.count == 1, data.recentMessages?.count == 1
    else { return false }
    let model = SessionModel(data)
    model.expanded = true
    model.showHistory = false
    guard model.messageGroups.map(\.text) == ["Saved result"] else { return false }
    model.showHistory = true
    guard model.messageGroups.map(\.text) == ["Earlier instruction", "Saved result"],
        model.messageGroups.first?.isUser == true
    else { return false }
    let store = MonitorStore(context: nil, emit: { _, _, _ in true })
    let target = FocusTarget.header(entry.id)
    let action = FocusAction()
    var activated = false
    action.perform = { activated = true }
    store.focus.listButtons[target] = RegisteredFocusButton(
        frame: CGRect(x: 0, y: 0, width: 100, height: 28), enabled: true, action: action)
    store.activate(target)
    guard activated else { return false }
    let view = NSHostingController(
        rootView: SessionRow(row: model, store: store, repository: entry))
    let size = view.sizeThatFits(in: CGSize(width: 460, height: 2000))
    return size.width <= 461 && size.height > 80 && size.height < 2000
}
