import AppKit
import SwiftUI

struct ApplicationSettings: View {
    @ObservedObject var store: MonitorStore
    let data: SettingsData
    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("Show sessions in the monitor").font(.system(size: 11)).foregroundStyle(dim)
            ForEach(data.applications) { app in
                Toggle(
                    isOn: Binding(
                        get: { app.enabled },
                        set: {
                            store.send([
                                "type": "preference", "name": "application", "application": app.id,
                                "enabled": $0,
                            ])
                        })
                ) {
                    HStack(spacing: 12) {
                        if let icon = store.icon(app.iconPath) {
                            Image(nsImage: icon).resizable().frame(width: 20, height: 20)
                        }
                        Text(app.name)
                        Spacer(minLength: 12)
                    }
                }.toggleStyle(.switch)
            }
            if data.applications.isEmpty {
                Text("Applications appear here when their sessions are discovered.")
                    .foregroundStyle(dim)
            }
        }.font(.system(size: 12))
    }
}
