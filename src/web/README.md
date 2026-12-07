# Shared HTML frontend

The HTML/CSS/JavaScript here serves two independent hosts:

- `design/previews/monitor-ui.html` embeds `index.html` with synthetic data from `mock-data.js`.
- The resident HTTP server embeds the same shell, renderer and CSS, using `remote.js` to obtain real snapshots and send typed API commands. See [Web access](../../docs/web-access.md).

The default macOS window now hosts this renderer in WKWebView through `native.js`, using the existing window human actor rather than HTTP. GTK remains a native frontend; SwiftUI and AppKit remain development fallbacks on macOS. Starting the web listener is optional and does not start another agent client. See [macOS WKWebView](../../docs/macos-webkit.md).

`monitor.js` coordinates snapshots, interaction state, commands, filtering, history
paging and layout. The main monitor uses plain display models and component
updaters in `components/`:

- `model.js` projects a live session into display data, including expansion,
  selection, history, command disclosure and the composer draft.
- `session.js` renders expanded list cards; `chat.js` renders the selected chat.
  They share `session-header.js` (identity, metadata and commands) and
  `session-content.js` (messages, history, requests and composer). Changing modes
  preserves the same DOM nodes, drafts and browser selection.
- `session-summary.js` renders the split session index, with metadata, unread
  indicators and inline requests, without constructing conversation content.
- `agent.js` owns the on-demand Codex tool journal, streamed output, and per-session viewing state. Its detailed payloads are separate from regular session snapshots.
- `right-panel.js` owns tab selection and persistent view containers.
  `pull-request-view.js` owns PR details, reviews and comment navigation;
  `linear.js` owns linked Linear task details and manual linking;
  `run.js` owns launcher groups, parameters and embedded terminals. Each view
  owns its toolbar and refresh callback. Tab switches hide the inactive view
  without remounting its content.
- `pull-request.js` renders the shared compact PR indicators and metadata.
- `repository.js` projects inactive worktrees and saved sessions into the same
  session component, with repository controls and no live-agent commands.
- `overview.js` owns the shared header metrics component: session counts and
  quota share one render model, spacing and right edge in list and chat layouts.
- `usage.js` owns quota windows, reset disclosure and keyed reset rows.
- `core.js` provides data comparison, fixed child anchors and keyed list updates.

Working-copy indicators use the monitor's independently checked local state, so
uncommitted additions/deletions remain visible even without a GitHub pull request.
They include staged, unstaged and untracked files, and exclude committed changes.
A clean working copy removes the indicator without inventing a PR or PR number.

Every component has `update(root, model, previous = null)`: a null previous model
creates its initial HTML; later calls compare values and change only the affected
DOM properties. Fixed children use local `data-part` anchors. Dynamic lists use
stable `_key` values and temporary indexes over their existing child elements;
models never retain DOM references. Existing nodes move with their focus and
selection preserved. Previous models are isolated from mutable host snapshots.
Rich message HTML is sanitized and applied only to its content leaf when that
value changes. Purely visual hover stays in CSS; browser-owned text selection and
IME composition are preserved rather than replayed on every snapshot.

`EngiMonitor.mount(root, send, options)` returns `setSnapshot`, `visibility`,
`reveal`, `expanded`, `messageResult`, presentation restoration and `destroy`.
Remote adapters retain message drafts until delivery is confirmed. Incoming
message HTML uses a small allowlist; images are restricted to authenticated
`/api/image/…` URLs. Settings and the repository operation dialog retain their
existing bounded markup reconciliation; they do not rebuild session components.

Run `swift scripts/check-web-components.swift` for targeted-mutation and keyed
lifecycle checks. It verifies one title/content write, no changes for identical
content, isolation from mutable snapshots, stable editors and selection, and list
reorder/removal/reinsertion. The existing session, history, disclosure, repository,
PR, live-settings and real HTTP/WebSocket checks cover integration and layout.

Arrow navigation first finds the nearest control beyond the current control's
edge along the requested axis (no overlap, with a 0.5 px layout tolerance).
Its bounds on that axis define the next row (Up/Down) or column (Left/Right).
Among candidates overlapping those fixed bounds, navigation chooses the nearest
perpendicular edge distance from the source center, then perpendicular center
distance, then forward edge distance. The group never grows transitively.
Thus the next row/column wins over a farther aligned control. Usage controls
remain a fallback when no other directional candidates exist. Nonempty editors
retain their caret keys; empty editors outside the selected chat join spatial navigation. Run
`swift scripts/check-web-spatial-focus.swift` for all four directions, row/column
selection, fallback, boundaries, disabled controls and editor-key coverage.

In compact layouts, touch navigation pages horizontally through the session
list, selected chat and right panel. Swiping left on a session card opens its
chat; the chat pages right to the list or left to its tools, and tools page
right back to the chat. The screen tracks the finger and settles on release. An inert, isolated render
shows the adjacent screen during the drag without selecting a session or issuing
backend commands; it is discarded on cancellation or replaced by the live view
on commit.
Vertical scrolling, text selection, editors and horizontal code/table scrollers
retain their gestures. Both screens finish moving from their current drag positions on release,
then the destination becomes interactive. Page animations respect reduced motion.

In the selected chat composer, Up/Down recalls sent user messages from the saved
session, independently of the messages loaded into the chat. The `sent_messages`
request reads newest-first pages of 20 from the monitor’s shared chat model and
returns an opaque cursor. Codex reads its SQLite conversation store or saved JSONL
transcript without starting or resuming the session. Typing or editing stops
recall; late replies cannot replace an edited draft. Run
`swift scripts/check-web-input-history.swift` for paging, editing and retry checks.

`observe_chats` reports the selected chat and expanded list entries. The monitor
owns one `tracked_chats` model per saved thread, shared across window, web and
Telegram readers. After satisfying a requested slice, it asynchronously reads
20-message pages until about 100 older messages remain beyond the deepest reader
boundary. `has_older` distinguishes a partial model from a complete conversation.
Read-ahead does not expand any consumer’s rendered slice. Every five seconds,
tracked heads refresh from the newest message back to an existing storage
position; an unchanged head takes one read, and a streaming replacement updates
the same position. Codex reuses one read-only SQLite connection per page. Hidden
views release their subscriptions, and the final observer releases the model;
in-flight replies use unique tokens and cannot restore a released model.

Live history anchors carry the provider's message ID when available, so streaming
text edits do not change the pagination boundary. A missing recent anchor first
refreshes the saved head. If that live item is not durable yet, the monitor waits
for a head refresh instead of scanning the entire older archive. Cached cursors
also match by storage position when only their content fingerprint has changed.

Initial snapshots and saved presentation restore disclosure geometry with
transitions temporarily disabled. The final layout is committed before enabling
transitions; subsequent user toggles retain their normal animation, including the
first opening of a lazy body. Only disclosure/icon transitions are suppressed,
so working indicators continue animating. Run
`swift scripts/check-web-initial-render.swift` (also at `ENGI_AIRPLANE_PREVIEW_WIDTH=390`)
for initial/restored geometry, lazy opening, later animation and header alignment.
The application name and installed version share a single baseline in the header.

The decorative mesh is rasterized once per mount into a bounded 460×2000 PNG period with alternating mirrored artwork. It repeats vertically and scrolls with the document; resizing the document does not rerun its SVG blur filters or regenerate the image. Light/dark opacity remains CSS-controlled. The original SVG remains the fallback if rasterization is unavailable. Only bundled decorative artwork enters the canvas; session text and images are never captured.

The shared composer now uses an inset 28 px upward-arrow Send control: hidden for blank drafts, vertically centered beside fitting single-line text, or in a separate bottom reservation for wrapping/newline text. The empty fill is 32 px tall. The same presentation is used by the preview and live web host without a query flag. Command blocks have no Copy control and use muted 10 px text with 6×8 px padding.

`settings.js` remains the preview-only settings host with mock General, Repositories, Integrations and Web states. The single Web access switch simulates enable/disable with automatic Cloudflare connection, collapsible ngrok/Tuna setup/status sections and simultaneous Cloudflare/ngrok/Tuna addresses, address selection and a120-second renewing QR using reserved example origins; it never starts a real listener or tunnel. Telegram simulates token checking, activation, replacement and cancellation without contacting Telegram. `remote.js` owns pairing, cookie-based API access, WebSocket reconnect, browser logout and delivery feedback. `remote.css` adapts viewport/safe-area sizing. The remote host never interprets mock settings events as production commands.

The mock parent/iframe bridge still checks message source windows and uses the `engi-host` / `engi-monitor` channels. It never contacts the monitor API. The header renders `versions.current` and optional `versions.available` from its host snapshot. Only the resident monitor owns checking, caching and comparing releases. The preview supplies synthetic version state and never queries GitHub; the remote host receives the same monitor-owned data over its existing stream. A newer available release replaces the installed-version caption with an underlined link beside the application name; the frontend only emits its normal link-open command. Opening the preview directly needs no server or credentials. The HTTP host replaces the inline mock bootstrap with an external script; it does not accept parent-window snapshot injection.

`scripts/render-monitor-mesh.swift` uses the prototype's decorative SVG to produce the native bitmap asset during development. WebKit remains a development-test dependency, not a native application renderer.

Preview settings verification: run `swift scripts/check-settings-preview.swift` from the repository root on macOS. It uses a hidden nonpersistent WebKit window with synthetic data and checks all three panes, preference events, Telegram replacement/cancellation/activation, unified Web access, automatic tunnel startup, address selection, QR renewal, keyboard navigation and both themes. Set `ENGI_AIRPLANE_PREVIEW_WIDTH=390` to check a narrow viewport. It does not contact the running monitor or external services.

## Web-access preview

Open `design/previews/monitor-ui.html?mode=web`, or use **Web access ↗** in the desktop preview controls. The outer mock host removes its fake macOS menu bar, frame and controls and fills the browser viewport. The embedded UI loads the production `remote.css` and mounts with `{settings:false, live:true}`, matching browser-access presentation: no pin or app settings, native browser sizing and a Disconnect action.

The preview still receives synthetic fixture snapshots and simulated responses through the existing parent/iframe bridge. It does not pair a browser, connect to the running monitor, open a WebSocket or submit actions to real agents. Disconnect shows a preview gate; Reconnect reloads the UI and resumes fixture snapshots. The desktop preview uses the selected theme when opening the link; a direct web-preview URL follows the system appearance unless `theme=light` or `theme=dark` is specified.

The static preview mounts with an additional `preview:true` option. Working fixture sessions offer a Stop control beside their current action; it is a plain square icon with no filled hover surface. Clicking simulates Stopping… and then idle without contacting an agent. The live remote host does not set this option and does not expose the simulated interrupt command.

## Session history navigation

Both hosts show only the latest message in expanded session and saved-session
cards. New messages replace that summary; cached history remains available when
opening the full chat. Lists and chats have no timeline gutter or Previous/Only
last controls. The chat loads older history automatically when scrolling upward.
See `scripts/check-web-list-latest.swift` and `scripts/check-web-chat-scroll.swift`.

Fenced Markdown code blocks preserve source line breaks, indentation and tree geometry. They use a single padded background and horizontal scrolling within the message width; nested code has no inline-code highlight or padding. Inline code in prose keeps its existing styling.

The live host and preview share the stacked header, compact action/disclosure hover geometry, header robots and in-button send spinners. User cards remain right aligned. Structured question replies carry explicit question/answer fields: the question is muted, the answer uses normal message color after a 5px gap, and multiline text remains intact. Ordinary chat is not heuristically split into questions and answers. The quota capsule occupies a fixed 36px layout slot; its reset inventory grows upward over content without changing the footer height or scroll inset.



Recognized explicit code-fence languages use shared Rust syntax highlighting with
light/dark token colors. No language guessing is performed; plain/unknown or
oversized blocks remain ordinary code. The static preview uses prepared mock
tokens, while live snapshots are colored by Rust. See
[SES-SYNTAX](../../docs/design/components/sessions.md#ses-syntax) for limits,
sanitization and cross-platform coverage.

Approval actions use a shared 32px compact height on both desktop and touch
screens. Split action/disclosure children reserve the wrapper's border thickness
so ordinary and split controls have the same outer height. Long labels may still
grow naturally to fit their text.


For live editing against real monitor data, use `web dev --directory /path/to/repo`
on the running application's CLI, then edit this directory and run `web reload`.
Files are read only when enabling development mode or explicitly reloading;
there is no background polling. The authenticated WebSocket publishes the reload
so connected clients refresh. `web dev --off` restores embedded files. This setting lasts only for the current web-server
lifetime. See [Live frontend development](../../docs/web-access.md#live-frontend-development)
for the file allowlist, reload protocol and error behavior.


The dedicated session screen enters History on open and starts at the newest
message, revealing five earlier messages from the retained timeline or the existing
WebSocket history API. Near-top upward scrolling loads additional five-message
pages. Cached and asynchronous prepends preserve the visible-message anchor;
requests are serialized per session and stop at exhaustion. Errors require explicit
retry rather than repeated background requests. The inline list keeps only the latest message. See `scripts/check-web-session-history.swift`.

Opening a chat applies its scroll position synchronously. A chat at the bottom
stays there through composer, viewport and message-content resizing. Manual
scrolling releases that position and cancels any pending initial-history scroll;
loading older messages then preserves the reader's visible anchor. See
`scripts/check-web-chat-scroll.swift`.

Selected chats use a unified rounded composer surface with a 44 px empty editor
and a 26 px circular Send control, hidden when no text or images are attached.
Stop remains visible while the agent is working. The editor stays transparent; images
and errors share its surrounding surface. Multiline drafts reserve a lower action
row, while Stop retains its transparent spinning treatment. Session-list editors
keep their compact presentation. See `scripts/check-web-composer-style.swift`.

The chat composer floats over the scrolling messages. A geometric viewport clip
follows the composer's lower rounded contour, preventing text from leaking around
its lower corners or beneath it. The panel's measured height reserves enough
scroll space to reveal the final message above the editor. Geometry updates on
resize, and the neutral scroll-to-bottom button stays centered above the panel.
See `scripts/check-web-floating-composer.swift`.

Split summaries show a message icon and unread reply count beside the unsent
draft indicator. Opening a chat clears its count; replies received while it is
open remain read. Leaving retains the observed message boundary, so later
replies increment the count once per message. Streaming edits and older history
pages do not increment it. Read boundaries and counts survive frontend reloads
through local storage and native presentation restoration. See
`scripts/check-web-unread.swift`.

The right-hand detail panel has its own tab strip. Its PR tab shows the pull
request icon and number and exists only when the selected session has a PR.
Chat stays in its own pane. PR navigation, refresh and the GitHub link remain
below the tabs; clicking the active tab preserves scrolling and cached details.


## Live browser settings

The production `EngiLiveSettings` adapter in `settings.js` renders the same three-tab
settings surface from `snapshot.settings`; it never uses the preview's simulated
accounts/tunnels/QR fixtures. Changes are authenticated `settings` commands routed
to monitor actors; Web controls use the resident IPC controller behind a narrow
server-side whitelist. SwiftUI and the browser share the pure settings projection
in `actors/human/settings.rs`. Shortcut recording remains host-only; host-specific
login/setup capabilities are explicit. Active editors and unchanged controls retain
DOM identity during monitor updates. Run `swift scripts/check-web-live-settings.swift`
for a hidden, synthetic-backend check with no real credential/service access.

### Lazy session content

A never-opened collapsed session initially mounts its header and an empty disclosure container. Messages, image elements, progress, approval forms, metadata, repository operations and the composer are created only on the first expansion or direct chat/programmatic reveal. Subsequent collapse retains those nodes and their editor state; ordinary component updates continue to apply. Removing a session removes its mounted content as before. The same lifecycle applies to live sessions, resumable sessions, worktrees and PR-only entries.

Verification: `scripts/check-web-components.swift` covers cold rows, updates before first open, first disclosure, retained draft/editor identity, programmatic reveal and direct chat entry. `scripts/check-repository-entries.swift` covers the shared lazy body in inactive rows.


Session and repository rows use a right-aligned **⋯** command menu. Opening a chat or application, rename, session settings and
worktree actions live in that menu; message sending and question responses remain
in the conversation. The shared component renders menu entries from the plain
view model. Popovers use the browser top layer, clamp to the visible viewport,
and support arrows, Home/End, Escape, outside click and single-menu dismissal.
Latest-only hides earlier messages in both list and selected-chat views. The floating scroll-to-latest shortcut scrolls down without dropping loaded history.

The menu sizes to its command labels and overlays its trigger: a matching **⋯**
button in the menu's top-right corner closes it. The dots share the first command row; the command list scrolls if space is limited. Stop sits at the right of the glowing
progress caption, uses the shared action-button appearance, and uses only a square icon without an expanding hover state.

Command menu entries have matching icons. Terminal sessions offer Activate Terminal without a duplicate Open in Terminal action.

Resume/Start is the first available repository command. Disabled commands are
omitted from menus. The close dots have a circular background and align with the
first command's vertical center; clicking them stops event propagation and only
dismisses the popover.

Quota capsules show only the remaining percentage at rest. Hover on pointer
devices reveals the existing name, bar and reset time; keyboard focus also
reveals those details. Clicking keeps the existing reset-inventory disclosure
and loading flow. Open reset inventories retain the full-width capsule, while
the fixed footer slot prevents layout shifts. Touch devices reveal details with
the click disclosure rather than a sticky hover step.

Session folder, model, branch and PR details render in a context header above
the conversation. This header stays fixed above the scroll body in the selected
chat. Collapsed rows retain their compact presentation; the composer remains
in its dedicated bottom area. Header context is shared by saved-session rows.


## Pasted image attachments

Pasting PNG, JPEG or WebP files into the message field adds removable previews.
Native WebKit also converts image formats from the macOS pasteboard to PNG when
its clipboard event does not expose a supported image file. Reading the native
pasteboard happens only during an explicit paste into the composer. There are
at most four images and 4 MiB of decoded image bytes per message. Attachments
can be sent with text or alone, including the first message of a new Engi chat.
Previews use temporary browser blob URLs; drafts retain the inline image bytes
across frontend reloads. Failed sends preserve both text and attachments.

The frontend submits inline image URLs to the monitor. Its shared input validator
checks count, total bytes, supported MIME types and image signatures before any
agent call. No filesystem path or remote image URL is accepted as an attachment.
The existing App Server/owner connection receives standard image input parts;
no temporary file is written. Confirmed user image messages enter the bounded
activity timeline, retain their attachments across provider echoes, and remain
readable from saved conversation history. Image-only history anchors include
image identities so Previous does not repeat the current message.

The right panel also has a Run tab for the selected session. It lazily lists
`.sh` and `.py` files beneath that session's `scripts` directory, including
subdirectories. The monitor resolves the session directory and discovers files
on a background worker; browser clients never supply a filesystem path. The
frontend caches each session's listing and the panel refresh button rereads it.

Script listings include a short description from a Python module docstring or
leading comments, plus a heuristic Script / Library / Unknown classification.
Analysis reads at most 64 KiB per file, never imports or executes the source, and
ignores quoted examples when looking for entry points. The type tooltip explains
the detected evidence; files without clear structural clues remain Unknown.

Each script row has Run and Stop controls and an inline PTY terminal below its
description. The monitor owns the process and its terminal, so changing tabs or
reloading the frontend preserves the process. Terminal input supports text,
paste, Enter, editing/navigation keys, and Ctrl+C. Processes run from the selected
session directory with Python 3 or Bash; scripts are never started by discovery.
Output is retained up to 128 KiB per process and fetched as cursor deltas while
the Run panel is visible. Runs are scoped to the native window or paired web
device; monitor shutdown stops their process groups. No more than eight scripts
run concurrently.

The embedded xterm.js 6.0.0 screen supports alternate-screen TUI applications,
ANSI colors/attributes, cursor operations, mouse reporting and terminal keys.
FitAddon 0.11.0 follows panel width and the terminal's resizable height; dimensions
are sent to the monitor's PTY with TIOCSWINSZ, delivering SIGWINCH to the process.
Input (including legacy binary mouse reports) travels through the same ordered
monitor command path. Terminal instances, observers and subscriptions are
released when their rows leave the DOM or the frontend is destroyed. Runtime
assets and MIT licenses are bundled locally; no CDN is used.

Script discovery also extracts launch parameters. The isolated Python standard-
library helper parses Python AST declarations (`argparse`) and common Shell
`getopts`/`case`/argument checks. It does not import or execute the target. The
launch panel supports subcommands, flags, required/positional arguments, choices,
defaults, numeric values and exclusive groups. Dynamic/custom parsers can use the
extra-arguments field when argument usage is detected. Values are passed as an
argv array directly to the interpreter; the displayed command is a preview.

Documented invocation examples in the project or scripts README can supply
additional wrapper flags (for example `./scripts/run-macos.sh --release` when the
wrapper forwards `"$@"` to Flutter). Only examples naming that exact script are
considered; source declarations keep priority. Documentation is read as text.

Run groups launchers by source: the project Makefile first, then `scripts/`.
Literal Make targets are read without evaluating the Makefile; comments and
`make help` echo descriptions supply their summaries. Pattern rules, variables,
and special targets are excluded. Starting a target revalidates it and runs
`make -f <makefile> -- <target>` in the same project PTY as scripts.

The session heading includes a repository filter beside the counters and quotas.
Clicking a repository name applies an exclusive selection immediately; checkboxes
edit a draft until Apply. Reset shows all repositories. Selection survives frontend
reloads. Active sessions carry the main repository path resolved from the monitor's
cached worktree inventory, including linked worktrees outside the repository folder.
Filtering the session index preserves the chat currently open on the right.
