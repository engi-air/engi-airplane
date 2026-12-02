import AppKit
import SwiftUI

@MainActor final class MonitorStore: ObservableObject {
    @Published var chat: SessionModel?
    var listReading: ListReadingState?
    @Published var showSettings = false
    @Published var settingsTab = 0
    @Published var settings: SettingsData?
    @Published var web: WebData?
    @Published var webBusy = false
    @Published var recordingShortcut = false
    @Published var rows: [SessionModel] = []
    @Published var repositoryAction: RepositoryOperation?
    @Published var repositoryEntries: [RepositoryEntry] = []
    var visibleRepositoryEntries: [RepositoryEntry] {
        let words = query.split(whereSeparator: { $0.isWhitespace }).map(String.init)
        return repositoryEntries.filter { entry in
            let haystack =
                ([entry.title, entry.repositoryName, entry.directory ?? "", entry.branch ?? ""]
                + entry.pullRequests.flatMap { [String($0.number), $0.title, $0.base] }).joined(
                    separator: " ")
            return words.allSatisfy { haystack.localizedStandardContains($0) }
        }
    }
    @Published var error: String?
    let summary = SummaryModel()
    let focus = FocusModel()
    let footer = FooterModel()
    @Published var query = "" { didSet { refreshSummary() } }
    @Published var detached = false
    var presentation = Presentation()
    private var icons: [String: NSImage] = [:]
    private var images: [String: NSImage] = [:]
    var imageLoader: LoadImage?
    var fixture = false
    private var telegramAutoOpen = false
    private var telegramPreviousLink: String?
    var embedded = false
    var projectIcon: NSImage?
    private var pendingFocus: String?
    var visibleRows: [SessionModel] {
        rows.filter { query.isEmpty || $0.data.title.localizedStandardContains(query) }
    }

    func image(_ id: String) -> NSImage? {
        if let image = images[id] { return image }
        guard let imageLoader else { return nil }
        let bytes = Array(id.utf8)
        guard
            let pointer = bytes.withUnsafeBufferPointer({
                imageLoader(context, $0.baseAddress, $0.count)
            })
        else { return nil }
        let image = Unmanaged<NSImage>.fromOpaque(pointer).takeRetainedValue()
        images[id] = image
        return image
    }

    func icon(_ path: String?) -> NSImage? {
        guard let path else { return nil }
        if let icon = icons[path] { return icon }
        let icon = NSWorkspace.shared.icon(forFile: path)
        icons[path] = icon
        return icon
    }

    func restore(_ value: Presentation) {
        presentation = value
        for row in rows {
            row.restore(value)
        }
    }

    func save() -> Presentation {
        var result = Presentation()
        for row in rows {
            if !row.draft.isEmpty { result.drafts[row.id] = row.draft }
            if let request = row.data.request {
                result.contexts[row.id] = request.context
                result.answers[row.id] = row.answers
                result.custom?[row.id] = row.custom
            }
            if let id = row.sendID { result.sendIDs?[row.id] = id }
        }
        return result
    }

    func focusSession(_ key: String) {
        guard let row = rows.first(where: { $0.id == key }) else {
            pendingFocus = key
            return
        }
        pendingFocus = nil
        if let chat, chat.id != key {
            leaveChat()
            enterChat(row)
        }
        row.expanded = true
        focus.reveal = key
        focus.target =
            targets.first(where: { target in
                switch target {
                case .action(let id, _), .choice(let id, _, _), .input(let id, _), .submit(let id):
                    return id == key
                default: return false
                }
            }) ?? .header(key)
    }
    private(set) var revision: UInt64 = 0
    private(set) var snapshots = 0
    var decodeFailures = 0
    private var identities: [String: SessionModel] = [:]
    var context: UnsafeMutableRawPointer?
    var emit: EmitCommand?
    init(context: UnsafeMutableRawPointer?, emit: @escaping EmitCommand) {
        self.context = context
        self.emit = emit
    }

    func apply(_ snapshot: Snapshot) {
        guard snapshot.revision >= revision else { return }
        revision = snapshot.revision
        snapshots += 1
        var next: [SessionModel] = []
        for data in snapshot.sessions {
            let row = identities[data.id] ?? SessionModel(data)
            if identities[data.id] == nil {
                row.restore(presentation)
            }
            identities[data.id] = row
            row.apply(data)
            next.append(row)
        }
        if rows.map(\.id) != next.map(\.id) { rows = next }
        let ids = Set(next.map(\.id))
        identities = identities.filter { ids.contains($0.key) }
        if let chat, !ids.contains(chat.id) { leaveChat() }
        refreshSummary()
        if summary.version != snapshot.version { summary.version = snapshot.version }
        if summary.available != snapshot.versions.available {
            summary.available = snapshot.versions.available
        }
        if summary.checked != (snapshot.versions.checkedAt != nil) {
            summary.checked = snapshot.versions.checkedAt != nil
        }
        if repositoryEntries != (snapshot.repositoryEntries ?? []) {
            repositoryEntries = snapshot.repositoryEntries ?? []
        }
        if repositoryAction != snapshot.repositoryAction {
            repositoryAction = snapshot.repositoryAction
        }
        setSettings(snapshot.settings)
        if let value = snapshot.web, web != value { web = value }
        if let busy = snapshot.webBusy, webBusy != busy { webBusy = busy }
        if footer.usage != snapshot.usage { footer.usage = snapshot.usage }
        if footer.resets != snapshot.resets { footer.resets = snapshot.resets }
        let liveImageIDs = Set(
            (snapshot.sessions.flatMap(\.allImages)
                + (snapshot.repositoryEntries ?? []).flatMap {
                    $0.history?.messages.flatMap(\.images) ?? []
                }).map(\.id))
        images = images.filter { liveImageIDs.contains($0.key) }
        if let target = focus.target, !targets.contains(target) { focus.target = nil }
        if let key = pendingFocus, rows.contains(where: { $0.id == key }) { focusSession(key) }
        if snapshots == 1, let request = rows.first(where: { $0.data.request != nil }) {
            focusSession(request.id)
        }
        if error != snapshot.error { error = snapshot.error }
    }

    func refreshSummary() {
        let text = ["waiting", "working", "finished", "idle"].compactMap { status -> String? in
            let count = visibleRows.filter { $0.data.status == status }.count
            return count == 0 ? nil : "\(count) \(status == "waiting" ? "waiting for you":status)"
        }.joined(separator: " · ")
        if summary.text != text { summary.text = text }
    }

    func applyDelta(_ fields: [String: Field]) throws {
        if let value = fields["repositoryAction"] {
            repositoryAction = try value.decode(RepositoryOperation?.self)
        }
        if let value = fields["repositoryEntries"] {
            let next = try value.decode([RepositoryEntry].self)
            if repositoryEntries != next { repositoryEntries = next }
        }
        if let value = fields["settings"] {
            let next = try value.decode(SettingsData.self)
            setSettings(next)
        }
        if let value = fields["web"] {
            let next = try value.decode(WebData?.self)
            if web != next { web = next }
        }
        if let value = fields["webBusy"] {
            let next = try value.decode(Bool.self)
            if webBusy != next { webBusy = next }
        }

        let nextRevision = try fields["revision"]!.decode(UInt64.self)
        guard nextRevision >= revision else { return }
        let changes = try fields["sessions"]!.decode([RowDelta].self)
        for change in changes {
            if let row = identities[change.id] {
                var data = row.data
                try data.patch(change.fields)
                row.apply(data)
            } else {
                let data = try Field.object(change.fields).decode(SessionData.self)
                let row = SessionModel(data)
                row.restore(presentation)
                identities[data.id] = row
            }
        }
        if let order = fields["order"] {
            let ids = try order.decode([String].self)
            guard ids.allSatisfy({ identities[$0] != nil }) else {
                throw NSError(
                    domain: "SwiftUIProjection", code: 1,
                    userInfo: [NSLocalizedDescriptionKey: "Missing session in ordered state"])
            }
            let next = ids.compactMap { identities[$0] }
            if rows.map(\.id) != ids { rows = next }
            let retained = Set(ids)
            identities = identities.filter { retained.contains($0.key) }
            if let chat, !retained.contains(chat.id) { leaveChat() }
        }
        if let value = fields["version"] { summary.version = try value.decode(String.self) }
        if let value = fields["versions"] {
            let versions = try value.decode(VersionsData.self)
            summary.available = versions.available
            summary.checked = versions.checkedAt != nil
        }
        if let value = fields["usage"] { footer.usage = try value.decode([UsageData].self) }
        if let value = fields["resets"] { footer.resets = try value.decode(ResetsData.self) }
        if let value = fields["error"] { error = try value.decode(String?.self) }
        revision = nextRevision
        snapshots += 1
        refreshSummary()
        if let target = focus.target, !targets.contains(target) { focus.target = nil }
        if let key = pendingFocus, rows.contains(where: { $0.id == key }) { focusSession(key) }
        if fields["order"] != nil || fields["repositoryEntries"] != nil
            || changes.contains(where: {
                $0.fields["images"] != nil || $0.fields["history"] != nil
                    || $0.fields["recentMessages"] != nil
            }
            )
        {
            let referencedImages: [MediaData] = rows.flatMap { row in
                var images = row.data.allImages
                images.append(contentsOf: row.anchor?.images ?? [])
                return images
            }
            let ids = Set(
                (referencedImages
                    + repositoryEntries.flatMap { $0.history?.messages.flatMap(\.images) ?? [] })
                    .map(\.id))
            images = images.filter { ids.contains($0.key) }
        }
    }

    func setSettings(_ next: SettingsData) {
        if settings != next { settings = next }
        if telegramAutoOpen, let link = next.telegram.link, link != telegramPreviousLink {
            telegramAutoOpen = false
            send(["type": "openUrl", "url": link])
        }
    }

    @discardableResult func send(_ value: [String: Any]) -> Bool {
        guard let emit, let bytes = try? JSONSerialization.data(withJSONObject: value) else {
            return false
        }
        let accepted = bytes.withUnsafeBytes {
            emit(context, $0.bindMemory(to: UInt8.self).baseAddress, bytes.count)
        }
        if !accepted { error = "The UI command queue is busy. Try again." }
        if accepted && value["type"] as? String == "telegram" {
            if value["action"] as? String == "connect" {
                telegramAutoOpen = true
                telegramPreviousLink = settings?.telegram.link
            }
            if value["action"] as? String == "cancel" { telegramAutoOpen = false }
        }
        return accepted
    }

    func seen(_ row: SessionModel) {
        if let generation = row.data.finished {
            send(["type": "seen", "session": row.id, "generation": generation])
        }
    }
}
