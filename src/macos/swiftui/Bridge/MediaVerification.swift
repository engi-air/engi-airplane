import AppKit
import SwiftUI

@MainActor func verifyMessageGalleries(sample: SessionData) -> Bool {
    let humanBounds = HumanThreadMarker().path(in: CGRect(x: 8, y: 11, width: 12, height: 12))
        .boundingRect
    guard abs(humanBounds.midX - 14) < 0.001, abs(humanBounds.midY - 17) < 0.001 else {
        return false
    }
    guard imageMessageText(" [Image]\n", hasPreview: true).isEmpty,
        imageMessageText("[Image]", hasPreview: false) == "[Image]",
        imageMessageText("Caption [Image]", hasPreview: true) == "Caption [Image]"
    else { return false }
    let old = MediaData(id: "Oldest", width: 640, height: 360)
    let middle = MediaData(id: "Middle", width: 360, height: 640)
    let newest = MediaData(id: "Newest", width: 400, height: 400)
    let groups = MessageGroup.consecutiveImages([
        .init(id: "caption", text: "Caption before images", images: [old, middle]),
        .init(id: "image-only", text: "[Image]", images: [newest]),
        .init(id: "separator", text: "Text between galleries", images: []),
        .init(id: "second-run", text: "", images: [old]),
        .init(id: "repeated", text: "", images: [old]),
        .init(id: "empty", text: "\n", images: []),
    ])
    guard groups.count == 3, groups[0].id == "caption",
        groups[0].text == "Caption before images",
        groups[0].newestFirstImages.map(\.id) == ["Newest", "Middle", "Oldest"],
        groups[1].text == "Text between galleries", groups[1].images.isEmpty,
        groups[2].images.count == 2,
        MessageGroup.consecutiveImages([]).isEmpty
    else { return false }

    var data = sample
    data.recentMessages = nil
    data.message = ""
    data.images = [newest]
    data.history = HistoryData(
        messages: [.init(id: "old", text: "", images: [old])],
        loading: false, exhausted: true, error: nil)
    let session = SessionModel(data)
    session.anchor = .init(id: "anchor", text: "", images: [middle])
    guard session.messageGroups.count == 1,
        session.messageGroups[0].newestFirstImages.map(\.id) == ["Newest", "Middle", "Oldest"],
        session.data.history?.messages.count == 1, session.data.images == [newest]
    else { return false }

    let colors: [NSColor] = [.systemGreen, .systemOrange, .systemBlue]
    let images = groups[0].newestFirstImages.enumerated().map { index, item in
        let image = NSImage(size: NSSize(width: item.width ?? 400, height: item.height ?? 400))
        image.lockFocus()
        colors[index].setFill()
        NSBezierPath(rect: NSRect(origin: .zero, size: image.size)).fill()
        (item.id as NSString).draw(
            at: NSPoint(x: 20, y: 20),
            withAttributes: [.font: NSFont.systemFont(ofSize: 24), .foregroundColor: NSColor.white])
        image.unlockFocus()
        return image
    }
    let gallery = NSHostingController(
        rootView: ImageGallery(images: images).frame(width: 560).background(rgb(0x14151c)))
    let size = gallery.sizeThatFits(in: CGSize(width: 560, height: 2000))
    guard size.width == 560, size.height > 0, size.height <= 232 else { return false }
    if let path = ProcessInfo.processInfo.environment["ENGI_AIRPLANE_SWIFTUI_SCREENSHOT"] {
        let view = gallery.view
        view.frame = NSRect(origin: .zero, size: size)
        view.layoutSubtreeIfNeeded()
        if let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds) {
            view.cacheDisplay(in: view.bounds, to: bitmap)
            try? bitmap.representation(using: .png, properties: [:])?.write(
                to: URL(fileURLWithPath: path + "-gallery.png"))
        }
    }
    return true
}
