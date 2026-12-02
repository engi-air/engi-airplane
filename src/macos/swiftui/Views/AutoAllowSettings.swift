import SwiftUI

struct AutoAllowSettings: View {
    @ObservedObject var row: SessionModel
    let store: MonitorStore
    @State private var contentHeight: CGFloat = 0
    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Auto allow once").font(.system(size: 12, weight: .semibold))
            if (row.data.autoAllow ?? []).isEmpty {
                Text("No saved questions. Enable Auto allow in a permission request to add one.")
                    .font(.system(size: 11)).foregroundStyle(dim)
            } else {
                ScrollView {
                    VStack(alignment: .leading, spacing: 6) {
                        ForEach(row.data.autoAllow ?? []) { rule in
                            HStack(alignment: .top, spacing: 8) {
                                Text(rule.question).font(.system(size: 11)).textSelection(.enabled)
                                    .fixedSize(horizontal: false, vertical: true).frame(
                                        maxWidth: .infinity, alignment: .leading)
                                FocusButton {
                                    store.send([
                                        "type": "removeAutoAllow", "session": row.id,
                                        "rule": rule.id,
                                    ])
                                } label: {
                                    Image(systemName: "xmark").frame(width: 24, height: 24)
                                }.buttonStyle(IconButtonStyle()).focusable(false).help(
                                    "Remove this auto allow rule"
                                )
                                .accessibilityLabel("Remove auto allow: \(rule.question)")
                            }
                        }
                    }.background(
                        GeometryReader { geometry in
                            Color.clear.preference(
                                key: AutoAllowContentHeight.self, value: geometry.size.height)
                        })
                }.frame(
                    height: min(
                        160,
                        contentHeight > 0
                            ? contentHeight : CGFloat((row.data.autoAllow ?? []).count) * 32)
                )
                .onPreferenceChange(AutoAllowContentHeight.self) { contentHeight = $0 }
            }
            if let error = row.data.autoAllowError {
                Text(error).font(.caption).foregroundStyle(amber)
            }
        }.padding(.leading, 38).padding(.vertical, 8).padding(.trailing, 4)
    }
}

private struct AutoAllowContentHeight: PreferenceKey {
    static var defaultValue: CGFloat { 0 }
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) {
        value = max(value, nextValue())
    }
}
