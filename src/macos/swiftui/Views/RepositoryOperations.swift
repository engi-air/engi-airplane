import SwiftUI

struct RepositoryOperations: View {
    let entry: RepositoryEntry
    let store: MonitorStore
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            ForEach(Array(entry.pullRequests.dropFirst())) { pr in
                FocusButton {
                    openLink(store, pr.url)
                } label: {
                    Label(
                        "#\(pr.number) \(pr.title) → \(pr.base)", systemImage: "arrow.triangle.pull"
                    )
                    .font(.system(size: 11)).foregroundStyle(dim)
                }.buttonStyle(.plain).actionPointer()
            }
            if entry.worktree?.available == false {
                Text("Worktree folder is missing").font(.system(size: 11)).foregroundStyle(
                    Color.orange)
            }
            if entry.worktree?.locked == true {
                Text("Locked worktree").font(.system(size: 11)).foregroundStyle(dim)
            }
            if let error = entry.worktree?.local?.error ?? entry.error {
                Text(error).font(.system(size: 10)).foregroundStyle(dim)
            }
            FlowLayout(gap: 6, rowGap: 6) {
                if entry.directory != nil && entry.worktree?.available != false {
                    control("Remove…", operation: "delete").disabled(
                        entry.directory == entry.repository || entry.worktree?.locked == true)
                    control("Commit…", operation: "commit").disabled(
                        entry.worktree?.local?.dirty != true)
                    control("Discard…", operation: "discard").disabled(
                        entry.worktree?.local?.dirty != true)
                } else {
                    control(
                        entry.directory == nil ? "Create worktree…" : "Restore folder…",
                        operation: "create"
                    ).disabled(entry.worktree?.locked == true)
                    if entry.directory != nil {
                        control("Remove registration…", operation: "delete").disabled(
                            entry.worktree?.locked == true)
                    }
                }
            }
        }
    }
    private func control(_ title: String, operation: String) -> some View {
        FocusButton(title) {
            store.send([
                "type": "repositoryAction",
                "request": ["action": "plan", "candidate": entry.id, "operation": operation],
            ])
        }
        .buttonStyle(GlassButtonStyle())
    }
}
