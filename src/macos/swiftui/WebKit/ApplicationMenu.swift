import AppKit

/// The detached window's menu uses the same commands and availability as its web UI.
@MainActor
final class ApplicationMenu: NSObject {
    weak var host: WebKitHost?
    private var previousMenu: NSMenu?
    private var menu: NSMenu?
    private let sessionMenu = NSMenu(title: "Session")
    private let viewMenu = NSMenu(title: "View")
    private var signature = ""

    init(host: WebKitHost) {
        self.host = host
        super.init()
    }

    func install() {
        guard menu == nil, NSApp.activationPolicy() != .prohibited else { return }
        previousMenu = NSApp.mainMenu
        let main = NSMenu()
        let application = submenu("Engi AIR plane", in: main)
        add("About Engi AIR plane", "about", to: application)
        add("Check for Updates…", "updates", to: application)
        application.addItem(.separator())
        add("Settings…", "settings", key: ",", to: application)
        application.addItem(.separator())
        let services = submenu("Services", in: application)
        NSApp.servicesMenu = services
        application.addItem(.separator())
        standard("Hide Engi AIR plane", #selector(NSApplication.hide(_:)), key: "h", to: application)
        let hideOthers = standard("Hide Others", #selector(NSApplication.hideOtherApplications(_:)), key: "h", to: application)
        hideOthers.keyEquivalentModifierMask = [.command, .option]
        standard("Show All", #selector(NSApplication.unhideAllApplications(_:)), to: application)
        application.addItem(.separator())
        add("Quit Engi AIR plane", "quit", key: "q", to: application)

        let file = submenu("File", in: main)
        add("Add Repository/Folder…", "add-repository", to: file)
        // Preserve the existing responder-chain Edit menu exactly.
        if let edit = previousMenu?.items.first(where: { $0.title == "Edit" })?.submenu?.copy() as? NSMenu {
            attach(edit, title: "Edit", to: main)
        }
        attach(sessionMenu, title: "Session", to: main)
        attach(viewMenu, title: "View", to: main)
        let window = submenu("Window", in: main)
        standard("Minimize", #selector(NSWindow.performMiniaturize(_:)), key: "m", to: window)
        standard("Zoom", #selector(NSWindow.performZoom(_:)), to: window)
        window.addItem(.separator())
        add("Always on Top", "always-on-top", to: window)
        add("Attach to Menu Bar", "attach", to: window)
        window.addItem(.separator())
        standard("Bring All to Front", #selector(NSApplication.arrangeInFront(_:)), to: window)
        NSApp.windowsMenu = window
        let help = submenu("Help", in: main)
        add("Documentation", "documentation", to: help)
        NSApp.helpMenu = help
        menu = main
        NSApp.mainMenu = main
        update(host?.applicationMenuModel ?? [:])
        syncWindowLevel()
    }

    func uninstall() {
        guard let menu else { return }
        if NSApp.mainMenu === menu {
            NSApp.windowsMenu = nil
            NSApp.servicesMenu = nil
            NSApp.helpMenu = nil
            NSApp.mainMenu = previousMenu
        }
        self.menu = nil
        previousMenu = nil
        signature = ""
    }

    func update(_ model: [String: Any]) {
        guard menu != nil,
            let data = try? JSONSerialization.data(withJSONObject: model, options: [.sortedKeys]),
            let next = String(data: data, encoding: .utf8), next != signature
        else { return }
        signature = next
        populate(sessionMenu, items: model["session"] as? [[String: Any]] ?? [])
        populate(viewMenu, items: model["view"] as? [[String: Any]] ?? [])
    }

    func showUpdateResult(_ result: [String: Any]) {
        let item = menu?.items.first?.submenu?.items.first(where: { $0.representedObject as? String == "updates" })
        item?.title = "Check for Updates…"
        item?.isEnabled = true
        guard let window = host?.web.window else { return }
        let alert = NSAlert()
        let release = result["available"] as? [String: Any]
        if let error = result["error"] as? String {
            alert.messageText = "Could not check for updates"
            alert.informativeText = error
        } else if let version = release?["version"] as? String {
            alert.messageText = "Engi AIR plane \(version) is available"
            alert.informativeText = "Current version: \(result["current"] as? String ?? "")"
            alert.addButton(withTitle: "Open Release")
        } else {
            alert.messageText = "You’re up to date"
            alert.informativeText = "Engi AIR plane \(result["current"] as? String ?? "")"
        }
        alert.addButton(withTitle: "OK")
        alert.beginSheetModal(for: window) { response in
            if release != nil, response == .alertFirstButtonReturn,
                let text = release?["url"] as? String, let url = URL(string: text), url.scheme == "https"
            { NSWorkspace.shared.open(url) }
        }
    }

    private func populate(_ menu: NSMenu, items: [[String: Any]]) {
        menu.autoenablesItems = false
        menu.removeAllItems()
        for model in items {
            if model["separator"] as? Bool == true, !menu.items.isEmpty { menu.addItem(.separator()) }
            guard let title = model["title"] as? String, let id = model["id"] as? String else { continue }
            let item = add(title, id, to: menu)
            item.isEnabled = model["enabled"] as? Bool ?? true
            item.state = model["checked"] as? Bool == true ? .on : .off
            if let children = model["children"] as? [[String: Any]] {
                let child = NSMenu(title: title)
                populate(child, items: children)
                item.submenu = child
            }
        }
    }

    private func syncWindowLevel() {
        let floating = UserDefaults.standard.bool(forKey: "MonitorAlwaysOnTop")
        host?.web.window?.level = floating ? .floating : .normal
        menu?.items.first(where: { $0.title == "Window" })?.submenu?.items
            .first(where: { $0.representedObject as? String == "always-on-top" })?.state = floating ? .on : .off
    }

    @objc private func performMenuItem(_ sender: NSMenuItem) {
        guard let host, let id = sender.representedObject as? String else { return }
        switch id {
        case "about": NSApp.orderFrontStandardAboutPanel(nil)
        case "updates":
            sender.title = "Checking for Updates…"
            sender.isEnabled = false
            host.javascript("menuCommand", ["id": id])
        case "settings": host.javascript("configure", ["settings": true])
        case "attach": host.send(["id": UUID().uuidString, "event": ["type": "pin"]])
        case "always-on-top":
            UserDefaults.standard.set(!UserDefaults.standard.bool(forKey: "MonitorAlwaysOnTop"), forKey: "MonitorAlwaysOnTop")
            syncWindowLevel()
        case "add-repository":
            guard let window = host.web.window else { return }
            let panel = NSOpenPanel()
            panel.title = "Add Repository/Folder"
            panel.canChooseDirectories = true
            panel.canChooseFiles = false
            panel.allowsMultipleSelection = false
            panel.beginSheetModal(for: window) { [weak host] response in
                guard response == .OK, let path = panel.url?.path else { return }
                host?.javascript("menuCommand", ["id": "add-repository", "directory": path])
            }
        case "documentation":
            NSWorkspace.shared.open(URL(string: "https://github.com/melsomino/engi-airplane#readme")!)
        default: host.javascript("menuCommand", ["id": id])
        }
    }

    @discardableResult private func add(_ title: String, _ id: String, key: String = "", to menu: NSMenu) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: #selector(performMenuItem(_:)), keyEquivalent: key)
        item.target = self
        item.representedObject = id
        menu.addItem(item)
        return item
    }
    @discardableResult private func standard(_ title: String, _ action: Selector, key: String = "", to menu: NSMenu) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: action, keyEquivalent: key)
        menu.addItem(item)
        return item
    }
    private func attach(_ child: NSMenu, title: String, to menu: NSMenu) {
        let item = NSMenuItem(title: title, action: nil, keyEquivalent: "")
        item.submenu = child
        menu.addItem(item)
    }
    private func submenu(_ title: String, in menu: NSMenu) -> NSMenu {
        let child = NSMenu(title: title)
        attach(child, title: title, to: menu)
        return child
    }
}
