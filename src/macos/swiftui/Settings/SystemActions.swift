import AppKit
import SwiftUI

@MainActor func pasteboardCopy(_ value: String) {
    NSPasteboard.general.clearContents()
    NSPasteboard.general.setString(value, forType: .string)
}

@MainActor func openLink(_ store: MonitorStore, _ url: String) {
    store.send(["type": "openUrl", "url": url])
}
