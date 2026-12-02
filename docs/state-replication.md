# Revisioned monitor state replication

Implemented in `src/actors/monitor/updates.rs`, with the production publisher created by `ActorSystem::start` on macOS and `linux::run` on Linux.

## Ownership and messages

The monitor remains the only state owner. Each published `State` has a monotonically increasing `revision`. Publication computes one typed `StateDiff` against the preceding checkpoint, independently of the number of subscribers.

`Handle::subscribe_updates()` creates an incremental subscription. Its first `recv()` returns `StateUpdate::Checkpoint(Arc<State>)`. Subsequent messages are `StateUpdate::Diff(Arc<StateDiff>)`:

- `base_revision` identifies the state against which the changes were computed.
- `revision` identifies the resulting state.
- Only changed top-level fields are present. `Some(None)` explicitly clears an optional value; outer `None` leaves it unchanged.
- Sessions use keyed upserts, removals and an optional ordering vector. A change to one session does not resend every other session. An upsert currently contains the entire changed session, including its bounded activities; it is not a character-level or activity-field patch.
- Other collections are currently replaced atomically when changed. For example, changing history can carry the history map, not only an individual history entry. Do not describe this as a fully recursive domain diff.

A consumer MUST apply a diff only when its local revision equals `base_revision`, and the target revision is newer. `StateDiff::apply` rejects an incompatible baseline before mutation. A consumer requesting full state calls `Updates::checkpoint()`; this resets the subscription baseline and discards the stale queued tail.

The broadcast queue retains at most 64 diffs. A lagged subscriber receives the latest checkpoint automatically rather than applying a broken chain. Subscribing/resynchronizing registers for future changes before reading the checkpoint; overlapping updates are ignored by revision. Handles hold weak publisher references so they do not keep a stopped producer's update stream alive.

`Handle::snapshot()` remains a direct read of the current checkpoint for command validation, synchronous OS presentation and diagnostics. `Handle::subscribe()` provides a compatibility replica for existing observers: normal updates advance its local state from diffs, and it falls back to the checkpoint after lag or a publication race. The watch channel stores/wakes checkpoint readers; the incremental payload is the separate broadcast diff, not a serialized copy of the full state.

## Frontend boundaries

The window human actor consumes checkpoints/diffs and maintains a local domain replica. It still projects that domain state into a frontend-specific DTO. The shared web projection and the SwiftUI fallback have different shapes, so the domain diff is not sent verbatim to either renderer.

The WKWebView bridge sends an initial projected checkpoint, then sparse session-field/root-field deltas with `baseRevision` and `revision`. A renderer with an incompatible baseline requests `resync`, which returns a projected checkpoint. Adjacent queued deltas are merged fieldwise before delivery, preserving the oldest base revision and newest target revision. Updates held during a mouse gesture do not replace controls between mouse-down and mouse-up.

UI-local changes (for example an error or asynchronous settings result) may share a monitor revision. Such changes are not separate domain revisions. Command acknowledgements use a distinct `reply` envelope and MUST NOT be coalesced into state deltas. An acknowledgement means mailbox acceptance; message delivery remains monitor-owned state.

The remote WebSocket retains its existing per-browser projected protocol and independent transport revision. The native domain revision and browser transport revision are intentionally different: device-scoped history and projection filtering can produce different visible changes. The server's monitor subscription now reconstructs its state from the central diffs before making the browser projection.

## Verification

`actors::monitor::updates::tests` covers initial checkpoints, sparse updates, clearing optional fields, incompatible revisions, independent subscribers, bounded-queue lag and checkpoint recovery. The monitor actor tests exercise the production publisher through their harness. `scripts/check-webkit-window.swift` checks real WKWebView checkpoint/delta delivery, retained DOM identity and drafts, settings, native pin commands and resynchronization using synthetic sessions only.

## Shared frontend reload

`State.frontend_assets` identifies the validated shared asset content; `frontend_reload` counts explicit reload requests independently of content hashes. Asset observations update the former; a forced reload increments the latter. Both are part of the monitor diff protocol. The native host reloads on either change and restores its cached checkpoint/presentation. A browser receives `assets` for changed files and a separate `reload` generation event for forced reloads, avoiding two navigations for one automatic asset change. `web reload` refreshes/validates the active asset set before requesting a forced reload; an invalid partial set fails without replacing the last complete assets or issuing a reload.
