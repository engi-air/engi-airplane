import SwiftUI

struct RobotFace: Shape {
    func path(in rect: CGRect) -> Path {
        let scale = rect.width / 22
        return Path(
            roundedRect: CGRect(
                x: rect.minX + 3.8 * scale, y: rect.minY + 3.4 * scale,
                width: 14 * scale, height: 9.2 * scale),
            cornerSize: CGSize(width: 3.2 * scale, height: 3.2 * scale))
    }
}

struct RobotShell: View {
    let width: CGFloat
    let colors: [Color]
    var vertical = false
    var thin = false
    private var gradient: LinearGradient {
        LinearGradient(
            stops: [
                .init(color: colors[0], location: 0),
                .init(color: colors[1], location: vertical ? 1 : 0.75),
            ],
            startPoint: vertical ? .top : UnitPoint(x: 0.2175, y: -0.1725),
            endPoint: vertical ? .bottom : UnitPoint(x: 0.7825, y: 1.1725))
    }
    var body: some View {
        ZStack {
            RobotBody(thin: thin).fill(gradient, style: FillStyle(eoFill: true))
            RobotEars().fill(gradient)
        }.frame(width: width, height: width * 16 / 22)
    }
}

struct RobotEars: Shape {
    func path(in rect: CGRect) -> Path {
        let width = rect.width * 3.2 / 22
        let height = rect.width * 6.2 / 22
        let inset = rect.width * 0.8 / 22
        var path = Path()
        for x in [rect.minX + inset, rect.maxX - inset - width] {
            path.addRoundedRect(
                in: CGRect(x: x, y: rect.midY - height / 2, width: width, height: height),
                cornerSize: CGSize(width: rect.width * 1.3 / 22, height: rect.width * 1.3 / 22))
        }
        return path
    }
}

struct RobotGlow: View {
    let width: CGFloat
    let color: Color
    var header = false
    var body: some View {
        let height = width * 16 / 22
        let inset: CGFloat = header ? 36 : 28
        let layers: [(CGFloat, Color)] =
            header
            ? [(3, rgb(0xa5b8ff).opacity(0.6)), (12, rgb(0x6550ed).opacity(0.533))]
            : [(3, color.opacity(0.6)), (9, color.opacity(0.44))]
        Canvas { context, size in
            let face = RobotFace().path(
                in: CGRect(x: inset, y: inset, width: width, height: height))
            let body = RobotBody().path(in: CGRect(x: 0, y: 0, width: width, height: height))
            let ears = RobotEars().path(in: CGRect(x: 0, y: 0, width: width, height: height))
            if !header {
                // A small reflected edge light, independent of the outer halo.
                // Keep the face center and eye pixels free of additive shadows.
                var interior = context
                interior.clip(to: face)
                interior.fill(face, with: .color(color.opacity(0.05)))
                interior.drawLayer { layer in
                    layer.addFilter(.blur(radius: 2))
                    layer.translateBy(x: inset, y: inset)
                    layer.fill(
                        body, with: .color(color.opacity(0.32)), style: FillStyle(eoFill: true))
                    layer.fill(ears, with: .color(color.opacity(0.32)))
                }
            }
            var mask = Path(CGRect(origin: .zero, size: size))
            mask.addPath(face)
            context.clip(to: mask, style: FillStyle(eoFill: true))
            for (radius, glowColor) in layers {
                context.drawLayer { layer in
                    layer.addFilter(.blur(radius: radius))
                    layer.translateBy(x: inset, y: inset)
                    layer.fill(
                        body, with: .color(glowColor), style: FillStyle(eoFill: true))
                    layer.fill(ears, with: .color(glowColor))
                }
            }
        }.frame(width: width + inset * 2, height: height + inset * 2)
            .frame(width: width, height: height)
            .allowsHitTesting(false)
    }
}
