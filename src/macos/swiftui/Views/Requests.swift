import AppKit
import SwiftUI

struct RequestCard: View {
    @ObservedObject var row: SessionModel
    @ObservedObject private var focus: FocusModel
    let store: MonitorStore
    let request: RequestData
    init(row: SessionModel, store: MonitorStore, request: RequestData) {
        self.row = row
        self.store = store
        self.request = request
        self.focus = store.focus
    }
    @FocusState private var ownFocus: String?
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        BalancedCardLayout(enabled: request.interaction.questions.isEmpty) {
            content
        }
        .background(RequestSurface())
        .disabled(row.requestBusy || !row.data.live)
        .onChange(of: store.focus.target) { target in
            if case .input(let id, let q) = target, id == row.id {
                ownFocus = q
            } else {
                ownFocus = nil
            }
        }
        .onChange(of: ownFocus) { value in
            if let q = value {
                store.focus.target = .input(row.id, q)
                row.answers[q] = row.custom[q] ?? ""
            }
        }
    }

    private var content: some View {
        VStack(alignment: .leading, spacing: 20) {
            if !request.interaction.questions.map(\.title).contains(request.body)
                && request.body
                    != request.interaction.questions.map(\.title).joined(separator: "\n\n")
            {
                Text(request.body).font(.system(size: 13, weight: .semibold)).fixedSize(
                    horizontal: false, vertical: true)
            }
            if !request.interaction.questions.isEmpty {
                ForEach(request.interaction.questions) { q in
                    VStack(alignment: .leading, spacing: 8) {
                        Text(q.title).font(.system(size: 13, weight: .semibold))
                        ForEach(q.choices, id: \.label) { choice in
                            FocusButton {
                                row.answers[q.id] = choice.label
                                if request.interaction.questions.count == 1 {
                                    store.submitAnswers(
                                        row, target: .choice(row.id, q.id, choice.label))
                                }
                            } label: {
                                SendingLabel(
                                    text: choice.label,
                                    busy: sending(.choice(row.id, q.id, choice.label))
                                )
                                .fixedSize(horizontal: false, vertical: true)
                            }.buttonStyle(
                                ChoiceButtonStyle(
                                    selected: row.answers[q.id] == choice.label,
                                    focused: focus.target == .choice(row.id, q.id, choice.label))
                            ).focusable(false).focusGeometry(.choice(row.id, q.id, choice.label))
                            if !choice.description.isEmpty {
                                Text(choice.description).font(.system(size: 11)).foregroundStyle(
                                    dim
                                ).fixedSize(horizontal: false, vertical: true).padding(.leading, 24)
                            }
                        }
                        if q.freeform {
                            if q.secret {
                                SecureField("Your own answer", text: binding(q.id)).focused(
                                    $ownFocus, equals: q.id
                                ).textFieldStyle(.plain).padding(10).background(
                                    RoundedRectangle(cornerRadius: 10).fill(
                                        ownFocus == q.id
                                            ? Color(nsColor: .textBackgroundColor)
                                            : Color.white.opacity(0.12))
                                ).overlay(
                                    KeyboardOutline(
                                        shape: RoundedRectangle(cornerRadius: 10),
                                        visible: ownFocus == q.id)
                                ).focusGeometry(.input(row.id, q.id))
                            } else {
                                TextField("Your own answer", text: binding(q.id), axis: .vertical)
                                    .focused(
                                        $ownFocus, equals: q.id
                                    ).textFieldStyle(.plain).lineLimit(1...8).padding(10)
                                    .background(
                                        RoundedRectangle(cornerRadius: 10).fill(
                                            ownFocus == q.id
                                                ? Color(nsColor: .textBackgroundColor)
                                                : Color.white.opacity(0.12))
                                    ).overlay(
                                        KeyboardOutline(
                                            shape: RoundedRectangle(cornerRadius: 10),
                                            visible: ownFocus == q.id)
                                    ).focusGeometry(.input(row.id, q.id))
                            }
                        }
                    }
                }
                FocusButton {
                    store.submitAnswers(row)
                } label: {
                    SendingLabel(text: "Send answer", busy: sending(.submit(row.id)))
                }.buttonStyle(
                    GlassButtonStyle(primary: true, focused: focus.target == .submit(row.id))
                ).focusable(false).focusGeometry(.submit(row.id)).disabled(
                    !request.interaction.questions.allSatisfy {
                        !(row.answers[$0.id] ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
                            .isEmpty
                    })
            }
            if request.interaction.actions.isEmpty && request.interaction.questions.isEmpty {
                FocusButton("Answer in editor…") {
                    store.send(["type": "open", "session": row.id])
                }
                .buttonStyle(GlassButtonStyle()).focusable(false).environment(\.isEnabled, true)
            }
            if let command = request.interaction.command, !command.isEmpty,
                !request.interaction.actions.contains(where: {
                    $0.detail.isEmpty && ["Allow", "Allow once"].contains($0.label)
                })
            {
                FocusButton {
                    if !row.details.insert("main").inserted { row.details.remove("main") }
                } label: {
                    Label(
                        "Command",
                        systemImage: row.details.contains("main") ? "chevron.up" : "chevron.down")
                }.buttonStyle(GlassButtonStyle()).focusable(false)
                if row.details.contains("main") {
                    Text(command).font(.system(size: 10, design: .monospaced)).foregroundStyle(dim)
                        .textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
                        .padding(8).background(CommandSurface())
                }
            }
            FlowActions(actions: request.interaction.actions) { action in
                SplitAction(
                    action: action,
                    primary: request.interaction.actions.first?.id == action.id
                        && ["Allow", "Allow once"].contains(action.label),
                    hasDetail: !detail(action).isEmpty, expanded: row.details.contains(action.id),
                    focused: focus.target == .action(row.id, action.id),
                    busy: sending(.action(row.id, action.id)),
                    perform: { store.respond(row, action: action.id) },
                    toggle: {
                        if !row.details.insert(action.id).inserted { row.details.remove(action.id) }
                    }
                ).focusGeometry(.action(row.id, action.id))
            }
            ForEach(request.interaction.actions.filter { row.details.contains($0.id) }) { action in
                Text(detail(action)).font(.system(size: 10, design: .monospaced)).foregroundStyle(
                    dim
                ).textSelection(.enabled).fixedSize(horizontal: false, vertical: true).padding(8)
                    .background(CommandSurface())
            }
            if let error = request.error { Text(error).font(.caption).foregroundStyle(amber) }
        }.padding(14)
    }

    private func sending(_ target: FocusTarget) -> Bool {
        guard row.requestBusy else { return false }
        if let pending = row.responseTarget { return pending == target }
        // A request submitted from another surface has no local clicked target.
        return target
            == (request.interaction.questions.isEmpty
                ? request.interaction.actions.first.map { .action(row.id, $0.id) }
                : .submit(row.id))
    }

    private func binding(_ id: String) -> Binding<String> {
        Binding(
            get: { row.custom[id] ?? "" },
            set: {
                row.custom[id] = $0
                row.answers[id] = $0
            })
    }

    private func detail(_ action: ActionData) -> String {
        if !action.detail.isEmpty { return action.detail }
        return ["Allow", "Allow once"].contains(action.label)
            ? request.interaction.command ?? "" : ""
    }
}

struct SplitAction: View {
    let action: ActionData
    let primary: Bool
    let hasDetail: Bool
    let expanded: Bool
    let focused: Bool
    let busy: Bool
    let perform: () -> Void
    let toggle: () -> Void
    @Environment(\.isEnabled) private var enabled
    private enum Part { case main, disclosure }
    @State private var hoveredPart: Part?
    var body: some View {
        HStack(spacing: 0) {
            FocusButton(action: perform) {
                SendingLabel(text: action.label, busy: busy).padding(.horizontal, 12).frame(
                    minHeight: 32
                ).contentShape(
                    Rectangle()
                )
                .background { highlight(.main) }
            }.buttonStyle(.plain).focusable(false)
                .onHover { updateHover(.main, inside: $0) }
            if hasDetail {
                Rectangle().fill(Color.white.opacity(0.25)).frame(width: 1, height: 16)
                FocusButton(action: toggle) {
                    Image(systemName: expanded ? "chevron.up" : "chevron.down").frame(
                        width: 28, height: 32
                    ).contentShape(Rectangle())
                        .background { highlight(.disclosure) }
                }
                .environment(\.focusIdentity, nil)
                .buttonStyle(.plain).focusable(false).help(
                    expanded ? "Hide command" : "Show command"
                )
                .onHover { updateHover(.disclosure, inside: $0) }
            }
        }.font(.system(size: 12, weight: .semibold)).foregroundStyle(primary ? .white : ink)
            .clipShape(Capsule())
            .background(ActionSurface(primary: primary, hover: false, focused: enabled && focused))
            .overlay(KeyboardOutline(shape: Capsule(), visible: enabled && focused))
            .opacity(enabled ? 1 : 0.45)
            .actionPointer(enabled: enabled)
    }

    @ViewBuilder private func highlight(_ part: Part) -> some View {
        if enabled && hoveredPart == part {
            if primary {
                LinearGradient(
                    colors: [.white.opacity(0.10), .white.opacity(0.03)], startPoint: .top,
                    endPoint: .bottom)
            } else {
                HoverSurface()
            }
        }
    }

    private func updateHover(_ part: Part, inside: Bool) {
        if inside && enabled {
            hoveredPart = part
            NSCursor.pointingHand.set()
        } else if hoveredPart == part {
            hoveredPart = nil
            NSCursor.arrow.set()
        }
    }
}
