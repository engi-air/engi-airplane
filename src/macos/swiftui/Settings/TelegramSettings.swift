import AppKit
import SwiftUI

struct TelegramSettings: View {
    @ObservedObject var store: MonitorStore
    let data: TelegramPreference
    var sectioned = false
    @State private var name = "Engi AIR plane"
    @State private var username = ""
    @State private var token = ""
    @State private var waiting = false
    @State private var previousLink: String?
    private var setup: Bool { !data.connected || data.settingUp }
    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            if !setup {
                if sectioned {
                    Text("Connected").font(.system(size: 11)).foregroundStyle(green)
                } else {
                    Text("Telegram is connected").font(.system(size: 15, weight: .bold))
                }
                FlowLayout(gap: 10, rowGap: 8) {
                    Text("@" + data.username).font(.system(size: 13)).textSelection(.enabled)
                    FocusButton("Test") { action("test") }.buttonStyle(GlassButtonStyle())
                    FocusButton("Open") { openBot() }.buttonStyle(GlassButtonStyle())
                }
                HStack {
                    FocusButton("Change bot") { action("begin") }.buttonStyle(GlassButtonStyle())
                    FocusButton("Unlink bot") { action("disconnect") }.buttonStyle(
                        GlassButtonStyle())
                }
            } else {
                if !sectioned {
                    Text("Set up Telegram integration").font(.system(size: 15, weight: .bold))
                }
                Text("Set up your personal Telegram bot in a few simple steps.")
                Text(
                    "We chose personal Telegram bots over shared ones to protect your privacy. Your bot connects directly to the app running on your Mac, so your conversations never pass through our servers — only Telegram’s."
                ).foregroundStyle(dim)
                Text("Already have a bot? Just paste its token below.").foregroundStyle(dim)
                HStack {
                    Text("1. Open BotFather and send /newbot.").fontWeight(.semibold)
                    Spacer()
                    FocusButton("Open") {
                        openLink(store, "tg://resolve?domain=BotFather&text=%2Fnewbot")
                    }.buttonStyle(GlassButtonStyle())
                }
                Text("2. Choose your bot’s name and username").fontWeight(.semibold)
                HStack {
                    Text("Bot name:").frame(width: 82, alignment: .leading)
                    TextField("Bot name", text: $name).textFieldStyle(.plain).padding(8).background(
                        CommandSurface())
                    FocusButton("Copy") { pasteboardCopy(name) }.buttonStyle(GlassButtonStyle())
                }
                HStack {
                    Text("Bot username:").frame(width: 82, alignment: .leading)
                    TextField("Bot username", text: $username).textFieldStyle(.plain).padding(8)
                        .background(CommandSurface())
                    FocusButton {
                        username = suggestedUsername(random: true)
                    } label: {
                        Image(systemName: "arrow.clockwise")
                    }.buttonStyle(IconButtonStyle())
                    FocusButton("Copy") { pasteboardCopy(username) }.buttonStyle(GlassButtonStyle())
                }
                Text("Must be unique. Regenerate if the username is taken.").foregroundStyle(dim)
                Text("3. Copy the token from BotFather and paste it below.").fontWeight(.semibold)
                Text("Find it in BotFather’s last message.").foregroundStyle(dim)
                HStack {
                    SecureField("Paste the entire token from BotFather", text: $token)
                        .textFieldStyle(.plain).padding(8).background(CommandSurface())
                    FocusButton("Paste") {
                        token = NSPasteboard.general.string(forType: .string) ?? ""
                    }
                    .buttonStyle(GlassButtonStyle())
                }
                Text("Your bot token will be stored securely in macOS Keychain.").foregroundStyle(
                    dim)
                if data.connected {
                    Text("Your current bot stays connected until you start the new bot.")
                        .foregroundStyle(dim)
                }
                HStack {
                    FocusButton("Connect") {
                        waiting = true
                        previousLink = data.link
                        store.send([
                            "type": "telegram", "action": "connect",
                            "token": token.trimmingCharacters(in: .whitespacesAndNewlines),
                        ])
                        token = ""
                    }.buttonStyle(GlassButtonStyle(primary: true)).disabled(
                        token.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    if data.link != nil {
                        FocusButton("Open bot") { openBot() }.buttonStyle(GlassButtonStyle())
                    }
                    Spacer()
                    FocusButton("Cancel") {
                        waiting = false
                        token = ""
                        action("cancel")
                    }.buttonStyle(GlassButtonStyle())
                }
            }
            if !data.text.isEmpty && data.text != "Not connected" {
                Text(data.text).foregroundStyle(dim)
            }
        }.font(.system(size: 11)).onAppear {
            if username.isEmpty {
                username =
                    store.fixture ? "engiairplane_demo_user_bot" : suggestedUsername(random: false)
            }
        }
        .onChange(of: data.link) { _ in waiting = false }
        .onDisappear { token = "" }
    }

    private func action(_ name: String) { store.send(["type": "telegram", "action": name]) }
    private func openBot() {
        if let link = data.link {
            openLink(store, link)
        } else if !data.username.isEmpty {
            openLink(store, "https://t.me/" + data.username)
        }
    }

    private func suggestedUsername(random: Bool) -> String {
        let latin = (NSFullUserName().applyingTransform(.toLatin, reverse: false) ?? "my").folding(
            options: .diacriticInsensitive, locale: Locale(identifier: "en_US_POSIX")
        ).lowercased()
        let words = latin.components(
            separatedBy: CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyz0123456789").inverted
        ).filter { !$0.isEmpty }.joined(separator: "_")
        let suffix =
            random ? "_" + String(UUID().uuidString.lowercased().prefix(4)) + "_bot" : "_bot"
        let prefix = "engiairplane_"
        return prefix
            + String((words.isEmpty ? "my" : words).prefix(32 - prefix.count - suffix.count))
            .trimmingCharacters(in: CharacterSet(charactersIn: "_")) + suffix
    }
}
