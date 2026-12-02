import AppKit
import SwiftUI

struct ActionPointer: ViewModifier {
    let enabled: Bool
    @ViewBuilder func body(content: Content) -> some View {
        if #available(macOS 15, *) {
            content.pointerStyle(enabled ? .link : .default)
        } else {
            content.onContinuousHover { phase in
                switch phase {
                case .active:
                    if enabled { NSCursor.pointingHand.set() }
                case .ended:
                    if NSCursor.current == .pointingHand { NSCursor.arrow.set() }
                }
            }
        }
    }
}

extension View {
    func actionPointer(enabled: Bool = true) -> some View {
        modifier(ActionPointer(enabled: enabled))
    }
}
