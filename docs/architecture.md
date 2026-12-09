# Architecture

![Beacon architecture: sessions, hook helper, Rust core, Tauri app and CLI](images/architecture.png)

## Parts

- **Hook helper (`beacon-hook.exe`, `crates/hook`).** Connected apps run it for each hook event. It fails open: if Beacon is slow, stopped or crashed, the app carries on.
- **Core (`crates/core`).** The session registry, the state machine, the decision broker and the named-pipe server. It keeps sessions, queued prompts and snoozes in `state.json` so they survive a restart.
- **Protocol (`crates/protocol`).** The wire format shared by the helper, the core and its clients.
- **CLI (`beacon.exe`, `crates/cli`).** The command line, the hook installer and doctor.
- **App (`app`, `app/src-tauri`).** `beacon-app.exe`: a Tauri host with the tray, the overlay and the panel window, with a React and TypeScript panel.

## Security

- The helper talks to the core over a named pipe that only your user can open, with a random token.
- Secrets are redacted where Beacon first stores the text: request previews, titles, activity lines, the last message, MCP form messages and API errors.
- Beacon's own code makes no network connections. Refreshing usage runs one `claude -p` request through Claude Code, only when you ask.

## Data

Beacon keeps its data in `%LOCALAPPDATA%\Beacon`: `config.json` (core settings), `ui.json` (app settings and positions), `state.json`, `logs\`, `backups\` of hook settings files, and `install.json`. The panel's WebView2 profile lives in `%LOCALAPPDATA%\com.project-graphite.beacon`.

## Inactive sessions

Beacon moves inactive hook-only sessions into the Ended group after 30 minutes once they finish, become idle or are marked stalled.
