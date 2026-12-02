import SwiftUI

struct SessionHistoryControls: View {
    @ObservedObject var row: SessionModel
    @ObservedObject var store: MonitorStore
    var readOnly = false
    var body: some View {
        HStack(spacing: 0) {
            FocusButton {
                if readOnly {
                    row.showHistory = true
                    store.send(["type": "history", "session": row.id, "count": 5])
                } else {
                    store.previousMessage(row)
                }
            } label: {
                Group {
                    if row.historyPagePending || row.data.history?.loading == true {
                        ProgressView().controlSize(.mini)
                    } else {
                        HistorySymbol()
                    }
                }.foregroundStyle(dim)
            }.accessibilityLabel("Previous 5 messages").help(
                row.data.history?.error ?? "Load 5 earlier messages"
            )
            .disabled(
                row.resettingHistory || row.historyPagePending || row.data.history?.loading == true
                    || (row.data.history?.exhausted == true && row.recentStart == 0))
            FocusButton {
                if readOnly { row.showHistory = false } else { store.latestMessage(row) }
            } label: {
                HistorySymbol(latest: true).foregroundStyle(dim)
            }.accessibilityLabel("Latest message only").help("Latest message only")
                .disabled(!row.hasDisplayedHistory && row.data.history?.loading != true)
        }.buttonStyle(IconButtonStyle()).focusable(false)
    }
}
