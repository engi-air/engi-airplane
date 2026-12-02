import CoreGraphics
import Foundation

@main enum SpatialFocusCheck {
    static func main() {
        let a = CGRect(x: 10, y: 10, width: 80, height: 30)
        let choices = [("far", CGRect(x: 10, y: 250, width: 80, height: 30)),
                       ("right", CGRect(x: 110, y: 10, width: 80, height: 30)),
                       ("near", CGRect(x: 10, y: 60, width: 80, height: 30)),
                       ("diagonal", CGRect(x: 250, y: 45, width: 80, height: 30))]
        precondition(SpatialNavigation.nearest(from: a, candidates: choices, direction: .down) == "near")
        precondition(SpatialNavigation.nearest(from: a, candidates: choices, direction: .right) == "right")
        precondition(SpatialNavigation.nearest(from: a, candidates: choices, direction: .up) == nil)
        precondition(SpatialNavigation.nearest(from: a, candidates: choices, direction: .left) == nil)
        precondition(SpatialNavigation.nearest(from: choices[2].1, candidates: [("a", a)], direction: .up) == "a")
        precondition(SpatialNavigation.nearest(from: choices[1].1, candidates: [("a", a)], direction: .left) == "a")
        // Slightly different vertical centers within a shared row are not Up/Down.
        let sameRow = CGRect(x: 110, y: 14, width: 28, height: 22)
        precondition(SpatialNavigation.nearest(from: a, candidates: [("same",sameRow)], direction: .down) == nil)
        precondition(SpatialNavigation.nearest(from: a, candidates: [("hidden",CGRect.zero)], direction: .down) == nil)
        for direction in [FocusDirection.up, .down, .left, .right] {
            let horizontal = direction == .left || direction == .right
            let backwards = direction == .left || direction == .up
            func rect(_ forward: CGFloat, _ cross: CGFloat) -> CGRect {
                CGRect(x: horizontal ? forward : cross, y: horizontal ? cross : forward,
                       width: 40, height: 40)
            }
            let source = rect(backwards ? 370 : 20, 200)
            let near: CGFloat = backwards ? 240 : 150
            let anchor = rect(near, 280)
            let sameRow = rect(near + (backwards ? -25 : 25), 225)
            let outside = rect(near + (backwards ? -50 : 50), 200)
            let far = rect(backwards ? 20 : 370, 200)
            precondition(SpatialNavigation.nearest(from: source,
                candidates: [("far", far), ("anchor", anchor)], direction: direction) == "anchor")
            precondition(SpatialNavigation.nearest(from: source,
                candidates: [("far", far), ("anchor", anchor), ("same", sameRow), ("outside", outside)],
                direction: direction) == "same")
        }
        print("PASS: four directions, nearest row/column, perpendicular selection, fixed group, boundaries")
    }
}
