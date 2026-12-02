import SwiftUI

struct RepositoryOperationView: View {
    @ObservedObject var store: MonitorStore
    let operation: RepositoryOperation
    @State private var message = ""
    @State private var measuredHeight: CGFloat = 0
    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                Text(operation.plan?.title ?? (operation.busy ? "Working…" : "Worktree operation"))
                    .font(.system(size: 17, weight: .semibold))
                if operation.busy { ProgressView() }
                if let plan = operation.plan {
                    Text((plan.path as NSString).abbreviatingWithTildeInPath)
                        .font(.system(size: 12)).textSelection(.enabled)
                    if let branch = plan.branch {
                        Text("Branch: " + branch).font(.system(size: 11))
                    }
                    if !plan.head.isEmpty {
                        Text("HEAD: " + plan.head).font(.system(size: 10)).textSelection(.enabled)
                    }
                    if let remote = plan.remoteBranch {
                        Text("Origin branch: " + remote).font(.system(size: 11))
                    }
                    if let head = plan.originHead {
                        Text("Origin HEAD: " + head).font(.system(size: 10)).textSelection(.enabled)
                    }
                    ForEach(plan.warnings ?? [], id: \.self) { warning in
                        Text(warning).font(.system(size: 11)).foregroundStyle(Color.orange)
                    }
                    if !plan.files.isEmpty {
                        ScrollView {
                            VStack(alignment: .leading, spacing: 5) {
                                ForEach(plan.files) { file in
                                    Text(
                                        file.status + "  " + (file.oldPath.map { $0 + " → " } ?? "")
                                            + file.path
                                    )
                                    .font(.system(size: 11, design: .monospaced))
                                }
                            }.frame(maxWidth: .infinity, alignment: .leading)
                        }.frame(maxHeight: 160)
                    }
                    if plan.messageRequired && operation.phase == "preview" {
                        TextField("Commit message", text: $message).textFieldStyle(.roundedBorder)
                            .disabled(operation.busy)
                    }
                    if operation.phase == "preview" {
                        ForEach(plan.choices) { choice in
                            FocusButton(choice.title) {
                                store.send([
                                    "type": "repositoryAction",
                                    "request": [
                                        "action": "confirm", "id": plan.id, "option": choice.id,
                                        "message": message,
                                    ],
                                ])
                            }.buttonStyle(GlassButtonStyle())
                                .foregroundStyle(choice.destructive ? Color.red : ink)
                                .disabled(
                                    plan.messageRequired
                                        && message.trimmingCharacters(in: .whitespacesAndNewlines)
                                            .isEmpty
                                )
                        }
                    }
                }
                if let result = operation.message {
                    Text(result).font(.system(size: 12)).textSelection(.enabled)
                }
                if let error = operation.error {
                    Text(error).font(.system(size: 12)).foregroundStyle(Color.orange)
                }
                FocusButton(operation.phase == "done" ? "Close" : "Cancel") {
                    store.send(["type": "repositoryAction", "request": ["action": "cancel"]])
                }.buttonStyle(GlassButtonStyle()).disabled(operation.busy)
            }.padding(20).frame(maxWidth: .infinity, alignment: .leading)
                .background(
                    GeometryReader { g in
                        Color.clear.preference(
                            key: RepositoryOperationHeight.self, value: g.size.height)
                    })
        }
        .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 16))
        .padding(16).foregroundStyle(ink)
        .onPreferenceChange(RepositoryOperationHeight.self) { height in
            if store.embedded && abs(height - measuredHeight) > 1 {
                measuredHeight = height
                store.send(["type": "resize", "height": max(240, height + 32)])
            }
        }
        .onPreferenceChange(FocusButtons.self) { store.focus.repositoryButtons = $0 }
        .onAppear { store.focus.target = nil }
        .onDisappear {
            store.focus.repositoryButtons = [:]
            store.focus.target = nil
        }
    }
}

private struct RepositoryOperationHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) {
        value = max(value, nextValue())
    }
}
