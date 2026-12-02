import AppKit
import SwiftUI

struct ListScrollOrigin: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}

/// Only the artwork observes scroll position; header controls and rows do not
/// need to rebuild for every pixel of movement.
@MainActor final class ListBackdropState: ObservableObject {
    @Published var offset: CGFloat = 0
    @Published var headerHeight: CGFloat = 96
    @Published var documentHeight: CGFloat = 0
}

struct ScrollingListBackdrop: View {
    @ObservedObject var state: ListBackdropState
    let image: NSImage?
    var body: some View {
        GeometryReader { geometry in
            ZStack(alignment: .topLeading) {
                if let image {
                    MeshBackdrop(image: image)
                        .frame(height: max(state.documentHeight, geometry.size.height))
                }
                HeaderDecoration().offset(y: state.headerHeight - 44 + 1)
            }
            .offset(y: state.offset)
            .frame(width: geometry.size.width, height: geometry.size.height, alignment: .topLeading)
            .clipped()
        }.allowsHitTesting(false)
    }
}
