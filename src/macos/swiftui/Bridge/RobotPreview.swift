import AppKit
import SwiftUI

@MainActor func captureRobotPreview(_ path: String) {
    let preview = NSHostingController(
        rootView: HStack(spacing: 22) {
            VStack(spacing: 8) {
                Robot()
                Text("Idle")
            }
            VStack(spacing: 8) {
                Robot(working: true)
                Text("Working")
            }
            VStack(spacing: 8) {
                Robot(waiting: true)
                Text("Waiting")
            }
            VStack(spacing: 8) {
                Robot(large: true)
                Text("Header")
            }
        }.font(.system(size: 11)).foregroundStyle(dim)
            .frame(width: 340, height: 100).background(rgb(0x14151c))
            .preferredColorScheme(.dark))
    let view = preview.view
    view.frame = NSRect(x: 0, y: 0, width: 340, height: 100)
    view.layoutSubtreeIfNeeded()
    if let bitmap = view.bitmapImageRepForCachingDisplay(in: view.bounds) {
        view.cacheDisplay(in: view.bounds, to: bitmap)
        try? bitmap.representation(using: .png, properties: [:])?.write(
            to: URL(fileURLWithPath: path + "-robots.png"))
    }
}
