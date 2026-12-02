import AppKit
import SwiftUI

enum RobotGeometry {
    static func sessionWidth(working: Bool) -> CGFloat { working ? 24 : 18 }
}

struct RobotBody: Shape {
    var thin = false
    func path(in rect: CGRect) -> Path {
        let scale = rect.width / 22
        func box(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat) -> CGRect {
            CGRect(
                x: rect.minX + (x + 0.8) * scale, y: rect.minY + y * scale, width: w * scale,
                height: h * scale)
        }
        var p = Path()
        p.addRoundedRect(
            in: box(1.4, 0.4, 17.2, 15.2),
            cornerSize: CGSize(width: 4.8 * scale, height: 4.8 * scale))
        if thin {
            p.addRoundedRect(
                in: box(2.6, 1.6, 14.8, 12.8),
                cornerSize: CGSize(width: 3.6 * scale, height: 3.6 * scale))
        } else {
            p.addPath(RobotFace().path(in: rect))
        }

        return p
    }
}

struct Robot: View {
    var working = false
    var waiting = false
    var large = false
    var sleeping = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.colorScheme) private var scheme
    private var tint: Color { waiting ? amber : working ? green : rgb(0x99a9bd) }
    var body: some View {
        TimelineView(.animation(minimumInterval: 0.15, paused: !working || reduceMotion)) { tick in
            let eyes = RobotEyeMotion.sample(
                tick.date.timeIntervalSinceReferenceDate, animate: working && !reduceMotion)
            let width: CGFloat = large ? 40 : RobotGeometry.sessionWidth(working: working)
            ZStack {
                if large && scheme == .dark {
                    RobotGlow(width: width, color: tint, header: true)
                } else if working && !large {
                    RobotGlow(width: width, color: scheme == .dark ? rgb(0x44f4ba) : rgb(0x19976f))
                }
                RobotShell(
                    width: width,
                    colors: large
                        ? (scheme == .dark
                            ? [rgb(0xa2e4ff), rgb(0x8c75ff)] : [rgb(0x6599e8), rgb(0x7d5fe2)])
                        : working
                            ? (scheme == .dark
                                ? [rgb(0xb6ffe6), rgb(0x4bebb1)] : [rgb(0x30a48d), rgb(0x188468)])
                            : [tint, tint], vertical: working && !large, thin: sleeping)
                ForEach(0..<2) { eye in
                    Capsule().fill(large ? (scheme == .dark ? rgb(0x7fe7ff) : rgb(0x247ea8)) : tint)
                        .frame(width: width * 3.6 / 22, height: width * (sleeping ? 1.2 : 3.6) / 22)
                        .opacity(working && !large ? (eye == 0 ? eyes.left : eyes.right) : 1)
                        .position(x: width * (eye == 0 ? 8.25 : 13.35) / 22, y: width * 8 / 22)
                }
            }.opacity(sleeping ? 0.65 : 1).frame(width: width, height: width * 16 / 22)
                .frame(width: large ? 40 : 28, height: large ? 35 : 28)
        }.accessibilityLabel(
            working ? "Working" : waiting ? "Waiting for you" : sleeping ? "Saved agent" : "Agent")
    }
}
