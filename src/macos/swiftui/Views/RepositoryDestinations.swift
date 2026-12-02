import AppKit
import SwiftUI

/// Only the available application destinations differ from live-session navigation.
struct RepositoryDestinations: View {
    let entry: RepositoryEntry
    let store: MonitorStore
    var body: some View {
        if entry.directory != nil, entry.worktree?.available != false {
            HStack(spacing: 2) {
                if entry.kind == "resume" || entry.kind == "worktree" {
                    destination("VS Code", target: "vscode", bundle: "com.microsoft.VSCode")
                    destination("Terminal", target: "terminal", bundle: "com.apple.Terminal")
                }
                Robot(large: true).scaleEffect(0.4).frame(width: 28, height: 28)
                    .accessibilityLabel("Managed session launch: coming later")
                    .help("Managed session launch: coming later")
            }
        }
    }
    private func destination(_ name: String, target: String, bundle: String) -> some View {
        let path = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundle)?.path
        return FocusButton {
            store.send([
                "type": "repositoryAction",
                "request": ["action": "open", "candidate": entry.id, "target": target],
            ])
        } label: {
            Group {
                if let image = store.icon(path) {
                    Image(nsImage: image).resizable().frame(width: 16, height: 16)
                        .overlay {
                            if target == "terminal" {
                                RoundedRectangle(cornerRadius: 4).strokeBorder(
                                    Color.white.opacity(0.42), lineWidth: 0.35)
                            }
                        }
                } else {
                    Image(
                        systemName: target == "terminal"
                            ? "terminal" : "chevron.left.forwardslash.chevron.right"
                    ).font(.system(size: 13))
                }
            }.frame(width: 28, height: 28)
        }.buttonStyle(IconButtonStyle()).help(
            target == "terminal"
                ? entry.savedSession == nil ? "Start Codex in Terminal" : "Resume Codex in Terminal"
                : "Open folder in \(name)"
        )
        .accessibilityLabel(
            target == "terminal"
                ? entry.savedSession == nil ? "Start Codex in Terminal" : "Resume Codex in Terminal"
                : "Open folder in \(name)"
        )
        .disabled(entry.directory == nil || entry.worktree?.available == false || path == nil)
    }
}
