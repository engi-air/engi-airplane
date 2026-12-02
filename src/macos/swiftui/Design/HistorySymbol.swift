import SwiftUI

// These compact history symbols match the prototype's 24-unit SVG paths.
struct HistorySymbol: View {
    var latest = false
    var body: some View {
        ZStack {
            HistoryArrow(latest: latest)
                .stroke(style: StrokeStyle(lineWidth: 1.3, lineCap: .round, lineJoin: .round))
            if !latest {
                Circle().frame(width: 16 * 2.6 / 24, height: 16 * 2.6 / 24)
                    .position(x: 8, y: 14)
            }
        }.frame(width: 16, height: 16).accessibilityHidden(true)
    }
}

private struct HistoryArrow: Shape {
    let latest: Bool
    func path(in rect: CGRect) -> Path {
        func point(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            CGPoint(x: rect.minX + rect.width * x / 24, y: rect.minY + rect.height * y / 24)
        }
        var path = Path()
        path.move(to: point(12, latest ? 3 : 17))
        path.addLine(to: point(12, latest ? 17 : 4))
        path.move(to: point(6, latest ? 11 : 10))
        path.addLine(to: point(12, latest ? 17 : 4))
        path.addLine(to: point(18, latest ? 11 : 10))
        if latest {
            path.move(to: point(5, 21))
            path.addLine(to: point(19, 21))
        }
        return path
    }
}
