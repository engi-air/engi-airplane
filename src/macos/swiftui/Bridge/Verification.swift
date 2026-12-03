import AppKit
import SwiftUI

@_cdecl("engi_swiftui_verify")
@MainActor public func verify(_ pointer: UnsafeMutableRawPointer?) -> Bool {
    precondition(Thread.isMainThread)
    guard let pointer else { return false }
    let host = Unmanaged<SwiftUIHost>.fromOpaque(pointer).takeUnretainedValue()
    let store = host.store
    if store.snapshots == 1 {
        // The fixture calls this before pumping the run loop or receiving any
        // actor updates: the first tree must already have expanded messages.
        guard store.decodeFailures == 0, !store.rows.isEmpty,
            let row = store.rows.first(where: { $0.data.status == "working" }),
            row.expanded, !row.data.message.isEmpty,
            !MarkdownModel(row.data.message).blocks.isEmpty
        else { return false }
        return true
    }
    guard verifyAllButtonFocus(store) else { return false }
    guard store.snapshots > 2, store.decodeFailures == 0,
        let row = store.rows.first(where: {
            !($0.data.request?.interaction.actions.isEmpty ?? true)
        })
    else { return false }
    if host.verification == nil {
        if let path = ProcessInfo.processInfo.environment["ENGI_AIRPLANE_SWIFTUI_SCREENSHOT"] {
            captureRobotPreview(path)
            captureHeaderPreview(path, store: store)
        }
        guard verifySessionControls(sample: row.data) else {
            print("FAIL: session controls")
            return false
        }
        guard verifyAutoAllowControls(sample: row.data) else {
            print("FAIL: auto allow controls")
            return false
        }
        guard verifySessionChat(sample: row.data) else {
            print("FAIL: session chat")
            return false
        }
        guard verifyMessageGalleries(sample: row.data), verifyCodeBlockLayout() else {
            print("FAIL: message layout")
            return false
        }
        let brightEyes = RobotEyeMotion.sample(0.9, animate: true)
        let darkEyes = RobotEyeMotion.sample(2.1, animate: true)
        guard abs(brightEyes.left - 1) < 0.000001, abs(brightEyes.right - 1) < 0.000001,
            abs(darkEyes.left) < 0.000001, abs(darkEyes.right) < 0.000001,
            RobotEyeMotion.sample(2.1, animate: false) == .init(left: 1, right: 1)
        else { return false }
        for step in 0..<24 {
            let seconds = Double(step) / 10
            let frame = RobotEyeMotion.sample(seconds, animate: true)
            let repeated = RobotEyeMotion.sample(seconds + 2.4, animate: true)
            guard (0...1).contains(frame.left), (0...1).contains(frame.right),
                abs(frame.left - repeated.left) < 0.000001,
                abs(frame.right - repeated.right) < 0.000001
            else { return false }
        }
        var directory = row.data
        directory.directory = NSHomeDirectory()
        guard directory.directoryLabel == "~" else { return false }
        directory.directory = NSHomeDirectory() + "/dev/demo"
        guard directory.directoryLabel == "~/dev/demo" else { return false }
        directory.directory = NSHomeDirectory() + "-other/dev/demo"
        guard directory.directoryLabel == directory.directory else { return false }
        let wrapping = Text(
            "Confirm the previous benchmark process identity before stopping it after the bulk preparation equivalence check is complete."
        ).font(.system(size: 13, weight: .semibold))
            .fixedSize(horizontal: false, vertical: true).padding(14)
        let wrappingProposal = CGSize(width: 600, height: 2000)
        let originalWrap = NSHostingController(rootView: wrapping).sizeThatFits(
            in: wrappingProposal)
        let balancedWrap = NSHostingController(rootView: BalancedCardLayout { wrapping })
            .sizeThatFits(in: wrappingProposal)
        guard balancedWrap.width < originalWrap.width - 10,
            abs(balancedWrap.height - originalWrap.height) <= 0.5
        else { return false }
        guard var compact = row.data.request else { return false }
        compact.body = "Allow this command?"
        let cardRow = SessionModel(row.data)
        let card = NSHostingController(
            rootView: RequestCard(row: cardRow, store: store, request: compact))
        let proposal = CGSize(width: 1200, height: 2000)
        let shortSize = card.sizeThatFits(in: proposal)
        guard shortSize.width > 0, shortSize.width < 800 else { return false }
        compact.body = String(repeating: "A long request must wrap within the window. ", count: 50)
        card.rootView = RequestCard(row: cardRow, store: store, request: compact)
        let longSize = card.sizeThatFits(in: proposal)
        guard longSize.width <= proposal.width, longSize.height > shortSize.height
        else { return false }
        let keyboard = MonitorStore(context: nil, emit: { _, _, _ in false })
        keyboard.focus.target = .compose("keyboard-fixture")
        let editor = NSTextView(frame: .zero)
        for modifier: UInt64 in [1 << 17, 1 << 18, 1 << 19] {
            editor.string = "firstsecond"
            editor.setSelectedRange(NSRange(location: 5, length: 0))
            guard keyboard.key(36, modifier, "\r", editor: editor),
                editor.string == "first\nsecond", editor.selectedRange().location == 6
            else { return false }
            editor.string = "abXYcd"
            editor.setSelectedRange(NSRange(location: 2, length: 2))
            guard keyboard.key(76, modifier, "\r", editor: editor), editor.string == "ab\ncd"
            else { return false }
        }
        guard
            let questionRow = store.rows.first(where: {
                $0.data.request?.interaction.questions.contains(where: { $0.freeform && !$0.secret }
                ) == true
            }),
            let question = questionRow.data.request?.interaction.questions.first(where: {
                $0.freeform && !$0.secret
            })
        else { return false }
        let answer = SessionModel(questionRow.data)
        keyboard.rows = [answer]
        keyboard.focus.target = .input(answer.id, question.id)
        for modifier: UInt64 in [1 << 17, 1 << 18, 1 << 19] {
            editor.string = "firstsecond"
            editor.setSelectedRange(NSRange(location: 5, length: 0))
            guard keyboard.key(36, modifier, "\r", editor: editor),
                editor.string == "first\nsecond"
            else { return false }
        }
        answer.custom[question.id] = "first\nsecond"
        guard keyboard.key(36, 0, "\r", editor: editor),
            answer.answers[question.id] == "first\nsecond", editor.string == "first\nsecond"
        else { return false }
        guard let choice = question.choices.last else { return false }
        keyboard.focus.target = .choice(answer.id, question.id, choice.label)
        guard keyboard.key(36, 0, "\r", editor: nil),
            answer.answers[question.id] == choice.label, keyboard.error == nil,
            answer.responseTarget == nil
        else { return false }
        // The rejected fixture callback marks an error only if a command was
        // attempted. Enter on Send answer must attempt that command, unlike a choice.
        keyboard.focus.target = .submit(answer.id)
        guard keyboard.key(36, 0, "\r", editor: nil), keyboard.error != nil else { return false }
        keyboard.error = nil
        keyboard.focus.target = .header(answer.id)
        let wasExpanded = answer.expanded
        guard keyboard.key(36, 0, "\r", editor: nil), keyboard.chat == nil,
            answer.expanded != wasExpanded
        else { return false }
        keyboard.focus.target = .chat(answer.id)
        guard keyboard.key(36, 0, "\r", editor: nil), keyboard.chat === answer else { return false }
        keyboard.leaveChat()
        guard answer.expanded != wasExpanded else { return false }
        keyboard.error = nil
        keyboard.focus.target = .application(answer.id)
        guard keyboard.key(36, 0, "\r", editor: nil), keyboard.error != nil else { return false }
        keyboard.error = nil
        keyboard.focus.target = .destination(answer.id)
        guard keyboard.key(36, 0, "\r", editor: nil), keyboard.error != nil else { return false }
        let qr = PairingModel("https://monitor-preview.example/#pair=synthetic-demo")
        guard let pattern = qr.pattern, pattern.side > 0, pattern.modules.contains(true),
            pattern.modules.contains(false)
        else { return false }
        let doc = MarkdownModel(
            "# Heading\n\n**Bold** and [link](https://example.com)\n\n| Name | Value |\n| --- | ---: |\n| Sample | 42 |\n\n```rust\nlet value = 42;\n```\n"
        )
        guard doc.blocks.contains(where: { $0.table }), doc.blocks.contains(where: { $0.code }),
            doc.blocks.flatMap(\.runs).contains(where: { $0.heading == 1 }),
            doc.blocks.flatMap(\.runs).contains(where: { $0.link == "https://example.com" })
        else { return false }
        let list = MarkdownModel(
            "9. Parent item\n\n   ```rust\n   let value = 42;\n   ```\n\n   Continuation paragraph.\n\n   > Nested quote\n\n   | Name | Value |\n   | --- | --- |\n   | A | B |\n\n   1. Nested item\n\n      ```text\n      nested code\n      ```\n\n10. Next item\n\nOutside list."
        )
        guard let parent = list.blocks.first(where: { $0.marker == "9. " }),
            let code = list.blocks.first(where: { $0.code }),
            let table = list.blocks.first(where: { $0.table }),
            let continuation = list.blocks.first(where: {
                $0.runs.contains(where: { $0.text.contains("Continuation paragraph") })
            }),
            let nestedCode = list.blocks.last(where: { $0.code }),
            let next = list.blocks.first(where: { $0.marker == "10. " }),
            let outside = list.blocks.last,
            parent.contentInset > parent.markerWidth,
            code.contentInset == parent.contentInset,
            table.contentInset == parent.contentInset,
            continuation.contentInset == parent.contentInset,
            nestedCode.contentInset > code.contentInset,
            next.markerWidth > parent.markerWidth,
            outside.contentInset == 0
        else { return false }
        row.draft = "Draft survives updates"
        row.expanded = false
        if ProcessInfo.processInfo.environment["ENGI_AIRPLANE_SWIFTUI_SCREENSHOT"] != nil,
            let working = store.rows.first(where: { $0.data.status == "working" })
        {
            working.showHistory = true
            working.recentStartID = working.conversation.first?.id
            working.data.history = HistoryData(
                messages: [
                    .init(id: "earlier-1", text: "Earlier agent update.", images: []),
                    .init(
                        id: "earlier-2", text: "Another update before the current report.",
                        images: []),
                ], loading: false, exhausted: true, error: nil)
        }
        host.verification = (row, store.snapshots)
        return true
    }
    guard let (original, previous) = host.verification, original === row,
        store.snapshots > previous,
        row.draft == "Draft survives updates", !row.expanded
    else { return false }
    guard let request = row.data.request, let action = request.interaction.actions.first else {
        return false
    }
    let view = host.view
    if let path = ProcessInfo.processInfo.environment["ENGI_AIRPLANE_SWIFTUI_SCREENSHOT"],
        let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds)
    {
        view.cacheDisplay(in: view.bounds, to: bitmap)
        try? bitmap.representation(using: .png, properties: [:])?.write(
            to: URL(fileURLWithPath: path))
    }
    return store.send([
        "type": "respond", "session": row.id, "context": request.context, "action": action.id,
    ])
}
