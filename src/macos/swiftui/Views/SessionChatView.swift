import SwiftUI

struct SessionChatView: View {
    @ObservedObject var row: SessionModel
    @ObservedObject var store: MonitorStore
    @ObservedObject private var focus: FocusModel
    let mesh: NSImage?
    @StateObject private var scrolling = ChatScrollController()
    @Environment(\.colorScheme) private var scheme

    init(row: SessionModel, store: MonitorStore, mesh: NSImage?) {
        self.row = row
        self.store = store
        self.mesh = mesh
        self.focus = store.focus
    }

    var body: some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 0) {
                SessionHeader(row: row, store: store, focus: store.focus, chat: true)
                SessionCounts(summary: store.summary).font(.system(size: 11))
                    .padding(.leading, 38).padding(.bottom, 3)
            }.padding(.horizontal, 12).padding(.top, 3)
                .overlay(alignment: .bottom) { Divider().opacity(0.25) }
            ScrollViewReader { proxy in
                ScrollView {
                    VStack(alignment: .leading, spacing: 0) {
                        if row.historyPagePending || row.data.history?.loading == true {
                            ProgressView("Loading previous messages…").controlSize(.small)
                                .font(.caption).foregroundStyle(dim).padding(.vertical, 8)
                        }
                        if let error = row.historyPageError ?? row.data.history?.error {
                            HStack {
                                Text(error).font(.caption).foregroundStyle(amber)
                                FocusButton("Retry") { loadPrevious(retry: true) }
                                    .buttonStyle(GlassButtonStyle()).focusable(false)
                            }.padding(.leading, 38).padding(.vertical, 8)
                        }
                        SessionContent(row: row, store: store, chat: true)
                    }.backgroundPreferenceValue(MessageMarkers.self) { markers in
                        SessionThreadLine(
                            color: row.data.status == "waiting"
                                ? amber : row.data.status == "working" ? green : dim,
                            working: row.data.status == "working", markers: markers, chat: true)
                    }.padding(.horizontal, 12).padding(.top, 8)
                        .background(ChatScrollObserver(controller: scrolling))
                }.frame(maxWidth: .infinity, maxHeight: .infinity)
                    .onChange(of: focus.geometryReveal) {
                        if let target = $0 { proxy.scrollTo(target) }
                    }
            }
            HStack(alignment: .bottom, spacing: 6) {
                SessionComposer(row: row, store: store)
                if row.data.canStop && row.data.request == nil {
                    StopControl(busy: row.data.stopping) {
                        store.send(["type": "interrupt", "session": row.id])
                    }.focusGeometry(.stop(row.id))
                        .overlay(
                            KeyboardOutline(
                                shape: Capsule(), visible: focus.target == .stop(row.id)))
                }
            }.padding(.horizontal, 8).padding(.vertical, 6)
                .overlay(alignment: .top) { Divider().opacity(0.25) }
                .overlay(alignment: .topTrailing) {
                    FocusButton {
                        scrolling.latest()
                    } label: {
                        HistorySymbol(latest: true).frame(width: 28, height: 28)
                    }.buttonStyle(IconButtonStyle()).focusable(false)
                        .background(Circle().fill(scheme == .dark ? rgb(0x30283f) : rgb(0xeeeaf5)))
                        .overlay(Circle().strokeBorder(dim.opacity(0.25), lineWidth: 1))
                        .shadow(color: .black.opacity(0.2), radius: 4, y: 2)
                        .accessibilityLabel("Scroll to latest message").help(
                            "Scroll to latest message"
                        )
                        .padding(.trailing, 12).offset(y: -36)
                }
        }.foregroundStyle(ink).frame(minWidth: 460, maxWidth: .infinity, maxHeight: .infinity)
            .background {
                if let mesh { MeshBackdrop(image: mesh).allowsHitTesting(false) }
            }.background(scheme == .dark ? rgb(0x14151c) : rgb(0xf6f6f9))
            .onPreferenceChange(FocusButtons.self) { focus.chatButtons = $0 }
            .onPreferenceChange(FocusFrames.self) { store.focus.chatFrames = $0 }
            .onAppear {
                scrolling.nearTop = { loadPrevious() }
                if !row.historyPagePending && row.data.history?.loading != true {
                    scrolling.finishInitialLoad()
                }
            }
            .onChange(of: row.messageGroups.map(\.id)) { _ in
                if !row.historyPagePending && row.data.history?.loading != true {
                    if scrolling.initialBottom {
                        scrolling.finishInitialLoad()
                    } else {
                        scrolling.finishPrepend()
                    }
                }
            }
            .onChange(of: row.historyPagePending || row.data.history?.loading == true) { loading in
                if !loading {
                    if scrolling.initialBottom {
                        scrolling.finishInitialLoad()
                    } else {
                        scrolling.finishPrepend()
                    }
                }
            }
    }

    private func loadPrevious(retry: Bool = false) {
        guard store.chat === row, !row.historyPagePending, row.data.history?.loading != true,
            retry || (row.historyPageError == nil && row.data.history?.error == nil),
            row.recentStart > 0 || row.data.history?.exhausted != true
        else { return }
        scrolling.beginPrepend()
        store.previousMessage(row)
        if !row.historyPagePending { scrolling.finishPrepend() }
    }
}
