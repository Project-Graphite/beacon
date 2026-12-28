# Beacon

Beacon is a Windows tray app and overlay that brings every running Claude Code, Codex, Antigravity and GitHub Copilot session into one panel, where you can also answer Claude Code requests and send prompts.

## Capabilities

- Lists sessions with their state, progress and current step, grouped by state.
- Answers permission requests, questions and plan approvals for Claude Code sessions.
- Sends prompts to Claude Code sessions, queued for the end of the turn or sent immediately to wake an idle session.
- Shows an overlay (an edge tab or a pill), a tray icon and notifications when a session needs attention.
- Pushes alerts to a phone through ntfy or a webhook when the user is away.
- Keeps a history of ended sessions, time and usage statistics, and Claude Code account usage.
- Fails open: if Beacon is closed or unavailable, connected apps continue running normally.

## At a glance

| Item | Value |
| :--- | :--- |
| Platform | Windows 11 |
| Stack | Rust workspace (`beacon-protocol`, `beacon-hook`, `beacon-core`, `beacon-cli`), Tauri 2 host, React 19 and TypeScript panel |
| Licence | MIT |
| Version | 1.0.1 |
| Release downloads | [Beacon releases](https://github.com/Project-Graphite/beacon/releases) |
| Source | [github.com/Project-Graphite/beacon](https://github.com/Project-Graphite/beacon) |

## Documentation

- [Installation](installation.md): requirements, the installer and portable zip, connecting apps, verification and uninstalling.
- [Configuration](configuration.md): settings, configuration files, environment variables and where Beacon keeps its data.
- [Features](features/README.md): the overlay, panel, requests, prompts, notifications, away alerts, history and accounts.
- [Architecture](architecture.md): components, data flow, storage, security and session lifecycle.
- [Reference](reference/README.md): the command line, the connection for other programs, hook events, session states and keyboard shortcuts.
- [Development](development.md): repository layout, build and test commands, CI and releases.
- [Troubleshooting](troubleshooting.md): symptoms, causes and resolutions.
