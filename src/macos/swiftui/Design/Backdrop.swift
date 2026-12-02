import AppKit
import SwiftUI

struct HeaderWave: Shape {
    var closed = false
    func path(in rect: CGRect) -> Path {
        func point(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            CGPoint(x: rect.width * x / 460, y: rect.height * y / 60)
        }
        let curves: [(CGFloat, CGFloat, CGFloat, CGFloat, CGFloat, CGFloat)] = [
            (38, 44, 59, 38, 86, 34), (117, 28, 137, 47, 179, 44), (211, 43, 236, 30, 264, 29),
            (292, 27, 303, 43, 337, 44), (371, 46, 393, 31, 421, 35), (440, 37, 449, 40, 460, 39),
        ]
        var p = Path()
        p.move(to: point(0, 38))
        for c in curves {
            p.addCurve(to: point(c.4, c.5), control1: point(c.0, c.1), control2: point(c.2, c.3))
        }
        if closed {
            p.addLine(to: CGPoint(x: rect.width, y: 0))
            p.addLine(to: .zero)
            p.closeSubpath()
        }
        return p
    }
}

struct HeaderDecoration: View {
    @Environment(\.colorScheme) private var scheme
    private var edge: LinearGradient {
        LinearGradient(
            stops: [
                .init(color: rgb(0x39304f).opacity(0), location: 0),
                .init(color: rgb(0x63416f).opacity(0.35), location: 0.21),
                .init(color: rgb(0xd682c6).opacity(0.85), location: 0.42),
                .init(color: rgb(0xefabeb), location: 0.53),
                .init(color: rgb(0xc579f3).opacity(0.9), location: 0.62),
                .init(color: rgb(0x7950c2).opacity(0.65), location: 0.77),
                .init(color: rgb(0x39304f).opacity(0), location: 1),
            ], startPoint: .leading, endPoint: .trailing)
    }
    var body: some View {
        GeometryReader { geometry in
            ZStack {
                Ellipse().fill(
                    EllipticalGradient(stops: [
                        .init(
                            color: rgb(scheme == .dark ? 0xdb7cde : 0xc7afe0)
                                .opacity(scheme == .dark ? 0.65 : 0.20), location: 0),
                        .init(
                            color: rgb(scheme == .dark ? 0xad48bf : 0xc7afe0)
                                .opacity(scheme == .dark ? 0.30 : 0.08), location: 0.4),
                        .init(color: .clear, location: 1),
                    ])
                )
                .frame(width: geometry.size.width * 248 / 460, height: 44 * 44 / 60)
                .position(x: geometry.size.width * 252 / 460, y: 44 * 37 / 60)
                .blur(radius: 7)
                HeaderWave().stroke(edge, lineWidth: 18)
                    .opacity(scheme == .dark ? 0.18 : 0.12).blur(radius: 8)
                HeaderWave().stroke(edge, lineWidth: 5)
                    .opacity(scheme == .dark ? 0.26 : 0.12).blur(radius: 3)
            }.mask(HeaderWave(closed: true))
            HeaderWave().stroke(edge, lineWidth: 0.65)
                .opacity(scheme == .dark ? 1 : 0.5)
        }.frame(height: 44).clipped().allowsHitTesting(false)
    }
}

struct MeshBackdrop: View {
    let image: NSImage
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        GeometryReader { g in
            let scale = g.size.width / 460 * 1.08
            ZStack(alignment: .topLeading) {
                LinearGradient(
                    colors: scheme == .dark
                        ? [rgb(0x14151c), rgb(0x121319), rgb(0x17171f)]
                        : [rgb(0xf6f6f9), rgb(0xeff0f4), rgb(0xf3f3f7)], startPoint: .topLeading,
                    endPoint: .bottomTrailing)
                Ellipse().fill(
                    EllipticalGradient(stops: [
                        .init(
                            color: rgb(scheme == .dark ? 0x7462b3 : 0xa295cf)
                                .opacity(scheme == .dark ? 0.149 : 0.133), location: 0),
                        .init(color: .clear, location: 0.8),
                    ])
                )
                .frame(width: 570, height: 380)
                .position(x: g.size.width * 0.08, y: 0)
                ForEach(0..<max(1, Int(ceil(g.size.height / (1000 * scale)))), id: \.self) { tile in
                    Image(nsImage: image).resizable().frame(
                        width: g.size.width * 1.08, height: 1256 * scale
                    )
                    .scaleEffect(x: tile % 2 == 0 ? 1 : -1, y: 1)
                    .opacity(scheme == .dark ? 0.62 : 0.32)
                    .offset(x: -g.size.width * 0.04, y: (CGFloat(tile) * 1000 - 128) * scale)
                }
            }.frame(width: g.size.width, height: g.size.height, alignment: .topLeading).clipped()
        }
    }
}
