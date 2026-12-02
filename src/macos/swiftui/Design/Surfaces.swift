import AppKit
import SwiftUI

struct ActionSurface: View {
    let primary: Bool
    let hover: Bool
    var focused = false
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        Group {
            if primary {
                LinearGradient(
                    colors: focused
                        ? (hover
                            ? [rgb(0x8b70ec), rgb(0x5852d5), rgb(0x506ad4)]
                            : [rgb(0x7d63da), rgb(0x514dc0), rgb(0x4659bf)])
                        : (hover
                            ? [rgb(0x9a76ff), rgb(0x5c50eb), rgb(0x4c70e4)]
                            : [rgb(0x7455ee), rgb(0x4548cb), rgb(0x414dc8)]),
                    startPoint: .topLeading,
                    endPoint: .bottomTrailing
                )
                .overlay(
                    LinearGradient(
                        stops: [
                            .init(color: Color.white.opacity(focused ? 0.18 : 0.25), location: 0),
                            .init(color: .clear, location: 0.24),
                            .init(color: rgb(0x242078).opacity(0.15), location: 1),
                        ], startPoint: .top, endPoint: .bottom))
            } else if hover || focused {
                HoverSurface().opacity(hover ? 1 : 0.85)
            } else {
                LinearGradient(
                    colors: scheme == .dark
                        ? [rgb(0x51465f).opacity(0.60), rgb(0x423954).opacity(0.68)]
                        : [rgb(0xe1d5ed), rgb(0xd4c4e5)], startPoint: .topLeading,
                    endPoint: .bottomTrailing)
            }
        }.clipShape(Capsule())
            .overlay(
                Capsule().strokeBorder(
                    primary ? rgb(0xbfbaff) : Color.white.opacity(0.09), lineWidth: 1)
            )
            .shadow(
                color: primary
                    ? rgb(0x7e68ff).opacity(focused ? 0.22 : hover ? 0.45 : 0.3) : .clear, radius: 8
            )
    }
}

struct CommandSurface: View {
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        RoundedRectangle(cornerRadius: 11).fill(
            LinearGradient(
                colors: scheme == .dark
                    ? [rgb(0x211c2e), rgb(0x241f32)] : [rgb(0xe8e0ee), rgb(0xebe4f0)],
                startPoint: .top, endPoint: .bottom)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 11).strokeBorder(
                rgb(0xa38acb).opacity(0.19), lineWidth: 1))
    }
}

struct QuotaSurface: View {
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        Canvas { context, size in
            let dark = scheme == .dark
            let rect = CGRect(origin: .zero, size: size)
            let shape = Path(roundedRect: rect, cornerRadius: 18)
            context.clip(to: shape)
            func light(
                _ target: inout GraphicsContext, _ x: CGFloat, _ y: CGFloat, _ rx: CGFloat,
                _ ry: CGFloat, _ stops: [Gradient.Stop]
            ) {
                target.drawLayer { c in
                    c.translateBy(x: size.width * x, y: size.height * y)
                    c.scaleBy(x: max(0.1, size.width * rx), y: max(0.1, size.height * ry))
                    c.fill(
                        Path(ellipseIn: CGRect(x: -1, y: -1, width: 2, height: 2)),
                        with: .radialGradient(
                            Gradient(stops: stops), center: .zero, startRadius: 0, endRadius: 1))
                }
            }
            context.fill(
                shape,
                with: .linearGradient(
                    Gradient(stops: [
                        .init(color: rgb(dark ? 0x28233e : 0xe5deee), location: 0),
                        .init(color: rgb(dark ? 0x211c30 : 0xebe5f2), location: 0.72),
                        .init(color: rgb(dark ? 0x211c30 : 0xebe5f2), location: 1),
                    ]), startPoint: .zero, endPoint: CGPoint(x: size.width, y: 0)))
            light(
                &context, 0, -0.1, 0.9, 1.7,
                [
                    .init(color: rgb(dark ? 0x8276c5 : 0xa394d3).opacity(0.18), location: 0),
                    .init(color: .clear, location: 0.7),
                ])
            light(
                &context, 1, 1.1, 0.7, 1.5,
                [
                    .init(color: rgb(dark ? 0x8b58b4 : 0xb18ccc).opacity(0.078), location: 0),
                    .init(color: .clear, location: 0.75),
                ])
            context.fill(
                shape,
                with: .linearGradient(
                    Gradient(colors: [rgb(0xb5a4e6).opacity(0.027), .clear]), startPoint: .zero,
                    endPoint: CGPoint(x: 0, y: size.height)))
            // Draw the continuous rim independently from the opaque inner fill.
            let rim = Path(roundedRect: rect.insetBy(dx: 0.5, dy: 0.5), cornerRadius: 17.5)
                .strokedPath(StrokeStyle(lineWidth: 1))
            context.clip(to: rim)
            context.fill(
                shape,
                with: .linearGradient(
                    Gradient(colors: [rgb(0x544466).opacity(0.145), rgb(0x4b3b61).opacity(0.125)]),
                    startPoint: .zero, endPoint: CGPoint(x: size.width, y: 0)))
            light(
                &context, 0, 0, 0.7, 1.5,
                [
                    .init(color: rgb(dark ? 0xa38de5 : 0x9684c1).opacity(0.65), location: 0),
                    .init(color: rgb(0x7f69bc).opacity(0.22), location: 0.4),
                    .init(color: .clear, location: 0.75),
                ])
            light(
                &context, 1, 1, 0.85, 1.8,
                [
                    .init(color: rgb(dark ? 0xb47cce : 0xa578bf).opacity(0.57), location: 0),
                    .init(color: rgb(0x7f559a).opacity(0.22), location: 0.45),
                    .init(color: .clear, location: 0.8),
                ])
        }.allowsHitTesting(false)
    }
}

struct RequestSurface: View {
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        GeometryReader { g in
            LinearGradient(
                colors: scheme == .dark
                    ? [rgb(0x2d2738), rgb(0x262235), rgb(0x2c2540)]
                    : [rgb(0xf4edf7), rgb(0xeee8f4), rgb(0xeee3f6)], startPoint: .leading,
                endPoint: .trailing
            )
            .overlay(
                RadialGradient(
                    colors: [rgb(0xd9985a).opacity(0.15), .clear],
                    center: UnitPoint(x: -0.12, y: 0.32), startRadius: 0,
                    endRadius: g.size.width * 0.55)
            )
            .overlay(
                RadialGradient(
                    colors: [rgb(0x9956ce).opacity(0.17), .clear],
                    center: UnitPoint(x: 1.12, y: 0.72), startRadius: 0,
                    endRadius: g.size.width * 0.6))
        }.clipShape(RoundedRectangle(cornerRadius: 16))
            .overlay(
                RoundedRectangle(cornerRadius: 16).strokeBorder(
                    LinearGradient(
                        colors: [
                            rgb(0xedbd81).opacity(0.7), rgb(0x9a7274).opacity(0.42),
                            rgb(0xc28bd6).opacity(0.7),
                        ], startPoint: .leading, endPoint: .trailing), lineWidth: 1))
    }
}
