# Session list, expanded content, and footer

<a id="sessions-membership"></a>
## Membership, ordering, filtering

**SE-01 (S/T):** Display open discovered sessions including idle. Do not substitute a history archive for live discovery. Filter by enabled application before rendering. Filtering never deletes the underlying session or stops its agent. Refresh automatically from monitor snapshots; no Refresh control in the native popup or current Telegram keyboard.

**Discovery edge case (M/G provider):** Losing rotated VS Code membership logs must not by itself hide a thread retained by that live extension host’s own Codex writer. The fallback requires the writer’s parent PID to match the currently verified host generation; explicit closed roles win. No matching live host means no fallback. This only affects list membership/workspace association; it does not establish permission or messaging capability. Sources: `codex::open`, `vscode::{writer_parents,resolve_live_with_writers}`.

M/G grouping rank: VS Code, Terminal, identified desktop applications, Unknown. Then application ID, then natural title order, then stable session key. M uses Foundation localizedStandardCompare, G uses lowercase GLib FilenameCollationKey; locale/case equivalence is not guaranteed. H fixtures are fixed within explicitly enumerated VS Code/Terminal/Codex groups, not dynamically sorted. Native list sorting and the live web projection share `platform::session_order`, using the host platform’s collation rather than the phone’s locale. The web renderer follows incoming group/session order on every snapshot, including renames and newly discovered sessions; moving existing nodes MUST preserve editor drafts, focus and selection rather than rebuild session documents. The prototype continues to follow its fixture order.

M/G/H render one flat session list, ordered first by application and then by natural title/stable session key, without application heading rows or application-group containers. A 16×16 application icon follows every session title with an 8 pt gap. At rest there is no destination arrow. Hovering or keyboard-focusing the title reveals a 14 pt right arrow before the icon (4 pt gap), moving the icon right; the title hover/focus surface includes both. The native highlight retains its existing height (`SESSION_HEADER_HEIGHT - 6`) and reserves the complete destination width. H derives the highlight width directly from its title button. The first session has its own robot just like every subsequent session. Application boundaries add no special gap or decoration; ordinary row separators continue across them. The HTML fixture preserves its supplied order; live web order is projected by the monitor host.

**SE-02 (M/H implemented; G differs):** Hiding application headings MUST NOT merge groups, change their ordering, remove robot controls, or add a separate keyboard target for the application icon. Clicking the title still opens that session in its host application. G still displays application name/icon headings; parity is pending. M resolves bundle ID/file icons, G desktop-entry/theme icons, H fixture assets; unresolved native icons use a generic application fallback.

Sources: [M](../../../src/macos/menu.rs) `render_rows`, `client_icon`, `SessionRowView::set_highlight`; [G](../../../src/linux/ui.rs) `refresh`, `Row::update`; [M geometry](../../../src/macos/session_layout.rs); [H](../../../src/web/monitor.js) `sessionMarkup`, `render`, [CSS](../../../src/web/monitor.css) `.engi-open-destination`, `.engi-meta`.

<a id="sessions-header"></a>
## Session header anatomy and targets

| Element | Visible states | Pointer/activation | Keyboard |
|---|---|---|---|
| Robot |Neutral head; green eyes working; orange eyes request |Separate rounded icon hover; disclosure toggle |Excluded from native custom Up/Down traversal; H normal tab stop |
| Title |One-line, semibold, truncated, filter match emphasis |Measured rounded hover; click opens host |Native title traversal target; Enter opens; Right expands,Left collapses |
| Working status |Green filled circle with small solid rightward play triangle |Informational, tooltip Working |No answer/disclosure action |
| Needs response |Orange filled ! |Informational; does not grant permission |Not an approval target |
| Finished unseen |Blue filled check |Native click acknowledges current completion without closing/expanding; H status span inert |Not in native custom traversal |
| Unknown |M muted questionmark.circle; G muted “?” drawing |Informational |No approval action |
| Chevron |Right collapsed; rotates down expanded |Separate icon hover/click toggle |Not in native custom traversal; H normal tab stop |

**SE-03 (S):** Opening the host is distinct from disclosure. Robot/chevron toggle; title opens. Tooltip is “Switch to <application>” in the native frontends and H. On title hover or title keyboard focus, a rightward arrow followed by the actual application icon appears immediately after the title, inside its existing rounded highlight. These are decorative, not independent targets; activation anywhere in the title still opens the host. Reserve their width even while hidden to prevent title movement. Arrow14, application icon16, gap4, title-to-decoration gap8; native title allocation reserves42. Long titles truncate before the decorations and never displace the status or disclosure controls. Unfocused/unhovered titles hide both decorations. On native keyboard focus the arrow uses selected text ink; the application icon keeps its original colors. Working/request glyphs occupy space before the chevron. Idle has no status glyph. Title hit/highlight ends after measured text plus padding and excludes the right-hand controls. H/M/G differ in exact highlight origins and target size; [geometry](foundations.md#visual-geometry).

**SE-04 (S):** Multiple sessions can be expanded. On opening, native working/request sessions expand. Within an open popup, manual collapse survives unchanged updates. A new request reopens its session. M recognizes new approval ID and first working occurrence per open lifecycle; G recognizes changed approval/interaction token but does not auto-open an already-known idle row merely because it later becomes working. H initially expands fixture `delivery` only. See [D-04](../discrepancies.md#d-04).

<a id="sessions-robot-motion"></a>
## Working robot motion

**SE-ROBOT-01 (S, implemented H/M/G):** A working session keeps its robot at the normal 14×11 artwork size. Only its eyes animate; the head must not breathe, rotate, translate, fade, resize its row, or change its hit target. Application headings scroll independently with their groups and never cover the robot.

**SE-WORKING-01 (S, implemented H/M/G):** The working status is a static green filled disc, diameter15 within an18×18 symbol viewport, with a small solid rightward play triangle centered optically inside. H/M/G render the same6.72×8.32 filled triangle directly within the18×18 viewport. Its centroid coincides with the disc center: base at x−2.24 with endpoints y±4.16, tip at x+4.48. M uses `WorkingStatusView`, G Cairo and H inline SVG, avoiding font/symbol alignment insets. Light appearance uses white triangle ink, dark appearance uses dark green `#10351e`; disc green follows each frontend's established working palette. No outline-only triangle, rotating arrows or status animation. The glyph is informational, with “Working” tooltip/native label, and is not an actionable Play button. It must not enter answer navigation or acquire its own hover/click target. Request/finished state indicators retain their existing semantics and colors.

**SE-ROBOT-02 (S, implemented H/M/G):** Working eyes are green and cycle through left/right brightness pairs `.5/0 → 1/0 → 1/.5 → 1/1 → .5/1 → 0/1 → 0/.5 → 0/0 → repeat`, linearly interpolated across eight equal intervals of a 2.4-second cycle. Zero brightness means invisible eyes, without neutral eyes underneath. This follows the menu-bar eye pattern but uses its own slower cycle; it does not change menu-bar animation or counters. Request eyes remain orange and idle/other eyes remain neutral; these states have static eyes.

**SE-ROBOT-03 (S):** System reduced-motion disables eye animation, leaving both working eyes steadily green. H uses `prefers-reduced-motion`, M uses the workspace accessibility preference, G uses GTK's enable-animations preference. The app's *Menu bar animation* setting does not control session markers. Discovery redraws must not restart eye motion; native frontends use an owner-held monotonic epoch. Artwork, click targets and thread geometry remain fixed; native robot drawing is14×11 centered in the existing button bounds, with no extra vertical offset. The thread starts at the robot's normal contour.

Sources: [shared motion](../../../src/robot_motion.rs) `sample`; [AppKit robot](../../../src/macos/session_robot.rs) `advance`, `draw_robot`, `bottom_contour_in`; [AppKit controller](../../../src/macos/menu.rs) `advance_robot_eyes`; [GTK drawing](../../../src/linux/widgets.rs) `robot`, [GTK owner](../../../src/linux/ui.rs) `robot_epoch`; [HTML](../../../design/previews/monitor-ui.html) `engi-eye-blink`, `status`.

Acceptance: observe at least two cycles; verify green eyes alternate while head size/body opacity and row geometry/hover target remain fixed. Confirm the green status disc and small solid play triangle remain stationary in both themes, including after an approval resolves to working. Refresh discovery mid-cycle without a restart. Change working to request/idle and verify motion stops with correct eye color. Enable reduced motion and verify normal-sized static robot with both green eyes. Scroll across a group boundary and verify the application heading scrolls with its group and never covers a robot. Source/build checks verify M; GTK runtime and browser visual checks remain required.

<a id="sessions-expanded"></a>
## Expanded reading order and messages

Shared native reading order: header → earlier messages/current latest → active request card → folder/branch metadata. Request does not replace current message. Trailing whitespace is trimmed on message display. Native empty message reads **No messages yet**. H supplies populated fixture messages and a fallback previous fixture only.

M builds earlier chronological labels plus an anchor if the previously-latest message changed; when a request is present, includes nonempty latest before the card. G appends current latest to window history; no anchor preservation. Both are selectable native formatted text, and the main list owns vertical scrolling. macOS wide tables have a separate horizontal scroller. H uses explicit prewritten HTML (headings, links, lists, code); it has no backend parser or arbitrary-message ingestion.

Markdown native common source: [parser](../../../src/domain/markdown.rs) `parse`. Supports emphasis,strong,strike,headings,ordered/unordered/task lists,quotes,inline/fenced code,hard breaks and rule text. Soft breaks become spaces. Raw HTML is literal text, not executed. Images are not fetched. Links are only HTTP, HTTPS or mailto; local/command URLs stay text. GFM pipe tables are enabled. The parser preserves table/row/column identity, header state, alignment and inline styles; text-only projections use visible cell separators and row breaks. On macOS, table columns are measured from their unwrapped cell text using the displayed fonts and padding. The table fills at least its message viewport; its document width is the measured content width capped at twice that viewport. Overflow enables a native horizontal scroller; text beyond the cap wraps within its column. Vertical gestures over a table continue scrolling the session list; horizontal gestures and Shift-wheel scroll the table. Each table scrolls independently, without widening adjacent prose. Rebuilding a message (including host width changes) resets that table's horizontal offset. GNOME retains its text projection; this macOS addition does not claim GNOME parity. The current SwiftUI and web syntax-color contract is specified in [SES-SYNTAX](#ses-syntax); legacy renderers described in this paragraph do not consume syntax colors. M uses attributed NSTextField for ordinary messages and a read-only selectable TextKit1 NSTextView per table, with ordinary-width attributed labels for surrounding prose; G renders Pango markup. G preserves textual list/quote projection but does not reproduce M's paragraph indentation; exact typography is platform-specific.


Sources: [M markdown](../../../src/macos/markdown.rs) `message`, `attributed`; [G model](../../../src/linux/model.rs) `markup`; [G widgets](../../../src/linux/widgets.rs) `message`; [H CSS/fixtures](../../../design/previews/monitor-ui.html) `.engi-message`, `sessionMarkup`.

<a id="sessions-images"></a>
## Embedded agent images

M displays already-published PNG/JPEG tool images under their message using native NSImageView; no URL fetching or transcript reads occur in the frontend. This applies to current output, previous messages, and the saved latest-message anchor. An image-only `[Image]` placeholder is hidden only when a preview was successfully created. Invalid/unsupported images retain the text fallback. Text accompanying images remains selectable. Images preserve their aspect ratio, fit the message width and a maximum height of240pt, and are never enlarged beyond their pixel dimensions; stacked previews have8pt gaps. They scroll with the session content and have no separate keyboard target or image-opening action. Before decoding, reject unknown/zero dimensions, dimensions above8192, and a cumulative pixel budget above16 million per message; inspect at most10 images. WebP currently has no dimension reader and therefore falls back to text in this surface. G/H have no equivalent live-image rendering contract; Telegram forwarding is independent. Source: [M menu](../../../src/macos/menu.rs) `message_with_images`, `earlier_messages`, `MessageHistory`; [media](../../../src/domain/media.rs) `Image::dimensions`.

<a id="sessions-history"></a>
## Previous message gutter

**SE-05 (S):** Previous loads one earlier agent message and prepends locally; it does not replace or send a new message to the agent. Clicking it acknowledges an idle completion. Separate history cursors protect Telegram/window independence.

M: 16-wide clickable gutter beside first message, arrow10×12 centered vertically over its full message height. Decoration appears only over first-message/gutter region, including scroll-driven pointer resampling. Normal target remains allocated even when decoration hidden. Disabled during loading/exhaustion; tooltips distinguish Loading previous message…, No earlier agent messages, and retryable failure. G:34-wide gutter region,16-wide trailing previous button,2 end margin; pointer sampled each frame over first message event bounds. Button disabled for loading/exhaustion; gutter handler emits click, callback rechecks loading/exhaustion. History error appears in row feedback rather than equivalent per-state tooltips. H:12-wide gutter over first visible fixture message,8px glyph; pointer test uses the message's **vertical y band anywhere within product**, not x containment. Clicking reveals exactly one fixture and hides the button; no loading/exhausted/error state.

Expanded thread: subtle line from robot's contour, interrupted at request icon and filled5px message dots for second and later messages; no ring around robot and no terminal end-dot in current code. Native M line1 at label10%, dots25%, orange request disc15. G line.5 at fg22%, dots25%, request disc16; H actual SVG-stroke mask. First message has no dot. Application headings are separate from the session gutter and do not cover the thread or robot. These decorations are not interaction targets.

<a id="sessions-progress"></a>
## Current work caption

M/H show a muted, selectable single-line caption with tail ellipsis after the latest message and before metadata while a session is Working and has no active request. It is ephemeral activity, not a history message or approval. M uses11pt tertiary text, a16pt label,8pt preceding gap and the full caption as tooltip. Finishing an individual command/tool does not erase the last caption while the agent remains Working. A new nonempty activity description replaces it; empty reasoning summaries retain the previous caption. A subsequent agent message clears that old detail. The adapter's explicit current-action marker governs this caption, rather than its position relative to transcript messages in the merged timestamp-sorted activity list. A command first observed while waiting for approval can retain an earlier start time and still be the current command after Allow; its caption must remain visible. A source message that supersedes the action clears the marker. Idle/disconnection removes the line; a human request hides it until work resumes. Do not turn a status flag into a request card or request notification.

Codex owner snapshots/patches supply current command/tool metadata and public reasoning summaries; terminal App Server `item/started`, `item/completed` and public `item/reasoning/summaryTextDelta` notifications provide equivalent captions. Render known in-progress commands as **Running <command>**, tools as **Running <tool>…**, file changes as **Editing files…**, web searches as **Searching the web…**, and available public summaries as **Thinking: <summary>**. No arbitrary transcript reasoning content, encrypted reasoning, tool arguments/output, image data or full conversation history is included. While Working, missing/blank detail displays **Working…** instead of hiding the status line and shimmer; a known reasoning item with an empty public summary displays **Thinking…**. No details are inferred from private reasoning or tool output; joining an already-running terminal thread does not request its history merely to obtain a caption. Both Codex transports can show **Thinking…** before public summary text arrives. G and Telegram do not currently present this caption.

Descriptions are capped at512 Unicode characters; owner projection retains progress metadata only when its encoded field is at most8192 bytes, using the existing bounded streaming/spill decoder for oversized values. Public summary deltas are bounded separately and apply only to the current item. The last caption from the current turn can remain after its tool completes; it describes the last displayed activity, not a still-running process. A new turn/message must never resurrect an older caption. Captions never enable a human response control or cause a new request notification. Source: [Codex progress](../../../src/agents/codex/progress.rs) `current`, `caption`; [owner projection](../../../src/agents/codex/projection.rs) `Shape::Brief`; [App Server](../../../src/agents/codex/app_server.rs) `Connection::event`; [M menu](../../../src/macos/menu.rs) `render_rows`; [H](../../../src/web/monitor.js) `progressMarkup`.

H additionally previews a green highlight clipped to the work-caption text. It travels left to right during the first83.333% of a6-second cycle (5 seconds), followed by a1-second pause, then rests outside the text until the next cycle. A synchronized, non-interactive and accessibility-hidden text layer adds a2px blur and4px green glow only around the moving highlight. Base text stays muted between passes. Light/dark greens differ for contrast. The reduced-motion preference and the prototype's animation toggle disable the sweep. M uses the same5-second sweep /1-second pause and ease-in-out timing through a click-through native overlay. Its green glyphs and4pt halo are rasterized once per view/appearance; a moving alpha band samples that cached raster at at most30 updates per second while the popup is open. Pause frames and Reduce Motion do not animate. Closing the popup releases the cached halo. Native text remains selectable and is the sole accessibility text; the decorative overlay has no focus or pointer target. The native Menu bar animation setting retains its existing scope; system Reduce Motion disables this popup effect. Source: [native caption](../../../src/macos/work_caption.rs) `WorkGlow`, `position`.

<a id="sessions-composer"></a>
## Session message composer

M/H append an automatically growing multiline **Message agent…** field with an inset, icon-only **Send message** button after the latest message and before session metadata. Show it only in expanded Idle sessions (including unseen completions); hide it for Working, Confirmation, Unknown, or any active approval/question. A draft survives collapse, filtering, popup close, and temporary work/request states during this process; session removal discards it. Drafts are not persisted to disk. M retains the native field/controller across row rebuilds and restores the editing selection after layout. H retains drafts across snapshot replacements and simulates delivery through its mock host. G has no corresponding composer yet.

M requires the explicit `can_send_message` capability to enable input. Otherwise the disabled field displays a note directing the user to the agent app. Codex direct owner IPC and existing shared App Server terminal connections advertise this capability; Claude/Cline do not. Terminal sends revalidate loaded/idle state and submit to the same thread without configuration overrides or resuming an unloaded thread. Availability can change before submission, in which case the transport reports failure. M shows delivery failures beneath the field, with the full error in a tooltip, and preserves the draft. It does not open the host or install a new connection as a fallback.

**SE-08 (M implemented; H simulated; G missing):** Shift-Return inserts a newline; Return or Send submits the current text once through the shared monitor message command, addressed to this session's stable key. Whitespace-only input and text above16000 Unicode characters must not dispatch. Disable input and Send while a delivery is pending; show **Sending…**. Clear the draft only on confirmed successful delivery. On failure, retain the draft and re-enable explicit retry if the session is still idle/live. Never automatically retry. Recheck session availability against the current snapshot immediately before dispatch. Working/request transitions hide the composer without discarding its draft. No success toast or popup dismissal is required.

Input accepts native editing shortcuts, including Command-V; Left/Right edit text and must not toggle session disclosure. Up/Down leave editing and move through the popup's existing ordered targets. The input is one target, followed by enabled Send; blank drafts omit disabled Send from navigation. Focusing the input starts editing directly. Input has a rounded resting fill with only the theme keyboard outline while focused, without a hover fill. Send uses the shared glass hover/focus surface. The input grows vertically to fit soft-wrapped and explicitly separated lines, shrinks when text is removed or successfully sent, and retains its selection and draft through resizing. The session metadata moves below it; popup overflow uses the existing document scroll. The empty field has a 32 pt/px fill and no Send control. A nonblank single line uses a 44 pt/px fill when the measured text fits before the right-side button (10 pt left padding, 48 pt reserved at the right in H; equivalent native text-cell clearance in M). Its 28×28 round upward-arrow button is vertically centered. A soft-wrapped line, explicit newline, or text reaching the button area switches to a full-width text region with 10 pt top padding and a 44 pt/px bottom reservation; Send sits 8 pt/px from the lower-right inside edge. Clearing the draft returns to the compact empty state. Native drawing adds 4 pt of transparent clearance around the fill; feedback reserves 16 pt only when nonempty, with 10 pt text. H measures browser text and scroll height; M measures the native field cell at 12 pt. A disconnected/native pending field retains the same geometry and draft. The composer is placed8pt below the message, before metadata and scrolls with session content, above the quota overlay's reserved trailing clearance.

Sources: [M composer](../../../src/macos/session_composer.rs) `Composer`, `available`; [M menu](../../../src/macos/menu.rs) `render_rows`, `handle_session_key`, `keyboard_targets`; [shared delivery](../../../src/actors/monitor/mod.rs) `Command::SendMessage`, `Command::MessageSent`; [H](../../../src/web/monitor.js) `composerMarkup`, submit handler; [mock host](../../../design/previews/mock-data.js) `message` handler.

Acceptance: an Idle session has input; Working/Confirmation/Unknown do not; blank Return sends no command; repeated submission while pending sends one command; Failed preserves text; Sent clears text; collapse/reopen preserves an unsent draft; editing shortcuts affect the field rather than the session filter; a new approval hides the field; unrelated session updates never change its addressed session key.

<a id="sessions-metadata"></a>
## Metadata

M/H place folder, optional model and optional Git branch at the end of details, outside the request card, in a left-aligned wrapping row (16 pt horizontal gap, 2 pt vertical gap). Each icon/text pair moves as one block to the next line when it does not fit; a single overlong block is end-ellipsized to the available width. G retains separate metadata rows. Home prefix becomes `~`; M handles exact home as `~`, G currently produces `~/`. Full directory tooltip retained. Text selectable on native platforms, ellipsized if long (G middle; H end). No Directory:/Branch: text prefixes. Folder/branch icons are secondary12px. Branch missing means omit row; unknown branch is not fabricated. Metadata cannot currently be disabled in native settings; H has a Show folder and branch toggle.

Git symbolic branch is preferred; detached checkout displays `HEAD · <short commit>`. Unborn branches can display their symbolic name; missing/non-directory/non-repository omits branch. Codex database title prioritizes nonblank name, then nonblank title, then Untitled; archived rows excluded when schema supports archived. Title display is not guessed from the latest tool command.

The expanded-session footer also includes an optional model row after directory and before branch, using the same secondary11-point text,16-point row height and1-point inter-row gap. M uses the `cpu` symbol; G uses `computer-chip-symbolic`; H uses Lucide `cpu`. Text uses `Session::model_label`: the provider-supplied display name is used verbatim, followed by the session-reported reasoning level when available (e.g. `GPT-6.1-Sol Medium`). Codex reads exact slug→display_name entries from its own `models_cache.json` under the configured Codex home during discovery; changes appear on subsequent snapshots. Missing/unreadable/malformed/oversized catalogs, missing entries and blank display names fall back to the raw model identifier. No capitalization, separator replacement or guessed model names. Known effort labels are None, Minimal, Low, Medium, High, Extra High (`xhigh`), Max, Ultra; unknown effort strings remain unchanged. Text is selectable in M and truncated consistently with other metadata. Tooltip: “Model: <identifier>”. Hide the entire row when missing/blank; never show a global/default model as though it belonged to the session. Model changes arrive through ordinary monitor snapshots without altering status, disclosure, answers or focus.

Codex reads `threads.model` when the database schema supports it; null/blank/missing columns fall back to the last nonempty `turn_context.payload.model` observed in the initial 4 MiB rollout tail or subsequent appended records. Database values take precedence over potentially older journal context. Reasoning effort comes from `threads.reasoning_effort`, falling back to the matching latest model context's `payload.effort`; never use a global/catalog default or carry effort from a different model. A model context preceding the initial/reset bootstrap tail and never observed afterward can remain unknown. Claude reads main assistant `message.model`, excluding sidechains and `<synthetic>` responses, retaining its last known identifier when later records omit it. Persisted hook records default missing model to unknown. Cline currently has no verified model source and hides the row. The model is also available as nullable `model`, `modelDisplayName`, `reasoningEffort` and `modelLabel` in the local sessions JSON API; this change does not add it to system notifications or Telegram messages.


Model catalog source: [Codex models](../../../src/agents/codex/models.rs) `display_names`, [Codex adapter](../../../src/agents/codex/mod.rs) `open`, [Session](../../../src/domain/session.rs) `model_label`.

Source: [Session::working_directory](../../../src/domain/session.rs), [M](../../../src/macos/menu.rs) `session_metadata`, [G](../../../src/linux/ui.rs) `Row::update`, [git](../../../src/app/git.rs) `branch`.

<a id="sessions-footer"></a>
## Footer and empty/error states

Pinned footer is outside main scroll. Full-width separator, denser opaque background, optional `Filter: <query>`, usage rows, version left, Settings/power right. Power **quits** natively; H toggles a local Pause/Resume state and version text only. Settings M closes the menu then opens settings; G opens settings and may leave popup visible while settings active. H toggles an in-footer overlay.

Quota label `Codex <Window::label()>`: Weekly10080min,Daily1440,integer-hour else minutes. Value is rounded/clamped **remaining** percentage `100−used_percent`, not usage consumed. Reset at/past now produces `—` until new report; missing date `—`. >=day uses local abbreviated month/day; shorter windows local HH:mm. M dates/percent columns right-aligned, fixed12gap and widths measured across rows; G horizontal14gap and independently measured row labels. M unavailable quota: Codex usage + one dash; G two dashes; H static74%,Nov7,Weekly. M tooltip includes full reset, observed_at, expired note; G date tooltip raw reset timestamp/observed string.

Native empty states distinguish **No open sessions**, **No visible sessions**, **No matching sessions**. M prioritizes nonblank title query then hidden sessions; G prioritizes empty underlying list/entirely disabled apps then query. H no empty/filter fixture. G shows discovery/preference error at popup top and open-target errors there; M does not render discovery_error in the session popup. Request/history errors have their own controls.

Acceptance: natural sort Task2/Task10 per locale; hide an app and preserve catalog; scroll a one-session and a multi-session group; load history then receive new output/request; verify latest remains above card and one scroller moves everything. Inspect exact-home path, missing branch, empty quota and expired quota separately. All footer tools must remain outside scroll and last-row hover must have clearance.

<a id="sessions-markdown-tables"></a>
### Markdown table presentation (macOS)

Pipe tables require a valid Markdown header separator row. macOS renders them using native NSTextTable/NSTextTableBlock paragraphs in a transparent, non-editable, selectable NSTextView. Header cells are bold with a subtle background; cells have0.5pt separators and5pt padding. Column widths use bounded relative content-length weights (8–40 characters per column) within the message width; long content wraps inside cells and contributes to measured message height. Left/center/right alignment follows the Markdown colon markers, with left as the default. Inline strong/emphasis/code and safe links retain their existing styles. Empty cells retain their geometry; literal fenced code and malformed pipe text remain ordinary text. Separate tables have distinct identities. The same renderer is used for current messages, earlier history and approval descriptions; the main list remains the scrolling region. There is no WebKit or remote asset loading. Ordinary messages retain the existing NSTextField presentation.

GNOME and Telegram currently consume the shared text projection with cell separators and row breaks; they do not gain a graphical table grid from this change. The HTML prototype accepts prepared fixture HTML and has no new Markdown parser. These are presentation differences, not verified grid parity. Sources: `domain/markdown.rs` `TableCell`, `parse`; `macos/markdown.rs` `message`, `attributed`; `MenuController::render_rows`. Coverage: parser cases for alignment/inline formatting/empty cells/escaped pipes/multiple tables/malformed code; offscreen native captures in both appearances and narrow-width wrapping assertions.

<a id="sessions-activity-projections"></a>
## Activity-backed content

The [content state contract](../state-models.md#state-content-timeline) is the common source for latest output, current work caption and active request. No frontend may treat equal displayed texts as event identity. Multiple same-kind messages/actions can coexist in the bounded tail. Current native layouts project the latest agent output and oldest pending request; earlier output remains accessible through existing source-history paging. A completed command caption may stay current until a newer description/message/turn supersedes it; its execution status and caption eligibility are independent. Message sending requires the explicit connection capability, not merely a visible transcript or request observation.

Codex transcript and live App Server agent messages with the same provider item ID MUST update one timeline message, regardless of arrival order. Transport-specific prefixes MUST NOT create additional visible messages. Identical text with distinct provider IDs remains distinct. Source: `agents::codex::message_activity_id`, `RolloutReader::consume`, `app_server::Connection::event`; regression: `live_and_rollout_messages_share_identity_without_deduplicating_text`.

Working-status simplification (2026-11-17, M/H/live web): the right-side green filled Play badge is omitted for working sessions. The working robot's green illumination/eye animation, current-action caption and aggregate counters remain unchanged. Request and unseen-finished badges keep their established positions and behavior, as does the disclosure chevron. Sources: `MenuController::status_icon`, `src/web/monitor.js::status`. This supersedes the earlier Play-badge rendering descriptions.

Flat-list revision (2026-11-17): macOS renders every session in the same list with uniform separators, including at application transitions. Web/prototype articles are direct siblings, not nested in per-application sections; filtering marks only the first visible article as first and preserves editor nodes/drafts when order changes. GTK packs retained session rows directly into its list without application headings. Application identity remains available in each session title destination; application preferences and app-aware sorting remain unchanged. Sources: `MenuController::render_rows`, `src/web/monitor.js::{setSnapshot,applyFilter}`, `src/linux/ui.rs::refresh`, `platform::session_order`. This supersedes earlier group-heading and inter-group-spacing descriptions.

<a id="sessions-interrupt"></a>
## Interrupting a working Codex session

**SE-STOP-01 (M implemented; H simulated; G/live web unavailable):** An expanded, working Codex session with a live connection and no pending request shows an interruption button at the right of its current-action line. It is absent for other providers, disconnected sessions, idle sessions, and approval/question forms. The action requests interruption of the current turn; it does not deny an approval, close a session, kill a process, or start/resume another agent. Escape retains its existing popup/filter behavior and is not an interruption shortcut.

**SE-STOP-02:** The resting control is a 28 pt circle with a 2 pt neutral outline and an 8 pt muted-red solid square. Hover expands the button leftward, revealing **Stop** to the left of the square (6 pt gap), within a 66 pt pill. The text uses 11 pt semibold type. Hover uses the ordinary session/control hover fill with no outline or inset-shadow contour; text/square become saturated red (#C41427 light / #FF4658 dark). The current-action label reserves space so hovering does not reflow it or change row height. Native tooltip/accessibility name: **Interrupt current turn**. H also reveals the caption for keyboard focus; its coarse-pointer minimum target is 44 px.

**SE-STOP-03:** Activating the button enqueues a monitor-owned interruption request. Duplicate requests are suppressed while sending or acknowledged. The UI displays **Stopping…**, disables the action, and pauses the action shimmer. A successful transport acknowledgement MUST NOT manufacture an idle/completed state: the button remains pending until the agent observation leaves working. An error is shown in the action caption and the button tooltip, with the action enabled for an explicit retry. No automatic resend follows an uncertain result. Closing/reopening the native popup retains monitor-owned pending/error state while the session is still working.

**SE-STOP-04:** VS Code/desktop Codex uses the already observed owner, rechecks its identity, and submits `thread-follower-interrupt-turn` with `mode=user-stop` and the observed `expectedTurnId`. A changed owner or missing active turn fails without starting/resuming a thread. Terminal Codex uses its existing shared App Server connection: verifies the thread remains loaded/working, reads only the newest turn metadata (`limit=1`, `itemsView=notLoaded`), then sends `turn/interrupt` for that turn ID. It never loads transcript history for Stop. A stale/completed turn is rejected rather than substituted by an unqualified stop.

H uses synthetic fixture state: **Stopping…** lasts 800 ms, then the fixture becomes idle, shows **Interrupted**, and restores its message composer. This simulation never contacts an agent and is not enabled by the live web host. Native M does not append a synthetic transcript message. G has no Stop control. These availability/feedback differences are explicit parity gaps, not a shared-platform requirement.

Sources: [M control](../../../src/macos/stop_button.rs) `StopButton`, [M host](../../../src/macos/menu.rs) `render_rows`, `interrupt_session`, `RowStatus`; [monitor](../../../src/actors/monitor/mod.rs) `Command::Interrupt`, `Command::Interrupted`; [Codex owner](../../../src/agents/codex/runtime.rs) `Runtime::interrupt`, `active_turn`; [terminal](../../../src/agents/codex/app_server.rs) `Runtime::interrupt`, `Connection::interrupt`; [H renderer](../../../src/web/monitor.js) `progressMarkup`; [H fixtures](../../../design/previews/mock-data.js) interrupt event handler.

<a id="sessions-prototype-history-controls"></a>
## Header history controls

H preview and the default macOS SwiftUI frontend: an expanded session shows Previous message (up arrow with a dot below) and Latest message only (down arrow with a baseline) immediately before its disclosure button. Collapsing the session hides both controls. Previous loads one older message per activation, retaining the currently displayed history. It is disabled while loading and after history is exhausted. Latest discards displayed history and leaves the current message, request, composer and metadata intact; it is disabled when no older messages are displayed. The preview fixture provides three older messages and resets its history cursor on Latest, so a subsequent Previous starts with the nearest older message again. The previous message control beside the message body is removed in this experiment. The live Web Access renderer and diagnostic AppKit frontend retain their older message-body history controls. Native Latest resets only this session’s window history, advances its request generation, ignores a pending old read, and leaves Telegram/Web histories unchanged. The next Previous starts at the nearest older message again. Sources: `src/web/monitor.js` `sessionMarkup`, click handler (`options.preview`); `design/previews/mock-data.js` history/latest handlers; `src/web/monitor.css` `.engi-history-controls`.

The default macOS SwiftUI frontend displays sending progress on the activated approval, single-question choice, Send answer or composer button. Mouse and keyboard submissions share this target tracking. Progress replaces the label visually while retaining its geometry and accessible name; all request response controls are disabled until delivery settles. A failed send removes progress and preserves the draft/answers for retry. A request initiated elsewhere has no locally activated button; its first approval action or Send answer is used for progress. Native delivery uses actual monitor state, without the prototype's artificial two-second delay. Sources: `State/SessionCommands.swift`, `State/SessionModel.swift`, `Views/Requests.swift`, `Design/SendingLabel.swift`.

<a id="sessions-preview-user-history"></a>
## Conversation history and user entries

The HTML prototype and default macOS SwiftUI frontend distinguish user and agent
messages in chronological order. User entries use compact neutral translucent
cards aligned to the right, limited to 75% of the message area width, without
author labels. Text inside the cards is left-aligned and selectable. User entries
have a person outline on the timeline, as specified in
[SES-HUMAN-TIMELINE-MARKER](#ses-human-timeline-marker). Agent messages retain Markdown/media rendering; their
miniature robot marker is 10×8 px in the prototype (10 pt wide natively), follows
the line gradient, is reinforced for visibility, and has a minimum opacity of
approximately 22% at the faded end. The line is interrupted around each robot
and both remain centered on the same vertical axis.

The prototype preloads an illustrative conversation. Native sessions initially
show their latest agent output and any newer user input. Previous first reveals
one earlier entry from the bounded retained activities, then requests earlier
provider transcript entries on demand. The first disk page is anchored to the
oldest retained provider message, with an explicit author; later pages retain
the append-stable transcript cursor. Repeated identical user inputs remain
separate. Latest clears this consumer's disk history and returns to the newest
message; drafts, choices and other consumers' histories are retained.

Confirmed chat messages and structured question answers sent through the monitor
enter its bounded session-activity model as user messages. Approval decisions
(Allow once, Allow similar, Deny) do not create conversation entries; this rule
is based on the response type, not the text of an ordinary user message. Failed or uncertain delivery
MUST NOT create a successful user entry. Secret question answers are replaced
with `[Private answer]` before recording. This is in-memory activity history,
not a new durable archive. Provider echoes replace confirmed monitor entries
one-to-one when author, text and timestamps identify the same input. Different
messages with identical text are not globally coalesced.

Codex and Claude transcript readers support textual user messages for native
conversation history. Known Codex asynchronous-question reply envelopes render
as question/answer text rather than protocol wrappers. Generated companion-page open/snapshot envelopes are excluded from user prose, including when followed by an actual prompt; unknown markup and fenced examples are retained. Older approvals made in
another client cannot be reconstructed unless the provider retained them; Cline
currently retains its existing assistant-history reader. Telegram, live Web
Access and diagnostic AppKit keep their existing assistant-only pagination.

Sources: `domain/history.rs` `Message`, `Anchor`; `agents/history.rs`
`jsonl_from`, `codex_conversation`, `claude_conversation`;
`actors/monitor/input_history.rs`; `actors/human/swiftui/projection.rs`;
`State/SessionModel.swift`, `State/SessionCommands.swift`, `Views/UserMessage.swift`,
`Design/SessionThreadLine.swift`; prototype `recordUserReply` / `.engi-user-card`.

The current native working robot uses the prototype's pale mint vertical shell
gradient, a 3pt near / 9pt soft outer mint halo and a gentle interior reflection.
Only the eyes animate. The header robot retains its separate blue/purple style.
Sources: `Design/Robot.swift`, `Design/RobotGlow.swift`. Generated Codex page
context filtering is implemented in `agents/codex/user_text.rs`; it removes
recognized valid companion-page envelopes, preserves real prompt text around
them, and leaves unknown, malformed or fenced examples literal.

### SE-05d — Native conversation pages and user markers

The SwiftUI window's Previous control reveals up to five earlier conversation messages per activation, counting both authors. It first reveals retained messages; if fewer than five remain locally, it requests only the remainder from the provider. The adapter publishes the fetched page in chronological order as a single result. Exhaustion permits a short final page; an I/O error preserves any messages already read and leaves the cursor retryable. Latest invalidates in-flight pages for the window without changing other consumers' history. Legacy agent-only history consumers retain their one-message request behavior.

User messages retain their right alignment and 75% maximum card width. A decorative 12pt person outline is centered on the timeline beside the first text line; see [SES-HUMAN-TIMELINE-MARKER](#ses-human-timeline-marker). It has no hover, focus or click target. Source: `Views/UserMessage.swift`, `State/SessionCommands.swift`, `actors/agents.rs::history_page`, `monitor::Command::HistoryPageObserved`.

### SE-06d — Upward quota inventory does not resize the window

In the SwiftUI window, the first quota row remains 36pt high when its reset inventory opens. The inventory grows upward over the scrolled session content; it is excluded from the footer's layout height, scroll bottom inset and natural window-size calculation. Loading, ready, empty and error inventory states therefore do not move the quota row or resize the window. Additional quota rows retain their positions. Source: `Views/UsageFooter.swift::UpwardQuotaCard`, `Views/MonitorView.swift`.

### SE-05e — Structured question replies and shared browser conventions

Confirmed question replies preserve explicit question and answer boundaries in message metadata, including replies later read from Codex transcripts. For each pair, native and HTML user cards render a muted question, a 5pt/px vertical gap, and the answer in normal message color. Preserve internal line breaks in both fields. Separate multiple pairs with 6pt/px. Plain user messages are never split using punctuation or line-count guesses. Private answers remain redacted in both metadata and fallback text.

The live browser follows the same five-message conversation paging and user-card/person-marker behavior as SwiftUI, using authenticated per-device history. Its header, compact hovers, miniature thread markers and send-button busy indicators share the prototype implementation; preview mode only controls simulated data/actions. Expanded quota inventory remains outside the fixed 36px footer-row layout, matching SE-06d.

### SE-05f — Reading mode determines new-message behavior

In latest-message mode, show only the newest conversation message (either author). A new message replaces the displayed one without enabling history. Previous explicitly enters history mode and pins the visible boundary before asynchronous loading starts. While history mode is active, newly arriving messages append after the opened conversation; existing visible message IDs and DOM/view identities remain stable. Latest returns to replacement behavior. In the HTML preview and live web session list, sending preserves the existing reading mode; latest-only stays latest-only, and open history retains its boundary. The dedicated web and SwiftUI chats always use history. Sending from the SwiftUI list also preserves its reading mode; answering a question does not itself change reading mode. This contract is shared by SwiftUI, the HTML preview and the live browser, within the bounded retained activity timeline.


<a id="ses-syntax"></a>
### SES-SYNTAX — Fenced code syntax colors

Implemented in the shared Rust projection, macOS SwiftUI and live web frontend.
A fenced block with a recognized explicit language receives syntax colors;
inline code, indented/unlabelled blocks, explicit plain text and unknown languages
keep their ordinary code color. An explicitly labelled fence shows a compact
10pt/px muted language caption above the snippet, inside its existing surface,
with a 4pt/px gap. The caption is outside the native horizontal scroller; it is
part of the web scrolling block. It is not included in selectable code text.
Aliases receive readable labels (for example `rs` → Rust, `py` → Python, `sh` →
Shell); unknown language tokens are displayed literally, bounded to 64 characters.
Unlabelled blocks omit the caption. No additional action buttons are introduced. There is no language guessing. The first fence-info
word identifies the language; aliases include `rs`, `py`, `python3`, `js`, `bash`,
`zsh`, `shell`, `yml`, `c++` and `c#`.

Colors come from syntect's bundled grammars, with `base16-ocean.dark` for dark
appearance and `InspiredGitHub` for light appearance. Theme changes select the
corresponding RGB value without changing source text. Native runs and web tokens
use the same Rust highlighter. The static HTML prototype displays prepared mock
tokens in that payload format; it does not independently parse languages. GNOME
and Telegram do not consume these syntax colors. Existing command/approval detail
panels retain their own presentation; this contract covers Markdown code fences.

Highlighting MUST preserve the parsed code's characters, indentation and line
breaks. SwiftUI code blocks MUST retain their full intrinsic text height even
under a short height proposal; multi-line code MUST NOT collapse to an ellipsized
first line. Horizontal overflow scrolls without wrapping or hiding later lines. It MUST NOT change selection or horizontal scrolling behavior. Separate
fences MUST start separate grammar states, even for the same language. Oversized
or failed parsing MUST fall back to the unchanged plain code, without an error UI.
Limits: 16 KiB UTF-8 per block, 1,024 bytes per line, 500 lines, 4,096 colored spans.
Grammar/theme data loads lazily. Cached results are shared across frontends, with
32 entries and a 2 MiB accounted entry-storage budget; these limits exclude the
loaded grammar tables and results still owned by active callers.

Web HTML MUST escape code text. Only direct spans inside `pre > code` with two
six-digit RGB attributes may become syntax tokens. Other source attributes,
including inline styles and event handlers, MUST be removed by the sanitizer.
Raw agent HTML remains literal text in the Rust Markdown projection.

Acceptance: Rust/Python/shell/JSON/JavaScript fences retain their exact source and
receive multiple token colors; inline code and plain/unknown-language trees stay
plain; switching appearance changes token colors; malicious HTML in a fence
remains visible text; narrow-screen blocks scroll horizontally without widening
the page. Automated coverage: `domain::syntax::tests`,
`domain::markdown::tests::fenced_highlighting_preserves_text_and_block_identity`,
`web::projection::tests::code_colors_use_shared_tokens_and_escape_source`, and
`scripts/check-web-frontend.swift`. The SwiftUI `verifyCodeBlockLayout` fixture
checks a four-line Rust struct under 34pt height proposals at 180pt and 600pt widths.

Sources: `src/domain/syntax.rs` (`highlight`, `generate`, `Cache`),
`src/domain/markdown.rs` (`highlight_blocks`, `Style`),
`src/macos/swiftui.rs` (`native_message`),
`src/macos/swiftui/Markdown/MarkdownModels.swift` (`MarkdownModel`),
`src/macos/swiftui/Markdown/RichText.swift` (`SyntaxColors`, `richText`),
`src/web/server/projection.rs` (`code_html`), `src/web/monitor.js` (`safeHTML`),
`src/web/monitor.css` (`.engi-code-token`).


<a id="ses-list-continuations"></a>
### SES-LIST-CONTINUATIONS — Nested list block alignment

In SwiftUI, every block inside an ordered or unordered list item retains its
list indentation, including continuation paragraphs, fenced code, tables and
quotes. A continuation aligns to the item's text, after its marker; nested
items add a further indentation level. Marker width is measured using the
message font with a 14pt minimum; each list level adds 12pt before its marker.
Multi-digit numbering therefore reserves sufficient width. Code and table
horizontal scrolling remain inside the indented available width. Content after
the list returns to zero list indentation. Quote padding is additional.

The web/prototype use semantic `ol`/`ul`/`li`, with the same 26px list padding
and 8px vertical margins for both list types; nested block children retain their
native HTML list placement. This change does not alter GNOME's text projection.

Sources: `MarkdownModel.load`, `MarkdownBlock.contentInset`,
`MessageView` in `src/macos/swiftui/Markdown/`; `src/web/monitor.css`.
Verification: the SwiftUI fixture checks parent code/table/continuation offsets,
nested code, multi-digit markers and return to the outer margin.


Image-only records can retain the internal `[Image]` text fallback. SwiftUI hides
that exact standalone marker (ignoring surrounding whitespace) when at least one
attached image decodes successfully, for either author. Captions containing the
word remain intact; failed native previews retain the marker. The web projection
omits the standalone marker when image payloads are attached and emits its usual
image elements/alt text. The underlying conversation text is not rewritten.
Consecutive image-only records containing this marker still join the native
gallery. Sources: `imageMessageText`, `MessageGroup.consecutiveImages`,
`web::projection::html`; fixtures: `verifyMessageGalleries` and
`image_placeholder_is_hidden_only_with_attached_media`.


<a id="ses-human-timeline-marker"></a>
### SES-HUMAN-TIMELINE-MARKER — Human messages on the thread

SwiftUI, web access and the prototype place a 12pt/px person outline on the
session timeline for each visible human message, including when it is the first
or only displayed message. The glyph is horizontally centered on the line; its
center is 17pt/px below the message card's top, aligned with the first text line.
There is no person icon to the card's right. Human cards remain right aligned,
with a maximum width of 75% of the available message width.

The person uses the same position-dependent gradient and minimum brightness as
the miniature agent robot markers. The timeline is interrupted across the glyph
so it does not run through its head or body. The marker is decorative, takes no
keyboard focus and does not intercept pointer input. Native drawing uses a 0.9pt
round stroke in a 12pt box; the web uses the equivalent 24-unit SVG with a 1.8-unit
stroke as a mask. The web samples the shared timeline gradient at the marker's
vertical offset, with the same doubled gradient layer and base color as robots.

Sources: `MessageMarkers`, `MessageMarker`, `SessionThreadLine`,
`HumanThreadMarker`, `MessageBlock`, `RightAlignedMessageLayout`;
`src/web/monitor.js` (`layout`), `src/web/monitor.css` (`.engi-user-timeline`).
Verification: `verifyMessageGalleries` checks person geometry; the browser fixture
checks its center against the line and verifies gradient/offset assignment.
GNOME and Telegram presentation are not changed by this contract.


<a id="ses-native-navigation-handoff"></a>
### SES-NATIVE-NAVIGATION-HANDOFF — Native application activation

On macOS, activating a session title (by pointer or Enter) closes the pinned
menu before opening the destination application. Opening is dispatched on the
resident controller in the default run-loop mode, after NSMenu event tracking,
menu-close cleanup and restoration of the previous foreground application have
finished. The destination must not remain hidden behind an active menu until
the user manually closes it. The queued target survives disposal of the popup.
A deliberately detached window is retained; navigation does not close it.
Target validation and finished-state acknowledgement keep their existing rules.
The same handoff applies to session-open platform commands from other channels
when the macOS menu is visible. It does not change the browser's navigation rules.

For the separate **Activate application** icon half, the current macOS trial
closes the pinned menu, requests application-only activation in default run-loop
mode, and reopens the same NSMenu after its destination becomes frontmost. It
retains the disposable popup controller and live SwiftUI tree during this short
handoff, preserving chat, history, filter and draft rather than creating a
nonactivating preview panel. Native menu tracking/neighbor-arrow navigation stays
with AppKit. On reopening, foreground restoration belongs to the retained popup
and targets the newly activated application when the menu later closes.

Activation receipts identify the actual application path. For VS Code, a valid
session workspace directory or `.code-workspace` file is passed to its bundled
CLI on a worker, letting VS Code focus its matching workspace window. Do not pass
`--reuse-window` (which selects the last active window) or force a new window.
Wait for CLI completion before checking foreground application. Ordinary files
and missing workspace paths do not become editor-opening requests. Without a
usable workspace, activation falls back to the application. This identifies a
workspace, not a unique window ID when the same workspace has multiple windows.
Terminal discovery reports its host asynchronously. Poll at 30ms only during the handoff, with a
10-second bound; failure/timeout reopens the menu rather than leaving its UI
retained indefinitely. Normal closing still disposes the popup. The precise
visible blink and OS foreground-restoration behavior require a real desktop
check; the isolated regression proves ordering/confirmation gating, not that
macOS will never flicker. The previous temporary-panel route is not used for this
action by the trial. Detached windows keep their existing direct activation path.

Sources: `MenuController::{pause_for_application_reopen,begin_application_reopen,poll_application_reopen}`,
`native::{activate_application_observed,vscode_workspace_target,vscode_window_command}`,
`terminal::activate_observed`,
`MenuController::drain_ui`, `open_target_after_menu`,
`openDeferredTarget:`, `dismiss_menu`. Regression: `verify_navigation` in the
SwiftUI integration fixture verifies no activation during the native event-tracking
mode and exactly one delivery after the menu closes, without opening a real app.

<a id="ses-combined-disclosure"></a>
## Combined session disclosure and independent application destination

SwiftUI, live web and the shared HTML prototype: robot and title form one content-width capsule hover/focus target. Clicking either toggles the inline preview and acknowledges an unseen completion. Enter/Space on the focused header does the same. The independent trailing chat-bubble button opens the dedicated chat and never rotates into a disclosure chevron; Left/Right collapse/expand only when that header has keyboard focus. The application icon follows as a separate hover/focus target, with a “Switch to <application>” accessible label and tooltip; activating it opens the session in its application. It does not toggle expansion. History/status/chevron controls remain independent. This supersedes earlier title-as-navigation and separate robot-hover contracts; legacy frontends have not been changed by this revision.

In the HTML preview and live web session list, sending a valid message preserves the reading mode. In latest-only mode subsequent messages replace the displayed message; an already-open history stays open. Dedicated web chat retains history. SwiftUI uses the same rule: sending from the list preserves reading mode, while the dedicated chat retains history. Within open history subsequent user/agent messages append after the retained boundary. An already open history retains its boundary and loaded pages. Empty, unavailable or otherwise rejected-before-submission sends do not change mode. Delivery failure preserves the draft; it does not reset history mode. Sources: `SessionRow`, `MonitorStore::{activate,sendMessage,openSession}`, `monitor.js::{sessionMarkup,conversationStart}` and its submit handler. Native regression: `verifySessionControls`; web regression: `scripts/check-web-frontend.swift`.

Composer one-line stability (2026-11-20): empty and short single-line drafts retain the same height when Send appears/disappears. SwiftUI keeps 10pt vertical text padding and 2pt vertical button insets; web/prototype retain a 32px one-line field with 8px vertical text padding. The button stays vertically centered for short text. Wrapping/newlines may grow the field; the top text inset does not change.

<a id="ses-application-split"></a>
## Application activation and session navigation split

SwiftUI, live web and prototype (2026-11-20): the application destination initially shows its icon. Hover or focus within reveals a capsule with two independently highlighted halves: application icon, vertical separator, right arrow. The icon dispatches application activation and does not request monitor dismissal or change expansion/history. The arrow retains session-specific navigation and the existing macOS menu-close handoff. Keyboard navigation reaches both actions separately; focusing the icon reveals the arrow, and Enter/Space executes the focused half. The header/robot disclosure remains independent. Arrow space is reserved while concealed so revealing the split cannot move a different action underneath the pointer.

macOS activation raises the host application rather than opening the session URL. Terminal activation resolves the existing terminal host without selecting a tab; arrow navigation retains tab selection. The monitor owns these commands; no frontend chooses an arbitrary application path or session URL. Both input channels validate that the referenced session remains visible. GNOME's activation fallback uses its existing session opener without explicitly hiding the monitor; a separate application-only GNOME routing contract remains unverified. Sources: `ApplicationDestination`, `MonitorStore::{activateApplication,openSession}`, `Input::ActivateApplication` in SwiftUI/web, `Command::ActivateApplication`, `PlatformCommand::ActivateApplication`, `native::activate_application`, `terminal::{activate,dispatch,focus}`, `monitor.js::sessionMarkup`, `remote.js::send`.

Verification: `application_activation_is_distinct_from_session_navigation` checks the actor routes distinct platform commands. `menu_visual_test::verify_navigation`/native shell fixtures cover the existing arrow handoff; the hidden WebKit smoke test exercises both halves without toggling expansion. A separate native probe showed that OS activation can cancel NSMenu tracking. The macOS shell therefore transfers the same live content to a temporary nonactivating floating panel before activation. It keeps the pinned visual mode and does not overwrite detached geometry; the arrow or Close dismisses that panel, and the pin promotes it to a normal detached window. Native fixtures verify the panel host, retained root, key capability, unchanged pin state/geometry and dismissal without activating a real user session.

Codex environment context filtering (2026-11-21): complete generated `environment_context` envelopes are omitted from user-message history, including consecutive environment updates. Text outside the envelopes and structured question replies remain visible. Context-only entries have no visible user text. Inline prose examples, fenced code and incomplete envelopes remain literal. The same normalizer serves the recent activity timeline and paged history, so native, web and Telegram projections receive the same cleaned content. Source: `agents::codex::user_text::{display,question_replies,strip_generated_context}`.

Web/prototype readability adjustment (2026-11-22): conversation body text is 14px
(previously 13px). Its color is `#eee9f7` in dark appearance and `#3b314c` in light
appearance. Secondary text uses `#c6bfdc` / `#665b75` respectively. Compact code,
controls and native frontend typography retain their established sizes. Source:
`src/web/monitor.css`, glass-reference stage tokens.

<a id="ses-focused-web-view"></a>
## Focused session screen (SwiftUI, HTML and live web)

Clicking the trailing chat-bubble button opens that session in a dedicated local
reading mode; it does not activate the host application. The combined robot/title
capsule expands/collapses the inline preview. Its accessible expanded state tracks
the preview. The chat button has an Open session chat label and is a separate
keyboard target. This applies to SwiftUI and HTML/live web;
legacy AppKit/GNOME title actions remain platform-specific.
The dedicated screen keeps its session header at the top and message controls at the bottom. Only the middle content
scrolls. The fixed header and composer surround are transparent, revealing the
continuous window backdrop rather than separate solid panels. Other sessions, the
application brand header and quota capsules are hidden.
The title shows a back arrow on hover/focus; clicking it or pressing Escape returns
to the list. List filtering, scroll position, inline expansion, history mode and
message drafts are retained. If the selected session disappears, the list returns.

Entering this screen enables History immediately: show the latest message and up
to five older cached messages, requesting the missing portion of that initial page
through the existing history channel. Start at the newest message after that
initial load. In SwiftUI, retain bottom anchoring through late scroll-probe attachment,
message/image measurement and viewport resizing until a user wheel gesture,
scrollbar/content click or scroll-navigation key takes over. Completing an async
history request is not by itself proof that layout has finished. Layout changes
must not subsequently steal the user's reading position. Native geometry regression:
`scripts/check-chat-scroll.swift`, compiled alongside `Views/SessionChatScroll.swift`.
Preserve already-open history when returning to the session.
Scrolling within 48px of the top loads another five older messages, using the
retained timeline before the file cursor. Upward wheel/touch gestures also work
when the current page is too short to scroll. One page per session may be pending;
loading/end-of-history guards prevent duplicate or exhausted requests. The first
visible message and its viewport offset remain stable when older content is
prepended, including after asynchronous replies. Failures do not cause automatic
retry loops; an error offers an explicit Retry action. In the dedicated screen,
Previous is omitted because upward scrolling loads history. A separate back-arrow
button on the right of the fixed session header returns to the session list. Latest floats above
the fixed message composer, outside the session header, and only scrolls
to the newest message, retaining loaded messages, cursor and reading mode. The
inline list keeps its existing Previous and latest-only controls. Returning restores
the list’s previous reading mode and message boundary; loading older messages in
chat does not enable history in the list. Both views share drafts and confirmed
responses. The fixed chat header includes the global, nonzero status counters and
a one-line ellipsized title; the Back button never wraps to the counters row.

In the live web host, the app follows the visual viewport height and top offset
when the on-screen keyboard opens or pans the page. The session header remains
visible at the top and the composer stays above the keyboard; message content
scrolls independently. Actual keyboard behavior requires device verification.

The lower composer is present in this mode but enabled only under the established
idle/finished and live-connection rules. While a Codex turn is working without a
pending request, a Stop action interrupts it. Its busy state blocks duplicate
clicks, and failures remain visible. Disconnection/diagnostic read-only mode disables
Stop. All commands retain the existing session identity and server-side validation;
this screen does not create a separate agent connection. SwiftUI sends through
the existing MonitorStore/actor bridge; there is no web view or separate API client.
SwiftUI keeps the hidden list view mounted to preserve its scroller, restores its
query and expansion on return, and returns automatically if the session disappears.
The native chat requests a 720pt popup height, capped by the existing screen/Dock
constraints; detached windows retain their native sizing.

Sources: `SessionChatView`, `SessionHeader`, `SessionComposer`,
`SessionChatScroll::{ChatScrollController,ChatScrollObserver}`,
`SessionChat::{enterChat,leaveChat}`, `HistoryPaging`, `MonitorStore::{apply,applyDelta}`,
`monitor.js::{openSession,backToSessions,sessionMarkup,composerMarkup,stopMarkup}`,
`.engi-session-mode` in shared/remote CSS, `remote.js::{send,present,offline}`,
`web::Input::Interrupt`, `web::projection::session`. Verification:
`scripts/check-web-session-view.swift`, `scripts/check-web-session-history.swift`,
`interrupt_is_authenticated_and_revalidates_the_current_session`
and the real-browser regression suite.

Focused web-session compact geometry: the fixed header has a 34px minimum height
with 3px vertical padding (top safe-area inset retained on mobile); its interactive
controls are 28px high. The footer Stop control is 28px high and at least 28px wide,
including coarse-pointer devices, with a 1.5px rim. Its existing hover/busy label
behavior is retained. Source: focused-session selectors in shared/remote CSS.


<a id="sessions-pr"></a>
## SE-PR: Pull request footer (SwiftUI and shared web renderer)

The metadata order is directory, model (when known), branch (last). Below it, an open GitHub PR for the session's working directory and branch is a compact continuation of the footer, not a request card. The first row contains the pull-request symbol and linked `#number title → target-branch` (target branch muted, omitted if unknown in an older cache record); there is no manual Refresh control. Text is 11pt/px, secondary colored, with the established circular hover treatment. The native title is limited to two lines; the web title wraps. Cached content remains visible during background refresh. The mockup uses the production web renderer.

**SE-PR-01 — Independent indicators.** Show only relevant icons, with accessible labels/tooltips. Review is one of clock (waiting for requested people/teams), warning circle (changes pushed without a review request), circled check (approved), or comment bubble (review feedback). Pending requested reviewers take priority; otherwise current changes-requested decisions precede approvals, then comments, then missing review request. Only decisions for the current head and after the latest push/new review round count. A later comment does not revoke the same reviewer's approval. Native icons are SF Symbols; web icons are stroke SVGs. Waiting is muted, missing/feedback amber, approval green. A separate blue ellipsis-bubble icon means nonempty comments from someone other than the PR author since the last push/rebase. A local completed rebase also advances the comment boundary, using its branch reflog timestamp (up to 128 recent entries); author replies never reset it. Missing reflogs retain the server push boundary. Local rebasing does not manufacture a new remote review round before push. Local changes show only uncommitted work, using green `+N` / red `−N` added/deleted line counts; show both line counts when either is nonzero (including `−0`). Hide the entire line-count pair when both are zero. Counts include staged, unstaged and bounded untracked text files relative to local HEAD. Committed changes are excluded even before push. They represent the resulting local diff, not a sum of intermediate edits. Binary files do not invent line counts. A clean checkout that is only behind has no local indicator. When local changes exist but counts cannot be determined, show muted `Local changes` with an explanation. Untracked counting is limited to 4 MiB per file / 32 MiB total; symlinks count as one line without reading their targets. Approval, comments and local changes can therefore appear together. Unknown indicators are omitted rather than guessed.

**SE-PR-02 — Authoritative time.** The boundary is the latest GitHub repository activity timestamp for a push/force-push/branch-creation whose resulting SHA matches the current PR head. Commit authored/committed dates and PR update time are never substituted. Review requests on the same SHA start a new review round but do not move the independent comments boundary. If push history cannot establish the boundary, pending requested reviewers can still show waiting; other review/comment indicators remain unknown.

**SE-PR-03 — Cache and refresh.** The monitor owns a shared cache keyed by working directory and branch. Sessions with the same scope share reads; frontends only project snapshots. The legacy `RefreshPullRequest` command remains supported internally but is not exposed by the panel. Remote data has a five-minute TTL; local changes refresh approximately every 15 seconds for a cached PR, serially in a background worker. Failed remote reads retry on a 60-second schedule. An internal explicit refresh can bypass the TTL and coalesces while loading. Branch changes cannot project the previous branch's result. Only enabled applications are observed. The cache survives restart in `pull-request-cache.json` with mode 0600; it stores PR metadata/flags, not raw comments or credentials. Reads/writes are bounded and serialized; no fetch, push or review mutation is performed.

**SE-PR-04 — Empty/unavailable.** A successful no-PR result hides the footer. First lookup shows `Checking pull request…`; a failed first lookup shows `Pull request unavailable` with an explanatory tooltip. A failed refresh retains cached PR data plus a warning; local Git failure omits the numeric local-change counts and explains that local changes are unknown. GitHub must be connected in Settings → Integrations; background reads use direct API requests and native Git reads. Discovery currently uses the `origin` GitHub repository and an open PR with `origin-owner:branch`; fork-to-upstream PR discovery, GitHub Enterprise and other hosting providers are not implemented. API pagination caps at 1,000 records per endpoint and each refresh is time bounded; failures never silently report a partial clean state. Local change checks use local HEAD and do not require fetching the PR head.

Acceptance: approved + later comment + dirty files renders three independent indicators; a behind-only clean checkout has no local-change indicator; an author reply leaves the comment dot unchanged; push/rebase invalidates a previous-head approval; a pending requested reviewer shows waiting; switching branches never flashes the former branch's PR; background refresh retains the cached title; a network error preserves the title; a branch without an open PR hides the footer.

Sources: [`domain/pull_request.rs`](../../../src/domain/pull_request.rs), [`app/pull_requests`](../../../src/app/pull_requests/mod.rs) (`summarize`, `last_push`, `local`, `inspect`), [`monitor/pull_requests.rs`](../../../src/actors/monitor/pull_requests.rs) (`Checker`), native [`PullRequestFooter.swift`](../../../src/macos/swiftui/Views/PullRequestFooter.swift), shared [`monitor.js`](../../../src/web/monitor.js) (`pullRequestMarkup`), [`monitor.css`](../../../src/web/monitor.css) (`.engi-pr`). GNOME GTK does not yet render PR metadata; its existing model and branch rows retain their platform presentation, now in model-before-branch order.


<a id="sessions-fixed-list-header"></a>
## Fixed session-list header

SwiftUI and the shared prototype/live-web list keep the application brand, version,
status counts and toolbar fixed at the top while session rows and expanded contents
scroll below. The quota overlay remains fixed at the bottom. SwiftUI places the
header outside the scroll document and includes its measured height in natural
popup sizing; the sizing-only document retains the header. The shared web renderer likewise places the header outside its list scroller.
Only header content (robot, identity, counters and buttons) is fixed. The mesh and
decorative wave belong to one background layer translated with the list scroll
offset across the entire window, including behind the header. No separate opaque
or stationary header fill is used. The scroller starts below the header, so session
text cannot overlap fixed controls. SwiftUI observes the offset only in the
artwork view; per-pixel scrolling does not rebuild the header controls. Settings
and dedicated chat retain their own headers. Source: `MonitorListView`,
`MonitorDocument::includeHeader`, `MonitorMetrics`, `.engi-list > .engi-brand`.
Regression: `scripts/check-web-session-view.swift` checks the header's viewport
position after moving the session list's scroll offset.


The unfocused message composer shares the human-message card's low-opacity fill,
thin muted rim and 12pt/px corner radius (SwiftUI `HumanMessageSurface`; web
`.engi-compose-input:not(:focus)` / `.engi-user-card`). Focus retains the existing
editing surface and keyboard outline. Neither transition changes padding or
control height; web uses an inset rim to avoid adding border-box height.


The session-list scroll clip begins 16pt/px above the header's layout bottom,
inside its empty lower clearance. An equal top inset inside the scroll document
preserves the initial row positions and natural popup height. Background scroll
offset subtracts this inset; the artwork therefore does not jump on entry. This
small overlap applies to the list, not the dedicated chat or settings screen.

The upper list clip fades from transparent to fully opaque over 32pt/px rather
than ending abruptly. This mask affects scrolling content only; the moving mesh,
fixed header controls and quota overlay retain their normal opacity. The bottom
edge is unchanged.

## Repository opportunities {#sessions-repository-opportunities}

Below live sessions, the list also renders read-only repository opportunities:
saved Codex sessions in unoccupied worktrees, worktrees for new sessions, and open
PRs without a local worktree. These use the same scrolling document and text
filter, but are separate from live session counts and actions. They show repository,
path (when present), branch and linked PR details, with no start/resume controls.
They are hidden inside a session chat. Stable IDs preserve rows across updates.
The full matching, cache, refresh and failure contract is documented in
[Background repository inventory](../../repository-inventory.md).
Sources: `RepositoryEntryRow.swift`, `monitor.js::renderRepositoryEntries`,
`domain/repository_inventory.rs::candidates`.


### Repository row actions {#sessions-repository-actions}

Worktree opportunities expose host application navigation and explicit
create/restore/remove/commit/discard previews. Confirmation, keyboard isolation,
revalidation and partial-result behavior are normative in
[Worktree operations](../../worktree-operations.md). These remain repository actions,
not live agent or resume controls. Closed/merged PRs and missing registrations
remain visible on their worktree row; the open/newest primary PR determines numbered
row ordering. UI sources: `RepositoryEntryRow.swift`, `RepositoryOperationView.swift`,
`monitor.js::renderRepositoryEntries`, `renderRepositoryOperation`.

### Header PR indicators and inactive disclosures {#sessions-header-pr-indicators}

macOS SwiftUI and the shared web renderer (including the prototype) place the PR
indicators on a separate second row after the complete title/robot/control row,
aligned with the title's left edge. Indicators remain visible when collapsed.
One primary indicator represents merged (purple merge), closed (red closed-PR),
or, for an open PR, its review: approved (green check), changes requested (red
file-diff), waiting (solid amber dot), or review not requested (amber alert).
Comments and uncommitted addition/deletion counts remain independent. Missing
remote review data produces no invented approval or pending state. Live PR
snapshots currently expose open PRs; repository inventory also supplies closed
and merged states. Footer PR links and target branch remain available;
footer indicators are not duplicated.

Repository opportunities start collapsed, and the title/robot or separate chevron
toggles their details/actions. Expansion survives incoming snapshots for the same
row ID. Header typography, title-sized hover and icon-button hover follow live
rows. The resumable robot uses the idle robot's size and shell, closed eyes and
no antenna. GTK has not adopted this header/disclosure presentation.

Resumable/worktree headers include independent 28-point VS Code and Terminal
icon buttons immediately after the title, without a split or navigation arrow.
They open the existing worktree folder using the repository Open action and do
not toggle expansion. On macOS, Terminal starts Codex in that directory: exact
saved-thread resume for resumable entries, a fresh session for worktrees without
history. Missing folders hide these targets; macOS additionally
disables a target whose application is unavailable. PR-only entries have no such
buttons until a local worktree exists. Missing worktrees also hide the future
Engi-managed launch marker. The actions are not repeated in the body.
The sleeping robot uses a thinner, muted outline than the idle robot while keeping
the same size.

### Shared session panel and dormant history {#sessions-shared-panel}

Live sessions and inactive repository entries use the same panel implementation:
SwiftUI `SessionRow`, `SessionHeader`, `SessionContent`, `MessageBlock`, and
`PullRequestFooter`; HTML `sessionMarkup(session, capabilities)`. Repository
adapters convert inventory/history data to this presentation. They do not create
live domain sessions or grant message, approval, interrupt or launch authority.
`RepositoryEntryRow` owns only a stable presentation model and adapts updates.
`RepositorySessionPresentation` and `repositorySession` supply data; they do not
implement a second header, conversation, timeline or metadata layout.

For a resumable row, expanding requests its newest transcript message, read-only.
Previous loads at most five older conversation messages; Latest hides the earlier
messages locally. The same markdown, user-answer bubbles, media galleries and
marker styling apply. A worktree or PR without a saved session shows No messages
yet. Missing transcript/error and loading states remain explicit. Sending,
requests, Stop and live application split navigation are omitted by capability;
the inventory application destinations and worktree actions remain available.
There is no manual Refresh control on either session panel; cache updates remain
background work. Footer fields are shown only when known. Inventory discovery
currently supplies the saved branch/path but no model name; no model is inferred.

History uses existing `ConversationHistory` commands and per-client cursors. The
monitor resolves an exact currently registered candidate to a disconnected,
read-only Codex transcript source, never adding it to `State.sessions`. Thus it
does not affect discovery, live counters, sorting, notifications or authority.
A changed newest saved thread invalidates the old pages and advances their
request generation so an older in-flight reply cannot restore stale messages.
Images are scoped to the same registered source and window/device history.
No transcript content is written into the repository-inventory disk cache.
Sources: `State::history_source`, `State::replace_repository_inventory`,
`swiftui::commands::command`, `server::dispatch`, `SessionHeader`,
`RepositorySessionPresentation`, `monitor.js::repositorySession`.

A worktree whose folder is missing uses a more muted folder outline with an
internal cross. Its application destinations are hidden; restore/remove actions
remain in the expanded panel.
