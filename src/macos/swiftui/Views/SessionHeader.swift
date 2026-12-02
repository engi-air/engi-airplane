import SwiftUI

struct SessionHeader: View {
    @ObservedObject var row: SessionModel
    @ObservedObject var store: MonitorStore
    @ObservedObject var focus: FocusModel
    var chat = false
    var repository: RepositoryEntry? = nil
    @State private var historyRequested = false
    @State private var hover = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                FocusButton {
                    if chat {
                        store.leaveChat()
                    } else if repository != nil {
                        toggleRepository()
                    } else {
                        store.toggleSession(row)
                    }
                } label: {
                    HStack(spacing: 10) {
                        if chat && hover {
                            Image(systemName: "arrow.left").frame(width: 28, height: 28)
                        } else if let repository, repository.kind != "resume" {
                            RepositoryMarker(entry: repository)
                        } else {
                            Robot(
                                working: row.data.status == "working",
                                waiting: row.data.status == "waiting",
                                sleeping: repository?.kind == "resume"
                            )
                            .frame(width: 28, height: 28)
                        }
                        Text(row.data.title).font(.system(size: 14, weight: .semibold))
                            .lineLimit(1).truncationMode(.tail)
                    }.padding(.horizontal, 7).frame(height: chat ? 28 : 40)
                        .background {
                            if hover || focus.target == .header(row.id) {
                                HoverPlate(shape: Capsule()).frame(height: 28)
                            }
                        }
                        .overlay(
                            KeyboardOutline(
                                shape: Capsule(), visible: focus.target == .header(row.id)
                            )
                            .frame(height: 28)
                        )
                        .contentShape(Capsule())
                }.buttonStyle(.plain).focusable(false).actionPointer().onHover { hover = $0 }
                    .padding(.leading, -7).layoutPriority(-1)
                    .accessibilityLabel(row.data.title).help(
                        chat
                            ? "Back to sessions"
                            : row.expanded ? "Collapse session" : "Expand session"
                    )
                    .focusGeometry(.header(row.id))
                if let repository {
                    RepositoryDestinations(entry: repository, store: store)
                } else {
                    ApplicationDestination(row: row, store: store)
                }
                Spacer(minLength: 0)
                if row.data.status == "waiting" {
                    Image(systemName: "exclamationmark.circle.fill").font(.system(size: 16))
                        .foregroundStyle(amber).frame(width: 28, height: 28)
                }
                if row.data.status == "finished" {
                    FocusButton {
                        store.seen(row)
                    } label: {
                        Image(systemName: "checkmark.circle.fill").font(.system(size: 16))
                            .foregroundStyle(rgb(0x8cd8ff))
                    }.buttonStyle(IconButtonStyle()).focusable(false)
                }
                if chat {
                    FocusButton {
                        store.leaveChat()
                    } label: {
                        Image(systemName: "arrow.left").frame(width: 28, height: 28)
                    }.buttonStyle(IconButtonStyle()).focusable(false)
                        .accessibilityLabel("Back to sessions").help("Back to sessions")
                } else if let repository {
                    if row.expanded && repository.savedSession != nil {
                        SessionHistoryControls(row: row, store: store, readOnly: true)
                    }
                    FocusButton {
                        toggleRepository()
                    } label: {
                        Image(systemName: row.expanded ? "chevron.down" : "chevron.right")
                            .foregroundStyle(dim).frame(width: 28, height: 28)
                    }.buttonStyle(IconButtonStyle()).help(
                        row.expanded ? "Collapse session" : "Expand session")
                } else {
                    if row.expanded { SessionHistoryControls(row: row, store: store) }
                    FocusButton {
                        store.enterChat(row)
                    } label: {
                        Image(systemName: "bubble.left.and.bubble.right").font(.system(size: 14))
                            .frame(width: 28, height: 28).foregroundStyle(dim)
                    }.buttonStyle(IconButtonStyle()).focusable(false)
                        .focusGeometry(.chat(row.id))
                        .accessibilityLabel("Open session chat").help("Open session chat")
                        .overlay(
                            KeyboardOutline(shape: Circle(), visible: focus.target == .chat(row.id))
                        )
                }
            }.frame(minHeight: chat ? 32 : 40)
            if let status = repository?.localIndicators ?? row.data.pullRequest,
                status.hasIndicators
            {
                PullRequestIndicators(status: status).padding(.leading, 38).padding(.bottom, 6)
            }
        }
    }
    private func toggleRepository() {
        row.expanded.toggle()
        if row.expanded, let repository, repository.savedSession != nil, repository.history == nil,
            !historyRequested
        {
            historyRequested = true
            store.send(["type": "history", "session": row.id, "count": 1])
        }
    }

}
