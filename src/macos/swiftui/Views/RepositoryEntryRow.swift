import SwiftUI

/// Converts an inventory entry into the common session presentation, without agent authority.
struct RepositoryEntryRow: View {
    let entry: RepositoryEntry
    let store: MonitorStore
    @State private var sourceID: String?
    @StateObject private var row: SessionModel
    init(entry: RepositoryEntry, store: MonitorStore) {
        self.entry = entry
        self.store = store
        _sourceID = State(initialValue: entry.savedSession?.id)
        let model = SessionModel(entry.sessionPresentation)
        model.expanded = false
        model.showHistory = false
        _row = StateObject(wrappedValue: model)
    }
    var body: some View {
        SessionRow(row: row, store: store, repository: entry)
            .onChange(of: entry) { value in
                let changed = sourceID != value.savedSession?.id
                sourceID = value.savedSession?.id
                row.apply(value.sessionPresentation)
                if changed && row.expanded && value.history == nil && value.savedSession != nil {
                    row.showHistory = false
                    store.send(["type": "history", "session": value.id, "count": 1])
                }
            }
    }
}
