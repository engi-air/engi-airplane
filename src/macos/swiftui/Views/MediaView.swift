import AppKit
import SwiftUI

struct MediaView: View {
    // Already newest-first, as projected by MessageGroup for a visible image run.
    let media: [MediaData]
    let store: MonitorStore

    var body: some View {
        let images = media.compactMap { store.image($0.id) }
        if images.count > 1 {
            ImageGallery(images: images)
        } else if let image = images.first {
            Image(nsImage: image).resizable().scaledToFit()
                .frame(maxWidth: .infinity, maxHeight: 440)
                .clipShape(RoundedRectangle(cornerRadius: 10)).accessibilityLabel("Agent image")
        }
    }
}

struct ImageGallery: View {
    let images: [NSImage]

    private func previewSize(_ image: NSImage) -> CGSize {
        let width = max(1, image.size.width)
        let height = max(1, image.size.height)
        let scale = min(340 / width, 220 / height)
        return CGSize(width: min(340, width * scale), height: min(220, height * scale))
    }

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: 8) {
                // Duplicate image references are distinct visible occurrences.
                ForEach(Array(images.enumerated()), id: \.offset) { _, image in
                    Image(nsImage: image).resizable().scaledToFit()
                        .frame(width: previewSize(image).width, height: previewSize(image).height)
                        .clipShape(RoundedRectangle(cornerRadius: 10))
                        .accessibilityLabel("Agent image")
                }
            }
        }.frame(height: (images.map { previewSize($0).height }.max() ?? 0) + 12)
            .accessibilityElement(children: .contain)
            .accessibilityLabel("Image gallery, newest first")
    }
}
