# Engi AIR plane: audit and change plan

Audit date: 2026-12-03. The existing remote repository was renamed after user
approval on 2026-12-03. Release publication has not been performed. The current
working tree contains ongoing changes; they must be preserved, without resetting
files or rewriting project history.

## Product identity

- Product: **Engi AIR plane**.
- Expansion: **Engineering AI Robot Plane**.
- Category: **Agentic Engineering Environment**.
- Tagline and product rule: **Just attach.**
- Repository: `melsomino/engi-airplane`.
- Keep the existing robot artwork and animation. Do not invent capabilities.
- Describe existing session/context discovery honestly: some integrations still
  need setup. **New → choose a folder** now creates a fresh Codex conversation;
  the first submitted message starts work. Folder selection alone does not
  start a model turn or resume another conversation.

## Inventory

The old identities occur in 163 project text files (excluding vendored terminal
code and binary assets). They include Rust package/binary/build variables,
macOS bundle and Swift ABI/library names, GTK/GNOME desktop identities, scripts,
web JS/CSS/storage/cookie namespaces, temporary IPC identities, bridge/hook
commands, documentation and download links. Asset paths also need renaming.

| Surface | Existing | Target |
| --- | --- | --- |
| Rust package/repository | `ai-agent-monitor` | `engi-airplane` |
| Executable | `AIAgentMonitor` | `engi-airplane` |
| macOS app | `AI Agent Monitor.app` | `Engi AIR plane.app` |
| Bundle ID | `com.melsomino.ai-agent-monitor` | `com.melsomino.engi-airplane` |
| Swift symbols/library | `AAM…`, `libAAMSwiftUI.dylib` | `Engi…`, `libEngiSwiftUI.dylib` |
| Build configuration | `AI_AGENT_MONITOR_*`, `AAM_*` | `ENGI_AIRPLANE_*` |
| macOS state | `~/Library/Application Support/AI Agent Monitor` | `~/Library/Application Support/Engi AIR plane` |
| Codex integration state | `~/.codex/ai-agent-monitor` | `~/.codex/engi-airplane` |
| Linux state/desktop/extension | `ai-agent-monitor` namespaces | `engi-airplane` namespaces |
| JS/CSS/bridge/storage | `AAM…`, `aam…` | `Engi…`, `engi…` |
| Browser cookie | `aam_session` | `engi_session` |
| DMG | `AI-Agent-Monitor-{architecture}.dmg` | `Engi-AIR-plane-{architecture}.dmg` |
| Native icon resource | `AppIcon-robots` | `EngiRobot` (same artwork) |

### Local data and credentials

Preserve all preference keys/values, application filters, keyboard shortcut,
launch-at-login choice, window/pane layout, registered repositories, managed
Codex session registrations, Telegram pairing, tunnel configuration, web device
registrations and server state. Rewrite only paths/identifiers belonging to this
project; never rename third-party Codex/VS Code configuration directories.

The macOS Keychain namespaces are currently:

- Telegram: service `local.codex.agent-monitor.notify.telegram`, account `bot-token`.
- Tuna: service `local.codex.agent-monitor.tuna`, account `tuna-api-key`.
- ngrok: service `local.codex.agent-monitor.ngrok`, account `ngrok-authtoken`.
- GitHub: currently falls through the same ngrok service, with its own
  `github-api-token` account. Give GitHub a separate, explicit new service.

Linux uses Secret Service with application attribute `ai-agent-monitor`.
Notarization uses a separate Keychain profile, currently defaulting to
`ai-agent-monitor-notary`; it needs an explicit one-off profile transfer or a
new profile before notarization, rather than a runtime fallback.

Changing Bundle ID is a new application identity to macOS. Notification,
Automation and login-item approval may need to be granted again; copying app
preferences cannot transfer OS privacy authorization. Keychain access must be
verified using the new signed executable, not inferred from copied attributes.

Browser storage and cookies belong to each browser and origin. Host migration
cannot silently rewrite storage on a paired phone. Preserve device registration
and web-server configuration; paired browsers may need one explicit re-pair under
the new cookie name. Never export tokens into a JSON report, logs or plaintext
migration files.

### Releases and CI

The public repository currently has no `.github` workflow directory or other
checked-in CI configuration. Add a real build/test workflow for the renamed
package, rather than claiming an existing publishing pipeline was updated.
Keep notarization and publication separate and explicitly invoked.

Current update behavior is release discovery plus an open/download link, not an
automatic installer. Rename the API endpoint, validated release URLs, download
asset names and user agent. Do not add a silent installer or claim one exists.

Remote baseline, read via GitHub API:

- repository ID `1435754340`, node ID `R_kgDOVZPfZA`, default branch `main`;
- 1 star, 0 forks; GitHub Pages disabled; administrative permission available;
- existing releases: v0.4.0 (`450177422`), v0.3.0 (`445393321`),
  v0.2.0 (`432584163`), each with its existing DMG and checksum asset;
- `melsomino/engi-airplane` returned 404 to the connected account. Availability
  must be rechecked immediately before the rename.

Rename the existing repository by its stable ID; do not create a replacement,
transfer commits, recreate releases or force-push tags. Verify repository ID,
star count and release/asset IDs after the rename. Do not reuse the old repository
name, because that would break GitHub's redirects. Old release binaries and their
filenames are historical artifacts and should remain untouched.

## Execution plan and review gates

1. Prepare local source/resource/script/documentation changes using the mapping
   above. Preserve the robot bytes. Remove startup legacy preference migrations;
   the new runtime must use only its own namespaces. Prepare CI and local release
   packaging with a first branded candidate version of **0.5.0**.
2. Prepare a one-off local migration outside normal app startup. Inventory source
   locations, stop the old app and tunnels, take a private rollback backup, copy
   preferences/state, transfer credentials directly in memory through Keychain,
   update this app's hooks/bridge paths and recreate its login registration.
   Verify the new app can read credentials without revealing their values.
   Keep old records/backup until verification; do not delete user data blindly.
3. Run Rust, JS and WebKit checks; build/sign local artifacts, verify Bundle ID,
   executable, icon hashes, state restoration, hooks, pairing and update URLs.
   Produce a concrete audit/result report before any remote mutation.
4. **Remote rename gate:** present the report and exact rename operation first.
   After approval, rename the existing repository, update origin, verify stable
   IDs/history/releases and check CI. Defer physically moving the checkout until
   its active agent session can safely use the new path; do not strand a live
   conversation in a nonexistent working directory or leave a permanent alias.
5. **Publication gate:** present the exact version, commit/tag, artifacts, hashes,
   signing/notarization results and test status first. Historical releases remain
   unchanged. Run notarization only after explicit instruction, as required by
   AGENTS.md; publish only after approval.

## Local implementation and verification results

Completed locally on 2026-12-03, before remote rename/publication:

- Renamed Rust package/binary, Bundle ID, Swift ABI/library, native resources,
  Linux desktop/extension identities, state directories, Keychain services,
  web/storage/IPC namespaces, build variables, installers and release/update URLs.
  The existing startup preference migration was removed. Normal startup does not
  depend on the old product identity.
- Added the macOS/browser **New → choose a folder** flow. The monitor creates a
  fresh durable Codex thread, then selects it once discovery publishes it. A folder
  need not contain Git. Existing same-folder threads are not resumed implicitly.
  The mock app-server check confirms no model turn is started by folder selection.
- Updated README, integration/platform/design documentation, build/restart/signing
  scripts and release preparation. Historical release names and binary filenames
  remain historical records. Existing videos/screenshots are marked as historical
  captures; embedded old branding was not retouched to misrepresent the recording.
  Added macOS/Linux test/build CI; it has not yet run
  on GitHub because nothing has been pushed.
- Preserved both robot assets byte for byte:
  PNG SHA-256 `fc7b7c10f52bc7a394b0990400ba80a4730dc32ed8dd115e180393fa4b8510d0`;
  ICNS SHA-256 `18d4c078a879b84bf58716ea99a9685ae8789f0e6256d2f28852cf83d74e7d08`.
- Performed the one-off local migration using temporary tools outside the repo.
  Copied preferences (excluding the obsolete migration marker), seven persisted
  app-state files and managed Codex registrations. Updated app-owned integration
  paths. Transferred the three existing Telegram/Tuna/ngrok credentials directly
  through Keychain, verified them and restricted access to the new signed app.
  There was no stored GitHub API token to migrate; none was imported from `gh`.
- Migrated all four native WebKit preference entries into the new bundle/origin:
  split ratio, PR width, repository filter and chat read state. Read-state rows
  were merged by their saved timestamp. Old records remain intact for rollback.
- Recreated the enabled login item for the new bundle, then unregistered the old
  bundle's login item without starting the old monitor. The private rollback
  backup is `~/Library/Application Support/Engi AIR plane.rebrand-backup-20261203`.
- Started **0.5.0+2200** with the required `restart-macos.py --web-dev` workflow.
  The new monitor discovered all nine existing sessions. Telegram, ngrok and
  Tuna connected using the transferred credentials; eight web device records
  were preserved. Agents were not terminated for the migration.
- Rust: **568 passed, 0 failed, 11 ignored**. JS history merge/echo/permission
  checks passed. WebKit component, New/folder, repository-filter, settings,
  split-layout and swipe-navigation checks passed. JavaScript and shell syntax
  checks and `git diff --check` passed. Linux execution and remote CI remain
  unverified locally; the macOS candidate was built and run.

### Review candidate

- Version: **0.5.0+2200**; bundle `com.melsomino.engi-airplane`;
  executable `engi-airplane`.
- App: `build/Engi AIR plane.app`.
- Installer: `build/release/Engi-AIR-plane-apple-silicon.dmg`, 16,359,197 bytes.
- Installer SHA-256:
  `385b785fdd79ba6be53131e805ebe3e1a1bc7362207914c27c92e2cec223dee9`.
- App and DMG signed with the existing Developer ID; strict signature checks
  passed. The DMG filesystem was verified and mounted read-only; its app metadata,
  executable, signature and unchanged robot icon were checked inside the image.
  Checksums were regenerated after signing. No notarization, tagging or release
  publication has been performed. The remote was renamed afterward, as recorded
  below. The machine-readable candidate manifest is `build/release/REBRAND-CANDIDATE.json`.

### Remaining steps and practical limits

1. **Remote rename completed after approval.** The existing repository is now
   `melsomino/engi-airplane`; its description is
   `Agentic Engineering Environment. Just attach.` Repository ID
   `1435754340`, node ID, one star, all six Git refs (including commit SHAs),
   three release IDs and every release asset ID/name/size/digest were verified
   unchanged. Local `origin` now uses `git@github.com:melsomino/engi-airplane.git`.
   Nothing was pushed or published by the rename. CI will run after the reviewed
   changes are committed and pushed.
2. Move the canonical checkout to `engi-airplane` only after handing off the
   active agent session to the new path. This running session still uses the old
   working directory; no permanent old-path alias has been installed.
3. Prepare the exact release commit/tag and final artifacts for publication.
   Notarization requires explicit instruction under AGENTS.md. The existing
   notary Keychain profile has been retained, not deleted; selecting or copying
   it for the renamed release profile is part of that authorized release step.
   Rebuilding or stapling changes the candidate checksum, so present the final
   manifest again before publication.

macOS privacy/notification approval belongs to the new OS identity and may need
user confirmation. Browser storage on other devices is not host-owned: registered
devices are retained, but a browser can need re-pairing for the renamed cookie.
No permanent compatibility layer or recurring migration service was added.
The old signed bundle and old local data remain as a rollback copy, not an active
service. Temporary migration helpers are not shipped with the application.

## References

- [GitHub: renaming an existing repository](https://docs.github.com/en/repositories/creating-and-managing-repositories/renaming-a-repository)
- [Apple: changing bundle identifiers](https://developer.apple.com/documentation/xcode/changing-the-bundle-identifier)
- [Apple: updating Keychain items](https://developer.apple.com/documentation/security/updating-and-deleting-keychain-items)
