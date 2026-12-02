# Codex connections in VS Code

AI Agent Monitor supports two local transports. Older Codex extensions expose a
same-user client IPC router; those sessions keep their existing integration.
The Codex extension inspected as version 26.1117.31558 (bundled CLI
0.171.0-alpha.13) no longer contains that router. Its ordinary app-server uses a
private stdio connection, which another application cannot join.

For this version, explicitly configure the monitor's local stdio bridge:

```sh
"build/AI Agent Monitor.app/Contents/MacOS/AIAgentMonitor" configure-codex-vscode
```

The command installs a small launcher under
`$CODEX_HOME/ai-agent-monitor/codex-vscode` (normally `~/.codex/ai-agent-monitor/`)
and changes only the root `chatgpt.cliExecutable` VS Code setting. Existing
comments, formatting and unrelated settings are retained. The original file is
saved privately as `vscode-settings.before-bridge.jsonc` beside the launcher.
A pre-existing unrelated custom CLI setting is rejected rather than overwritten.
Use `--settings PATH` for an alternate VS Code settings file, and `--codex PATH`
only when deliberately selecting a custom Codex executable. Otherwise the launcher
selects the newest installed Codex extension's CLI at each invocation.

After setup, reload each VS Code window whose Codex sessions should use the new
transport. Reloading is a user action: setup does not restart windows, interrupt
agents, answer pending requests or migrate a running private app-server. Resolve
or stop important in-flight work before reloading that window. Existing windows
continue using their current process until reloaded.

## Transport and ownership

The launcher intercepts only the extension's ordinary `app-server` stdio launch.
It starts one shared Codex app-server using the native `--listen unix://PATH`
transport, protected by a private same-user directory and a serialized startup
lock. Each VS Code window gets its own WebSocket connection through a JSON-line
stdio relay. The monitor connects independently to that same app-server. Other
CLI invocations (`--version`, protocol generation, custom transports, and future
unknown arguments) are executed by the original Codex CLI unchanged.

The CLI bundled with the inspected extension cannot use `app-server daemon start`
without a complete standalone Codex package. Its `app-server proxy --sock` also
did not complete initialization against the inspected Unix WebSocket listener.
The monitor therefore provides the small stdio/WebSocket relay rather than
requiring a second CLI installation. Both clients speak the installed app-server
JSON-RPC protocol; there is no modification of the extension or its bundled code.

Observation never starts a server. Only an explicit VS Code CLI launch starts the
shared server. Closing/restarting the monitor does not terminate it or its running
threads. The server can remain running after a VS Code window closes; monitor
visibility still depends on membership in a live extension host. Successful
subscribed resumes, completed thread creation (including prewarmed threads), and
view events with already attached/resumed history establish membership. A bare
focus change or a resume attempt does not. Unsubscribe and host exit remove it. This is separate
from window visibility and web/Telegram settings.

On macOS, a live terminal client can resume a thread originally created in VS Code.
The rollout's creation source does not change on that resume. Before applying the
IDE membership filter, the monitor reconciles foreground terminal clients: an
explicit thread ID wins; otherwise one client accounts for the most recently
updated eligible thread in its launch directory. Verified live IDE membership is
excluded from directory-only guesses. The matched thread is presented as Terminal
and uses the terminal App Server connection; a daemon-held rollout alone does not
keep a closed terminal session visible.

The monitor first calls `thread/loaded/list`, then joins only matching already
loaded sessions through `thread/resume` with `excludeTurns: true`. It supplies no
model, permission, sandbox or instruction overrides. Unknown/unloaded session IDs
are never resumed by discovery. It does not start a turn except for an explicit
user message, and does not interrupt except for an explicit Stop action.
Approvals preserve the exact original JSON request ID and are answered over the
observing connection; success requires `serverRequest/resolved`. An answer in
VS Code invalidates the corresponding monitor ticket. Lost acknowledgements
remain uncertain and are not retried automatically. Reconnect generations are
unique across the terminal and VS Code observers to prevent stale cross-transport
tickets from being accepted.

## Compatibility and troubleshooting

- Each window must be reloaded once after setup. An old private stdio process
  cannot be observed through the new socket just because the monitor restarted.
- An absent/refused old `~/.codex/ipc/ipc.sock` does not imply that a new extension
  can recreate that router. Repeated monitor/window restarts cannot restore a
  protocol the installed extension no longer provides.
- `sessions --json` reports `connection.live` and `canSendMessage` per session.
  File discovery alone is not a live approval connection.
- The new socket is `$CODEX_HOME/ai-agent-monitor/vscode.sock`. Socket and startup
  files are local. No tunnel, Telegram bot, remote daemon or permission hook is
  involved.
- To revert, remove the bridge's `chatgpt.cliExecutable` setting and reload the
  affected VS Code windows. The private original-settings backup is for reference;
  do not overwrite newer unrelated settings with an older complete file.
- Insiders users should pass their settings file explicitly. Other VS Code
  derivatives require explicit configuration; their settings are not rewritten
  automatically.

Implementation: `src/app/codex_bridge/`, `src/agents/codex/app_server.rs`,
`src/agents/codex/mod.rs`, and `src/agents/codex/vscode.rs`. The legacy router
adapter remains in `src/agents/codex/runtime.rs`. Tests cover relay framing and
exact payloads, JSONC preservation, argument pass-through, endpoint validation,
new extension membership (resumed, newly created and prewarmed threads), and both terminal/VS Code approval delivery.
