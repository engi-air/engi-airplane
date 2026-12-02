import CoreGraphics
import Foundation

enum FocusDirection { case up, down, left, right }

/// Find the next nonoverlapping row/column, then the nearest perpendicular
/// control in its fixed bounds. Layout order does not determine focus.
enum SpatialNavigation {
    static func nearest<ID>(
        from source: CGRect, candidates: [(ID, CGRect)], direction: FocusDirection
    ) -> ID? {
        let horizontal = direction == .left || direction == .right
        let backwards = direction == .left || direction == .up
        let sourceStart = horizontal ? source.minX : source.minY
        let sourceEnd = horizontal ? source.maxX : source.maxY
        let sourceCenter = horizontal ? source.midX : source.midY
        let sourceCross = horizontal ? source.midY : source.midX
        var available:
            [(
                id: ID, start: CGFloat, end: CGFloat, gap: CGFloat,
                cross: CGFloat, center: CGFloat
            )] = []
        for (id, rect) in candidates where rect.width > 0 && rect.height > 0 {
            let start = horizontal ? rect.minX : rect.minY
            let end = horizontal ? rect.maxX : rect.maxY
            let center = horizontal ? rect.midX : rect.midY
            let crossStart = horizontal ? rect.minY : rect.minX
            let crossEnd = horizontal ? rect.maxY : rect.maxX
            let crossCenter = horizontal ? rect.midY : rect.midX
            let gap = backwards ? sourceStart - end : start - sourceEnd
            let forward = backwards ? sourceCenter - center : center - sourceCenter
            guard gap >= -0.5, forward > 0.5 else { continue }
            available.append(
                (
                    id, start, end, max(0, gap),
                    max(0, crossStart - sourceCross, sourceCross - crossEnd),
                    abs(crossCenter - sourceCross)
                ))
        }
        guard
            let anchor = available.min(by: {
                ($0.gap, $0.cross, $0.center) < ($1.gap, $1.cross, $1.center)
            })
        else { return nil }
        return available.filter { $0.start < anchor.end && $0.end > anchor.start }
            .min(by: { ($0.cross, $0.center, $0.gap) < ($1.cross, $1.center, $1.gap) })?.id
    }
}
