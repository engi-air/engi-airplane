# Engi AIR plane

<div align="center">
  <img src="assets/EngiRobot.png" width="128" alt="Engi AIR plane">

  **Agentic Engineering Environment**

  Engineering AI Robot Plane · **Just attach.**

  [Download for macOS (Apple Silicon)](https://github.com/melsomino/engi-airplane/releases/latest/download/Engi-AIR-plane-apple-silicon.dmg) · [Install on Ubuntu](#build-from-source-ubuntu) · [Releases](https://github.com/melsomino/engi-airplane/releases)

  macOS 13+ · Ubuntu GNOME (experimental) · Rust · Apache-2.0
</div>

Engi AIR plane keeps track of your coding agent sessions across terminals, VS Code, and desktop apps.

It shows which agents are working, which are waiting for input, and what they're asking you to approve. You can respond from the monitor, desktop notifications, or Telegram without switching back to the agent's window.

Engi attaches to existing agent sessions and working contexts so you can keep using your terminal or editor. Some integrations require the setup described below. Choose **Add → a folder** in the repository filter to open a fresh Codex conversation, then send its first message when ready. You can also resume saved Codex conversations. The Codex daemon owns execution across app restarts. Choosing a folder does not start a model turn or change another conversation.

## Demo

The demo and screenshots were recorded before the rebrand; names and layout may differ from the current interface.

https://github.com/user-attachments/assets/f491aea5-8d64-4dc3-ad42-f22e84ae4da0

### Multiple Codex sessions

![Engi AIR plane showing four working Codex sessions over VS Code](docs/images/sessions.png)

## Platforms

Codex is the primary integration. Claude Code and Cline support is experimental.

| | macOS | Ubuntu GNOME |
|---|---|---|
| System integration | Menu bar | GNOME top panel extension |
| Monitor interface | Shared web interface with native macOS integration | Native GTK 3 |
| Codex connection | Local; newer VS Code needs setup | Local; newer VS Code needs setup |
| Notifications | Action buttons and text replies for supported requests | Action buttons; open the monitor for custom or multi-question replies |
| Credential storage | macOS Keychain | Secret Service keyring |
| Availability | Signed DMG; source builds | Source builds |
| Platform status | Supported | Experimental |

The GNOME Shell extension provides the panel icon, global shortcut, and Wayland window positioning. Ubuntu capabilities and limitations are described in the [platform guide](docs/ubuntu.md).

## Features

- **New work.** On macOS and in browser access, choose **Add → a folder** in the repository filter to create a fresh Codex conversation. Send its first message to start work.
- **Session monitoring.** See working, waiting, and idle sessions in one place. Sessions are grouped by their host application.
- **Approvals and questions.** Review commands, permission scopes, and questions. Respond using the actions provided by the agent.
- **Desktop notifications.** Receive requests and use supported response actions. Available controls depend on the platform and request type.
- **Telegram.** Browse sessions, read messages, answer requests, and send messages to supported live sessions from your phone.
- **Local changes.** Open a [diff workspace](docs/local-diffs.md) from the chat header: file tree, staged/unstaged changes and a retained navigation context. Available in the shared macOS/browser interface.
- **Project navigation.** Return to the relevant VS Code workspace. On macOS, Terminal and iTerm also support matching-tab selection.
- **Local operation.** Session discovery and monitoring run locally on the machine hosting your agents. No monitor account or hosted monitor service is required.

### Questions and custom answers

![Agent questions with preset choices, custom answer fields, and a shared Send answer button](docs/images/questions.png)

### Approval requests

![Permission request with command details, Allow once, Allow similar commands, and Deny](docs/images/approvals.png)

## Supported agents

| Agent | Session monitoring | External responses | Setup |
|---|---|---|---|
| **Codex** | CLI, VS Code, desktop | Approvals, questions, custom answers | Local connection; [new VS Code setup](docs/codex-vscode-connection.md) |
| **Claude Code** (experimental) | Terminal and VS Code | One-time permission approval | Hooks |
| **Cline** (experimental) | Task activity and messages | Open the request in Cline | Hooks |

### Codex

Codex sessions are discovered automatically. The monitor uses local Codex connections to receive requests and send responses. Older clients and the terminal app-server retain their existing connections.

Newer VS Code extensions (including 26.1117) require a one-time [shared app-server bridge setup](docs/codex-vscode-connection.md), followed by reloading the affected windows. The bridge changes the VS Code CLI executable setting; it does not install permission hooks or change Codex permissions.

### Claude Code

Claude Code uses lifecycle and permission hooks. The monitor can display session activity and forward one-time permission approvals.

Restart Claude Code after installing the hooks. Sessions already running may not appear until another hook event.

### Cline

Cline uses hooks for activity tracking and message updates.

Requests appear in the monitor, but must currently be approved in Cline itself.

**Note:** Agent integrations depend on the agent's version and available interfaces. Some request types may not be supported. You can always respond in the agent's own interface.

## Installation

### macOS

1. Download the [latest DMG](https://github.com/melsomino/engi-airplane/releases/latest).
2. Open it and drag Engi AIR plane into Applications.
3. Launch the app.

The monitor appears as a robot icon in the menu bar.

On first launch, it detects supported agents and sets up the required integrations. Newer Codex VS Code extensions require the [shared app-server bridge](docs/codex-vscode-connection.md). Claude Code may need to be restarted, and Cline requires hooks to be enabled.

You can check or repeat setup under **Settings → Integrations**.

Release preparation includes Developer ID signing and Apple notarization. Check the selected release notes for the signing and notarization status of that download.

Prebuilt releases require macOS 13 or later and Apple Silicon. Intel builds are possible from source.

### Ubuntu GNOME (experimental)

[Build and install from source](#build-from-source-ubuntu), including the companion GNOME Shell extension. There is no prebuilt Ubuntu package yet.

For newer Codex VS Code extensions, configure the [shared app-server bridge](docs/codex-vscode-connection.md). For Claude Code or Cline, open **Settings → Integrations → Check & set up** to install the required hooks.

![Engi AIR plane on Ubuntu GNOME showing Codex sessions over VS Code](docs/images/ubuntu.png)

## Using the monitor

Click the robot icon in the macOS menu bar or GNOME top panel to see your sessions.

On macOS, the pin in the header detaches the monitor into a regular window with a Dock and Cmd+Tab entry. Pin it back using the same control. Popup width and detached window position and size are saved independently.

The counters use **green** for working sessions and **orange** for pending requests. Completed sessions return to idle without a separate completion badge or counter.

Select a session to open its conversation. On macOS and in the browser, older messages load as you scroll back. The session list shows the latest message; wide windows show the list and selected chat side by side, with PR details and Run tools in the right panel. Permission decisions stay outside the conversation history. Your messages appear on the right.

The right panel also includes a **Linear** tab. Connect under
**Settings → Integrations → Linear** using **Sign in with Linear** (OAuth with PKCE)
or a personal API key. OAuth requires a registered Linear application's public
Client ID and the exact callback `http://localhost:43821/oauth/linear/callback`.
Enter the Client ID under **OAuth application setup**; no client secret is needed.
Sign-in opens in the browser on the monitor's host computer, including when
initiated from the paired web interface. Access and refresh tokens stay together
in the host keychain. Tokens refresh on demand; expired or revoked refresh tokens
require signing in again. Engi detects task IDs such as `ENG-123` in
the session title, branch or PR title; ambiguous contexts require a manual link.
You can also paste a task ID or Linear URL. Manual links survive restarts.
The tab reads the task description, status, assignee, priority, project and latest
50 comments. Tasks load on demand, use a 30-second monitor cache, and can be
refreshed explicitly. This integration currently reads tasks; it does not change
statuses or post comments. Credentials stay in the host system keychain.


When an agent requests permission or asks a question, the available responses appear in the session panel.

On macOS and in browser access, the arrow inside **Allow once** reveals the full command; the arrow inside **Allow similar** reveals its scope. These arrows only show details. Click the action text to send the decision.

Responses are checked against the current request before being sent. Requests already resolved in the agent's own interface are removed from the monitor.

Use the session commands to open its working folder in VS Code or return to its terminal. On macOS, Terminal and iTerm can select the corresponding tab when it can be identified. Terminal-tab selection is not implemented on Ubuntu.

You can configure a global keyboard shortcut under **Settings → General**.

GitHub PRs, reviews and CI checks use the GitHub API directly. Connect your account
in **Settings → Integrations → GitHub** using a token or the explicit GitHub CLI
import button. Background repository monitoring uses libgit2 and does not require
installed `git` or `gh`; explicit Git operations still require `git`. See
[repository monitoring and credentials](docs/repository-inventory.md#native-repository-reads-and-github-access).

### macOS notification actions

Supported actions are also available in desktop notifications; more complex requests can be answered in the monitor.

![Native macOS notification with its Allow once, Allow similar commands, and Deny menu open](docs/images/notifications.png)

## Telegram

Telegram integration is optional. It lets you check your agents and respond to requests when you're away from the computer running them.

You can:

- Browse sessions and read message history.
- See pending approvals and questions.
- Respond using the agent's available choices.
- Send messages to supported live Codex sessions.
- View the current working directory and Git branch.

The selected session stays available between messages. Session views update automatically as the agent's state changes.

Requests arrive as separate messages with their own answer buttons. Session cards show agent messages and navigation; answering another session's request does not change the selected session.

### Telegram sessions and replies

In a selected Codex session, embedded images from agent tool results are forwarded as photos or files. **Previous message** can also show images from earlier history. User-uploaded images and links to local files are not forwarded automatically.

![Telegram bot showing demo agent messages and the session list](docs/images/telegram.png)

### Why a personal bot?

We chose personal Telegram bots over shared ones to protect your privacy. Your bot connects directly to the app running on your computer, so your conversations never pass through our servers — only Telegram's.

The bot token is stored in macOS Keychain or Ubuntu's Secret Service keyring.

### Setup

Open **Settings → Telegram**.

1. Click **Open** to open BotFather in Telegram, then send `/newbot`.
2. Copy the suggested bot name and username from the app into BotFather.
3. Copy the token provided by BotFather, paste it into the app, and click **Connect**.

The monitor opens your bot in Telegram. Press **Start** to complete the connection. If the chat was already authorized, connection completes automatically.

The settings screen then shows the connected bot, with options to test it, open it, replace it, or unlink it.

Send `/web_access` to the bot to receive temporary browser connection links when Web access is enabled on your computer.

You can change bots without interrupting the current connection. The old bot remains active until the replacement is successfully connected.

**Your computer must be awake and Engi AIR plane must be running** for Telegram integration to work.

## Privacy and permissions

Engi AIR plane runs locally. It does not require an account or a hosted service.

- **Agent sessions:** Session information, message history, and Git metadata are read locally.
- **Agent responses:** Approvals and messages are sent to existing agent sessions only after you submit them.
- **Telegram:** When enabled, relevant session information and messages are sent through Telegram's servers. The monitor does not use a separate relay service.
- **Credentials:** Your Telegram bot token is stored in macOS Keychain or Ubuntu's Secret Service keyring.
- **macOS permissions:** Notifications require notification permission. Switching to specific terminal tabs may require Automation permission.
- **Ubuntu integration:** The GNOME Shell extension provides panel positioning and global shortcuts; the desktop notification service controls notification presentation.

Telegram messages are not end-to-end encrypted. Avoid enabling Telegram delivery for sessions containing information you don't want to send through Telegram.

The monitor does not transmit your project files to a separate monitoring service.

## Settings

Settings has five sections on macOS (four on Ubuntu). On macOS, it opens inside the menu popup; use Sessions or Escape to return. Ubuntu uses a separate settings window.

| Section | Options |
|---|---|
| General | Launch at login, menu bar animation, keyboard shortcut |
| Applications | Show or hide sessions from individual applications |
| Agents | Agent detection, hook setup, integration status |
| Telegram | Bot setup, connection, testing, replacement, unlinking |
| Web (macOS) | Enable browser access, select a local address, pair a phone by QR |

Application visibility preferences are retained across restarts.

For phone access, open **Settings → Web**, enable the server and scan its QR code. Web access is off by default and uses HTTP on your local network. [Setup, CLI and limitations](docs/web-access.md).

## Limitations

- Monitoring is local to the machine hosting your agents.
- Remote agents running over SSH or inside containers require a separate integration mechanism.
- Claude Code and Cline integrations are experimental.
- Cline approvals must currently be handled in Cline.
- Sending new messages through Telegram requires a supported live Codex connection.
- The Telegram integration requires the computer and monitor to remain running.
- Ubuntu support is experimental; see [Ubuntu setup and limitations](docs/ubuntu.md).

## Build from source (Ubuntu)

Requires Ubuntu with GNOME and Rust with support for the 2024 edition.

Install Rust using [rustup](https://rustup.rs/) if it is not already installed.

Install the system dependencies, then build:

```sh
sudo apt-get update
sudo apt-get install git build-essential pkg-config libgtk-3-dev libsqlite3-dev \
  libsecret-tools lsof curl xdg-utils zip

git clone https://github.com/melsomino/engi-airplane.git
cd engi-airplane
cargo build --release --locked
```

Install the executable, desktop launcher, and GNOME top-panel extension:

```sh
./scripts/install-ubuntu.sh
```

Log out and back in if GNOME has not loaded the extension, then launch **Engi AIR plane** from the application menu or run:

```sh
"$HOME/.local/bin/engi-airplane"
```

For development, run `cargo run --locked` from the project directory. See [Ubuntu setup and limitations](docs/ubuntu.md) for desktop integration details and verification commands.

## Build from source (macOS)

Requires Rust with support for the 2024 edition and Xcode Command Line Tools with Swift 6.

```sh
git clone https://github.com/melsomino/engi-airplane.git
cd engi-airplane

cargo run --release --locked -- bundle
```

Local builds use ad-hoc signing by default. To sign with a Developer ID certificate from your Keychain, set `ENGI_AIRPLANE_SIGN_IDENTITY` to that identity.

The app bundle is created at:

```text
build/Engi AIR plane.app
```

For local installation:

```sh
mkdir -p "$HOME/Applications"
ditto "build/Engi AIR plane.app" \
  "$HOME/Applications/Engi AIR plane.app"
```

This produces an ad-hoc signed build for local development. Public releases use Developer ID signing and Apple notarization.

## Development

On macOS, rebuild, sign and restart the checkout's monitor with:

```sh
./scripts/restart-macos.py
./scripts/restart-macos.py --web-dev  # Also serve live frontend files from this checkout
```

The script preserves web access, its listening address and the active frontend
source. It stops managed tunnels before terminating only the monitor process;
Codex and its App Servers keep running. The current signing identity is reused
when its certificate is available; `ENGI_AIRPLANE_SIGN_IDENTITY` overrides it.
No DMG, notarization or publication is performed. `--no-build` restarts the existing
bundle, `--bundled-web` restores embedded assets, and `--dry-run` only inspects the
current state. Release builds use the local dependency cache (`--offline --locked`)
and Cargo's reported executable path, including custom target directories.


The application is written in Rust, using Tokio actors for session state, agent adapters, and user interactions.

The native frontends, desktop notifications, and Telegram integration share the same monitor state.

Agent adapters are separate from the interfaces that display requests and submit responses.

The [UI/UX Specification](docs/design/README.md) is the authoritative cross-platform reference for behavior and presentation. It compares the interactive HTML prototype, macOS native UI, and Ubuntu GNOME, with acceptance criteria and a [three-way parity matrix](docs/design/parity.md).

Additional technical documentation:

- [Actor architecture](docs/actor-architecture.md)
- [Agent integrations](docs/integrations.md)

## Interactive UI prototype

The [interactive HTML prototype](design/previews/monitor-ui.html) uses the HTML/CSS/JavaScript in `src/web/` with separate mock data. Open the preview directly from the repository; it requires no server. It is a design reference and does not connect to the running monitor. The macOS application hosts this shared interface in WKWebView, with AppKit for the native window/menu-bar shell and system integration; Ubuntu uses GTK. Web access remains optional. See the [macOS frontend notes](docs/macos-webkit.md) and [state replication protocol](docs/state-replication.md).

## License

Engi AIR plane is free to use and distributed under the [Apache License 2.0](LICENSE).

Agent services and Telegram are separate from the monitor.
