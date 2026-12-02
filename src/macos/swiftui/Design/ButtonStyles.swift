import AppKit
import SwiftUI

struct ChoiceButtonStyle: ButtonStyle {
    let selected: Bool
    let focused: Bool
    func makeBody(configuration: Configuration) -> some View {
        Surface(configuration: configuration, selected: selected, focused: focused)
    }

    private struct Surface: View {
        let configuration: Configuration
        let selected: Bool
        let focused: Bool
        @State private var hover = false
        @Environment(\.isEnabled) private var enabled
        var body: some View {
            HStack(alignment: .top, spacing: 7) {
                Image(systemName: selected ? "largecircle.fill.circle" : "circle").foregroundStyle(
                    selected ? rgb(0x7860ff) : dim
                ).frame(width: 16, height: 24)
                configuration.label.font(.system(size: 12)).padding(.horizontal, 6).padding(
                    .vertical, 4
                )
                .background {
                    if enabled && (hover || focused) {
                        HoverPlate(shape: RoundedRectangle(cornerRadius: 9))
                    }
                }
                .overlay(
                    KeyboardOutline(shape: RoundedRectangle(cornerRadius: 9), visible: focused))
            }.contentShape(Rectangle()).opacity(
                enabled ? (configuration.isPressed ? 0.75 : 1) : 0.45
            )
            .actionPointer(enabled: enabled)
            .onHover {
                hover = $0
                if $0 && enabled { NSCursor.pointingHand.set() } else { NSCursor.arrow.set() }
            }
        }
    }
}

// Shared circular hit surface for toolbar, disclosure and status controls.
struct IconButtonStyle: ButtonStyle {
    var size: CGFloat = 28
    func makeBody(configuration: Configuration) -> some View {
        Surface(configuration: configuration, size: size)
    }

    private struct Surface: View {
        let configuration: Configuration
        let size: CGFloat
        @State private var hover = false
        @Environment(\.isEnabled) private var enabled
        var body: some View {
            configuration.label.frame(width: size, height: size)
                .contentShape(Circle())
                .background { if enabled && hover { HoverPlate(shape: Circle()) } }
                .overlay(
                    Circle().strokeBorder(
                        Color.white.opacity(enabled && hover ? 0.12 : 0), lineWidth: 1)
                )
                .opacity(!enabled ? 0.45 : configuration.isPressed ? 0.7 : 1)
                .actionPointer(enabled: enabled)
                .onHover {
                    hover = $0
                    if $0 && enabled { NSCursor.pointingHand.set() } else { NSCursor.arrow.set() }
                }
        }
    }
}

struct GlassButtonStyle: ButtonStyle {
    var primary = false
    var focused = false
    var iconOnly = false
    func makeBody(configuration: Configuration) -> some View {
        Surface(
            configuration: configuration, primary: primary, focused: focused, iconOnly: iconOnly)
    }

    private struct Surface: View {
        let configuration: Configuration
        let primary: Bool
        let focused: Bool
        let iconOnly: Bool
        @State private var hover = false
        @Environment(\.isEnabled) private var enabled
        var body: some View {
            configuration.label.font(.system(size: 12, weight: .semibold))
                .frame(width: iconOnly ? 16 : nil, height: iconOnly ? 16 : nil)
                .foregroundStyle(primary ? .white : ink).padding(.horizontal, iconOnly ? 8 : 12)
                .padding(
                    .vertical, 8
                )
                .background(
                    ActionSurface(
                        primary: primary, hover: enabled && hover, focused: enabled && focused)
                )
                .overlay(KeyboardOutline(shape: Capsule(), visible: enabled && focused))
                .opacity(!enabled ? 0.45 : configuration.isPressed ? 0.75 : 1)
                .actionPointer(enabled: enabled)
                .onHover {
                    hover = $0
                    if $0 && enabled { NSCursor.pointingHand.set() } else { NSCursor.arrow.set() }
                }
        }
    }
}
