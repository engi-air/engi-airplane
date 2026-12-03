# macOS WKWebView window

The default macOS monitor content is the shared `src/web` frontend hosted in an in-process `WKWebView`. AppKit still owns the menu bar item, native menu/window lifecycle, pin/unpin, window placement and horizontal resizing. The pinned WebKit frontend uses a borderless, nonactivating NSPanel anchored to the status item. The status button directly toggles this panel and has no attached NSMenu. Native menu tracking can retain a cached menu surface when its view is moved into a separate panel, so the WebKit path never starts that tracking cycle. Both pinned and detached modes therefore host the same WKWebView inline in an ordinary window. Pinned panels retain status-item highlighting, compact geometry, separate width persistence, pin promotion and outside-click dismissal. They do not use NSMenu's neighboring-status-item keyboard traversal. The monitor, agent adapters, credentials, Telegram and notifications remain Rust actors.

The status item toggles visibility in both modes. Hiding a detached window retains its view and drafts; programmatic show requests still focus it. The pinned host receives the status item's screen rectangle and excludes it from outside-click dismissal, so a single status click cannot both dismiss and reopen the panel.

Unpinning hides the nonactivating panel, transfers the existing view into a new
ordinary NSWindow, and closes the empty panel with its delegate removed. It does
not mutate the style of a visible NSPanel into detached window chrome.
Saved detached position and size are restored after installing the final titlebar
style, so toggling FullSizeContentView cannot shrink the saved frame on each unpin.
Dismissal orders the panel out before closing it; the close delegate also removes
its content view before releasing the controller, including the native backdrop.

Opening a pinned menu assigns its neutral native surface as the initial responder,
so AppKit does not automatically enter the first message editor. Clicking an
editor and keyboard navigation still move focus into WebKit normally.

## Presentation and actor boundary

- `src/macos/swiftui.rs` loads the `engi_webkit_*` ABI from the existing native frontend dynamic library. The directory/library names remain unchanged; they are internal identifiers.
- `src/macos/swiftui/WebKit/` implements the native host, resource scheme, keyboard forwarding, clipboard and C entry points.
- `src/web/native.js` mounts the same `monitor.js` and `settings.js` as the prototype/browser. `native.css` removes browser-specific outer geometry; native window rounding remains OS-owned.
- `src/actors/human/swiftui/web_events.rs` translates bridge events into validated monitor commands or native window actions. The actor module name is retained for compatibility; it is not an agent adapter.
- Approval commands retain their exact projected request context. The adapter verifies it against the current session before translating to the native command context. It never substitutes a new request for a stale UI request.
- Settings use the existing typed settings whitelist and resident controller. Stored tokens are not projected into the page.

The window has no HTTP listener and does not need Web access enabled or a paired browser. Local resources are served from an explicit filename allowlist through `engi-resource://ui/`. Images resolve opaque session/image IDs through the existing history-scoped native loader; application icons resolve registered application IDs. Navigation out of the UI is cancelled and permitted external links go through the actor/OS path.

A nonpersistent website data store is used. Closing the monitor panel destroys its WKWebView and message handler, ends the window subscription. Ordinary drafts, disclosure/history selection and nonsecret form state are retained in the native shell's in-memory presentation snapshot. Password inputs and integration tokens are excluded. No browser credential or HTTP pairing token is needed by this host.

## Development and fallback

Continue using `./scripts/restart-macos.py --web-dev`. The script supplies `ENGI_AIRPLANE_WEB_DEV_DIR` for this launch, and the host reads the allowlisted frontend files from that checkout. The shared asset watcher validates/hashes frontend files and publishes changes through the monitor. WKWebView observes the same monitor-owned asset state as the browser channel; it has no independent polling timer. Run `"build/Engi AIR plane.app/Contents/MacOS/engi-airplane" web reload` to force all open frontends to reload even when the asset hash is unchanged, restoring the native state/presentation. This command does not restart the monitor and works for the native window even with Web access off. Each native document load uses a fresh resource URL generation, including all stylesheet/script references, so WebKit cannot keep old subresources after a forced reload. Packaged applications use bundled files under `Contents/Resources/web`.

`ENGI_AIRPLANE_MACOS_FRONTEND=swiftui` selects the retained SwiftUI fallback; `appkit` selects the older AppKit path. Native fixture tests keep SwiftUI by default unless WebKit is explicitly selected. These are developer launch environment options, not persistent user settings.

See [revisioned state replication](state-replication.md) for the state protocol. `scripts/check-webkit-window.swift <library> <src/web directory>` runs an isolated WKWebView smoke check without live adapters, network services or user sessions.

`scripts/check-webkit-panel.swift <library> <src/web>` checks native pointer hit testing, pointer cursor styling, Enter activation, ordinary keyboard typing and the native key bridge against a real NSPanel. It does not substitute DOM `.click()` for activation; CSS hover painting with the physical pointer remains a manual check.

## Startup measurements

`scripts/profile-webkit-startup.swift <library.dylib> <src/web> <snapshot.json>`
measures the production host in isolation with the supplied display snapshot,
then without repository entries, then with an empty interface. Each case runs
three times. The report separates synchronous host creation, waiting for initial
size, mounting, snapshot application and scheduled JavaScript tasks. This is host
readiness, not a measurement of the resident menu's full opening or GPU presentation.
The script emits timings and element counts, never message content or agent commands.
Detailed results are saved to `/tmp/engi-startup-profile.json`.

For the full resident opening path, create an empty
`menu-startup-profile.jsonl` file under the per-user state directory before opening
the menu. The opt-in trace records menu tracking, deferred open, native shell
construction, frontend creation/measurement, panel showing and first native draw.
It logs stage names and elapsed milliseconds only. Rename or remove the file to
disable tracing. No application restart is needed to enable or disable recording.

## Application icons

The native resource handler uses a process-wide `ApplicationIconCache` for
`/api/application/…`. It stores encoded 64×64 PNG data, so destroying and recreating
a menu host does not repeat icon lookup, drawing or PNG encoding. Entries expire
after five minutes to pick up application/icon changes; unavailable icons are
retried rather than cached. NSCache has limits of 128 entries and 4 MiB encoded
cost. Transparent padding preserves non-square icon proportions. Transcript
images under `/api/image/…` keep their existing full-resolution path.

Compile `ApplicationIconCache.swift` with
`scripts/check-application-icon-cache.swift` for the isolated cache check. Add
`native-icons` to the startup profiler's arguments to exercise the production
native-icon path: it reports loader calls per host and decoded image dimensions,
allowing repeated-host cache reuse to be checked directly.

## Detached window header

The WebKit frontend uses a full-size content view when detached. Native close,
minimize and zoom controls remain AppKit controls; the web header supplies the
robot, title, version and application actions on the same row. The window remains
opaque, with the shared header background extending underneath its title area.
The separate system title caption and native pin accessory are omitted in this
mode; the web toolbar's pin action switches back to the menubar presentation.

The host measures the actual native controls in WebKit coordinates and passes
`windowControlsInset` and `windowControlsCenterY` through its existing configuration
channel. Native-only CSS reserves that area in the main header, chat and settings.
Header mouse-down events outside interactive controls use the private
`window-drag` host message to invoke AppKit dragging; double-click uses native zoom.
These messages never reach monitor/agent command routing.

`swift scripts/check-webkit-titlebar.swift <library.dylib> <src/web>` verifies
alignment and hit-area separation at 460/620px, the web pin action, settings/chat
clearance and return to the original pinned layout. Native pointer dragging and
button interaction are checked in the running application.
