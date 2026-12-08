// Compile with the real WebKit/ApplicationMenu.swift; no window is shown.
import AppKit

@MainActor final class WebKitHost {
    let web = NSView()
    var applicationMenuModel: [String: Any] = [:]
    var commands: [[String: Any]] = []
    func javascript(_ function: String, _ value: Any) {
        commands.append(["function": function, "value": value])
    }
    func send(_ value: [String: Any]) { commands.append(value) }
}

@main struct ApplicationMenuTests {
    @MainActor static func main() {
        let app = NSApplication.shared
        _ = app.setActivationPolicy(.accessory)
        let original = NSMenu()
        let edit = NSMenu(title: "Edit")
        edit.addItem(withTitle: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        let editItem = NSMenuItem(title: "Edit", action: nil, keyEquivalent: "")
        editItem.submenu = edit
        original.addItem(editItem)
        app.mainMenu = original
        let host = WebKitHost()
        host.applicationMenuModel = [
            "session": [["id": "pin-session", "title": "Pin Session"], ["id": "resume", "title": "Resume", "enabled": false]],
            "view": [["id": "chat", "title": "Chat", "checked": true]],
        ]
        let controller = ApplicationMenu(host: host)
        controller.install()
        let menu = app.mainMenu!
        assert(menu.items.map(\.title) == ["Engi AIR plane", "File", "Edit", "Session", "View", "Window", "Help"])
        func section(_ title: String) -> NSMenu { menu.items.first { $0.title == title }!.submenu! }
        assert(section("File").items.map(\.title) == ["Add Repository/Folder…"])
        assert(section("Edit").items.map(\.title) == ["Copy"])
        assert(section("Edit").items[0].target == nil)
        assert(section("Session").items[1].isEnabled == false)
        assert(section("View").items[0].state == .on)
        assert(section("Window").items.contains { $0.title == "Attach to Menu Bar" })
        assert(!section("View").items.contains { $0.title == "Display Mode" })
        let pin = section("Session").items[0]
        _ = app.sendAction(pin.action!, to: pin.target, from: pin)
        assert((host.commands.last?["value"] as? [String: String])?["id"] == "pin-session")
        host.applicationMenuModel = ["session": [["id": "pin-session", "title": "Unpin Session"]], "view": []]
        controller.update(host.applicationMenuModel)
        assert(section("Session").items.map(\.title) == ["Unpin Session"])
        controller.uninstall()
        assert(app.mainMenu === original)
        print("Application menu tests passed.")
    }
}
