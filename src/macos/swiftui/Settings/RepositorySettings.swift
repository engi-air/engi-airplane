import SwiftUI

struct RepositorySettings: View {
    @ObservedObject var store: MonitorStore
    let data: SettingsData
    @State private var path = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Label("Repositories", systemImage: "folder").font(.system(size: 18, weight: .semibold))
            Text("Keep a list of local Git repositories on this computer.")
                .font(.system(size: 11)).foregroundStyle(dim)
            if (data.repositories ?? []).isEmpty {
                Text("No repositories added yet.").font(.system(size: 12)).foregroundStyle(dim)
            }
            ForEach(data.repositories ?? []) { repository in
                HStack(spacing: 12) {
                    Image(systemName: "folder").foregroundStyle(dim)
                    VStack(alignment: .leading, spacing: 4) {
                        Text(repository.name).font(.system(size: 13, weight: .semibold))
                        Text((repository.path as NSString).abbreviatingWithTildeInPath)
                            .font(.system(size: 11)).foregroundStyle(dim).textSelection(.enabled)
                            .fixedSize(horizontal: false, vertical: true)
                        if let scanned = repository.lastScannedAt {
                            Text(
                                scanned == 0
                                    ? "Discovering worktrees…"
                                    : "\(repository.worktreesCount ?? 0) worktrees · \(repository.pullRequestsCount.map { "\($0) PRs" } ?? "Checking GitHub…")"
                            )
                            .font(.system(size: 10)).foregroundStyle(dim)
                        }
                        if let error = repository.inventoryError {
                            Text(error).font(.system(size: 10)).foregroundStyle(dim)
                        }
                    }
                    Spacer(minLength: 0)
                    FocusButton {
                        store.send(["type": "repository", "path": repository.path, "add": false])
                    } label: {
                        Image(systemName: "xmark")
                    }
                    .buttonStyle(GlassButtonStyle()).help("Remove from the list")
                }
            }
            HStack(spacing: 10) {
                TextField("Repository folder path", text: $path)
                    .textFieldStyle(.roundedBorder)
                    .onSubmit(add)
                FocusButton("Add") { add() }
                    .buttonStyle(GlassButtonStyle()).disabled(
                        path.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
            if let result = data.repositorySuggestions, result.query == path, !path.isEmpty {
                VStack(alignment: .leading, spacing: 3) {
                    ForEach(result.paths, id: \.self) { suggestion in
                        FocusButton {
                            path = suggestion
                        } label: {
                            HStack(spacing: 8) {
                                Image(systemName: "folder")
                                Text(suggestion).lineLimit(1).truncationMode(.middle)
                                Spacer(minLength: 0)
                            }.font(.system(size: 11)).foregroundStyle(dim)
                        }.buttonStyle(GlassButtonStyle())
                    }
                    if let error = result.error {
                        Text(error).font(.system(size: 11)).foregroundStyle(dim)
                    }
                }
            }
            if let error = data.repositoriesError {
                Text(error).font(.system(size: 11)).foregroundStyle(Color.orange)
            }
        }
        .task(id: path) {
            guard !path.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
            try? await Task.sleep(nanoseconds: 200_000_000)
            guard !Task.isCancelled else { return }
            store.send(["type": "repositorySuggestions", "query": path])
        }
    }
    private func add() {
        let value = path.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !value.isEmpty else { return }
        path = (value as NSString).expandingTildeInPath
        store.send(["type": "repository", "path": path, "add": true])
    }
}
