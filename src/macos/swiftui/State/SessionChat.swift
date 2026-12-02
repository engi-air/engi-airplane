import AppKit
import SwiftUI

struct ListReadingState {
    let id: String
    let history: Bool
    let boundary: String?
    let anchor: HistoryMessage?
    let expanded: Bool
    let query: String
}

extension MonitorStore {
    func enterChat(_ row: SessionModel) {
        guard chat == nil else { return }
        listReading = ListReadingState(
            id: row.id, history: row.showHistory,
            boundary: row.recentStartID, anchor: row.anchor, expanded: row.expanded, query: query)
        focus.target = nil
        NSApp.keyWindow?.makeFirstResponder(nil)
        query = ""
        row.expanded = true
        chat = row
        seen(row)
        if !row.showHistory || (row.messageGroups.count <= 1 && row.data.history?.exhausted != true)
        {
            previousMessage(row)
        }
        row.showHistory = true
        refreshSummary()
        if embedded { send(["type": "resize", "height": 720]) }
    }

    func leaveChat() {
        guard let row = chat else { return }
        NSApp.keyWindow?.makeFirstResponder(nil)
        if let saved = listReading, saved.id == row.id {
            row.showHistory = saved.history
            row.recentStartID = saved.boundary
            row.anchor = saved.anchor
            row.expanded = saved.expanded
            query = saved.query
        }
        listReading = nil
        chat = nil
        focus.target = nil
        refreshSummary()
    }
}
