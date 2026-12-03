# Popup lifecycle, pointer, keyboard, and scrolling

<a id="life-open"></a>
## Opening and placement

macOS activates the monitor's accessory app while its interactive menu is open so cursor updates control the system pointer. It restores the previously active application when the menu closes if the monitor is still frontmost; a user-selected application takes precedence. This is a macOS cursor-ownership requirement, not a cross-platform focus rule.

Native entry points: system status button, configured shortcut, CLI/IPC show request, supported notification/body action. M `show()` avoids starting another tracking loop when already open; `menuWillOpen` refreshes/filters, starts pointer/keyboard tracking and answer focus. G `Desktop::show` presents/focuses a GTK window and first request after idle layout. The monitor remains resident when popup is closed. H popup is always present and status item is not a toggle.

**LC-01 (S):** On a new native open lifecycle, reset transient title query/disclosure traversal state as documented; expand currently working/request sessions, focus first response if available and scroll it into view. No available response means no forced response target. Do not grant permission, launch an agent or clear completion by opening.

M positioning belongs to native NSMenu tracking, corrected before draw/resize to usable screen. Window top aligned to visibleFrame top (menu-bar bottom); side/bottom margin4. Default/minimum width460; horizontal edge resizing and persistence follow [the macOS host contract](../platforms/macos.md#macos-popup-width). max height `min(screen.height*.8−20,visible.height−24)`, lower bound100; actual `min(max(content+footer+8,64+footer),maximum)`. Scroll viewport subtracts footer+8. Geometry uses actual status-item screen with main-screen fallback. Header/footer extension views cover native menu padding; this source intent still needs native runtime verification for flashes/gaps.

G undecorated Utility window408, root inset8 horizontal/4top/12bottom, clipped18radius. Max height same80%−20/workarea−24, minimum max120; content+footer+error+16 clamped footer+52..max. Shell compositor positions center under indicator, clamps x to workarea+4..right−width−4 and y to max(workarea.y,min(anchor.bottom,workarea.bottom−height−4)); rounded logical coordinates. It positions on map/toggle, not a custom per-frame reposition during every GTK size change. Wayland placement without extension is unavailable; GTK cannot impose absolute compositor coordinates. Do not promise macOS-style neighboring menu traversal on G.

Sources: [M menu](../../../src/macos/menu.rs) `show`, `will_open`, `resize_content`, `constrain_menu_to_work_area`, `sync_header_extension`; [G ui](../../../src/linux/ui.rs) `show`, `resize_to_content`; [Shell geometry](../../../src/linux/gnome-extension/geometry.js) `popupPosition`; [H](../../../design/previews/monitor-ui.html) `.engi-list`, `.engi-menu`.

<a id="life-close"></a>
## Closing and lifecycle cleanup

| Event | M | G | H |
|---|---|---|---|
| Status click/global shortcut while open |Native tracking/toggle close |Toggle hides |No status handler |
| Escape |Native menu dismissal/editor delegation |Explicit hide before editor routing |No handler |
| Click outside/switch app |OS NSMenu tracking |Focus-out delayed100ms; hide unless popup or settings active |No dismissal |
| Show desktop |OS native behavior, runtime-dependent |Compositor focus-out behavior; not explicitly handled |N/A |
| Open host title |Dismiss then command open |Command open; hide after successful activation/launch, error keeps window |Update version text only |
| Settings |Replace content inside existing status menu |Open settings; active settings exempts focus-out hide |In-popup settings screen |
| Power |Shutdown monitor |gtk main quit then monitor shutdown |Toggle demo pause, no sessions stopped |

**LC-02 (S):** Closing alone MUST NOT approve/deny or acknowledge completion. M clears keyboard focus, filter, disclosures, reveal/command expansion, local history and scroll-to-top; stops editing and timers. Active question-panel cache not explicitly emptied, so draft retention differs from documented “clear drafts” intent. G clears query/disclosure/focus and removes request cards/drafts, but shared Window history remains and scroll adjustment is not explicitly reset. H saved expansion uses widget state; no close lifecycle.

<a id="input-pointer"></a>
## Pointer, hover, and click targeting

M continuously samples pointer in common menu-tracking run-loop modes. `pointer::target_at` considers current window bounds, clipped viewport, toolbar/buttons and measured title headers. At most one **pointer** target is chosen per sample; hidden/disabled controls excluded. Leaving window clears hover. Keyboard target is separate and may remain while another item is hovered; this does not mean two keyboard foci. A field editor takes keyboard-target precedence. Foreground title hover, robot hover, finished/check/chevron hover and action hover are independent hit regions. Decorative views ignore hit-testing. G uses GTK widget hover and standard single focused_widget; H CSS `:hover` can affect ancestors simultaneously, so global single-hover exclusivity is not established there.

**IP-01 (current SwiftUI/HTML):** The combined title/robot capsule toggles the
inline preview; the independent trailing chat-bubble button opens dedicated chat. The
chat icon does not rotate when the preview expands. Enter/Space activate the focused
control; Left/Right on the title only collapse/expand. Application destination,
status acknowledgement and chat navigation retain separate hit regions. The older
robot/chevron-equivalence contract applies to legacy frontends only. See
[combined disclosure](../components/sessions.md#ses-combined-disclosure).

Previous-message pointer visibility is separately specified in [sessions](../components/sessions.md#sessions-history). H y-only first-message test can show history arrows in another column of the product; do not call it equivalent to native hit-testing.

<a id="input-keyboard"></a>
## Keyboard routing table

| Input/context | M | G | H |
|---|---|---|---|
| Up/Down outside settings |Titles then controls of expanded sessions; clamp ends; no focus→first/last |Same order but wraps ends; skips insensitive widgets |Titles,actions,radio/custom inputs visible/enabled; clamp ends |
| Up/Down in custom Entry |Commit editor, navigate preserving field position |Navigate before editor, even with modifiers |Navigate targets; custom radio and Entry are separate stops |
| Left/Right on title |Collapse/expand, no repeats; no focus→pass to native menu bar |Collapse/expand |Collapse/expand |
| Left/Right on same-row action buttons |Cycle enabled answers when all relevant controls share y center (≤.5 tolerance) |Cycle targets sharing horizontal GTK Box; radio uses toolkit |No action-specific cycle |
| Left/Right on vertical answers |Consume without disclosing parent |Toolkit/proceed |No special handler |
| Left/Right within input |Native cursor editing |GTK editing |Browser editing |
| Enter on title |Open app, acknowledge completion, close |Open via title clicked |Simulate navigation in version label |
| Enter on answer/button |Activate once, no auto-repeat |GTK button emit clicked |Browser button or explicit radio selection |
| Space on multi preset |Select once |Native radio/Button behavior |Browser radio behavior |
| Space on title |Printable query character; no disclosure |Native Button behavior may click title |Browser button click opens simulation |
| Enter in input |Select custom, leave open, no send |Multi activate selects custom; single no explicit handler |Select custom, prevent submit |
| Tab |Not in custom ordered traversal; native menu/editor behavior needs QA |GTK default traversal in addition to custom arrows |DOM order includes robot,chevron,history,settings |
| Printable outside editor |Accumulate title filter |IMMulticontext commit or unicode char accumulates filter |No title filter implementation |
| Backspace outside editor |Remove last composed NSString character; always consume |Pop unicode grapheme |Browser defaults |
| Cmd/Ctrl/Alt-modified |M Command/Control/Option bypass navigation after editor handling |Up/Down handled before modifier guard |No global modifier guard on custom arrow handler |

M filtering ANDs whitespace-separated case-insensitive title substrings; highlights all matching spans with UTF-16-safe ranges, merged overlaps. G same matching rule, markup underline per matching character; overlapping-match enumeration differs (G `match_indices` is nonoverlapping). Query visible in footer, not search input. M typing a query can establish first matching title focus; G clears focus on text commit. Input editing takes precedence over query. M cmd+A/X/C/V explicitly routed to field editor; G/browser standard edit handling.

M `keyboard_targets` excludes ContextToggle/robot/chevron/history/footer; includes disabled inline Send target for focus continuity but not activation. G `targets` sensitive titles/card widgets only, while GTK Tab may reach other focusable controls. H filter tests DOM visibility and disabled flags and uses `.engi-answer input`, including custom radio and text. These are differences, not one universal key map.

<a id="input-scroll"></a>
## Scrolling, reveal and motion

**IP-02 (S):** Expanded content MUST use the list's single vertical scroll region, not trap the wheel in an inner message. Footer stays pinned. When keyboard target changes, reveal its bounds with minimal movement. Opening a pending response similarly reveals its first control. M routes margin/root/reveal wheel to main scroll, prevents recursive routing, disables both elasticities. G uses GTK ScrolledWindow and adjustment clamp_page; application headings scroll as ordinary document content. H `overflow-y:auto`,max360,overscroll contain,scroll-padding8,scrollIntoView nearest.

M supports interrupted cubic240ms disclosure; redraw resizes all rows/footer and rotates chevron in same timeline. G Revealer240ms, toolkit animation disabled→0; H180ms ease/reduced-motion none. H keeps detail content visible until collapse finishes. Disclosure layout MUST NOT momentarily zero a live message field to measure it: draft height and viewport remain stable while other sections animate. Finishing/acknowledging an idle completion with unchanged detail content updates the badge in place and preserves the current disclosure animation. The shared web renderer batches layout work per animation frame (with an occluded-view fallback) and reuses unchanged thread masks and composer measurements. Regression: `swift scripts/check-web-disclosure.swift` checks disclosure geometry on a manually advanced WebKit animation timeline, draft preservation and badge updates; real-device frame pacing still requires runtime observation. Working status discs are static on all frontends. Session robot eye animation is independent of “Menu bar animation” and follows the system reduced-motion preference.

Acceptance: use keyboard from no focus; traverse beginning/end; compare clamp/wrap without declaring them equal. Edit a custom response, use Left/Right/Up/Down/Enter/Space and copy/paste, verify only current keyboard target highlighted. Scroll with pointer on margins, message, request and last-row hover; footer stays fixed. Open near side/bottom Dock or on offset/scaled displays; verify real OS placement and non-jumping resizing separately from arithmetic tests.


<a id="spatial-focus"></a>
## Spatial arrow navigation (SwiftUI, prototype and live web)

All four unmodified arrow keys move focus according to rendered geometry rather
than source/DOM order. Up/Down select a control above/below; Left/Right select a
control to the left/right. Targets must be beyond the originating control's edge
in that direction (0.5pt/px tolerance), excluding same-row controls from vertical
navigation. First choose the smallest forward edge gap, breaking ties by
perpendicular edge distance from the source center, then perpendicular center
distance. That anchor's span on the movement axis defines the nearest row for
Up/Down or column for Left/Right. Include candidates overlapping that fixed span;
do not grow the group transitively through neighboring controls. Within this
group choose the smallest perpendicular edge distance from the source center,
then perpendicular center distance, then forward gap, then stable traversal order.
A farther aligned control cannot bypass the nearest row/column.
Usage limit controls participate only when no other eligible target exists in
the requested direction. They also have lower priority when focus first enters
the interface; leaving the usage block follows the same geometry rules.
Use current rectangles after wrapping, expansion and
resizing. Hidden, collapsed, disabled and otherwise unavailable controls are
excluded. At a directional boundary keep focus unchanged; do not wrap. With no
focus, Down/Right start at the first eligible target, Up/Left at the last.

This supersedes Left/Right header expansion and action-row wrapping. Enter/Space
retain the current control's activation contract, including selecting an answer
without sending it. Nonempty text editors own arrow keys, selection and IME composition;
an empty field participates in spatial arrow navigation. Tab/Shift-Tab leave the editor and preserve ordinary sequential navigation.
Command/Control/Option/Shift arrow combinations are not intercepted. All enabled visible buttons participate, including toolbar, history, PR refresh,
settings and split/disclosure buttons. Composer Send is the sole button excluded
from keyboard traversal (including Tab in the web); Enter in the composer still
sends. Disabled and hidden buttons remain excluded.

Native views publish control rectangles through `FocusFrames`; list and dedicated
chat maintain independent registries. Moving to an offscreen control reveals that
control with the minimum scroll, preserving the fixed header and current reading
mode. Tab/Shift-Tab use the existing target order and wrapping. The browser measures
live DOM rectangles (the full answer label for radio choices), calls `keyboardFocus`
and scrolls the selected control into view. A custom answer is a single target,
not a radio stop followed by a second field stop. Geometry collection does not
send a monitor command, change a selection or activate a button.

Sources: `State/SpatialNavigation.swift`, `Design/FocusGeometry.swift`,
`State/KeyboardNavigation.swift`, `monitor.js::{focusRect,nearestFocus}`.
Acceptance: the nearest nonoverlapping row/column wins over a farther aligned
control, and perpendicular proximity chooses its member; horizontally adjacent buttons are reached by Left/Right; wrapping
changes those neighbors; disabled controls are skipped; arrows at an outer edge
retain focus; editor arrows do not submit or steal the caret. Regressions:
`scripts/check-spatial-navigation.swift`, `scripts/check-web-spatial-focus.swift`.


SwiftUI buttons use `FocusButton` to register current geometry, enabled state and
the live action callback. Existing semantic targets preserve special keyboard
activation (notably answer selection without submission). Registries are scoped
independently to list/chat/settings and cleared during host destruction, releasing
callbacks which can reference the store. The composer retains an ordinary Button
for Send. Its unfocused enabled surface shows the standard glass hover, reverting
to the human-card surface on pointer exit; focused editing retains its own surface
and outline. The shared web renderer applies the same hover rule and discovers all
buttons except composer Send directly from the current visible DOM.
