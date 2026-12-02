import SwiftUI

struct FocusFrames: PreferenceKey {
    static let defaultValue: [FocusTarget: CGRect] = [:]
    static func reduce(value: inout [FocusTarget: CGRect], nextValue: () -> [FocusTarget: CGRect]) {
        value.merge(nextValue(), uniquingKeysWith: { _, latest in latest })
    }
}
extension View {
    func focusGeometry(_ target: FocusTarget) -> some View {
        self.background(
            GeometryReader { geometry in
                Color.clear.preference(
                    key: FocusFrames.self, value: [target: geometry.frame(in: .global)])
            }
        ).id(target).environment(\.focusIdentity, target)
    }
}
