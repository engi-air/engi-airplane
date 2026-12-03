import AppKit
import SwiftUI

@MainActor private final class AutoAllowRecorder {
    var last: [String: Any] = [:]
}

@MainActor func verifyAutoAllowControls(sample: SessionData) -> Bool {
    var data = sample
    guard var request = data.request else { return false }
    request.interaction.questions = []
    request.interaction.actions = [
        .init(id: "allow", label: "Allow once", detail: ""),
        .init(id: "deny", label: "Deny", detail: ""),
    ]
    request.autoAllowContext = "synthetic-auto-context"
    request.busy = false
    data.request = request
    data.live = true
    data.canAutoAllow = true
    data.autoAllow = [.init(id: "allow?", question: "Allow?")]
    let row = SessionModel(data)
    let recorder = AutoAllowRecorder()
    let store = MonitorStore(
        context: Unmanaged.passUnretained(recorder).toOpaque(),
        emit: { context, bytes, count in
            MainActor.assumeIsolated {
                guard let context, let bytes,
                    let command = try? JSONSerialization.jsonObject(
                        with: Data(bytes: bytes, count: count)) as? [String: Any]
                else { return false }
                Unmanaged<AutoAllowRecorder>.fromOpaque(context).takeUnretainedValue().last =
                    command
                return true
            }
        })
    store.rows = [row]
    store.activate(.autoAllow(row.id))
    guard row.autoAllow else { return false }
    store.respond(row, action: "allow")
    guard recorder.last["type"] as? String == "rememberAutoAllow",
        recorder.last["context"] as? String == request.autoAllowContext
    else { return false }
    row.responseTarget = nil
    store.respond(row, action: "deny")
    guard recorder.last["type"] as? String == "respond",
        recorder.last["action"] as? String == "deny"
    else { return false }
    data.request?.context += "-next"
    row.apply(data)
    guard !row.autoAllow else { return false }
    let settings = NSHostingController(rootView: AutoAllowSettings(row: row, store: store))
    let size = settings.sizeThatFits(in: CGSize(width: 436, height: 500))
    if let path = ProcessInfo.processInfo.environment["ENGI_AIRPLANE_SWIFTUI_SCREENSHOT"],
        let request = row.data.request
    {
        let preview = NSHostingController(
            rootView: VStack(alignment: .leading, spacing: 14) {
                AutoAllowSettings(row: row, store: store)
                RequestCard(row: row, store: store, request: request)
            }.padding(12).frame(width: 460).background(rgb(0x14151c)).preferredColorScheme(.dark))
        let view = preview.view
        view.frame = NSRect(
            origin: .zero, size: preview.sizeThatFits(in: CGSize(width: 460, height: 900)))
        view.layoutSubtreeIfNeeded()
        if let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds) {
            view.cacheDisplay(in: view.bounds, to: bitmap)
            try? bitmap.representation(using: .png, properties: [:])?.write(
                to: URL(fileURLWithPath: path + "-auto-allow.png"))
        }
    }
    return size.width <= 437 && size.height <= 230
}
