import SwiftUI

// Tighten wrapped approval cards without adding lines or decision rows. Measure
// the real SwiftUI content instead of estimating widths from character counts.
struct BalancedCardLayout: Layout {
    var enabled = true

    struct Cache {
        var sizes: [CGFloat: CGSize] = [:]
    }

    func makeCache(subviews: Subviews) -> Cache { Cache() }
    func updateCache(_ cache: inout Cache, subviews: Subviews) { cache = Cache() }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) -> CGSize
    {
        guard let content = subviews.first else { return .zero }
        guard enabled, let width = proposal.width, width.isFinite, width > 0 else {
            return content.sizeThatFits(ProposedViewSize(width: proposal.width, height: nil))
        }
        if let size = cache.sizes[width] { return size }
        let original = content.sizeThatFits(ProposedViewSize(width: width, height: nil))
        guard original.width.isFinite, original.height.isFinite else { return original }
        var lower: CGFloat = 0
        var upper = original.width
        for _ in 0..<12 {
            if upper - lower <= 0.5 { break }
            let candidate = (lower + upper) / 2
            let size = content.sizeThatFits(ProposedViewSize(width: candidate, height: nil))
            if size.height <= original.height + 0.5 && size.width <= candidate + 0.5 {
                upper = candidate
            } else {
                lower = candidate
            }
        }
        // Round outward so placement cannot accidentally wrap one more word.
        let result = content.sizeThatFits(
            ProposedViewSize(width: min(width, upper.rounded(.up)), height: nil))
        if cache.sizes.count >= 16 { cache.sizes.removeAll(keepingCapacity: true) }
        cache.sizes[width] = result
        return result
    }

    func placeSubviews(
        in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache
    ) {
        subviews.first?.place(
            at: bounds.origin, anchor: .topLeading,
            proposal: ProposedViewSize(width: bounds.width, height: nil))
    }
}
