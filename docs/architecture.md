# Architecture

This page describes Beacon's components, how a hook event travels through them, where state is stored and how the core secures its channels.

![Beacon architecture: sessions, hook helper, Rust core, Tauri app and CLI](images/architecture.png)

## Components

| Component | Technology | Responsibility |
| :--- | :--- | :--- |
| Hook helper (`beacon-hook.exe`, `crates/hook`) | Rust | Run by a connected app for each hook event. Forwards the event to the core and, for waiting events, returns the reply on standard output. Fails open. |
| Protocol (`crates/protocol`) | Rust | The wire format shared by the helper, the core and its clients: frame magic, version, token and hook tags. |
| Core (`crates/core`) | Rust, Tokio | Session registry, state machine, decision broker, prompt queue, history, accounts, usage and the named-pipe server. |
| CLI (`beacon.exe`, `crates/cli`) | Rust | Command line, hook installer for each app, and `doctor`. Also runs the core without the app (`beacon daemon`). |
| App (`beacon-app.exe`, `app/src-tauri`) | Rust, Tauri 2, WebView2 | Hosts the core, the tray icon, the overlay, notifications and away alerts, and the panel window. |
| Panel (`app`) | React 19, TypeScript, Tailwind CSS, Vite | The user interface in the panel window. |

## Data flow

```text
connected app --hook event--> beacon-hook.exe --named pipe--> core --> panel, overlay, tray
                                    ^                          |
                                    +------ reply (decision) --+
```

1. The connected app runs `beacon-hook.exe <event>` with the event payload on standard input.
2. The helper reads `endpoint` from the Beacon home folder, opens the named pipe within 150 ms and writes one frame that carries the token, the event name, the helper's process identifier and a fixed set of environment variables.
3. The core updates the session and publishes a new snapshot to its subscribers: the app, and `beacon status --watch`.
4. For a waiting event (`PermissionRequest`, `Elicitation`, `Stop`, the doctor probe and the stop waiter), the helper keeps the pipe open and prints the core's reply. A permission request is answered when the user decides in the panel, a notification or `beacon decide`.
5. The app and the CLI send control requests (decisions, prompts, snoozes, acknowledgements, configuration) over the same pipe, with the control magic `BCC1` instead of the hook magic `BCN1`, as one JSON object on each line. Other programs can use the same requests; see [Connecting another program](reference/connection.md).

### Fail-open budgets

| Step | Budget |
| :--- | :--- |
| Connecting to the pipe | 150 ms |
| Sending the event | 2 seconds, then the helper exits with no decision |
| Reply to `Stop`, `Elicitation` and the doctor probe | 1 second |
| Reply to `PermissionRequest` | Until the user decides, up to the hook timeout of 3600 seconds |

When the core is not running, the helper starts the app once per 20 seconds if `autostart` exists and the event is a session start or a prompt submission (for Claude Code, unless `CLAUDE_CODE_SESSION_ATTENDED` is `0`), then continues without a decision when the pipe is still unavailable.

### Prompt wake-up

For Claude Code, Beacon registers two `Stop` handlers:

- A blocking `Stop` handler (10-second timeout) that delivers prompts queued during a turn.
- An asynchronous `StopWaiter` handler (`asyncRewake`, 24-hour timeout) that delivers prompts to idle sessions and re-registers automatically if the core restarts.

The helper attaches to Claude Code's console and types the prompt directly when the prompt box is visible. Otherwise, `Stop` adds the prompt as follow-up context and `StopWaiter` wakes the session with it. See [How a prompt arrives](features/prompts.md#how-a-prompt-arrives).

### Reconciliation

Every 5 minutes the core lists live Claude Code sessions with `claude agents --json`, which adds sessions that hooks have not reported and ends sessions that are gone.

## Storage

Beacon stores everything in the Beacon home folder and in the connected apps' own hook files; there is no database and no server. File names and formats are in [Configuration](configuration.md#folders-and-files). Files are replaced atomically. `state.json` is written at most every 2 seconds after a change.

## Security

- The core listens on one named pipe, `\\.\pipe\beacon-<random>`, created with a security descriptor that grants access to the current user only. The name and a 64-character hexadecimal token are generated at each start and stored in `endpoint`; every frame must carry the token.
- Control requests that decide or prompt are refused when the client descends from a Claude Code session process.
- Secrets are masked where Beacon first stores text; see [Requests](features/requests.md#secrets).
- Beacon only makes network connections when you configure or trigger them: [away alerts](features/away-alerts.md), **Check for updates** (checks GitHub for the latest version), and on-demand usage refreshes (runs one `claude -p` request through Claude Code).
- Hook helper copies live in the Beacon home folder, so a connected app's settings point at a path Beacon controls.

## Frontend and host

The panel talks to the host through Tauri commands and an event feed; it holds no state that the host cannot rebuild. The overlay (edge tab, pill and tray icon) is rendered natively by the host, not by the WebView.

## Linux

The crates keep the same public functions on Linux. The platform code is in each crate's `platform/unix.rs`.

| Subject | Linux behaviour |
| :--- | :--- |
| Helper and command line | `beacon-hook` and `beacon` |
| Beacon home | `BEACON_HOME`, else `$XDG_DATA_HOME/beacon`, else `~/.local/share/beacon`; the core sets it to mode `0700` |
| Transport | A Unix domain socket, `beacon-<random>.sock`, mode `0600`, in `$XDG_RUNTIME_DIR`, or in `run/` under the Beacon home (mode `0700`) when that is unset. The whole path must fit in the socket address limit of 107 bytes |
| Peer check | The core drops a connection from another user (`SO_PEERCRED`), which also gives the client's process identifier |
| Single instance | A file lock on `core.lock` in the Beacon home |
| Processes | Read from `/proc`; a zombie counts as ended; `pidfd_open` reports an exit |
| Managed Claude Code settings | `/etc/claude-code` |
| Codex and Antigravity hooks | The quoted helper path and the event, run by the agent's shell |
| Windows and focus | No windows are listed, so a jump reports no window and no session counts as in view |
| Idle time and screen lock | Always zero and unlocked |
| Clipboard | `wl-copy` or `xclip`, else an error |
