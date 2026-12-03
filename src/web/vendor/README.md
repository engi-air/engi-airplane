# Frontend dependencies

Locally vendored npm distributions; no runtime CDN or package installation.

- `@xterm/xterm` 6.0.0: `lib/xterm.js`, `css/xterm.css`, MIT license.
- `@xterm/addon-fit` 0.11.0: `lib/addon-fit.js`, MIT license.

Registry tarballs were verified against their published SHA-512 integrity values.
Upstream: https://github.com/xtermjs/xterm.js

These are upstream distribution builds. Application code remains in
`components/terminal.js`.

## Pierre Diffs

`pierre-diffs.js` is an offline build of `@pierre/diffs` 1.7.2 (Apache-2.0),
using its vanilla JavaScript API, JavaScript Shiki backend and virtualized renderer.
No React, CDN, runtime npm installation or optional WASM backend is used.
`pierre-diffs.LICENSE` includes upstream and bundled dependency licenses.

Rebuild from the lockfile:

```sh
npm ci --ignore-scripts --prefix tools/diffs
node tools/diffs/build.mjs
```

Readable integration source is in `tools/diffs/entry.js`; the dialog and file tree
are in `components/diff-dialog.js`. The build includes the full upstream catalog: 242 languages and 75 themes in
the pinned dependency versions. Language detection is automatic, with an explicit
override in the viewer. Generated output is approximately 10.3 MB (1.65 MB gzip) and loads only
when a text diff is first opened. Build analysis is written under `build/`.

Upstream API documentation: https://diffs.com/docs
Source: https://github.com/pierrecomputer/pierre
