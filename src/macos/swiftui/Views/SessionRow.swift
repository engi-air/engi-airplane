import SwiftUI

struct RowHost: View, Equatable {
    let row: SessionModel
    let store: MonitorStore
    nonisolated static func == (a: Self, b: Self) -> Bool { a.row === b.row && a.store === b.store }
    var body: some View { SessionRow(row: row, store: store) }
}

struct SessionRow: View {
    @ObservedObject var row: SessionModel
    @ObservedObject var store: MonitorStore
    var repository: RepositoryEntry? = nil
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SessionHeader(row: row, store: store, focus: store.focus, repository: repository)
            if row.expanded {
                SessionContent(row: row, store: store, repository: repository)
                    .transition(
                        .modifier(
                            active: RevealSection(progress: 0), identity: RevealSection(progress: 1)
                        ))
            }
        }.backgroundPreferenceValue(MessageMarkers.self) { markers in
            if row.expanded {
                SessionThreadLine(
                    color: row.data.status == "waiting"
                        ? amber : row.data.status == "working" ? green : dim,
                    working: row.data.status == "working", markers: markers)
            }
        }.padding(.vertical, 2).padding(.horizontal, 16)
            .overlay(alignment: .bottom) {
                Rectangle().fill(Color.white.opacity(0.1)).frame(height: 0.5).padding(
                    .horizontal, 20)
            }
    }
}
