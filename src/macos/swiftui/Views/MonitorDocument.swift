import SwiftUI

// One document definition for both the visible scroller and initial sizing.
struct MonitorDocument: View {
    @ObservedObject var store: MonitorStore
    var includeHeader = true
    var body: some View {
        VStack(spacing: 0) {
            if includeHeader { Header(summary: store.summary, store: store) }
            if !store.query.isEmpty {
                HStack {
                    Text("Filter: \(store.query)")
                    Spacer()
                    FocusButton {
                        store.query = ""
                        store.focus.target = nil
                    } label: {
                        Image(systemName: "xmark")
                    }.buttonStyle(IconButtonStyle()).focusable(false)
                }.font(.system(size: 11)).foregroundStyle(dim).padding(.horizontal, 20)
                    .padding(.bottom, 8)
            }
            ForEach(store.visibleRows) { row in
                RowHost(row: row, store: store).equatable().id(row.id)
            }
            ForEach(store.visibleRepositoryEntries) { entry in
                RepositoryEntryRow(entry: entry, store: store)
            }
            if store.visibleRows.isEmpty && store.visibleRepositoryEntries.isEmpty {
                Text(store.query.isEmpty ? "No open sessions" : "No matching sessions")
                    .foregroundStyle(dim).padding(24)
            }
            if let error = store.error {
                Text(error).font(.system(size: 11)).foregroundStyle(Color.orange).padding(
                    12)
            }
        }
    }
}
