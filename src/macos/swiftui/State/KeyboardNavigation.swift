import AppKit
import SwiftUI

extension MonitorStore {
    private var acceptsNewline: Bool {
        switch focus.target {
        case .compose: return true
        case .input(let id, let question):
            return rows.first(where: { $0.id == id })?.data.request?.interaction.questions
                .contains(where: { $0.id == question && $0.freeform && !$0.secret }) == true
        default: return false
        }
    }

    private var registeredButtons: [FocusTarget: RegisteredFocusButton] {
        repositoryAction?.visible == true
            ? focus.repositoryButtons
            : showSettings
                ? focus.settingsButtons : chat == nil ? focus.listButtons : focus.chatButtons
    }
    private var targetFrames: [FocusTarget: CGRect] {
        let frames =
            showSettings || repositoryAction?.visible == true
            ? [:] : chat == nil ? focus.listFrames : focus.chatFrames
        return frames.merging(
            registeredButtons.mapValues(\.frame), uniquingKeysWith: { _, button in button })
    }
    var targets: [FocusTarget] {
        let semantic = showSettings || repositoryAction?.visible == true ? [] : sessionTargets
        let controls = registeredButtons.filter { target, button in
            button.enabled && button.frame.width > 0 && button.frame.height > 0
                && !semantic.contains(target)
        }.keys.sorted { a, b in
            let x = registeredButtons[a]!.frame
            let y = registeredButtons[b]!.frame
            return x.minY == y.minY ? x.minX < y.minX : x.minY < y.minY
        }
        return semantic.filter { registeredButtons[$0]?.enabled != false } + controls
    }
    private var sessionTargets: [FocusTarget] {
        (chat.map { [$0] } ?? visibleRows).flatMap { row -> [FocusTarget] in
            var result: [FocusTarget] = [.header(row.id)]
            if icon(row.data.iconPath) != nil {
                result.append(contentsOf: [.application(row.id), .destination(row.id)])
            }
            if chat == nil { result.append(.chat(row.id)) }
            guard row.expanded else { return result }
            if let request = row.data.request, !row.requestBusy, row.data.live {
                if row.data.canAutoAllow == true { result.append(.autoAllow(row.id)) }
                for action in request.interaction.actions {
                    result.append(.action(row.id, action.id))
                }
                for q in request.interaction.questions {
                    for c in q.choices { result.append(.choice(row.id, q.id, c.label)) }
                    if q.freeform { result.append(.input(row.id, q.id)) }
                }
                if !request.interaction.questions.isEmpty
                    && request.interaction.questions.allSatisfy({
                        !(row.answers[$0.id] ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
                            .isEmpty
                    })
                {
                    result.append(.submit(row.id))
                }
            } else if row.data.request == nil
                && (row.data.status == "idle" || row.data.status == "finished")
            {
                if row.data.canSend && !row.messageSending { result.append(.compose(row.id)) }
            }
            if chat != nil && row.data.canStop && row.data.request == nil && !row.data.stopping {
                result.append(.stop(row.id))
            }
            return result
        }
    }

    func activate(_ target: FocusTarget) {
        switch target {
        case .control:
            if let button = registeredButtons[target], button.enabled { button.action.perform() }
        case .header(let id):
            if let row = rows.first(where: { $0.id == id }) {
                if chat != nil { leaveChat() } else { toggleSession(row) }
            } else if let button = registeredButtons[target], button.enabled {
                button.action.perform()
            }
        case .chat(let id):
            if let row = rows.first(where: { $0.id == id }) { enterChat(row) }
        case .application(let id):
            if let row = rows.first(where: { $0.id == id }) { activateApplication(row) }
        case .destination(let id):
            if let row = rows.first(where: { $0.id == id }) { openSession(row) }
        case .action(let id, let action):
            if let row = rows.first(where: { $0.id == id }) { respond(row, action: action) }
        case .choice(let id, let q, let choice):
            if let row = rows.first(where: { $0.id == id }), !row.requestBusy {
                // Keyboard activation selects; only Send answer submits.
                row.answers[q] = choice
            }
        case .submit(let id):
            if let row = rows.first(where: { $0.id == id }) { submitAnswers(row) }
        case .compose(let id):
            if let row = rows.first(where: { $0.id == id }) { sendMessage(row) }
        case .autoAllow(let id):
            if let row = rows.first(where: { $0.id == id }) { row.autoAllow.toggle() }
        case .stop(let id): send(["type": "interrupt", "session": id])
        case .input: break
        }
    }

    private func navigate(to target: FocusTarget) {
        focus.target = target
        switch target {
        case .input, .compose: break
        default: NSApp.keyWindow?.makeFirstResponder(nil)
        }
        focus.geometryReveal = target
    }

    func key(_ code: UInt16, _ flags: UInt64, _ text: String, editor: NSTextView?) -> Bool {
        let command = flags & (1 << 20) != 0
        let shift = flags & (1 << 17) != 0
        let newlineModifier = flags & ((1 << 17) | (1 << 18) | (1 << 19)) != 0
        let arrow = [UInt16(123), 124, 125, 126].contains(code)
        let emptyEditorArrow =
            arrow && editor?.isEditable == true && editor?.string.isEmpty == true
            && editor?.hasMarkedText() != true
        if let operation = repositoryAction, operation.visible {
            if code == 53 {
                if !operation.busy {
                    send(["type": "repositoryAction", "request": ["action": "cancel"]])
                }
                return true
            }
            if editor?.isEditable == true { return false }
            if ![UInt16(123), 124, 125, 126, 48, 36, 76, 49].contains(code) { return true }
        }
        if showSettings && repositoryAction?.visible != true {
            if recordingShortcut {
                if code == 53 {
                    recordingShortcut = false
                    return true
                }
                if !text.isEmpty {
                    send([
                        "type": "preference", "name": "shortcut", "key_code": code,
                        "modifiers": flags, "characters": text,
                    ])
                    recordingShortcut = false
                }
                return true
            }
            if code == 53 {
                showSettings = false
                return true
            }
            if editor?.isEditable == true && !emptyEditorArrow { return false }
            if ![UInt16(123), 124, 125, 126, 48, 36, 76, 49].contains(code) { return false }
        }
        if command { return false }
        if code == 53 {
            if chat != nil {
                leaveChat()
                return true
            }
            if !query.isEmpty { query = "" } else { send(["type": "closeMenu"]) }
            return true
        }
        let editing = editor?.isEditable == true
        if (code == 36 || code == 76), editing, editor?.hasMarkedText() == true {
            return false
        }
        if (code == 36 || code == 76), newlineModifier, acceptsNewline {
            // Returning false lets native field/menu Return handling submit or
            // dismiss instead. Insert at the actual caret/selection explicitly.
            if editing { editor?.insertNewlineIgnoringFieldEditor(nil) }
            return true
        }
        if editing && (code == 36 || code == 76) {
            switch focus.target {
            case .compose:
                if let target = focus.target { activate(target) }
            case .input(let id, let question):
                if let row = rows.first(where: { $0.id == id }) {
                    row.answers[question] = row.custom[question] ?? ""
                }
            default: break
            }
            return true
        }
        // Nonempty editors own arrow keys; an empty field joins spatial navigation.
        if editing && code != 48 && !emptyEditorArrow { return false }
        if [UInt16(123), 124, 125, 126].contains(code) {
            if flags & ((1 << 17) | (1 << 18) | (1 << 19)) != 0 { return false }
            let choices = targets
            guard !choices.isEmpty else { return true }
            let direction: FocusDirection =
                code == 123 ? .left : code == 124 ? .right : code == 125 ? .down : .up
            let frames = targetFrames
            if let current = focus.target, let rect = frames[current] {
                let candidates = choices.filter { $0 != current }.compactMap { target in
                    frames[target].map { (target, $0) }
                }
                if let next = SpatialNavigation.nearest(
                    from: rect, candidates: candidates, direction: direction)
                {
                    navigate(to: next)
                }
            } else {
                navigate(to: (code == 123 || code == 126) ? choices.last! : choices.first!)
            }
            return true
        }
        if code == 48 {
            let choices = targets
            guard !choices.isEmpty else { return true }
            let current = focus.target.flatMap { choices.firstIndex(of: $0) } ?? (shift ? 0 : -1)
            navigate(to: choices[(current + (shift ? -1 : 1) + choices.count) % choices.count])
            return true
        }
        if code == 36 || code == 76 || (code == 49 && focus.target != nil) {
            if let target = focus.target { activate(target) }
            return true
        }
        if chat == nil && !editing && !text.isEmpty
            && text.unicodeScalars.allSatisfy({ !CharacterSet.controlCharacters.contains($0) })
        {
            query += text
            focus.target = nil
            return true
        }
        if code == 51 && !query.isEmpty {
            query.removeLast()
            return true
        }
        return false
    }
}
