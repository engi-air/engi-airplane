> The default macOS content renderer is now WKWebView, hosted by the `WebKit/` bridge in this native library. See [macOS WKWebView](../../../docs/macos-webkit.md). The SwiftUI implementation below remains available as a development fallback and in fixture tests.

# macOS SwiftUI frontend

SwiftUI owns all application content in the default macOS frontend: header,
sessions, activity/history, Markdown, tables, images, requests, composer, quota
panels, all three settings tabs, and the installation-location notice. The Rust
monitor and agent actors remain authoritative. No WebView is used.

## Source layout

| Directory | Responsibility |
| --- | --- |
| `Bridge/` | C callbacks, hosting lifecycle, entry points and fixture verification |
| `Models/` | Typed wire data, snapshots and field patches |
| `State/` | Monitor/session state, drafts and keyboard navigation |
| `Design/` | Palette, surfaces, button styles, layout, robot and background |
| `Markdown/` | Parsed runs, attributed text, tables and message rendering |
| `Views/` | Header, sessions, requests, activity and quota panels |
| `Settings/` | Settings shell and separate General, Repositories, Integrations and Web screens |

Start with [MonitorStore](State/MonitorStore.swift),
[window content](Views/MonitorView.swift), or
[settings navigation](Settings/SettingsScreen.swift).
The Rust human actor is split into delivery (`mod.rs`), validated inputs
(`commands.rs`), snapshot/delta projection (`projection.rs`), and tests under
`src/actors/human/swiftui/`.

`build.rs` discovers Swift files recursively in sorted order. Relative paths and
contents participate in the library digest; adding, renaming or removing a source
invalidates the build. No manually maintained source list is required.

Run `scripts/format-swiftui.sh` after editing Swift sources. Use
`scripts/format-swiftui.sh --check` to lint without writing files. The local
`.swift-format` sets four-space indentation, a 100-column target, and separate
statements/declarations. Format related Rust sources with `rustfmt --edition 2024`.

## Native boundary

AppKit remains only for native integration: NSStatusItem/menu tracking, NSWindow
hosting/pinning/resizing, global events, NSWorkspace, cursor/pasteboard, application
icons and the OS notification integration. NSHostingView hosts SwiftUI; it does
not turn settings or messages into custom AppKit controls. SwiftUI itself uses
macOS controls internally, as expected for native SwiftUI applications.

The old AppKit frontend remains an explicit diagnostic fallback selected with
`ENGI_AIRPLANE_MACOS_FRONTEND=appkit`. Its renderer/control-tree tests are not proof of
SwiftUI behavior. It is not constructed for settings or messages in the default
frontend. Notification Answer actions focus the SwiftUI request instead of
opening a legacy answer form. The fallback installation alert is only used if
the Swift library cannot load.

## State and commands

`actors::human::swiftui` subscribes to the monitor watch channel. An initial
snapshot seeds the store before the hosting view is created, so the first tree
already contains expanded messages and requests. Saved presentation is restored
and the document/footer are synchronously measured at the real popup width before
the embedded view is shown. The temporary sizing tree is immediately released;
it uses the same `MonitorDocument` as the live scroller. Later content and footer
measurements are delivered together, avoiding partially measured resize events.
Initial focus reveal
does not animate; subsequent keyboard navigation does. The initial snapshot is
followed by sparse per-field deltas, stable IDs, explicit nulls and
optional authoritative ordering. Unchanged messages are not resent for progress
updates. The main-thread mailbox merges pending fields and defers delivery while
the mouse is pressed so the target cannot change between mouse-down and mouse-up.
Decoding failure is visible and can request a complete resync.

Swift retains per-session models and local drafts/choices/disclosures. The human
actor revalidates approval context/action IDs and complete answers before sending
existing monitor commands. The monitor retains final authority. Preference edits
use `Command::Platform`; agent setup uses the existing Setup service. Telegram
uses its existing actor's begin/connect/cancel/test/disconnect events. Replacing a
bot preserves the current one until the candidate activates. A newly issued
candidate link auto-opens once after explicit Connect.

Web settings use authenticated local IPC to the resident web controller from a
blocking worker, never the main/UI or monitor task. Only the visible Web screen
polls status; request work has a busy state, error feedback and no concurrent
mutating requests. QR pairing renews on expiry. Address selection is presentation
state; links, copy and QR use the same selected one-use pairing URL. Token inputs
are transient and cleared after submission/on leaving their screen. Only the
existing Keychain services persist secrets. Fixture mode never starts IPC polling.

## Markdown and tables

The `ParseMarkdown` C callback returns JSON domain runs, not an NSView.
Rust's shared Markdown parser supplies emphasis, strike, headings, list markers,
quotes, code, safe links and table-cell metadata. SwiftUI constructs selectable
AttributedString/Text, code ScrollViews and independent horizontal table layouts.
Natural table width is capped at twice the available message width; cells wrap
inside consistent columns. Vertical scrolling is handled by SwiftUI's parent
scroll view. There is no NSViewRepresentable, NSTextView or NSTextTable message
bridge. Images are lazily fetched as resources by opaque session/image IDs and
shown by SwiftUI Image; arbitrary agent paths are not opened.
Consecutive visible image runs share one horizontal gallery, newest at the left
and oldest at the right. A message's leading text stays above its images; text
between messages separates galleries. Grouping covers loaded history, the saved
message anchor and current output without loading extra history or modifying
provider records. Gallery previews fit within 340×220pt, with 8pt gaps, 10pt
corners and room for a horizontal scrollbar. One image keeps the existing large
preview. Missing image resources are skipped; repeated references remain visible
as separate occurrences.

Each message model parses only when its source changes. Its rendering state lives
with the disposable panel. Rust output follows a bounded two-pass buffer contract;
undersized buffers are never written. Invalid/oversized output falls back to
selectable source text. Only http/https/mailto links are executable links.

## Layout and interaction

Visual layers follow `src/web/monitor.css` and `src/macos/visual.rs`. SwiftUI owns
the hover/action/request/command/quota surfaces, elliptical lighting, external
2 pt theme focus outline, and the prototype robot silhouette with animated eyes.
The header uses a 16pt heading and a 10pt version on separate lines, with no
current-version checkmark. Session titles use 14pt and metadata 11pt.
Message prose, list markers and table cells use 14pt; Markdown headings use
17/16/15pt. Code stays 12pt and approval command panels stay 10pt.
The header's first row contains the 40pt robot, two-line identity and top-aligned
toolbar. Counters occupy a separate row, aligned with the identity's left edge.
Working robot eyes independently fade on/off over the same 2.4-second cycle as
`src/robot_motion.rs`. Reduced Motion keeps both eyes steadily lit; the working
frame and glow stay visible. Session artwork is 18pt wide when not working and
24pt when working, with an unchanged 28pt hit target. Working shells use the
prototype's vertical mint gradient (#b6ffe6 to #4bebb1 in dark appearance).
Their #44f4ba halo has a 3pt near glow and a soft 9pt outer glow, with enough
canvas padding to avoid clipping. A 5% face tint and a separate 2pt reflected
edge blur admit gentle interior light; the eyes keep their independent opacity
animation and do not cast their own shadow. The 40pt header robot shares the
prototype's
150-degree shell/ear gradient, exact eye positions and crisp cyan eyes. Its
3pt blue / 12pt purple exterior glow is masked out of the face opening (dark
appearance only); eyes and the assembled robot do not cast additional shadows.
Thread-line endpoints follow the actual session robot size.
Metadata abbreviates the current home directory to
`~`, with the full path in its tooltip and unmodified in the wire data.
Agent-message markers report layout anchors to the thread-line canvas. Their
miniature robot silhouettes are centered at the same 14pt hit-area center as
the line. Markers sample its gradient with added visibility and a minimum
opacity; user cards produce no markers.
The scrolling mesh preserves width-relative scale. Quota windows have separate
opaque 36 pt capsules, a 4 pt gap, 8 pt track and a continuous gradient rim.
The first quota capsule expands upward for reset inventory. Hourly windows show
reset time; daily/weekly windows show date.

Disclosure animates a clipped height anchored below its header, without translating
content into the previous row. The thread begins at the robot's lower contour.
Previous message uses a 16 pt gutter spanning the first message, with a 1 pt gap;
the region participates in layout and has its own hover, hidden chevron and busy/
exhausted handling. It is not a displaced overlay or a keyboard navigation target.

Session keyboard traversal is explicit: all four arrows choose the nearest eligible
control in their spatial direction; Tab/Shift-Tab retain sequential traversal.
Arrow navigation does not wrap or expand/collapse headers; Enter toggles the header.
In nonempty text editors arrows retain native caret/selection behavior; empty fields use spatial navigation. Outside editors, Enter submits an action/composer, custom-answer
Enter keeps the question open, Shift/Option/Control-Enter adds a newline in the
composer or a non-secret custom answer. Custom answers grow up to eight visible
lines; secret answers stay single-line. Escape clears
filtering or returns from settings/closes the popup. Stop is explicit. Settings
use SwiftUI native text/control navigation; shortcut recording captures a
Command/Option/Control chord and Escape cancels. Fields retain their resting fill
with only the focus outline; radio focus is on text, never on the dot.

## Lifecycle and builds

The monitor header sizes to its content, with 12pt top/leading/trailing and 31pt
bottom padding. The row-to-counters gap is 4pt, with a 52pt counter inset matching
the robot width plus its 12pt gap. Toolbar artwork fits a centered 15pt square
inside a 24×28pt label and a 28pt circular hit target, independent of symbol font
metrics. In pinned mode the live hosting view covers the entire native menu
content viewport, including the padding outside NSMenu's custom item. The item
allows that drawing overflow; the native window supplies corner clipping.
Legacy AppKit header/footer mesh slices are hidden, so a stationary strip cannot
remain above the scrolling SwiftUI document. Detached mode uses the ordinary
content bounds and restores item clipping.
The immediate native item viewer is expanded to the same viewport while retaining
its clipping: NSMenu restores that view's clipping regardless of public setters.
The actual custom item's size is unchanged, avoiding recursive menu growth.

Request cards fit their content up to the available document width. Decision rows
report their used width, rather than forcing a short approval to span the window.
Long request text and expanded commands wrap within that available width; answer
fields retain room for entry. Cards remain aligned with the session content.
Wrapped decision-only cards choose the narrowest measured width that preserves
their original height, so a short trailing line is balanced without adding text
lines or decision rows. Width results are cached until content changes; custom
answer forms keep their available entry width.

Pinning reparents the same hosting tree into the native standalone window. Pinned
mode puts Detach after GitHub, Settings and Quit in the header's right-hand button
row. Detached mode removes that content button and puts Pin to menu bar in the
right corner of the native window title bar. The button uses the existing pin
command in both hosts.

Pinned width and detached position/frame preferences remain separate. Settings switch
inside that tree; drafts remain in session models. Closing saves only small draft
presentation data in resident memory, ends editing and destroys the tree and its
watch/input subscription. Already accepted commands are drained. Delivery tokens
prevent queued callbacks from accessing a destroyed host. Swift runtime code stays
loaded for the process lifetime; no hidden SwiftUI UI keeps receiving updates.

Ordinary macOS Cargo builds use Swift 6, optimization and a macOS 13 deployment
target. `bundle` embeds and signs the Swift library before signing the app. This
is not notarization, which still requires an explicit user instruction. Linux
builds do not invoke Swift. The C ABI is private to each bundled Rust/Swift pair.

## Verification

`cargo test --test swiftui_frontend` uses a fixture agent and the real monitor/
human actor. It checks stable identities, draft retention, domain Markdown across
the C ABI, an approval reaching the fixture adapter, horizontal window resize,
settings round-trip without native panes, and disposable close. With
`ENGI_AIRPLANE_SWIFTUI_SCREENSHOT`, it captures the session view and all three settings tabs.
Fixture settings are synthetic and Web polling is disabled. No live agents,
Telegram, notifications, Keychain changes or web server startup are used.

`cargo test --all-targets` covers shared behavior and command validation. Tests
also verify Markdown buffer bounds and stale action rejection. Run
`scripts/run-swiftui-fixtures.sh` for an interactive fixture window, or `--check`
for hidden checks. VoiceOver, real notification permission dialogs, native menu
tracking, multi-display/Dock placement and oldest-supported-macOS behavior still
need OS-level release verification.

Expanded session headers contain Previous (up) and Latest (down) controls before
the disclosure. Latest resets only this session's window history through the
monitor actor, invalidating any older in-flight read; local drafts and question
answers survive. The previous sidebar control is removed.
Request submission progress appears on its activated button for both keyboard
and pointer activation; composer delivery progress occupies the send circle.
Failed deliveries retain inputs and allow retries.
The header wave follows the prototype's gradient stops, clipped elliptical pool
and two blurred contour highlights. It sits 1pt below the header bounds, matching
the prototype SVG, rather than extending another 14pt into the session content.

Agent-message markers use miniature 10pt robots on the timeline centerline,
with a brighter version of the line gradient and a 22% minimum opacity. The
line is interrupted around the silhouette. User messages have no markers.

Conversation messages retain their author through projection and pagination.
User cards are right aligned, at most 75% wide, without author labels. Previous
first reveals bounded retained messages, then reads earlier transcript pages
from an author-specific anchor. Latest leaves only the newest message. Secret
answers are redacted in monitor-recorded input activities; failed/uncertain
operations do not become successful messages. Cline, legacy AppKit and other
human channels retain their existing history capabilities. See the shared
session specification for provider and persistence limits.

Permission decisions (Allow once, Allow similar, Deny) do not enter conversation
history. Ordinary typed messages and structured question answers do.

## Standalone window menu

The WebKit standalone window installs the native application, File, Edit,
Session, View, Window, and Help menus. Edit keeps the existing responder-chain
commands. Session availability comes from the same web view model as the chat
header, with Pin/Unpin added for the selected conversation. File contains only
Add Repository/Folder, using the native directory chooser. Window → Attach to
Menu Bar returns to the transient panel. Closing a standalone window preserves
that mode; the next opening restores its saved frame. The mode is stored in
`MonitorStandaloneWindow` in macOS preferences, separately from window geometry.

Manual update checks reuse the monitor's existing release checker and coalesce
with an in-flight check. The native menu displays its success or error result.

Menu structure and dispatch can be checked without showing a window:

```sh
xcrun swiftc -swift-version 6 -parse-as-library src/macos/swiftui/WebKit/ApplicationMenu.swift tests/macos_application_menu.swift -o /tmp/engi-application-menu-tests
/tmp/engi-application-menu-tests
```
