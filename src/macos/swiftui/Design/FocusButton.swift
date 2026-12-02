import SwiftUI

private struct FocusModelKey: EnvironmentKey { static let defaultValue: FocusModel? = nil }
private struct FocusIdentityKey: EnvironmentKey { static let defaultValue: FocusTarget? = nil }
extension EnvironmentValues {
    var monitorFocus: FocusModel? {
        get { self[FocusModelKey.self] }
        set { self[FocusModelKey.self] = newValue }
    }
    var focusIdentity: FocusTarget? {
        get { self[FocusIdentityKey.self] }
        set { self[FocusIdentityKey.self] = newValue }
    }
}

@MainActor final class FocusAction: ObservableObject { var perform: () -> Void = {} }
struct RegisteredFocusButton: Equatable {
    var frame: CGRect
    var enabled: Bool
    var action: FocusAction
    static func == (a: Self, b: Self) -> Bool {
        a.frame == b.frame && a.enabled == b.enabled && a.action === b.action
    }
}
struct FocusButtons: PreferenceKey {
    static let defaultValue: [FocusTarget: RegisteredFocusButton] = [:]
    static func reduce(
        value: inout [FocusTarget: RegisteredFocusButton],
        nextValue: () -> [FocusTarget: RegisteredFocusButton]
    ) {
        value.merge(nextValue(), uniquingKeysWith: { _, latest in latest })
    }
}

/// A regular SwiftUI Button which also participates in spatial keyboard focus.
/// Its existing button style, label, enabled state and mouse action are preserved.
struct FocusButton<Label: View>: View {
    let action: () -> Void
    let label: Label
    @State private var identity = UUID().uuidString
    @StateObject private var callback = FocusAction()
    @Environment(\.monitorFocus) private var focus
    @Environment(\.focusIdentity) private var semanticTarget
    @Environment(\.isEnabled) private var enabled
    init(action: @escaping () -> Void, @ViewBuilder label: () -> Label) {
        self.action = action
        self.label = label()
    }
    var body: some View {
        let target = semanticTarget ?? .control(identity)
        let _ = { callback.perform = action }()
        let button = Button(action: action) { label }
            .background(
                GeometryReader { geometry in
                    if focus != nil {
                        Color.clear.preference(
                            key: FocusButtons.self,
                            value: [
                                target: RegisteredFocusButton(
                                    frame: geometry.frame(in: .global), enabled: enabled,
                                    action: callback)
                            ])
                    }
                }
            )
            .overlay {
                if let focus, semanticTarget == nil {
                    FocusButtonOutline(focus: focus, target: target)
                }
            }
        if semanticTarget == nil { button.id(target) } else { button }
    }
}
extension FocusButton where Label == Text {
    init(_ title: String, action: @escaping () -> Void) {
        self.action = action
        self.label = Text(title)
    }
}
private struct FocusButtonOutline: View {
    @ObservedObject var focus: FocusModel
    let target: FocusTarget
    var body: some View {
        GeometryReader { geometry in
            if geometry.size.height > 40 {
                KeyboardOutline(
                    shape: RoundedRectangle(cornerRadius: 12), visible: focus.target == target)
            } else {
                KeyboardOutline(shape: Capsule(), visible: focus.target == target)
            }
        }.allowsHitTesting(false)
    }
}
