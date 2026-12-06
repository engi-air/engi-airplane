# Background repository inventory

The manually maintained Repositories catalog now scopes a background inventory
owned by the monitor. This is read-only discovery: it does not fetch, checkout,
create or prune worktrees, start agents, resume threads or modify GitHub PRs.

## Data and refresh

For each registered local root the worker reads worktree registrations and local
branch names through libgit2. The main checkout is included. Bare records are excluded; missing/prunable records are retained and marked unavailable; detached checkouts retain their HEAD and have no branch.
The reader supports spaces/newlines in paths and `.git` files used by linked
worktrees. Existing physical paths are canonicalized.

Local inventory refreshes every 30 seconds. GitHub metadata refreshes every
300 seconds through authenticated GitHub GraphQL requests.
Open PRs and all-state branch lookups are batched in groups of 20 connections;
metadata includes the current head's aggregate CI status. A PR details snapshot
fetches reviews, review-request events, issue comments and inline review threads
in one GraphQL call when they fit in the first pages. Each connection and nested
thread is paginated independently. Partial GraphQL errors, pagination exhaustion
or a head change during pagination retain cached data rather than reporting a
partial clean state.

GraphQL's removed `pushedDate` field is not used. For a new head SHA the worker
still reads REST repository activity to establish the actual push timestamp;
a known head reuses its cached timestamp. Review rounds and independent comment
boundaries retain their existing push/rebase semantics. CI is stored separately
from review decisions: success, failure, error, pending or expected. A missing
rollup stays unknown and is never presented as success.

Each metadata/details pass has a 25-second network deadline; each Git command has
a four-second deadline. Discovery failures retry after 60 seconds. A local-only
update does not postpone a remote retry.

The first local result is published before a separate network pass. Only one
inventory worker runs at a time, off the monitor/UI threads; its future is retained
across cancellation by other actor events. No timer or filesystem access runs
inside frontend rendering. Removing a registered repository immediately removes
its projected opportunities; late results cannot reintroduce it.

`repository-inventory-cache.json` in the application state directory stores
worktrees, branches, PR summaries, saved-session metadata, timestamps and errors.
Writes are atomic with mode 0600; the cache is limited to 16 MiB and the catalog to
256 repositories. Each repository accepts up to 1,024 worktrees and 4,096 related PRs. GraphQL connections and REST activity reads have explicit page and response-size limits.
Startup restores the cache for registered repositories and refreshes local data
promptly while retaining the remote TTL. A failed lookup retains that component's
last known data and exposes a cached-data/error note. Cache write failures are
reported separately while the in-memory inventory remains available. No credentials, full agent
conversations or tool results are cached by this feature.

Repositories settings show worktree/PR counts and discovery errors. A missing
GitHub origin or unavailable GitHub API authentication does not suppress local rows.
Only GitHub.com `origin` is supported by this inventory; upstream-only PR discovery
and other hosts are not implemented. Closed/merged PRs remain associated with local worktrees; they do not become standalone launch candidates.

## Native repository reads and GitHub access

Background Git reads use `git2`/libgit2, including linked worktrees, HEAD, branches,
upstream counts, reflog and working-copy diffs. They do not invoke Git, register
external filters, run hooks, write the index, fetch objects or use credential helpers.
The two monitor readers share a bounded cache keyed by canonical worktree root.
Concurrent readers of the same worktree share a single scan. System filesystem
notifications invalidate the worktree and Git metadata; changes only to ignored,
untracked build output retain the cached snapshot. A full verification runs when
the snapshot is read after 60 seconds, or after 15 seconds if system watching is
unavailable. Explicit operation refreshes invalidate the affected worktree
immediately. Status, diff, binary detection and upstream counts come from one
local snapshot, so unchanged worktrees do not repeatedly recalculate line counts.

GitHub requests use one pooled `octocrab` client for REST and GraphQL, preserving
the existing batched queries, cursor pagination and CI/review interpretation.
The monitor owns the client, credentials status and local snapshot cache and
passes them to workers explicitly. Each logical API refresh retains its client
when the account changes. Requests have a 12-second total limit, a 2 MiB response
limit, no automatic redirects or retries, and shared per-connection rate-limit
backoff. Errors retain the previous snapshot rather than reporting a clean state.

Connect in **Settings → Integrations → GitHub** with a personal access token or
choose **Import from GitHub CLI**. Import runs `gh auth token --hostname github.com`
only after that explicit action. The verified token is stored in the host system
credential store and loaded once at startup; frontends and disk caches receive
only connection status. On macOS storage uses the Security framework directly.
An imported token is a copy: expiration or revocation requires reconnection.
Permissions must cover the selected repositories, PRs/reviews, commit statuses
and checks; marking a draft ready also needs PR write permission.

Explicit commit, discard, worktree and remote Git operations still use Git CLI;
they are separate from discovery. Migrating those operations, including SSH-agent
transport, is a separate step.

Native filesystem scans use bounded worker concurrency and cooperative scan/line
limits. A four-second deadline is checked after status collection and during diff
iteration; it cannot forcibly interrupt an individual libgit2/filesystem call.
No replacement job is spawned while that scheduler still owns its current job.

### Reader measurements

Development-build measurements on 2026-12-03, five fresh local snapshots per
checkout (the one-second cache is bypassed):

| Checkout | CLI elapsed | Native elapsed | CLI CPU | Native CPU | Child processes |
| --- | ---: | ---: | ---: | ---: | ---: |
| engi-airplane | 1.137 s | 0.284 s | 0.560 s | 0.284 s | 35 → 0 |
| acki-nacki | 1.233 s | 0.549 s | 0.854 s | 0.474 s | 35 → 0 |

CLI CPU includes both the reader process and its children. The reference runs
seven former inspection commands per snapshot using the old timeout wrapper,
with external fsmonitor disabled. It omits CLI output parsing and untracked-file
content reads, so it is not an end-to-end UI benchmark. Native measurements
include status, diff, untracked contents, binary detection and upstream counts.
These numbers do not estimate the monitor's total CPU consumption.

Reproduce with `cargo test --bin engi-airplane
app::local_git::tests::benchmark_native_and_cli_readers -- --ignored --nocapture`;
set `ENGI_AIRPLANE_GIT_BENCH_REPO` to choose another checkout. The probe is read-only and
makes no network requests. The running 0.4.0+2184 monitor was also observed with
no direct `git` or `gh` children while background monitoring was active.

## Saved Codex sessions

A read-only lookup uses the newest compatible local `state_*.sqlite` database.
It queries only registered worktree directories and their subfolders, assigns
nested directories to the most specific worktree, ignores archived threads and
reads at most 20 recent metadata rows per worktree. ID, title, directory, optional
Git branch and updated time are sufficient; no JSONL history or live connection
is opened. If Git branch metadata exists it must match the current worktree branch.
The newest matching record wins (ID breaks equal-time ties). If the schema has no
branch column, directory identity is the available evidence. A saved row is an
opportunity, not a guarantee that a future resume operation will succeed.
Dormant Claude/Cline session discovery is not implemented by this feature.

## Observable list contract

Live/discovered session rows retain their order and come first. Below them:

1. A worktree with no open session appears once. A matching saved Codex record
   produces **Saved Codex session**; otherwise it is **New session · Worktree**.
2. An open PR without a matching local worktree appears as **New session · No local
   worktree**. Its directory remains absent, not a fabricated future path.
3. A PR head matches a local branch only when both the head repository and branch
   agree. A fork's identically named branch does not consume the local worktree.
4. If any worktree exists for a PR, it belongs to that worktree or its live session,
   not an extra PR-only row. Multiple related open PRs remain attached to the row.

All open sessions, including idle sessions and sessions from hidden applications,
occupy their worktree even when launched from a subfolder. Nested worktrees use
the most specific matching root. Matching saved Codex thread IDs also suppress a second
row when the live client reports an alias path. Worktree paths and PR URLs provide
stable IDs and deduplicate overlapping catalog roots. Rows follow live sessions in this order: resumable sessions, worktrees, then PR-only entries. Within each category, numbered rows sort by primary PR number descending; unnumbered rows follow by
title and stable ID. Open related PRs take priority as primary, otherwise the newest
related closed/merged PR is primary.

These rows show title, candidate kind, repository, local directory when present,
branch and linked PR number/title/base/draft state. PR links may open GitHub.
They expose no Engi-managed launch, chat, answer, composer or stop action. The
macOS Terminal destination explicitly starts/resumes a regular Codex CLI session. Explicit
Git and application actions are described in [Worktree operations](worktree-operations.md). They do
not become `Session` objects or count toward panel/menu-bar working/waiting/
finished/idle totals, notifications or Telegram live-session navigation. They
participate in text filtering and the same scroller but are hidden in a single
session's chat. An otherwise empty live list does not show its empty-state message
when matching repository candidates are visible.

SwiftUI and web consume the same `repositoryEntries` projection; GTK reads the
same domain candidate function. The HTML prototype uses three synthetic examples.
The web candidate DOM is reconciled with stable IDs rather than replaced on every
state update. The normal WebSocket diff carries inventory-only changes; native
sparse deltas include the same field.

## Sources and verification

- Domain: `src/domain/repository_inventory.rs`.
- Workers: `src/app/repository_inventory.rs`,
  `src/agents/codex/saved_sessions.rs`, existing `app/pull_requests/github.rs`.
- Scheduler/cache: `src/actors/monitor/repository_inventory.rs`.
- Projection: `human/swiftui/projection.rs`, `web/server/projection.rs`,
  `human/settings.rs`.
- Views: `RepositoryEntryRow.swift`, `monitor.js::renderRepositoryEntries`,
  `linux/repository_entries.rs`.
- Tests cover a real temporary linked Git worktree, NUL parsing, read-only SQLite
  metadata, private cache round-trip, candidate matching/deduplication and live
  suppression, and WebKit list/count/filter/no-launch behavior via
  `scripts/check-repository-entries.swift`.

GTK rendering is source-reviewed on macOS; native Linux execution requires Linux
GTK libraries and a graphical test session.

Resumable rows use a muted robot with closed eyes in the macOS and web frontends (including the prototype). GTK currently uses a text caption instead of a robot marker.

Resumable rows now load saved conversation history on expansion through the
existing per-consumer history protocol, without starting an agent. The common
session panel renders messages and metadata and omits the composer. See
[Shared session panel](design/components/sessions.md#sessions-shared-panel).
No transcript data is stored in the inventory cache.
