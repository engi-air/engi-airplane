// Compile alongside ApplicationIconCache.swift; no user data or live monitor.
import AppKit

@main
struct ApplicationIconCacheCheck {
    @MainActor
    static func main() {
        _ = NSApplication.shared
        var time: TimeInterval = 0
        var loads = 0
        let cache = ApplicationIconCache(lifetime: 300, clock: { time })
        let image = NSImage(size: NSSize(width: 1024, height: 512), flipped: false) { bounds in
            NSColor.systemBlue.setFill()
            bounds.fill()
            return true
        }
        func load() -> NSImage? {
            loads += 1
            return image
        }

        let first = cache.png(for: "first", load: load)!
        let bitmap = NSBitmapImageRep(data: first)!
        precondition(bitmap.pixelsWide == 64 && bitmap.pixelsHigh == 64)
        precondition(bitmap.hasAlpha)
        precondition(bitmap.colorAt(x: 32, y: 0)!.alphaComponent == 0,
                     "Non-square icons must retain transparent padding")
        precondition(bitmap.colorAt(x: 32, y: 32)!.alphaComponent > 0.9)
        precondition(cache.png(for: "first", load: load) == first && loads == 1,
                     "Cache hits must skip loading and encoding")
        precondition(cache.png(for: "second", load: load) != nil && loads == 2,
                     "Different applications must have independent entries")
        time = 299
        precondition(cache.png(for: "first", load: load) != nil && loads == 2)
        time = 300
        precondition(cache.png(for: "first", load: load) != nil && loads == 3,
                     "Expired icons must refresh")

        var failures = 0
        for _ in 0..<2 {
            precondition(cache.png(for: "missing", load: { failures += 1; return nil }) == nil)
        }
        precondition(failures == 2, "Unavailable icons must remain retryable")
        precondition(cache.png(for: "missing", load: load) != nil && loads == 4)
        print("PASS: cache reuse, separate applications, expiry, retry, 64px output and transparent aspect ratio")
    }
}
