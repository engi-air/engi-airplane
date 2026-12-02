import AppKit
import SwiftUI

struct RootView: View {
    @ObservedObject var store: MonitorStore
    let mesh: NSImage?
    var body: some View {
        ZStack(alignment: .top) {
            MonitorView(store: store, mesh: mesh).opacity(store.showSettings ? 0 : 1)
                .allowsHitTesting(!store.showSettings && store.repositoryAction?.visible != true)
                .accessibilityHidden(store.showSettings || store.repositoryAction?.visible == true)
            if store.showSettings {
                SettingsScreen(store: store, mesh: mesh).allowsHitTesting(
                    store.repositoryAction?.visible != true
                ).accessibilityHidden(store.repositoryAction?.visible == true)
            }
            if let operation = store.repositoryAction, operation.visible {
                Color.black.opacity(0.5).ignoresSafeArea()
                RepositoryOperationView(store: store, operation: operation)
                    .id(operation.plan?.id ?? operation.phase)
                    .frame(maxHeight: .infinity, alignment: .center)
            }
        }.environment(\.monitorFocus, store.focus)
    }
}

struct MonitorView: View {
    @ObservedObject var store: MonitorStore
    let mesh: NSImage?
    var body: some View {
        ZStack {
            MonitorListView(store: store, mesh: mesh)
                .opacity(store.chat == nil ? 1 : 0)
                .allowsHitTesting(store.chat == nil).accessibilityHidden(store.chat != nil)
            if let row = store.chat {
                SessionChatView(row: row, store: store, mesh: mesh).id(row.id)
            }
        }
    }
}

struct MonitorListView: View {
    @ObservedObject var store: MonitorStore
    @ObservedObject var focus: FocusModel
    let mesh: NSImage?
    @Environment(\.colorScheme) private var scheme
    private let contentOverlap: CGFloat = 16
    @StateObject private var backdrop = ListBackdropState()
    @State private var measuredHeight: CGFloat = 0
    @State private var footerHeight: CGFloat = 46
    init(store: MonitorStore, mesh: NSImage?) {
        self.store = store
        self.focus = store.focus
        self.mesh = mesh
    }
    var body: some View {
        ScrollViewReader { proxy in
            VStack(spacing: 0) {
                Header(summary: store.summary, store: store, decorative: false)
                    .background(
                        GeometryReader { geometry in
                            Color.clear.preference(
                                key: MonitorMeasurements.self,
                                value: MonitorMetrics(header: geometry.size.height))
                        }
                    ).zIndex(1)
                ScrollView {
                    MonitorDocument(store: store, includeHeader: false).background(
                        GeometryReader { geometry in
                            Color.clear.preference(
                                key: MonitorMeasurements.self,
                                value: MonitorMetrics(content: geometry.size.height)
                            )
                            .preference(
                                key: ListScrollOrigin.self,
                                value: geometry.frame(in: .named("monitor-list-viewport")).minY
                                    - contentOverlap)
                        }
                    )
                    .padding(.top, contentOverlap)
                    .padding(.bottom, footerHeight)
                }.coordinateSpace(name: "monitor-list-viewport")
                    .mask {
                        VStack(spacing: 0) {
                            LinearGradient(
                                colors: [.clear, .black], startPoint: .top, endPoint: .bottom
                            )
                            .frame(height: 32)
                            Color.black
                        }
                    }
                    .overlay(alignment: .bottom) {
                        UsageFooter(model: store.footer, store: store).frame(maxWidth: .infinity)
                            .background(
                                GeometryReader { geometry in
                                    Color.clear.preference(
                                        key: MonitorMeasurements.self,
                                        value: MonitorMetrics(footer: geometry.size.height))
                                })
                    }
                    .padding(.top, -contentOverlap)
            }
            .background(ScrollingListBackdrop(state: backdrop, image: mesh))
            .background(scheme == .dark ? rgb(0x14151c) : rgb(0xf6f6f9))
            .onPreferenceChange(ListScrollOrigin.self) { value in
                if abs(backdrop.offset - value) > 0.01 { backdrop.offset = value }
            }
            .onPreferenceChange(FocusButtons.self) { focus.listButtons = $0 }
            .onPreferenceChange(FocusFrames.self) { focus.listFrames = $0 }
            .onChange(of: focus.geometryReveal) { target in
                if store.chat == nil, let target { proxy.scrollTo(target) }
            }
            .onPreferenceChange(MonitorMeasurements.self) { metrics in
                guard metrics.header > 0, metrics.content > 0, metrics.footer > 0 else { return }
                footerHeight = metrics.footer
                backdrop.headerHeight = metrics.header
                backdrop.documentHeight = metrics.height
                if abs(measuredHeight - metrics.height) > 1 {
                    measuredHeight = metrics.height
                    resize()
                }
            }
            .onChange(of: store.chat?.id) { if $0 == nil { resize() } }
            .onChange(of: store.showSettings) { if !$0 { resize() } }
            .onChange(of: store.repositoryAction?.visible) { if $0 != true { resize() } }
            .onAppear {
                // Initial focus is seeded before mounting; reveal it without
                // animating the first layout. Later keyboard moves animate.
                if store.chat == nil, let key = focus.reveal {
                    proxy.scrollTo(key, anchor: .center)
                }
            }
            .onChange(of: focus.reveal) { key in
                if store.chat == nil, let key {
                    withAnimation(.easeInOut(duration: 0.15)) {
                        proxy.scrollTo(key, anchor: .center)
                    }
                }
            }
        }.foregroundStyle(ink).frame(minWidth: 460)
    }

    private func resize() {
        if store.embedded && !store.showSettings && store.chat == nil
            && store.repositoryAction?.visible != true
        {
            store.send(["type": "resize", "height": max(100, measuredHeight)])
        }
    }
}
