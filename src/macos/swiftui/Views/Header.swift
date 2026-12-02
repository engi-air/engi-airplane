import AppKit
import SwiftUI

struct Header: View {
    @ObservedObject var summary: SummaryModel
    @ObservedObject var store: MonitorStore
    var decorative = true
    @Environment(\.colorScheme) private var scheme
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .top, spacing: 12) {
                Robot(large: true)
                VStack(alignment: .leading, spacing: 0) {
                    (Text("Engi ")
                        + Text("AIR").foregroundColor(
                            scheme == .dark ? rgb(0xc9b3ff) : rgb(0x7454b6)) + Text("plane"))
                        .font(.system(size: 16, weight: .semibold)).lineLimit(1)
                        .accessibilityLabel("Engi Airplane")
                    version
                }.frame(height: 35, alignment: .leading)
                    .frame(maxWidth: .infinity, alignment: .leading)
                toolbar
            }
            SessionCounts(summary: summary).font(.system(size: 11)).lineLimit(1)
                .padding(.leading, 52)
        }.padding(.horizontal, 12).padding(.top, 12).padding(.bottom, 31)
            .overlay(alignment: .bottom) { if decorative { HeaderDecoration().offset(y: 1) } }
    }

    @ViewBuilder private var version: some View {
        if let release = summary.available {
            FocusButton {
                store.send(["type": "release"])
            } label: {
                HStack(alignment: .center, spacing: 4) {
                    Text("♨").font(.system(size: 15, weight: .semibold))
                    Text("\(release.version) available").font(.system(size: 10, weight: .semibold))
                }
                .foregroundStyle(rgb(0xd3adff))
                .lineLimit(1)
            }.buttonStyle(.plain).actionPointer().focusable(false)
                .help("A new version is available")
        } else {
            Text("v\(summary.version)").font(.system(size: 10))
                .foregroundStyle(dim).lineLimit(1)
                .help(summary.checked ? "Up to date" : "Not checked yet")
        }
    }

    private var toolbar: some View {
        HStack(spacing: 2) {
            FocusButton {
                store.send(["type": "project"])
            } label: {
                Group {
                    if let icon = store.projectIcon {
                        Image(nsImage: icon).renderingMode(.template).resizable().scaledToFit()
                            .frame(width: 15, height: 15)
                    } else {
                        toolbarSymbol("chevron.left.forwardslash.chevron.right")
                    }
                }.frame(width: 24, height: 28)
            }.help("Open project on GitHub")
            FocusButton {
                store.focus.target = nil
                store.showSettings = true
            } label: {
                toolbarSymbol("gearshape")
            }.help("Settings")
            FocusButton {
                store.send(["type": "quit"])
            } label: {
                toolbarSymbol("power")
            }.help("Quit Engi Airplane")
            if !store.detached {
                FocusButton {
                    store.send(["type": "pin"])
                } label: {
                    toolbarSymbol("pin")
                }.help("Detach window")
            }
        }.font(.system(size: 14)).foregroundStyle(dim).buttonStyle(IconButtonStyle()).focusable(
            false)
    }

    private func toolbarSymbol(_ name: String) -> some View {
        Image(systemName: name).resizable().scaledToFit().frame(width: 15, height: 15)
            .frame(width: 24, height: 28)
    }
}

struct SessionCounts: View {
    @ObservedObject var summary: SummaryModel
    var text: Text {
        summary.text.components(separatedBy: " · ").enumerated().reduce(Text("")) { result, item in
            let color: Color =
                item.element.contains("waiting")
                ? amber
                : item.element.contains("working")
                    ? green : item.element.contains("finished") ? rgb(0x8cd8ff) : dim
            return result + Text(item.offset == 0 ? "" : " · ").foregroundColor(dim)
                + Text(item.element).foregroundColor(color)
        }
    }
    var body: some View { text }
}
