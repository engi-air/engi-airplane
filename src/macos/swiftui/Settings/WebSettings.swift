import AppKit
import SwiftUI

struct WebSettingsScreen: View {
    @ObservedObject var store: MonitorStore
    @State private var selected = ""
    @State private var remoteExpanded: Set<String> = []
    @State private var editing: Set<String> = []
    @State private var tokens: [String: String] = [:]
    private var data: WebData? { store.web }
    private var urls: [String] { data?.urls ?? [] }
    private var selectedURL: String { urls.contains(selected) ? selected : urls.first ?? "" }
    private var link: String {
        guard let i = urls.firstIndex(of: selectedURL), let links = data?.pairingLinks,
            links.indices.contains(i)
        else { return "" }
        return links[i]
    }
    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Toggle(
                isOn: Binding(
                    get: { data?.running ?? false },
                    set: {
                        web(
                            $0 ? ["action": "start", "listen": "0.0.0.0:8765"] : ["action": "stop"])
                    })
            ) {
                Text("Web access").font(.system(size: 15, weight: .bold)).frame(
                    maxWidth: .infinity, alignment: .leading)
            }.toggleStyle(.switch).disabled(store.webBusy)
            Text("Open your monitor in a browser on your phone.").foregroundStyle(dim)
            if data?.running == true {
                remote("ngrok", data?.ngrok)
                remote("tuna", data?.tuna)
                if let cloud = data?.tunnel {
                    if let url = cloud.url {
                        address(url.hasSuffix("/") ? url : url + "/", label: "Cloudflare")
                    } else {
                        HStack {
                            Text("Cloudflare")
                            Spacer()
                            Text(cloud.status ?? "not connected").foregroundStyle(dim)
                        }
                    }
                    if let error = cloud.error { Text(error).foregroundStyle(Color.orange) }
                }
                ForEach(urls.filter { !$0.hasPrefix("https://") }, id: \.self) { url in
                    address(
                        url, label: url.contains("127.0.0.1") ? "This computer" : "Local network")
                }
                Divider()
                if !selectedURL.isEmpty {
                    HStack {
                        Group {
                            if let destination = URL(string: link.isEmpty ? selectedURL : link) {
                                Link(selectedURL, destination: destination).foregroundStyle(
                                    keyFocus
                                ).underline()
                            } else {
                                Text(selectedURL).foregroundStyle(dim)
                            }
                        }
                        Spacer()
                        FocusButton {
                            pasteboardCopy(link)
                        } label: {
                            Image(systemName: "doc.on.doc")
                        }.buttonStyle(IconButtonStyle()).disabled(link.isEmpty)
                    }
                    HStack(spacing: 12) {
                        ProgressView(value: Double(data?.pairingExpiresIn ?? 0), total: 120).tint(
                            Color.purple)
                        Text("\(data?.pairingExpiresIn ?? 0) sec").foregroundStyle(dim)
                            .monospacedDigit()
                        FocusButton {
                            web(["action": "pair"])
                        } label: {
                            Image(systemName: "arrow.clockwise")
                        }.buttonStyle(IconButtonStyle()).disabled(store.webBusy)
                    }
                    HStack(alignment: .top, spacing: 18) {
                        if !link.isEmpty { PairingCode(link: link) }
                        VStack(alignment: .leading, spacing: 14) {
                            Text("Scan with your phone’s camera.")
                            Text(
                                selectedURL.hasPrefix("https:")
                                    ? "Works outside your Wi-Fi. Traffic passes through the selected tunnel."
                                    : selectedURL.contains("127.0.0.1")
                                        ? "Available on this computer only."
                                        : "Connect your phone to the same network.")
                            Text("The QR code renews automatically.")
                        }.foregroundStyle(dim)
                    }
                }
                Text("\(data?.devices?.count ?? 0) paired browsers").foregroundStyle(dim)
                ForEach(data?.devices ?? []) { device in
                    HStack {
                        Text(device.name).foregroundStyle(dim)
                        Spacer()
                        FocusButton("Revoke") { web(["action": "revoke", "id": device.id]) }
                            .buttonStyle(
                                GlassButtonStyle()
                            ).disabled(store.webBusy)
                    }
                }
                Text("Turning Web access off disconnects all browsers and stops the tunnels.").font(
                    .system(size: 10)
                ).foregroundStyle(dim)
            }
        }.font(.system(size: 12)).task {
            guard !store.fixture else { return }
            while !Task.isCancelled {
                if !store.webBusy {
                    web([
                        "action": data?.running == true && (data?.pairingExpiresIn ?? 0) == 0
                            ? "pair" : "status"
                    ])
                }
                try? await Task.sleep(nanoseconds: 1_000_000_000)
            }
        }.onDisappear { tokens = [:] }
    }

    private func web(_ control: [String: Any]) { store.send(["type": "web", "control": control]) }
    private func address(_ url: String, label: String) -> some View {
        FocusButton {
            selected = url
        } label: {
            HStack(spacing: 10) {
                Image(systemName: selectedURL == url ? "largecircle.fill.circle" : "circle")
                    .foregroundStyle(selectedURL == url ? keyFocus : dim)
                Text(label).foregroundStyle(ink)
                Spacer()
                Text("ready").foregroundStyle(dim)
            }
        }.buttonStyle(.plain)
    }
    @ViewBuilder private func remote(_ provider: String, _ remote: RemoteData?) -> some View {
        let saved = remote?.tokenSaved == true
        let ready = remote?.status == "ready"
        let status =
            ready
            ? "ready"
            : remote?.status == "starting"
                ? "connecting…"
                : remote?.status == "failed"
                    ? "connection failed" : saved ? "not connected" : "not configured"
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 6) {
                if let url = remote?.url {
                    FocusButton {
                        selected = url.hasSuffix("/") ? url : url + "/"
                    } label: {
                        Image(
                            systemName: selectedURL.trimmingCharacters(
                                in: CharacterSet(charactersIn: "/"))
                                == url.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
                                ? "largecircle.fill.circle" : "circle")
                    }.buttonStyle(.plain)
                } else {
                    Image(systemName: "circle").foregroundStyle(dim)
                }
                Text(provider)
                FocusButton {
                    if !remoteExpanded.insert(provider).inserted { remoteExpanded.remove(provider) }
                } label: {
                    Image(
                        systemName: remoteExpanded.contains(provider)
                            ? "chevron.down" : "chevron.right")
                }.buttonStyle(IconButtonStyle(size: 24))
                Spacer()
                Text(status).foregroundStyle(dim)
            }
            if remoteExpanded.contains(provider) {
                VStack(alignment: .leading, spacing: 7) {
                    if saved && !editing.contains(provider) {
                        HStack {
                            Text("Token stored securely in macOS Keychain").foregroundStyle(dim)
                            FocusButton("Change") { editing.insert(provider) }.buttonStyle(
                                GlassButtonStyle())
                            if !ready {
                                FocusButton("Reconnect") { web(["action": provider + "_start"]) }
                                    .buttonStyle(GlassButtonStyle()).disabled(store.webBusy)
                            }
                        }
                    } else {
                        Text(provider == "tuna" ? "API key" : "Token")
                        HStack {
                            SecureField(
                                "Paste token",
                                text: Binding(
                                    get: { tokens[provider] ?? "" }, set: { tokens[provider] = $0 })
                            ).textFieldStyle(.plain).padding(8).background(CommandSurface())
                            FocusButton {
                                openLink(
                                    store,
                                    provider == "ngrok"
                                        ? "https://dashboard.ngrok.com/get-started/your-authtoken"
                                        : "https://my.tuna.am/api_keys?lang=en")
                            } label: {
                                Image(systemName: "key")
                                Image(systemName: "arrow.up.right")
                            }.buttonStyle(GlassButtonStyle())
                            FocusButton("Connect") {
                                web([
                                    "action": provider + "_configure",
                                    "token": tokens[provider] ?? "",
                                ])
                                tokens[provider] = ""
                                editing.remove(provider)
                            }.buttonStyle(GlassButtonStyle()).disabled(
                                (tokens[provider] ?? "").trimmingCharacters(
                                    in: .whitespacesAndNewlines
                                ).isEmpty || store.webBusy)
                        }
                        Text("Will be stored securely in macOS Keychain.").font(.system(size: 10))
                            .foregroundStyle(dim)
                    }
                    if let error = remote?.error { Text(error).foregroundStyle(Color.orange) }
                }.padding(.leading, 16).overlay(alignment: .leading) {
                    Rectangle().fill(
                        LinearGradient(
                            colors: [dim.opacity(0.5), .clear], startPoint: .top, endPoint: .bottom)
                    ).frame(width: 1)
                }
            }
        }
    }
}
