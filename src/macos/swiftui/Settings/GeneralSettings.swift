import AppKit
import SwiftUI

struct GeneralSettings: View {
    @ObservedObject var store: MonitorStore
    let data: SettingsData
    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            Toggle(
                isOn: Binding(
                    get: { data.login == "Enabled" || data.login == "RequiresApproval" },
                    set: { preference("login", $0) })
            ) {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Launch at login").fontWeight(.semibold)
                    Text("Open Engi AIR plane automatically").foregroundStyle(dim)
                }
            }.disabled(data.login == "Unavailable")
            if data.login == "RequiresApproval" {
                FocusButton("Open Login Items settings") {
                    store.send(["type": "preference", "name": "loginSettings"])
                }.buttonStyle(GlassButtonStyle())
            }
            Divider()
            Toggle(isOn: Binding(get: { data.animation }, set: { preference("animation", $0) })) {
                VStack(alignment: .leading, spacing: 4) {
                    Text("Menu bar animation").fontWeight(.semibold)
                    Text("Animate the eyes while an agent is working").foregroundStyle(dim)
                }
            }
            Divider()
            HStack {
                Text("Keyboard shortcut").fontWeight(.semibold)
                Spacer()
                FocusButton(
                    store.recordingShortcut
                        ? "Press a shortcut…" : data.shortcutLabel ?? "Record shortcut"
                ) {
                    store.recordingShortcut = true
                    NSApp.keyWindow?.makeFirstResponder(nil)
                }.buttonStyle(GlassButtonStyle())
                FocusButton {
                    store.recordingShortcut = false
                    store.send(["type": "preference", "name": "shortcutClear"])
                } label: {
                    Image(systemName: "xmark")
                }.buttonStyle(IconButtonStyle())
            }
            Text("Open the sessions menu from any app").foregroundStyle(dim)
            if store.recordingShortcut {
                Text("Use Command, Option or Control with a key. Escape cancels.").foregroundStyle(
                    dim)
            }
        }.font(.system(size: 12)).padding(.top, 8)
    }

    private func preference(_ name: String, _ value: Bool) {
        store.send(["type": "preference", "name": name, "enabled": value])
    }
}
