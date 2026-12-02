import AppKit
import SwiftUI

struct KeyboardOutline<S: InsettableShape>: View {
    let shape: S
    let visible: Bool
    var body: some View {
        shape.inset(by: -2).stroke(visible ? keyFocus : .clear, lineWidth: 2).allowsHitTesting(
            false)
    }
}

struct HoverSurface: View {
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        Canvas { context, size in
            let dark = scheme == .dark
            let theta = Double.pi / 9
            let dx = cos(theta)
            let dy = sin(theta)
            let radius = (size.width * dx + size.height * dy) / 2
            let center = CGPoint(x: size.width / 2, y: size.height / 2)
            context.fill(
                Path(CGRect(origin: .zero, size: size)),
                with: .linearGradient(
                    Gradient(colors: [
                        rgb(dark ? 0x454c73 : 0xbbc9e7).opacity(dark ? 158 / 255 : 133 / 255),
                        rgb(dark ? 0x51416c : 0xcec0ea).opacity(dark ? 158 / 255 : 133 / 255),
                    ]), startPoint: CGPoint(x: center.x - radius * dx, y: center.y - radius * dy),
                    endPoint: CGPoint(x: center.x + radius * dx, y: center.y + radius * dy)))
            // Match draw_title_hover's elliptical highlights in flipped coordinates.
            for (x, y, rx, ry, color) in [
                (0.96, 1.0, 0.842, 0.877, UInt32(0xa18aff)),
                (0.09, 0.08, 0.618, 0.625, UInt32(0xb2e8ff)),
            ] {
                context.drawLayer { light in
                    light.translateBy(x: size.width * x, y: size.height * y)
                    light.scaleBy(x: max(0.1, size.width * rx), y: max(0.1, size.height * ry))
                    light.fill(
                        Path(ellipseIn: CGRect(x: -1, y: -1, width: 2, height: 2)),
                        with: .radialGradient(
                            Gradient(colors: [rgb(color).opacity(48 / 255), .clear]), center: .zero,
                            startRadius: 0, endRadius: 1))
                }
            }
        }.allowsHitTesting(false)
    }
}

struct HoverPlate<S: InsettableShape>: View {
    let shape: S
    var body: some View {
        HoverSurface().clipShape(shape)
            .overlay(
                shape.strokeBorder(
                    LinearGradient(
                        colors: [
                            rgb(0xe1e7ff).opacity(40 / 255), .clear,
                            rgb(0xa992e5).opacity(28 / 255),
                        ], startPoint: .top, endPoint: .bottom), lineWidth: 1))
    }
}
