import SwiftUI

/// A compact metadata continuation; remote state is owned by the monitor.
struct PullRequestFooter: View {
    let status: PullRequestStatusData
    let session: String
    @ObservedObject var store: MonitorStore
    var body: some View {
        if status.pullRequest != nil || status.loading || status.error != nil {
            HStack(alignment: .center, spacing: 8) {
                VStack(alignment: .leading, spacing: 4) {
                    if let pr = status.pullRequest {
                        FocusButton {
                            store.send(["type": "openUrl", "url": pr.url])
                        } label: {
                            HStack(alignment: .firstTextBaseline, spacing: 5) {
                                Image(systemName: "arrow.triangle.pull").foregroundStyle(dim)
                                (Text("#\(pr.number) \(pr.title)")
                                    + Text(pr.base.map { " → " + $0 } ?? "").foregroundColor(dim))
                                    .lineLimit(2)
                                    .multilineTextAlignment(.leading)
                            }
                        }.buttonStyle(.plain).actionPointer().help(pr.url)
                    } else {
                        Text(status.loading ? "Checking pull request…" : "Pull request unavailable")
                            .foregroundStyle(dim).help(status.error ?? "")
                    }
                }.frame(maxWidth: .infinity, alignment: .leading)
            }.font(.system(size: 11)).foregroundStyle(dim)
        }
    }
}
