import SwiftUI

struct MessageMarker {
    let bounds: Anchor<CGRect>
    let isUser: Bool
}

struct MessageMarkers: PreferenceKey {
    static var defaultValue: [MessageMarker] { [] }
    static func reduce(value: inout [MessageMarker], nextValue: () -> [MessageMarker]) {
        value.append(contentsOf: nextValue())
    }
}

// Line and marker geometry share the robot's centerline. Marker opacity has a
// lower bound so the miniature silhouette survives at the faded end of a thread.
struct SessionThreadLine: View {
    let color: Color
    let working: Bool
    let markers: [MessageMarker]
    var chat = false

    var body: some View {
        GeometryReader { geometry in
            let start: CGFloat =
                chat ? 0 : 20 + RobotGeometry.sessionWidth(working: working) * 16 / 22 / 2
            let positions = markers.map {
                (y: geometry[$0.bounds].minY + ($0.isUser ? 17 : 10), user: $0.isUser)
            }.sorted { $0.y < $1.y }
            Canvas { context, size in
                let x: CGFloat = 14
                let bottom = max(start, size.height - 13)
                guard bottom > start else { return }
                let width: CGFloat = 10
                let height = width * 16 / 22
                var line = Path()
                var cursor = start
                for position in positions {
                    let halfHeight = position.user ? 4.95 : height / 2
                    let top = min(bottom, max(cursor, position.y - halfHeight))
                    if top > cursor {
                        line.addRect(CGRect(x: x - 0.5, y: cursor, width: 1, height: top - cursor))
                    }
                    cursor = min(bottom, max(cursor, position.y + halfHeight))
                }
                if cursor < bottom {
                    line.addRect(CGRect(x: x - 0.5, y: cursor, width: 1, height: bottom - cursor))
                }
                let from = CGPoint(x: x, y: start)
                let to = CGPoint(x: x, y: bottom)
                context.fill(
                    line,
                    with: .linearGradient(
                        Gradient(colors: [color.opacity(0.5), .clear]), startPoint: from,
                        endPoint: to))
                let marker = GraphicsContext.Shading.linearGradient(
                    Gradient(stops: [
                        .init(color: color.opacity(0.805), location: 0),
                        .init(color: color.opacity(0.561), location: 0.5),
                        .init(color: color.opacity(0.22), location: 1),
                    ]), startPoint: from, endPoint: to)
                for position in positions {
                    let y = position.y
                    if position.user {
                        let rect = CGRect(x: x - 6, y: y - 6, width: 12, height: 12)
                        context.stroke(
                            HumanThreadMarker().path(in: rect), with: marker,
                            style: StrokeStyle(lineWidth: 0.9, lineCap: .round, lineJoin: .round))
                        continue
                    }
                    let rect = CGRect(
                        x: x - width / 2, y: y - height / 2, width: width, height: height)
                    context.fill(
                        RobotBody().path(in: rect), with: marker, style: FillStyle(eoFill: true))
                    context.fill(RobotEars().path(in: rect), with: marker)
                    var eyes = Path()
                    let radius = width * 1.8 / 22
                    for center in [CGFloat(8.25), CGFloat(13.35)] {
                        eyes.addEllipse(
                            in: CGRect(
                                x: rect.minX + width * center / 22 - radius,
                                y: y - radius, width: radius * 2, height: radius * 2))
                    }
                    context.fill(eyes, with: marker)
                }
            }
        }.allowsHitTesting(false)
    }
}

struct HumanThreadMarker: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        path.addEllipse(in: CGRect(x: 8, y: 3, width: 8, height: 8))
        path.move(to: CGPoint(x: 4, y: 21))
        path.addLine(to: CGPoint(x: 4, y: 19))
        path.addCurve(
            to: CGPoint(x: 12, y: 11), control1: CGPoint(x: 4, y: 14.58),
            control2: CGPoint(x: 7.58, y: 11))
        path.addCurve(
            to: CGPoint(x: 20, y: 19), control1: CGPoint(x: 16.42, y: 11),
            control2: CGPoint(x: 20, y: 14.58))
        path.addLine(to: CGPoint(x: 20, y: 21))
        return path.applying(
            CGAffineTransform(
                a: rect.width / 24, b: 0, c: 0, d: rect.height / 24, tx: rect.minX, ty: rect.minY))
    }
}
