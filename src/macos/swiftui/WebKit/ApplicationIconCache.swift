import AppKit

/// Encoded application icons survive individual menu/WebKit hosts.
/// Transcript images use a separate path and retain their original resolution.
@MainActor
final class ApplicationIconCache {
    static let shared = ApplicationIconCache()
    static let pixelSize = 64

    private final class Entry: NSObject {
        let data: Data
        let createdAt: TimeInterval

        init(data: Data, createdAt: TimeInterval) {
            self.data = data
            self.createdAt = createdAt
        }
    }

    private let entries = NSCache<NSString, Entry>()
    private let lifetime: TimeInterval
    private let clock: () -> TimeInterval

    init(
        lifetime: TimeInterval = 300,
        clock: @escaping () -> TimeInterval = { ProcessInfo.processInfo.systemUptime }
    ) {
        self.lifetime = lifetime
        self.clock = clock
        entries.countLimit = 128
        entries.totalCostLimit = 4 * 1024 * 1024
    }

    func png(for application: String, load: () -> NSImage?) -> Data? {
        let key = application as NSString
        let now = clock()
        if let entry = entries.object(forKey: key), now - entry.createdAt < lifetime {
            return entry.data
        }
        entries.removeObject(forKey: key)

        guard let image = load(), let data = encode(image) else { return nil }
        entries.setObject(Entry(data: data, createdAt: now), forKey: key, cost: data.count)
        return data
    }

    private func encode(_ image: NSImage) -> Data? {
        guard image.size.width > 0, image.size.height > 0,
            let bitmap = NSBitmapImageRep(
                bitmapDataPlanes: nil,
                pixelsWide: Self.pixelSize,
                pixelsHigh: Self.pixelSize,
                bitsPerSample: 8,
                samplesPerPixel: 4,
                hasAlpha: true,
                isPlanar: false,
                colorSpaceName: .deviceRGB,
                bytesPerRow: 0,
                bitsPerPixel: 0
            ),
            let context = NSGraphicsContext(bitmapImageRep: bitmap)
        else { return nil }

        let side = CGFloat(Self.pixelSize)
        let scale = min(side / image.size.width, side / image.size.height)
        let size = NSSize(width: image.size.width * scale, height: image.size.height * scale)
        let bounds = NSRect(x: (side - size.width) / 2, y: (side - size.height) / 2,
                            width: size.width, height: size.height)

        NSGraphicsContext.saveGraphicsState()
        defer { NSGraphicsContext.restoreGraphicsState() }
        NSGraphicsContext.current = context
        context.imageInterpolation = .high
        NSColor.clear.setFill()
        NSRect(x: 0, y: 0, width: side, height: side).fill(using: .copy)
        image.draw(in: bounds, from: .zero, operation: .sourceOver, fraction: 1)
        return bitmap.representation(using: .png, properties: [:])
    }
}
