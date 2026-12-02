import SwiftUI

struct SessionComposer: View {
    @ObservedObject var row: SessionModel
    @ObservedObject var store: MonitorStore
    @ObservedObject private var focus: FocusModel
    @FocusState private var composerFocus: Bool
    @State private var hover = false
    private var editable: Bool {
        row.data.canSend && !row.messageSending && row.data.request == nil
            && ["idle", "finished"].contains(row.data.status)
    }
    private var hasDraft: Bool {
        !row.draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    init(row: SessionModel, store: MonitorStore) {
        self.row = row
        self.store = store
        self.focus = store.focus
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack(alignment: .bottom) {
                TextField("Message agent…", text: $row.draft, axis: .vertical).focused(
                    $composerFocus
                ).font(.system(size: 13)).textFieldStyle(.plain).lineLimit(1...8)
                    .padding(.horizontal, 10)
                    // Keep the same line box before and after Send appears.
                    .padding(.vertical, 10)
                if hasDraft {
                    Button {
                        store.sendMessage(row)
                    } label: {
                        Group {
                            if row.messageSending {
                                ProgressView().controlSize(.mini)
                            } else {
                                Image(systemName: "arrow.up")
                            }
                        }.frame(width: 16, height: 16)

                    }.buttonStyle(GlassButtonStyle(primary: true, iconOnly: true))
                        .focusable(false).padding(.horizontal, 6).padding(.vertical, 2)
                }
            }.frame(minHeight: 36).background {
                if composerFocus {
                    RoundedRectangle(cornerRadius: 12).fill(Color(nsColor: .textBackgroundColor))
                } else if hover && editable {
                    HoverPlate(shape: RoundedRectangle(cornerRadius: 12))
                } else {
                    HumanMessageSurface()
                }
            }
            .overlay(
                KeyboardOutline(
                    shape: RoundedRectangle(cornerRadius: 12), visible: composerFocus)
            )
            .onHover { hover = $0 }
            .focusGeometry(.compose(row.id))
            .disabled(
                !row.data.canSend || row.messageSending || row.data.request != nil
                    || !["idle", "finished"].contains(row.data.status))
            if !row.data.canSend {
                Text("No live message connection. Open this session in the agent app.").font(
                    .caption
                ).foregroundStyle(dim)
            }
            if let note = row.messageNote {
                Text(note).font(.caption).foregroundStyle(Color.orange)
            }
            if let id = row.sendID, let result = row.data.sends[id], let error = result.error {
                Text(error).font(.caption).foregroundStyle(amber)
            }
        }
        .onChange(of: focus.target) { composerFocus = $0 == .compose(row.id) }
        .onChange(of: composerFocus) { if $0 { store.focus.target = .compose(row.id) } }
    }

}
