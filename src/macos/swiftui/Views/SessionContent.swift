import SwiftUI

struct SessionContent: View {
    @ObservedObject var row: SessionModel
    @ObservedObject var store: MonitorStore
    var chat = false
    var repository: RepositoryEntry? = nil
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            ForEach(
                Array(row.messageGroups.enumerated()), id: \.element.id
            ) { index, message in
                MessageBlock(
                    message: message.text, media: message.newestFirstImages,
                    store: store,
                    first: index == 0, isUser: message.isUser,
                    questionReplies: message.questionReplies
                ).id(message.id)
            }
            if repository != nil && row.data.history?.loading == true {
                ProgressView("Loading previous messages…").controlSize(.small).font(
                    .system(size: 11)
                ).foregroundStyle(dim).padding(.leading, 17)
            }
            if !chat, let error = row.historyPageError ?? row.data.history?.error {
                Text(error).font(.system(size: 11)).foregroundStyle(Color.orange)
            }
            VStack(alignment: .leading, spacing: 10) {
                if let progress = row.data.progress {
                    HStack(spacing: 8) {
                        WorkCaption(
                            text: row.data.stopping
                                ? "Stopping…" : row.data.stopError ?? progress,
                            active: !row.data.stopping && row.data.stopError == nil
                        ).help(progress)
                        Spacer(minLength: 0)
                        if row.data.canStop && !chat {
                            StopControl(busy: row.data.stopping) {
                                store.send(["type": "interrupt", "session": row.id])
                            }
                        }
                    }
                }
                if let request = row.data.request {
                    RequestCard(row: row, store: store, request: request)
                } else if row.data.status == "waiting" {
                    VStack(alignment: .leading, spacing: 12) {
                        Text("The agent is waiting for your confirmation or input.").font(
                            .system(size: 13, weight: .semibold))
                        FocusButton("Answer in editor…") {
                            store.send(["type": "open", "session": row.id])
                        }.buttonStyle(GlassButtonStyle()).focusable(false)
                    }.padding(14).frame(maxWidth: .infinity, alignment: .leading)
                        .background(
                            RoundedRectangle(cornerRadius: 16).fill(
                                Color.purple.opacity(0.12))
                        ).overlay(
                            RoundedRectangle(cornerRadius: 16).strokeBorder(
                                amber.opacity(0.6), lineWidth: 1))
                } else if repository == nil && !chat
                    && (row.data.status == "idle" || row.data.status == "finished")
                {
                    SessionComposer(row: row, store: store)
                }
                FlowLayout(gap: 16, rowGap: 2) { metadata }.font(.system(size: 11))
                    .foregroundStyle(dim.opacity(0.8))
                if let status = row.data.pullRequest {
                    PullRequestFooter(status: status, session: row.id, store: store)
                }
                if let repository { RepositoryOperations(entry: repository, store: store) }
            }.padding(.leading, 17)
        }.padding(.leading, 21).padding(.trailing, 8).padding(.top, 2).padding(.bottom, 13)
    }
    @ViewBuilder private var metadata: some View {
        if !row.data.directory.isEmpty {
            Label(row.data.directoryLabel, systemImage: "folder").lineLimit(1).help(
                row.data.directory)
        }
        if let model = row.data.model { Label(model, systemImage: "cpu").lineLimit(1) }
        if let branch = row.data.branch {
            Label(branch, systemImage: "point.3.connected.trianglepath.dotted").lineLimit(1)
        }
    }

}
