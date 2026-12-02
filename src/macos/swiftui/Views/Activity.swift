import AppKit
import SwiftUI

struct WorkCaption: View {
    let text: String
    let active: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    var body: some View {
        TimelineView(.animation(minimumInterval: 0.1, paused: !active || reduceMotion)) { tick in
            let phase =
                tick.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 6) / 5
            Text(text).font(.system(size: 11)).foregroundStyle(dim).lineLimit(1).overlay {
                if active && !reduceMotion && phase < 1 {
                    GeometryReader { geometry in
                        LinearGradient(
                            colors: [.clear, green.opacity(0.8), green, .clear],
                            startPoint: .leading, endPoint: .trailing
                        )
                        .frame(width: geometry.size.width * 0.36).offset(
                            x: geometry.size.width * (-0.4 + phase * 1.8))
                    }.mask(
                        Text(text).font(.system(size: 11)).lineLimit(1).frame(
                            maxWidth: .infinity, alignment: .leading)
                    ).shadow(color: green.opacity(0.4), radius: 3)
                }
            }
        }
    }
}

struct StopControl: View {
    let busy: Bool
    let action: () -> Void
    @State private var hover = false
    var body: some View {
        FocusButton(action: action) {
            HStack(spacing: 6) {
                if hover || busy {
                    Text(busy ? "Stopping…" : "Stop").font(.system(size: 11, weight: .semibold))
                }
                RoundedRectangle(cornerRadius: 1).frame(width: 8, height: 8)
            }.foregroundStyle(
                hover
                    ? Color(red: 1, green: 0.27, blue: 0.35)
                    : Color(red: 0.93, green: 0.57, blue: 0.6)
            )
            .padding(.horizontal, hover || busy ? 10 : 0).frame(minWidth: 28, minHeight: 28)
            .background { if hover { HoverPlate(shape: Capsule()) } }
            .overlay(
                Capsule().strokeBorder(hover ? .clear : Color.white.opacity(0.15), lineWidth: 2)
            )
            .contentShape(Capsule())
        }.buttonStyle(.plain).focusable(false).onHover {
            hover = $0
            if $0 { NSCursor.pointingHand.set() } else { NSCursor.arrow.set() }
        }.disabled(busy).help("Interrupt current turn")
    }
}
