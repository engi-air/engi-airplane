import AppKit
import SwiftUI

@MainActor func verifyCodeBlockLayout() -> Bool {
    let source = """
        ```rust
        struct AccountEntry {
            info: Info,
            funding: Arc<Vec<(u32, u128)>>,
        }
        ```
        """
    let model = MarkdownModel(source)
    guard model.blocks.count == 1, model.blocks[0].code,
        model.blocks[0].runs.first?.codeLanguage == "Rust",
        model.blocks[0].runs.map(\.text).joined().contains("funding: Arc<Vec<(u32, u128)>>,")
    else { return false }
    let host = NSHostingController(rootView: MessageView(markdown: source))
    // A short height proposal must not collapse a four-line code block into
    // a truncated first line. Horizontal overflow must not alter line count.
    let full = host.sizeThatFits(in: CGSize(width: 600, height: 2000))
    for width: CGFloat in [180, 600] {
        let compressed = host.sizeThatFits(in: CGSize(width: width, height: 34))
        guard compressed.height >= 72, abs(compressed.height - full.height) <= 1 else {
            print("FAIL: code block compressed from \(full) to \(compressed)")
            return false
        }
    }
    if ProcessInfo.processInfo.environment["ENGI_AIRPLANE_SWIFTUI_SCREENSHOT"] != nil {
        let view = host.view
        view.frame = NSRect(x: 0, y: 0, width: 600, height: full.height)
        view.layoutSubtreeIfNeeded()
        if let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds) {
            view.cacheDisplay(in: view.bounds, to: bitmap)
            if let data = bitmap.representation(using: .png, properties: [:]) {
                try? data.write(to: URL(fileURLWithPath: "/tmp/engi-code-block.png"))
            }
        }
    }
    return true
}
