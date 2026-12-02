import AppKit
import SwiftUI

struct UsageFooter: View {
    @ObservedObject var model: FooterModel
    let store: MonitorStore
    @State private var expanded = false
    @State private var pending: UInt64?
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        VStack(spacing: 4) {
            if model.usage.isEmpty {
                quotaCard(nil, index: 0)
            } else {
                ForEach(Array(model.usage.enumerated()), id: \.offset) { index, usage in
                    quotaCard(usage, index: index)
                }
            }
        }.frame(maxWidth: 284).padding(.horizontal, 16).padding(.bottom, 16).padding(.top, 8)
    }

    private func quotaCard(_ usage: UsageData?, index: Int) -> some View {
        UpwardQuotaCard {
            if index == 0 && expanded { resetInventory }
            if index == 0 {
                FocusButton {
                    toggleResets()
                } label: {
                    quotaRow(usage, index: index).contentShape(Capsule())
                }
                .buttonStyle(.plain).focusable(false).actionPointer()
                .accessibilityLabel(
                    expanded ? "Hide usage limit resets" : "Show usage limit resets"
                )
                .help("Usage limit resets")
            } else {
                quotaRow(usage, index: index)
            }
        }.zIndex(index == 0 ? 1 : 0)
    }

    private var resetInventory: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text("Usage limit resets").fontWeight(.semibold)
                if let count = model.resets.availableCount {
                    Text("\(count) available").foregroundStyle(dim)
                }
                Spacer()
                Text("Expires")
            }
            if let generation = pending,
                model.resets.generation <= generation || model.resets.phase == "loading"
            {
                ProgressView().controlSize(.small).frame(maxWidth: .infinity)
            } else if let error = model.resets.error {
                Text(error).foregroundStyle(Color.orange)
            } else if let credits = model.resets.credits, !credits.isEmpty {
                ForEach(Array(credits.enumerated()), id: \.offset) { _, credit in
                    HStack {
                        Text(credit.title)
                        Spacer()
                        Text(date(credit.expiresAt, full: true)).foregroundStyle(dim)
                    }
                }
            } else {
                Text("No usage limit resets available.").foregroundStyle(dim)
            }
        }.font(.system(size: 11)).padding(.horizontal, 13).padding(.top, 12).padding(.bottom, 8)
    }

    private func quotaRow(_ usage: UsageData?, index: Int) -> some View {
        HStack(spacing: 10) {
            Text(usage?.name ?? "Codex usage").font(.system(size: 11)).lineLimit(1).fixedSize()
            GeometryReader { geometry in
                ZStack(alignment: .leading) {
                    Capsule().fill(rgb(0x79639c).opacity(scheme == .dark ? 0.24 : 0.18))
                    if let usage, let remaining = usage.remaining {
                        Capsule().fill(
                            LinearGradient(
                                colors: [tint(usage).opacity(0.85), tint(usage)],
                                startPoint: .leading, endPoint: .trailing)
                        )
                        .overlay(Capsule().strokeBorder(Color.white.opacity(0.18), lineWidth: 0.5))
                        .shadow(color: tint(usage).opacity(0.25), radius: 4)
                        .frame(
                            width: geometry.size.width * CGFloat(max(0, min(100, remaining))) / 100)
                    }
                }
            }.frame(height: 8)
            Text(usage?.remaining.map { "\($0)%" } ?? "—").font(
                .system(size: 11, weight: (usage?.remaining ?? 100) <= 40 ? .bold : .regular)
            )
            .foregroundStyle(
                usage.map {
                    ($0.remaining ?? 0) >= 50 || ($0.remaining ?? 100) <= 40 ? tint($0) : quotaText
                } ?? quotaText
            )
            .fixedSize()
            HStack(spacing: 4) {
                Text(date(usage?.resetsAt, short: (usage?.minutes ?? 10080) < 1440)).font(
                    .system(size: 11)
                ).foregroundStyle(quotaText).fixedSize()
            }.padding(.leading, 12)
        }.padding(.horizontal, 12).frame(height: 30)
    }

    private func toggleResets() {
        expanded.toggle()
        if expanded {
            pending =
                model.resets.phase == "loading"
                ? (model.resets.generation > 0 ? model.resets.generation - 1 : 0)
                : model.resets.generation
            store.send(["type": "readUsageResets"])
        }
    }

    private var quotaText: Color { rgb(scheme == .dark ? 0xc0afd8 : 0x776385) }
    private func tint(_ usage: UsageData) -> Color {
        Color(
            red: Double(usage.rgb[0]) / 255, green: Double(usage.rgb[1]) / 255,
            blue: Double(usage.rgb[2]) / 255)
    }

    private func date(_ seconds: Int64?, full: Bool = false, short: Bool = false) -> String {
        guard let seconds else { return "—" }
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.dateFormat = full ? "HH:mm 'on' d MMM yyyy" : short ? "HH:mm" : "MMM d"
        return formatter.string(from: Date(timeIntervalSince1970: Double(seconds)))
    }
}

// The inventory paints above the quota row without entering the window's
// natural-height measurement or changing the scroller's bottom inset.
struct UpwardQuotaCard<Content: View>: View {
    @ViewBuilder var content: Content
    var body: some View {
        VStack(spacing: 0) { content }
            .fixedSize(horizontal: false, vertical: true)
            .background(QuotaSurface())
            .frame(height: 30, alignment: .bottom)
    }
}
