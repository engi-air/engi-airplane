import SwiftUI

struct IntegrationSettings: View {
    @ObservedObject var store: MonitorStore
    let data: SettingsData
    var body: some View {
        VStack(alignment: .leading, spacing: 20) {
            VStack(alignment: .leading, spacing: 12) {
                heading("Applications", symbol: "square.grid.2x2")
                ApplicationSettings(store: store, data: data)
            }
            Divider().opacity(0.25)
            VStack(alignment: .leading, spacing: 12) {
                heading("Agents")
                AgentSettings(store: store, data: data, showHeading: false)
            }
            Divider().opacity(0.25)
            VStack(alignment: .leading, spacing: 12) {
                heading("Telegram", symbol: "paperplane")
                TelegramSettings(store: store, data: data.telegram, sectioned: true)
            }
        }.frame(maxWidth: .infinity, alignment: .leading)
    }
    private func heading(_ text: String, symbol: String? = nil) -> some View {
        HStack(spacing: 10) {
            if let symbol {
                Image(systemName: symbol).font(.system(size: 21)).frame(width: 28, height: 28)
                    .foregroundStyle(dim)
            } else {
                Robot().frame(width: 28, height: 28)
            }
            Text(text).font(.system(size: 18, weight: .semibold))
        }
    }
}
