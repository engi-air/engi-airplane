# Local diff workspace

In a selected chat with local changes, the header has a **Local changes** icon.
It opens a modal workspace: changed-file tree on the left, selected file diff on
the right, refresh and close controls in the header. The separator can be dragged
or adjusted with the arrow keys while focused.

**All changes** shows the net worktree diff against HEAD, including staged edits
and untracked files. **Staged** compares HEAD to the index; **Unstaged** compares
the index to the working copy. A staged change undone only in the working copy
remains in the combined file list, with a note to inspect the separate sources.
Committed but unpushed changes are not included.

Selected file, diff source, collapsed folders, pane ratio and per-file scroll
positions are saved per session/context in browser/WebKit localStorage. Closing
the workspace releases the renderer, while retaining this navigation state.
Ordinary session snapshots do not reload or reset the open diff. Opening or
refreshing reads the current worktree; a file that disappeared is replaced by the
first remaining changed file.

The native host and authenticated web endpoint both resolve a known, visible
session or repository candidate through the monitor. Requests cannot supply an
arbitrary directory; a selected file must belong to the generated diff listing.
`libgit2` reads patches without starting Git or executing external diff drivers.
Reads are on demand, use at most two blocking workers, and never update the index.
Binary, metadata-only and oversized changes show a notice. A text preview is
limited to 4 MB per file, 2 MB per patch and 20,000 patch lines.

The display adapter in `tools/diffs/entry.js` accepts a raw unified patch and
annotation data. It uses Pierre's vanilla virtualized viewer. It is independent
of the Local changes data source, so later PR, commit or agent-change sources can
reuse it. Those additional sources, comments and sending selected lines to an
agent are not implemented by this change.

The view toolbar switches between unified and side-by-side layouts, line wrapping
and line numbers. **View options** opens the full theme and language catalogs,
appearance (system/light/dark), inline change highlighting (word variants,
characters or none), change indicators, hunk separators, background coloring and
line selection. View preferences are saved globally for this browser/WebKit and
applied immediately without rereading Git or replacing the viewer. They persist
across closing, file changes and app reloads.

The viewer is bundled locally and loaded on demand, with no network fetch to a
CDN. All 242 languages and 75 themes from the pinned upstream catalogs are
included. The approximately 10.3 MB distribution (1.65 MB gzip) is fetched only
when a text diff is first opened; the JavaScript highlighter remains the backend. See [vendored dependencies](../src/web/vendor/README.md) for reproduction,
versions, supported grammars and licenses. Verified in the local macOS WebKit;
older WebKit versions and other browsers have not been independently profiled.

## Validation

Run `cargo test --locked --bin engi-airplane`, then on macOS run
`swift scripts/check-web-local-diff.swift`. The WebKit check uses synthetic files
and tests lazy loading, source/file selection, close/reopen rendering, retained
pane/folder state and virtualization. It briefly orders a test window behind
other windows so WebKit's visibility observers can render virtualized rows.

The local 10,000-line text fixture rendered in roughly 20–50 ms for the render
call, with 150 mounted lines. This is a local synthetic measurement, not a latency
guarantee or profiling result for every language and browser. The authenticated
live API was also checked against a real changed file; its temporary device was
revoked afterward.
