import AppKit
import SwiftUI

// Animate only the revealed height; content remains anchored below its header.
struct DisclosureLayout: Layout {
    var progress: CGFloat
    var animatableData: CGFloat {
        get { progress }
        set { progress = newValue }
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let view = subviews.first else { return .zero }
        let size = view.sizeThatFits(ProposedViewSize(width: proposal.width, height: nil))
        return CGSize(width: size.width, height: size.height * max(0, min(1, progress)))
    }

    func placeSubviews(
        in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()
    ) {
        guard let view = subviews.first else { return }
        let size = view.sizeThatFits(ProposedViewSize(width: bounds.width, height: nil))
        view.place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(size))
    }
}

struct RevealSection: ViewModifier, Animatable {
    nonisolated var progress: CGFloat
    nonisolated var animatableData: CGFloat {
        get { progress }
        set { progress = newValue }
    }

    func body(content: Content) -> some View {
        DisclosureLayout(progress: progress) { content }.clipped()
    }
}

// Measure/wrap complete action blocks; never split an action from its disclosure.
struct FlowLayout: Layout {
    var gap: CGFloat = 10
    var rowGap: CGFloat = 10
    var fillWidth = true
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        arrange(proposal.width ?? 500, subviews).0
    }

    func placeSubviews(
        in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()
    ) {
        let positions = arrange(bounds.width, subviews).1
        for (index, view) in subviews.enumerated() {
            view.place(
                at: CGPoint(
                    x: bounds.minX + positions[index].0.x, y: bounds.minY + positions[index].0.y),
                proposal: ProposedViewSize(positions[index].1))
        }
    }

    private func arrange(_ width: CGFloat, _ views: Subviews) -> (CGSize, [(CGPoint, CGSize)]) {
        var x: CGFloat = 0
        var y: CGFloat = 0
        var height: CGFloat = 0
        var points: [(CGPoint, CGSize)] = []
        for view in views {
            let natural = view.sizeThatFits(.unspecified)
            let size = view.sizeThatFits(
                ProposedViewSize(width: min(width, natural.width), height: nil))
            if x > 0 && x + size.width > width {
                x = 0
                y += height + rowGap
                height = 0
            }
            points.append((CGPoint(x: x, y: y), size))
            x += size.width + gap
            height = max(height, size.height)
        }
        let usedWidth = points.map { $0.0.x + $0.1.width }.max() ?? 0
        return (CGSize(width: fillWidth ? width : usedWidth, height: y + height), points)
    }
}

struct FlowActions<Content: View>: View {
    let actions: [ActionData]
    @ViewBuilder var content: (ActionData) -> Content
    var body: some View { FlowLayout(fillWidth: false) { ForEach(actions) { content($0) } } }
}

struct ContentHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) {
        value = max(value, nextValue())
    }
}

struct MonitorMetrics: Equatable {
    var header: CGFloat = 0
    var content: CGFloat = 0
    var footer: CGFloat = 0
    var height: CGFloat { header + content + footer }
}

struct MonitorMeasurements: PreferenceKey {
    static let defaultValue = MonitorMetrics()
    static func reduce(value: inout MonitorMetrics, nextValue: () -> MonitorMetrics) {
        let next = nextValue()
        value.header = max(value.header, next.header)
        value.content = max(value.content, next.content)
        value.footer = max(value.footer, next.footer)
    }
}
