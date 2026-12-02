import AppKit
import SwiftUI

/// Application activation and session navigation are independent split targets.
struct ApplicationDestination: View {
    @ObservedObject var row: SessionModel
    let store: MonitorStore
    @ObservedObject private var focus: FocusModel
    @State private var hover = false
    @State private var hoveredPart: Bool?

    init(row: SessionModel, store: MonitorStore) {
        self.row = row
        self.store = store
        focus = store.focus
    }

    private var revealed: Bool {
        hover || focus.target == .application(row.id) || focus.target == .destination(row.id)
    }

    var body: some View {
        if let icon = store.icon(row.data.iconPath) {
            HStack(spacing: 0) {
                FocusButton {
                    store.activateApplication(row)
                } label: {
                    Image(nsImage: icon).resizable().frame(width: 16, height: 16)
                        .overlay {
                            if row.data.application == "Terminal" {
                                RoundedRectangle(cornerRadius: 4)
                                    .strokeBorder(Color.white.opacity(0.42), lineWidth: 0.35)
                            }
                        }
                        .frame(width: 28, height: 28).contentShape(Rectangle())
                        .background { if hoveredPart == false { HoverSurface() } }
                        .overlay(
                            KeyboardOutline(
                                shape: Circle(), visible: focus.target == .application(row.id)))
                }.buttonStyle(.plain).focusable(false).actionPointer()
                    .focusGeometry(.application(row.id))
                    .help("Activate \(row.data.application); keep monitor open")
                    .accessibilityLabel("Activate \(row.data.application)")
                    .onHover { inside in hoveredPart = inside ? false : nil }
                Group {
                    Rectangle().fill(dim.opacity(0.35)).frame(width: 1, height: 14)
                    FocusButton {
                        store.openSession(row)
                    } label: {
                        Image(systemName: "arrow.right").font(.system(size: 12))
                            .frame(width: 28, height: 28).contentShape(Rectangle())
                            .background { if hoveredPart == true { HoverSurface() } }
                            .overlay(
                                KeyboardOutline(
                                    shape: Circle(), visible: focus.target == .destination(row.id)))
                    }.buttonStyle(.plain).focusable(false).actionPointer()
                        .focusGeometry(.destination(row.id))
                        .help("Switch to session in \(row.data.application)")
                        .accessibilityLabel("Switch to session in \(row.data.application)")
                        .onHover { inside in hoveredPart = inside ? true : nil }
                }.opacity(revealed ? 1 : 0).allowsHitTesting(revealed)
                    .accessibilityHidden(!revealed)
            }.foregroundStyle(dim).background {
                if revealed { HoverPlate(shape: Capsule()) }
            }.clipShape(Capsule()).onHover { hover = $0 }
        }
    }
}
