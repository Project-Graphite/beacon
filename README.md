<p align="center"><img src=".images/icon.png" width="96" alt="Beacon"></p>

<h1 align="center">Beacon</h1>

<p align="center">Every Claude Code, Codex, Antigravity and GitHub Copilot session on your Windows PC in one small panel.<br>Answer Claude Code's permission prompts, questions and plans without hunting for the right window.</p>

<p align="center">
  <img src=".images/beacon-demo.webp" width="800" alt="The Beacon panel beside its overlay pill listing six sessions, as a pointer allows a permission request, answers a question and sends a finished session a prompt that wakes it.">
</p>

Run a few coding agents at once and sooner or later one of them has been waiting ten minutes for a yes. Beacon
keeps a small pill on the screen that says who is waiting, with a panel behind it where you can answer Claude
Code.

<p align="center">
  <img src=".images/faces.png" width="800" alt="Six square faces, one for each state: working, needs you, finished, idle, gone quiet and error">
</p>

In the panel, each session has a face that shows what it is doing. I look at that list all day and wanted it to
look back.

The first version had a whole browser inside it, just for the pill. This one draws the pill itself and uses
4 MB for it. The story is on [project-graphite.com/beacon](https://project-graphite.com/beacon). The sessions
in the pictures are made up.

## What it does

- Lists every running session with its state, progress and current step.
- Answers Claude Code's permission prompts, questions and plan approvals from one place.
- Sends a Claude Code session a prompt, now or when its turn ends.
- Shows a small overlay (an edge tab or a pill) and notifies you when a session needs you.
- Keeps headless and delegated runs out of the way in a folded Background group, alerting only when one waits on your answer.
- Fails open: when Beacon is slow, stopped or crashed, your agent carries on as if it were not there.

## How it works

```mermaid
flowchart LR
    CC[Your coding agent] -- hook events --> H[beacon-hook.exe]
    H -- named pipe --> C[Beacon core]
    C --> P[Panel, overlay and tray]
    P -- your answer --> C
    C -- allow or deny --> H
    H --> CC
```

Your agent runs Beacon's small helper for each hook event. The helper hands the event to Beacon over a
named pipe that only your user can open and, for a permission request, waits for your answer. When
Beacon is not running, the helper steps aside at once.

## Walkthrough

<p align="center">
  <img src=".images/panel-dark.png" width="380" alt="The panel in the dark theme, listing sessions grouped by state: a permission request and a question that need you, a finished session, two working sessions with their progress, an idle one and the collapsed Ended group">
  <img src=".images/panel-light.png" width="380" alt="A session opened in the light theme, showing a Bash permission request card with its command and the Allow, Deny and Deny with message buttons">
</p>

1. Open the panel from the edge tab, the pill, the tray icon or `Ctrl+Alt+Space` (changeable in Settings).
2. Sessions are grouped by state. Open one to see its plan, recent activity and the request it waits on.
3. Allow, deny or answer it. A request that looks destructive needs a second deliberate press, and
   secrets in a request stay masked until you ask to see them.
4. Type in the prompt box to send a Claude Code session a prompt. It is queued while the session works and wakes
   an idle one.

## Install

Requires Windows 11.

1. Download `Beacon-<version>-setup.exe` from [Releases](https://github.com/Project-Graphite/beacon/releases).
2. Run it. It installs for your user only. The installer is not code-signed yet, so SmartScreen may
   warn: choose **More info**, then **Run anyway**.
3. The installer names the coding agents it finds and asks whether to connect them. **Yes** adds Beacon's
   hooks to [each agent's own settings](docs/configuration.md#folders-and-files) and keeps a backup.

Beacon installs into `%LOCALAPPDATA%\Beacon\app` and starts in the tray. To remove it, use
**Settings > Apps > Installed apps > Beacon > Uninstall**; that also removes the hooks, unless Lattice is
installed and still uses them.

The release also has a portable `beacon-<version>-windows-x64.zip`: run
`beacon.exe install --provider <claude|codex|antigravity|copilot> --yes`, then `beacon-app.exe`; undo it
with `beacon.exe uninstall --all --yes`. `beacon.exe doctor` checks the hooks and the core, and
`beacon.exe status` lists sessions from a terminal. Other programs on the PC can follow the same sessions
through [Beacon's connection](docs/reference/connection.md).

## Build from source

Needs Rust 1.100 or later, Node 22.18 or later, and Visual Studio Build Tools with the C++ workload.

```powershell
cd app
npm install
npx tauri build --no-bundle -- --profile fast
cd ..
cargo build --profile fast -p beacon-cli -p beacon-hook
```

The binaries land in `target\fast\`. Run the tests with `cargo test -p <crate>` and `npm --prefix app test`.
`scripts\release.ps1` builds the installer, the zip and `SHA256SUMS.txt` into `dist\`.

## Project layout

| Path | What it is |
|---|---|
| `crates/protocol` | The wire format shared by the helper, the core and its clients |
| `crates/hook` | `beacon-hook.exe`, the helper your agent runs for each hook event |
| `crates/core` | Session registry, state machine, decision broker and pipe server |
| `crates/cli` | `beacon.exe`: the command line, hook installer and doctor |
| `app/` | The panel, in React and TypeScript |
| `app/src-tauri/` | `beacon-app.exe`: the native host, tray, overlay and panel window |
| `fixtures/` | Sanitised hook payloads used by the tests |

## Licence

MIT, see [LICENSE](LICENSE). Part of [Project Graphite](https://project-graphite.com).
