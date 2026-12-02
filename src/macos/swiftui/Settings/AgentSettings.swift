import AppKit
import SwiftUI

struct AgentSettings: View {
    @ObservedObject var store: MonitorStore
    let data: SettingsData
    var showHeading = true
    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            if showHeading { Text("Detected agents").font(.system(size: 13)) }
            ForEach(data.agents) { agent in
                VStack(alignment: .leading, spacing: 5) {
                    HStack(spacing: 12) {
                        Text(agent.name).fontWeight(.semibold)
                        Text(agent.status).font(.system(size: 11)).foregroundStyle(
                            agent.failed ? Color.orange : green)
                        Spacer()
                    }
                    Text(agent.detail.isEmpty ? agent.next : agent.detail).font(.system(size: 11))
                        .foregroundStyle(dim)
                    if !agent.directory.isEmpty {
                        Text(agent.directory).font(.system(size: 10)).foregroundStyle(dim)
                            .textSelection(.enabled)
                    }
                }
            }
            if !data.agentNote.isEmpty {
                Text(data.agentNote).font(.system(size: 11)).foregroundStyle(dim)
            }
            HStack {
                Spacer()
                FocusButton(data.agentBusy ? "Checking…" : "Check & set up") {
                    store.send(["type": "preference", "name": "setup"])
                }.buttonStyle(GlassButtonStyle()).disabled(data.agentBusy)
            }
        }.font(.system(size: 13))
    }
}
