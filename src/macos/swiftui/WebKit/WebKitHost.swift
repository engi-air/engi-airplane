import AppKit
import WebKit

/// Presentation-only host. It has no HTTP listener, credentials or agent access.
@MainActor
final class WebKitHost: NSObject, WKScriptMessageHandler, WKNavigationDelegate, WKURLSchemeHandler {
    var context: UnsafeMutableRawPointer?
    var emit: EmitCommand?
    var image: LoadImage?
    var view: WebKitSurface!
    var web: WKWebView!
    var outsideLocal: Any?
    var outsideGlobal: Any?
    var transient = false
    var syncingSurface = false
    var windowControlGeometry: [String: Double] = [:]
    var statusItemFrame: NSRect?
    var state: [String: Any]
    var presentation: [String: Any] = [:]
    var configuration: [String: Any] = [:]
    var applicationMenuModel: [String: Any] = [:]
    lazy var applicationMenu = ApplicationMenu(host: self)
    var ready = false
    var sized = false
    var closed = false
    var recordingShortcut = false
    var height: Double = 800
    var loadID = UUID().uuidString
    let directory: URL
    static let files = [
        "index.html", "monitor.css", "monitor.js", "settings.js", "remote.css", "native.css",
        "native.js",
        "components/script-options.js", "components/terminal.js", "vendor/xterm.js",
        "vendor/xterm.css", "vendor/addon-fit.js",
        "vendor/xterm.LICENSE", "vendor/addon-fit.LICENSE",
        "components/session-header.js",
        "components/session-content.js",
        "components/chat.js",
        "components/session-summary.js",
        "components/pull-request-view.js",
        "components/run.js",
        "components/diff-dialog.js", "vendor/pierre-diffs.js", "vendor/pierre-diffs.LICENSE",
        "components/agent.js",
        "components/linear.js",
        "components/right-panel.js",
        "components/core.js",
        "components/model.js",
        "components/message.js",
        "components/composer.js",
        "components/approval.js",
        "components/pull-request.js",
        "components/overview.js",
        "components/repository.js",
        "components/session.js",
        "components/usage.js",
    ]

    init(
        context: UnsafeMutableRawPointer?, emit: @escaping EmitCommand, image: @escaping LoadImage,
        directory: String, initial: [String: Any]
    ) {
        self.context = context
        self.emit = emit
        self.image = image
        self.directory = URL(fileURLWithPath: directory, isDirectory: true)
        state = initial
        super.init()
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .default()
        if let data = UserDefaults.standard.data(forKey: "recentLaunchers.v1"),
            let entries = try? JSONSerialization.jsonObject(with: data) as? [Any],
            let encoded = try? JSONSerialization.data(withJSONObject: entries),
            let json = String(data: encoded, encoding: .utf8)
        {
            config.userContentController.addUserScript(WKUserScript(
                source: "window.EngiSavedRecentLaunchers = \(json);",
                injectionTime: .atDocumentStart, forMainFrameOnly: true))
        }
        config.setURLSchemeHandler(self, forURLScheme: "engi-resource")
        config.userContentController.add(self, name: "monitor")
        web = WKWebView(frame: NSRect(x: 0, y: 0, width: 460, height: 800), configuration: config)
        web.setValue(false, forKey: "drawsBackground")
        web.navigationDelegate = self
        web.autoresizingMask = [.width, .height]
        view = WebKitSurface(frame: web.frame)
        view.autoresizingMask = [.width, .height]
        view.addSubview(web)
        view.host = self
        load()
    }
    func load() {
        ready = false
        sized = false
        loadID = UUID().uuidString
        web.load(
            URLRequest(
                url: URL(string: "engi-resource://ui/index.html?native=\(loadID)")!,
                cachePolicy: .reloadIgnoringLocalCacheData))
    }
    func send(_ value: [String: Any]) {
        guard let emit, let bytes = try? JSONSerialization.data(withJSONObject: value) else {
            return
        }
        _ = bytes.withUnsafeBytes { raw in
            emit(context, raw.bindMemory(to: UInt8.self).baseAddress, bytes.count)
        }
    }
    func javascript(_ function: String, _ value: Any) {
        guard ready, !closed else { return }
        web.callAsyncJavaScript(
            "window.EngiNative.\(function)(value)", arguments: ["value": value], in: nil, in: .page
        ) { _ in }
    }
    func update(_ value: [String: Any]) {
        if value["reply"] != nil {
            javascript("reply", value)
            return
        }
        let previousReload = state["frontendReload"] as? UInt64 ?? 0
        let previousAssets = state["frontendAssets"] as? String ?? ""
        if value["delta"] as? Bool == true {
            var rows = state["sessions"] as? [[String: Any]] ?? []
            for change in value["sessions"] as? [[String: Any]] ?? [] {
                guard let id = change["id"] as? String,
                    let fields = change["fields"] as? [String: Any]
                else { continue }
                if let index = rows.firstIndex(where: { $0["id"] as? String == id }) {
                    rows[index].merge(fields) { _, new in new }
                } else {
                    var row = fields
                    row["id"] = id
                    rows.append(row)
                }
            }
            if let order = value["order"] as? [String] {
                rows = order.compactMap { id in rows.first { $0["id"] as? String == id } }
            }
            state["sessions"] = rows
            for (key, field) in value where !["delta", "order", "sessions"].contains(key) {
                state[key] = field
            }
        } else {
            state = value
        }
        if (state["frontendReload"] as? UInt64 ?? 0) != previousReload
            || (state["frontendAssets"] as? String ?? "") != previousAssets
        {
            load()
            return
        }
        // Normal updates cross into JavaScript as sparse deltas, never a full
        // replacement. The local checkpoint is retained solely for page reload.
        javascript("update", value)
    }
    func userContentController(
        _ controller: WKUserContentController, didReceive message: WKScriptMessage
    ) {
        guard !closed, message.frameInfo.isMainFrame, message.frameInfo.securityOrigin.host == "ui",
            let body = message.body as? [String: Any]
        else { return }
        if body["native"] as? String == "update-check-result", let result = body["value"] as? [String: Any] {
            applicationMenu.showUpdateResult(result)
            return
        }
        if body["native"] as? String == "application-menu", let model = body["value"] as? [String: Any] {
            applicationMenuModel = model
            applicationMenu.update(model)
            return
        }
        if body["native"] as? String == "ready" {
            ready = true
            let initialConfiguration = configuration
            configuration.removeValue(forKey: "focusSession")
            javascript("configure", initialConfiguration)
            javascript("restore", presentation)
            javascript("update", state)
            return
        }
        if body["native"] as? String == "recent-launchers",
            let entries = body["value"] as? [Any], entries.count <= 50,
            let data = try? JSONSerialization.data(withJSONObject: entries), data.count <= 1024 * 1024
        {
            UserDefaults.standard.set(data, forKey: "recentLaunchers.v1")
            UserDefaults.standard.synchronize()
            return
        }
        if body["native"] as? String == "window-drag" {
            guard !transient, let window = web.window,
                window.styleMask.contains(.fullSizeContentView),
                let event = NSApp.currentEvent, event.type == .leftMouseDown,
                event.window === window
            else { return }
            if event.clickCount == 2 {
                window.performZoom(nil)
            } else {
                window.performDrag(with: event)
            }
            return
        }
        if body["native"] as? String == "presentation", let value = body["value"] as? [String: Any]
        {
            presentation = value
            return
        }
        if let event = body["event"] as? [String: Any] {
            if event["type"] as? String == "shortcut-record" {
                recordingShortcut = true
                javascript("reply", ["reply": body["id"] ?? "", "value": true])
                return
            }
            if event["type"] as? String == "size", let value = event["height"] as? Double {
                height = value
                sized = event["ready"] as? Bool != false
            }
            if event["type"] as? String == "copy", let text = event["text"] as? String {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(text, forType: .string)
                javascript("reply", ["reply": body["id"] ?? "", "value": true])
                return
            }
            if event["type"] as? String == "clipboard-images" {
                var images: [String] = []
                if let objects = NSPasteboard.general.readObjects(
                    forClasses: [NSImage.self], options: nil) as? [NSImage]
                {
                    guard objects.count <= 4 else {
                        javascript(
                            "reply", ["reply": body["id"] ?? "", "error": "Attach up to 4 images."])
                        return
                    }
                    var totalBytes = 0
                    for image in objects {
                        if let tiff = image.tiffRepresentation,
                            let bitmap = NSBitmapImageRep(data: tiff),
                            let png = bitmap.representation(using: .png, properties: [:])
                        {
                            totalBytes += png.count
                            guard totalBytes <= 4 * 1024 * 1024 else {
                                javascript(
                                    "reply",
                                    [
                                        "reply": body["id"] ?? "",
                                        "error": "Images must total at most 4 MB.",
                                    ])
                                return
                            }
                            images.append("data:image/png;base64," + png.base64EncodedString())
                        }
                    }
                }
                javascript("reply", ["reply": body["id"] ?? "", "value": images])
                return
            }
            if event["type"] as? String == "clipboard" {
                javascript(
                    "reply",
                    [
                        "reply": body["id"] ?? "",
                        "value": NSPasteboard.general.string(forType: .string) ?? "",
                    ])
                return
            }
        }
        send(body)
    }
    func stopOutsideTracking() {
        if let outsideLocal { NSEvent.removeMonitor(outsideLocal) }
        if let outsideGlobal { NSEvent.removeMonitor(outsideGlobal) }
        outsideLocal = nil
        outsideGlobal = nil
    }
    func outsideClick(_ event: NSEvent) {
        guard transient, !closed, let window = web.window, window.isVisible else { return }
        let point =
            event.window.map { $0.convertPoint(toScreen: event.locationInWindow) }
            ?? NSEvent.mouseLocation
        // The status button handles its own toggle. Global events can have no
        // window, so checking only the event window's level races with opening.
        if statusItemFrame?.contains(point) == true { return }
        if !window.frame.contains(point) {
            send(["id": UUID().uuidString, "event": ["type": "close"]])
        }
    }
    func syncOutsideTracking() {
        if !transient {
            stopOutsideTracking()
            return
        }
        if outsideLocal == nil {
            outsideLocal = NSEvent.addLocalMonitorForEvents(matching: [
                .leftMouseDown, .rightMouseDown,
            ]) { [weak self] event in
                self?.outsideClick(event)
                return event
            }
        }
        if outsideGlobal == nil {
            outsideGlobal = NSEvent.addGlobalMonitorForEvents(matching: [
                .leftMouseDown, .rightMouseDown,
            ]) { [weak self] event in
                self?.outsideClick(event)
            }
        }
    }
    func syncSurface() {
        guard !closed, !syncingSurface, let view, let web else { return }
        syncingSurface = true
        defer { syncingSurface = false }
        web.frame = view.bounds
        syncWindowControls()
        if configuration["detached"] as? Bool == true, web.window != nil { applicationMenu.install() }
    }

    private func syncWindowControls() {
        guard let window = web.window,
            window.styleMask.contains(.titled),
            window.styleMask.contains(.fullSizeContentView)
        else {
            windowControlGeometry = [:]
            return
        }
        let buttons = [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton]
            .compactMap { window.standardWindowButton($0) }
        let rectangles = buttons.map { web.convert($0.bounds, from: $0) }
        guard let right = rectangles.map(\.maxX).max(), let first = rectangles.first else { return }
        let geometry = [
            "windowControlsInset": Double(right + 12),
            "windowControlsCenterY": Double(first.midY),
        ]
        guard geometry != windowControlGeometry else { return }
        windowControlGeometry = geometry
        configure(geometry.mapValues { $0 as Any })
    }

    func configure(_ value: [String: Any]) {
        if value.keys.contains("statusItemFrame") {
            if let frame = value["statusItemFrame"] as? [String: Double],
                let x = frame["x"], let y = frame["y"],
                let width = frame["width"], let height = frame["height"],
                [x, y, width, height].allSatisfy({ $0.isFinite }),
                width > 0, height > 0
            {
                statusItemFrame = NSRect(x: x, y: y, width: width, height: height)
            } else {
                statusItemFrame = nil
            }
        }
        if let transient = value["transient"] as? Bool {
            self.transient = transient
            syncOutsideTracking()
        }
        if let detached = value["detached"] as? Bool {
            if detached { applicationMenu.install() } else { applicationMenu.uninstall() }
        }
        // A focus request is a one-shot command, not a preference to replay on reload.
        configuration.merge(value.filter { $0.key != "focusSession" || !self.ready }) { _, new in new }
        if ready { configuration.removeValue(forKey: "focusSession") }
        if let saved = value["presentation"] as? [String: Any] {
            presentation = saved
            javascript("restore", saved)
        }
        javascript("configure", value)
    }
    func webView(
        _ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping @MainActor @Sendable (WKNavigationActionPolicy) -> Void
    ) {
        let url = navigationAction.request.url
        if url?.scheme == "engi-resource", url?.host == "ui",
            navigationAction.targetFrame?.isMainFrame != false
        {
            decisionHandler(.allow)
        } else {
            if let url {
                send([
                    "id": UUID().uuidString, "event": ["type": "link", "url": url.absoluteString],
                ])
            }
            decisionHandler(.cancel)
        }
    }
    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) { if !closed { load() } }
    func webView(_ webView: WKWebView, start urlSchemeTask: any WKURLSchemeTask) {
        guard !closed, let url = urlSchemeTask.request.url, url.host == "ui" else {
            urlSchemeTask.didFailWithError(NSError(domain: "MonitorAsset", code: 404))
            return
        }
        var data: Data?
        var mime = "text/plain"
        let path = url.path
        if path.hasPrefix("/api/image/") || path.hasPrefix("/api/application/") {
            let parts = path.split(separator: "/")
            func decode(_ value: Substring) -> String? {
                var encoded = String(value).replacingOccurrences(of: "-", with: "+")
                    .replacingOccurrences(of: "_", with: "/")
                encoded += String(repeating: "=", count: (4 - encoded.count % 4) % 4)
                return Data(base64Encoded: encoded).flatMap { String(data: $0, encoding: .utf8) }
            }
            let key: [String: String]? =
                parts.count == 4
                ? decode(parts[2]).flatMap { session in
                    decode(parts[3]).map { ["session": session, "image": $0] }
                } : parts.count == 3 ? decode(parts[2]).map { ["application": $0] } : nil
            if let key, let image,
                let query = try? JSONSerialization.data(withJSONObject: key)
            {
                func loadImage() -> NSImage? {
                    let pointer = query.withUnsafeBytes {
                        image(context, $0.bindMemory(to: UInt8.self).baseAddress, query.count)
                    }
                    return pointer.map { Unmanaged<NSImage>.fromOpaque($0).takeRetainedValue() }
                }
                if let application = key["application"] {
                    data = ApplicationIconCache.shared.png(for: application, load: loadImage)
                } else if let native = loadImage() {
                    data = native.tiffRepresentation.flatMap {
                        NSBitmapImageRep(data: $0)?.representation(using: .png, properties: [:])
                    }
                }
                mime = "image/png"
            }
        } else {
            let name = String(path.dropFirst())
            if Self.files.contains(name) {
                data = try? Data(contentsOf: directory.appendingPathComponent(name))
            }
            mime =
                name.hasSuffix(".js")
                ? "application/javascript" : name.hasSuffix(".css") ? "text/css" : "text/html"
            if name == "index.html",
                let source = data.flatMap({ String(data: $0, encoding: .utf8) }),
                let start = source.range(of: "<script>\n(() =>")
            {
                var prefix = source[..<start.lowerBound].replacingOccurrences(
                    of: "img-src data:", with: "img-src 'self' data:")
                for name in Self.files where name != "index.html" {
                    let pattern =
                        "((?:href|src)=\")(" + NSRegularExpression.escapedPattern(for: name)
                        + ")(?:\\?[^\"]*)?(\")"
                    prefix = prefix.replacingOccurrences(
                        of: pattern, with: "$1$2?native=\(loadID)$3", options: .regularExpression)
                }
                data = Data(
                    (prefix
                        + "<link rel=\"stylesheet\" href=\"remote.css?native=\(loadID)\"><link rel=\"stylesheet\" href=\"native.css?native=\(loadID)\"><script src=\"native.js?native=\(loadID)\"></script></body></html>")
                        .utf8)
            }
        }
        guard let data, data.count <= 64 * 1024 * 1024 else {
            urlSchemeTask.didFailWithError(NSError(domain: "MonitorAsset", code: 404))
            return
        }
        urlSchemeTask.didReceive(
            URLResponse(
                url: url, mimeType: mime, expectedContentLength: data.count,
                textEncodingName: mime.hasPrefix("image/") ? nil : "utf-8"))
        urlSchemeTask.didReceive(data)
        urlSchemeTask.didFinish()
    }
    func webView(_ webView: WKWebView, stop urlSchemeTask: any WKURLSchemeTask) {}
    func dispose() {
        applicationMenu.uninstall()
        closed = true
        stopOutsideTracking()
        web.stopLoading()
        web.navigationDelegate = nil
        web.configuration.userContentController.removeScriptMessageHandler(forName: "monitor")
        web.removeFromSuperview()
        view.host = nil
        view.removeFromSuperview()
        emit = nil
        image = nil
        context = nil
        web = nil
        view = nil
    }
}
