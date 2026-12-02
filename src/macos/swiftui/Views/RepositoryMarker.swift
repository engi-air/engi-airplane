import SwiftUI

struct RepositoryMarker: View {
    let entry: RepositoryEntry
    private var missing: Bool { entry.kind == "worktree" && entry.worktree?.available == false }
    var body: some View {
        Image(systemName: entry.kind == "pull_request" ? "arrow.triangle.pull" : "folder")
            .font(.system(size: 17)).foregroundStyle(dim)
            .overlay {
                if missing {
                    Image(systemName: "xmark").font(.system(size: 7, weight: .semibold))
                        .foregroundStyle(dim).offset(x: 1, y: 2)
                }
            }.opacity(missing ? 0.45 : 1).frame(width: 28, height: 28)
            .accessibilityLabel(
                missing
                    ? "Worktree folder is missing"
                    : entry.kind == "pull_request" ? "Pull request" : "Worktree")
    }
}
