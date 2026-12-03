# Worktree operations

Repository rows now support explicit **VS Code**, **Terminal** (macOS),
**Create/restore**, **Remove**, **Commit** and **Discard** actions. The macOS Terminal destination starts regular Codex: it resumes the exact saved
thread for a resumable row, or starts a fresh session for a worktree without
history. Engi also starts and resumes conversations through its standard Codex daemon. Background discovery remains read-only.

The list includes open PRs authored by the GitHub account connected in Settings → Integrations, plus
PRs linked to local worktrees by both head repository and branch. Closed and
merged PRs remain attached to their worktrees; unrelated repository PRs and
history from branches without worktrees are excluded. Legacy cached PRs with
unknown authorship stay hidden unless linked to a worktree and are refreshed
without waiting for the normal remote cache TTL.

Expanding an inactive saved session requests its latest message even when an
empty history object already exists. Reopening an empty result retries one
initial read, allowing messages made available by Codex Resume to appear.
Exhausted history with loaded messages still blocks further pagination.
Monitor history cleanup retains both live session keys and saved-session
candidate keys from registered repositories, including requests still loading.
Removing a repository also removes its retained inactive history.
Codex conversations migrated to `thread_history_*.sqlite` are read directly from
their indexed user/agent items; older sessions retain JSONL support. SQLite reads
are scoped to the exact thread, skip reasoning/tool records, and use cursors that
survive appends while rejecting changed messages or a different database/thread.
History reads allow up to two seconds for transient SQLite writer locks in the
background worker; persistent index errors retain the underlying SQLite reason.

## Confirmation protocol

The monitor serializes repository actions through `repository_actions::Actions`.
A frontend submits only a candidate ID and an operation. The worker reconstructs
Git state, prepares a preview and stores the executable plan privately. The public
preview contains a random one-use ID, folder, branch, HEAD, relevant origin branch
and SHA, changed files, warnings and permitted confirmation choices. It contains
no origin credentials or executable command supplied by a frontend.

Confirm sends that ID, one offered choice and an optional commit message. The
monitor checks that the registered repository/candidate is still available. The
worker rebuilds the plan immediately before execution and compares its fingerprint.
HEAD, Git worktree registrations, branch, index, tracked diff, changed file list,
new-file contents, deletion scope and origin lease participate in the check.
Changed or expired plans do not execute. Unknown fields/options are rejected.
Only one operation executes at a time; cancellation dismisses a preview, never
interrupts an already running Git mutation. Dismissing the main UI does not trigger
a second operation. After an HTTP disconnect, the shared state reports the outcome;
confirmation is not automatically replayed.

No mutation is a default action. Cancel is explicit, the UI requires a nonempty
commit message and disables further
choices while running. Outcomes explicitly retain completed steps, path and any
error. After partial failure, inspect the result rather than assuming rollback.
The original reviewed metadata remains visible with a completed result. The monitor
refreshes local inventory immediately after success or partial execution, and
invalidates any older in-flight inventory generation.

Native SwiftUI uses an in-window confirmation surface with isolated keyboard
focus and restores list sizing afterward. Web uses a native modal dialog with
focus containment. GTK uses a modal native dialog. The HTML prototype simulates
preview/confirmation and never executes Git.

## Operation contracts

### Create and restore

An existing local branch is reused. A missing registered folder uses its old path;
its selected stale registration is removed before restoring it. Other registrations
are untouched; no global prune occurs. Detached worktrees use the saved commit.
A PR without a worktree proposes a sibling folder named `repository--branch`, with
a numeric suffix if occupied. Existing directories are never overwritten.

If the branch is absent, creation fetches `refs/pull/<number>/head` from origin
for a PR, otherwise its branch ref. A known PR SHA is shown in the preview and
rechecked after fetching. A changed PR head stops creation after the fetch, without
creating the worktree. Fetching is recorded as a completed step; nothing is pushed.
Unoccupied local branch changes also invalidate the preview.

### Remove

The preview offers only valid scopes: worktree; worktree plus local branch; or
worktree plus local and origin branch. A missing folder offers registration removal
only. The main checkout, catalog root, monitor's current working tree, locked trees,
and dirty/untracked files block deletion. Unpushed commits do not block deletion;
removing only the worktree preserves its local branch and commits. Detached HEAD has
no branch-deletion scope; a branch used by another worktree is not removed.

If origin cannot be checked, local scopes remain available. The origin scope uses
the actual configured origin upstream name when present, displays its SHA, checks
the push URL fingerprint and uses `--force-with-lease` for that exact remote ref.
Multiple push URLs do not expose the origin deletion scope. No remote itself is
removed. Worktree removal uses Git without `--force`. VS Code and Terminal windows
are not closed by deleting a worktree.

### Commit

The preview lists all dirty/staged/untracked paths, including rename sources.
A commit requires a message (up to 16,000 bytes). Only reviewed literal paths are
staged; shell/glob expansion is never used. Git creates a normal commit with the
repository's configured identity/hooks. No push occurs. If a hook/commit fails,
staging may remain and is reported as completed rather than hidden.

### Discard

The preview offers **keep new files** or **delete listed new files**. Staged
additions are unstaged first so the keep option preserves them too. Tracked files
and index are restored from HEAD; existing commits remain. The delete option
removes only the explicitly reviewed new file/symlink paths, preserving ignored
files. Merge conflicts, modified submodules and nested repositories require separate
handling. Fingerprinting new regular files is bounded to 64 MiB; large Git metadata/
diff output exceeds the operation's review limit rather than being silently cut.
Git subprocesses have a 60-second execution timeout; discovery commands remain
shorter. A subprocess failure is reported with completed steps and no assumed
rollback.

## Information parity with PR Stat

All registered worktree records remain visible, including missing/prunable records.
Local rows associate PRs of every author and state for the same repository/branch,
including closed and merged PRs. A local branch does not match a fork with the same
name. The primary related PR is open first, otherwise the highest PR number;
additional PRs remain in details. Independent PR-only candidates remain open PRs.
Live sessions come first, followed by resumable sessions, worktrees, and PR-only entries. Within each candidate category, numbered rows sort by primary PR number descending, then unnumbered rows by title.

Local status retains unknown upstream/counts and reports binaries separately.
Review and new-comment data are cached and refreshed with bounded work; unavailable
or pending details remain unknown or retain explicitly marked cached values.
The established monitor comment boundary (push/rebase) is preserved; PR Stat's
additional reset on author replies is deliberately not adopted implicitly.

## Sources and checks

- `domain/repository_action.rs`: typed request, preview and result state.
- `app/worktree_operations.rs`: plan fingerprinting and execution.
- `actors/monitor/repository_actions.rs`: private plans and one-at-a-time admission.
- `app/repository_prs.rs`, `repository_local.rs`: richer cached information.
- `RepositoryOperationView.swift`, `monitor.js::renderRepositoryOperation`,
  `linux/repository_operations.rs`: platform confirmation surfaces.
- Tests execute Git mutations only in temporary repositories, including a local
  bare origin. They cover missing-folder restoration, deletion scopes, stale files,
  empty messages, staged additions, literal filenames, ignored-file preservation,
  exact PR refs, origin lease changes and forged confirmation requests.
- `scripts/check-worktree-operations.swift` validates production and prototype
  confirmation UI without executing Git. GTK requires native Linux verification.

Session panels share the live-session renderer and expose no manual Refresh control.
Repository/PR refresh remains automatic; the internal refresh action stays
available to existing callers, without an on-screen button.

## Terminal start and resume

For an existing registered worktree, Terminal opens a new Apple Terminal shell
and runs `cd -- <quoted-folder> && codex resume -- <quoted-thread-id>` for a
resumable entry, or `cd -- <quoted-folder> && codex` for a new session. The thread
id comes from the selected saved-session metadata, not a picker or `--last`.
The existing live-session Terminal destination still focuses its current host/tab.
The explicit launch route is distinct from that focus route. Folder existence is
checked before handing off and again before invoking Terminal. Shell values are
single-quoted; the complete command is passed to AppleScript as an argument,
not interpolated into AppleScript source. Codex uses the user's normal CLI
configuration and approval rules. Tests use a shell-local fake Codex and never
start a real agent. Terminal automation may require the normal macOS Automation
permission. Missing folders hide application destinations and Engi conversation actions. The prototype describes the intended command only.


## Conversations in Engi

The command menu at the right of each existing-worktree row offers **Start** or **Resume**.
Every expanded row with an available worktree already includes a composer.
Submitting resumes its saved thread or creates a standard Codex `thread/start`,
then sends `turn/start` over the same connection. A blank thread
is not a durable saved conversation in Codex 0.172.0, so opening a worktree alone
does not create one. Resume uses the exact saved thread ID without changing its
sandbox, model or approval policy. Terminal and VS Code destinations remain available.

Engi uses `codex app-server daemon start` (idempotent) and the same-user Unix
control socket. The daemon owns execution and is never stopped when the monitor
exits. An atomic, owner-only `CODEX_HOME/engi-airplane/managed-sessions.json`
registry records conversation IDs and folders before the first turn is submitted.
A repeated start for an already registered folder reconnects without resending
its first task. Launch errors retain the browser's first-message draft.

Discovery includes registered conversations independently of Terminal processes
or VS Code membership. On reconnect, Engi may resume its own unloaded threads;
other clients' threads are still observed only while loaded. It restores the
latest 30 items with `thread/items/list`, preserving message identities and
both authors. Existing history paging, sends, interruption and approval handling
use the shared app-server connection. A daemon restart can interrupt running work;
reconnecting does not automatically replay a task or submit another message.

The ignored `managed_conversation_survives_client_restart` test creates an
isolated conversation with a sleep command, disconnects during execution,
reconnects, checks completion and restored messages, and archives the test
conversation. It requires explicit execution against the user's local daemon.


## Conversation names

The **⋯** command menu on Codex conversations and saved-session rows exposes **Rename…**. The
name dialog preserves its draft on errors and matches completion by operation
ID, so an earlier rename result cannot close a later dialog. Names are trimmed,
limited to 200 characters and must occupy one line.

Renaming calls the standard `thread/name/set` method on the corresponding local
app-server, including the shared VS Code bridge when that client is connected.
It does not resume the thread, start a turn or take over execution. Conversations
created outside Engi can be renamed as long as they are visible to the same local
Codex profile. The name is saved by Codex; live and saved-row titles are refreshed
after success. Web and native WebKit use the same action and dialog.

Engi conversation menus include **Leave session**. This removes only the selected
conversation from Engi's persistent reconnect registry; the next provider refresh
removes its monitor observation and unsubscribes the App Server connection.
Saved history remains available through Resume. Other clients' sessions cannot
use this action, and the Codex daemon is not stopped.

After Commit, Discard, Create or Remove, the operation worker refreshes local
worktree metadata and the affected session's cached PR diff before reporting
completion. The monitor publishes the command result and refreshed appearance
in one snapshot. This read makes no GitHub request and reuses local statistics
for unaffected worktrees whose HEAD and branch are unchanged. Partial failures
also refresh actual on-disk state. Applying these results invalidates older
background scans so they cannot restore stale counters or commands.

Expanded inactive rows with an available worktree always show a message composer.
Sending resolves the candidate on the monitor: a saved conversation is resumed
by its exact thread ID and receives the message immediately; a row without one
starts a new conversation with that message. Text and image attachments share
this path. Busy conversations reject the new turn and preserve the draft;
resume does not override saved permissions. Duplicate sends are disabled while
the operation is opening, and a failed operation leaves the draft editable.
