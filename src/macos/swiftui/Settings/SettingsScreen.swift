import AppKit
import SwiftUI

struct SettingsScreen: View {
    @ObservedObject var store: MonitorStore
    @ObservedObject private var focus: FocusModel
    let mesh: NSImage?
    @State private var height: CGFloat = 380
    private let tabs = [
        ("General", "gearshape"), ("Repositories", "folder"),
        ("Integrations", "puzzlepiece.extension"), ("Web", "network"),
    ]
    init(store: MonitorStore, mesh: NSImage?) {
        self.store = store
        self.mesh = mesh
        self.focus = store.focus
    }
    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: 24) {
                    HStack(spacing: 16) {
                        FocusButton("‹ Sessions") {
                            store.showSettings = false
                            store.recordingShortcut = false
                        }.buttonStyle(SettingsBackStyle())
                        Text("Settings").font(.system(size: 18, weight: .bold))
                        Spacer()
                        Text("v" + store.summary.version).font(.system(size: 10)).foregroundStyle(
                            dim)
                    }
                    HStack(spacing: 4) {
                        ForEach(0..<tabs.count, id: \.self) { index in
                            FocusButton {
                                store.recordingShortcut = false
                                store.settingsTab = index
                            } label: {
                                VStack(spacing: 10) {
                                    Image(systemName: tabs[index].1).font(.system(size: 22)).frame(
                                        height: 28)
                                    Text(tabs[index].0).font(.system(size: 11))
                                }.frame(maxWidth: .infinity).frame(height: 66).contentShape(
                                    RoundedRectangle(cornerRadius: 12))
                            }
                            .buttonStyle(SettingsTabStyle(selected: store.settingsTab == index))
                        }
                    }
                    if let data = store.settings {
                        Group {
                            switch store.settingsTab {
                            case 0: GeneralSettings(store: store, data: data)
                            case 1: RepositorySettings(store: store, data: data)
                            case 2: IntegrationSettings(store: store, data: data)
                            default: WebSettingsScreen(store: store)
                            }
                        }.padding(.horizontal, 6)
                        if let error = data.error {
                            Text(error).font(.system(size: 11)).foregroundStyle(Color.orange)
                        }
                    } else {
                        ProgressView().frame(maxWidth: .infinity)
                    }
                    if let error = store.error {
                        Text(error).font(.system(size: 11)).foregroundStyle(Color.orange)
                    }
                }.padding(18).background { if let mesh { MeshBackdrop(image: mesh) } }
                    .background(
                        GeometryReader { g in
                            Color.clear.preference(key: ContentHeight.self, value: g.size.height)
                        })
            }.onChange(of: focus.geometryReveal) { if let target = $0 { proxy.scrollTo(target) } }
        }.onPreferenceChange(FocusButtons.self) { focus.settingsButtons = $0 }
            .onDisappear { focus.settingsButtons = [:] }
            .foregroundStyle(ink).frame(minWidth: 460).onPreferenceChange(ContentHeight.self) {
                if abs(height - $0) > 1 {
                    height = $0
                    store.send(["type": "resize", "height": max(240, height)])
                }
            }
    }
}

struct SettingsBackStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        Surface(configuration: configuration)
    }

    private struct Surface: View {
        let configuration: Configuration
        @State private var hover = false
        var body: some View {
            configuration.label.font(.system(size: 12)).foregroundStyle(dim).padding(.horizontal, 6)
                .padding(.vertical, 7).contentShape(RoundedRectangle(cornerRadius: 12)).background {
                    if hover { HoverPlate(shape: RoundedRectangle(cornerRadius: 12)) }
                }.opacity(configuration.isPressed ? 0.7 : 1).onHover {
                    hover = $0
                    if $0 { NSCursor.pointingHand.set() } else { NSCursor.arrow.set() }
                }
        }
    }
}

struct SettingsTabStyle: ButtonStyle {
    let selected: Bool
    func makeBody(configuration: Configuration) -> some View {
        Surface(configuration: configuration, selected: selected)
    }

    private struct Surface: View {
        let configuration: Configuration
        let selected: Bool
        @State private var hover = false
        var body: some View {
            configuration.label.foregroundStyle(selected ? ink : dim).background {
                if selected || hover {
                    HoverPlate(shape: RoundedRectangle(cornerRadius: 12)).opacity(
                        selected ? 1 : 0.6)
                }
            }.opacity(configuration.isPressed ? 0.7 : 1).onHover {
                hover = $0
                if $0 { NSCursor.pointingHand.set() } else { NSCursor.arrow.set() }
            }
        }
    }
}
