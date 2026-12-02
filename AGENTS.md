# Project instructions

## macOS release notarization

- `scripts/release-macos.sh` prepares a signed, notarized, and stapled release locally. It does not publish to GitHub.
- Run this script only when the user explicitly instructs you to run it or notarize a release, before uploading release artifacts to GitHub.
- Do not run notarization automatically during builds, tests, app signing, DMG packaging, verification, commits, pushes, or release publication. A request for those operations alone does not authorize this script.
- Keep ordinary `bundle` and `dmg` signing separate from this explicitly requested notarization step.

## Development restarts

- When restarting the macOS monitor, use `./scripts/restart-macos.py --web-dev` so the web frontend is served live from this checkout.
- Keep this restart workflow unless the user explicitly requests a different mode.
