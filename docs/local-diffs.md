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

Selected file, diff source, expanded context, collapsed folders, pane ratio and per-file scroll
positions are saved per session/context in browser/WebKit localStorage. Closing
the workspace releases the renderer, while retaining this navigation state.
Ordinary session snapshots do not reload or reset the open diff. Opening or
refreshing reads the current worktree; a file that disappeared is replaced by the
first remaining changed file.

Hidden unchanged regions have a flat, full-width row with stacked arrows and a
hidden-line count in each column, without a filename. These rows are 24 px high. A single hidden line is loaded and shown automatically,
without a folding bar or a fold button.
A fully expanded region has inward-facing chevrons in the first line’s gutter;
clicking folds only that region and keeps the others expanded. Its blue boundaries appear
on hover in the pointed column only, with the same line during dragging. The top
boundary appends context to the upper fragment (drag down); the bottom prepends
context to the lower fragment (drag up). Each boundary spans
the visible column including its line-number gutter, also after horizontal
scrolling, wrapping or resizing. Click
a boundary to reveal a portion or drag toward the hidden region to reveal lines proportionally; reversing the
drag retracts context, including lines opened by earlier gestures or restored
from a previous visit. Retraction stops at the original patch context; the
opposite edge is preserved. Cancelling restores the previous expansion. Both expansion and
retraction apply signed deltas to the same Pierre renderer; the code surface and
horizontal scroll remain intact. The boundary stays anchored during movement,
release and cancellation, without competing browser scroll anchoring. Scroll correction
runs after Pierre finishes its layout and scroll repair, before the frame is
painted. During collapse, the adapter reserves enough scroll range to prevent
browser clamping near the end of short diffs, and reclaims that temporary space
as the viewport moves back up. Fast multi-line drags and direction changes are
covered by animation-frame sampling in the WebKit check. Newly
revealed context has a subtle separate background. The stacked arrows reveal the
entire hidden region. The **Expand all context** icon reveals all regions;
**Collapse all context** clears every individual expansion and returns to patch
context, retaining already-loaded file versions. **Expand by** in View
options selects the number of lines revealed per boundary click. The initial selected-file response includes the exact remaining EOF line count,
so its expander never needs speculative text. Zero trailing lines hide that
expander. Counting uses the verified blob/worktree versions; complete contents
are still omitted from the initial response. Both complete file versions load
only when needed and
stay attached to the same Pierre metadata object while view options change.
Expansion and scroll position restore when the same file revision is reopened.

Full-file requests carry a SHA-256 revision bound to the patch and complete blob
IDs. If the file changed after the diff was opened, expansion fails visibly and
asks for a refresh instead of mixing file versions. HEAD/index blobs are read by
object ID; worktree bytes are verified against the patch's complete blob ID.
Directory traversal uses anchored descriptors and does not follow symlink
components. A changed symlink's text is its target path, not target file contents.
Neither file contents nor hydrated metadata are written to localStorage; only
small navigation/expansion settings are persisted.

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

The header omits the title, repository directory and source selector. It always shows all local changes, including staged and unstaged edits, and groups the view controls on the right beside the unlabeled gear, refresh and close buttons. The view toolbar has mutually exclusive icon toggles for unified and side-by-side
layouts, line wrapping and line numbers. Selected icon toggles use a contrasting
background. **View options** opens the full theme catalog, inline change highlighting (word variants,
characters or none), change indicators, hunk separators, background coloring and
line selection. Dropdowns use content-sized custom menus; highlighting language is detected automatically. View preferences are saved globally for this browser/WebKit and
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
`swift scripts/check-web-local-diff.swift` and
`swift scripts/check-web-diff-context.swift`. The WebKit check uses synthetic files
and tests lazy loading, source/file selection, close/reopen rendering, retained
pane/folder state and virtualization. It briefly orders a test window behind
other windows so WebKit's visibility observers can render virtualized rows.

The local 10,000-line text fixture rendered in roughly 20–50 ms for the render
call, with 150 mounted lines. This is a local synthetic measurement, not a latency
guarantee or profiling result for every language and browser. The authenticated
live API was also checked against a real changed file; its temporary device was
revoked afterward.
