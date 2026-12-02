import Foundation

struct RobotEyeFrame: Equatable {
    let left: Double
    let right: Double
}

// The same 2.4-second, eight-step cross-blink as src/robot_motion.rs.
enum RobotEyeMotion {
    private static let levels: [RobotEyeFrame] = [
        .init(left: 0.5, right: 0), .init(left: 1, right: 0),
        .init(left: 1, right: 0.5), .init(left: 1, right: 1),
        .init(left: 0.5, right: 1), .init(left: 0, right: 1),
        .init(left: 0, right: 0.5), .init(left: 0, right: 0),
    ]

    static func sample(_ seconds: TimeInterval, animate: Bool) -> RobotEyeFrame {
        guard animate else { return .init(left: 1, right: 1) }
        let phase =
            ((seconds.truncatingRemainder(dividingBy: 2.4) + 2.4)
                .truncatingRemainder(dividingBy: 2.4)) / 2.4 * 8
        let index = Int(phase)
        let mix = phase - Double(index)
        let current = levels[index]
        let next = levels[(index + 1) % levels.count]
        return .init(
            left: current.left * (1 - mix) + next.left * mix,
            right: current.right * (1 - mix) + next.right * mix)
    }
}
