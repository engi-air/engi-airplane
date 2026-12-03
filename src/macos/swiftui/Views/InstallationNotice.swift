import AppKit
import SwiftUI

struct InstallationNotice: View {
    let close: () -> Void
    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("Move Engi AIR plane to Applications").font(.system(size: 17, weight: .semibold))
            Text(
                "Drag the app to Applications in the disk image, then open the installed copy. Agent integrations will be set up automatically there."
            ).font(.system(size: 13))
            HStack {
                Spacer()
                FocusButton("OK", action: close).buttonStyle(GlassButtonStyle(primary: true))
            }
        }.padding(24).frame(width: 420)
    }
}

@_cdecl("engi_swiftui_install_notice")
@MainActor public func installationNotice() {
    let window = NSWindow(
        contentRect: NSRect(x: 0, y: 0, width: 420, height: 200), styleMask: [.titled],
        backing: .buffered, defer: false)
    window.title = "Engi AIR plane"
    window.isReleasedWhenClosed = false
    window.contentView = NSHostingView(
        rootView: InstallationNotice {
            NSApp.stopModal()
            window.orderOut(nil)
        })
    window.center()
    NSApp.activate(ignoringOtherApps: true)
    NSApp.runModal(for: window)
    window.contentView = nil
}
