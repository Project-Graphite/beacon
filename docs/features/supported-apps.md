# Supported apps

Beacon connects to an app by adding hook entries to that app's own hook configuration; each hook runs `beacon-hook.exe`, which forwards the event to Beacon.

## Capabilities by app

| App | Hook file | Sessions listed | Permission requests, questions and plans | Prompts | Jump to window |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Claude Code | `settings.json` | Yes | Yes | Yes | Yes |
| Codex | `hooks.json` | Yes | No | No | No |
| Antigravity | `hooks.json` | Yes | No | No | No |
| GitHub Copilot | `hooks\project-graphite-beacon.json` | Yes | No | No | No |
| Custom agent | none (`beacon track`) | Yes | No | No | No |

Codex, Antigravity, GitHub Copilot and custom agents are monitored only. Their sessions show state and activity, raise alerts and appear in the history, but Beacon cannot answer for them. A prompt for such a session must be sent from the session's own app.

## Hook events

| App | Events Beacon registers |
| :--- | :--- |
| Claude Code | See [Hook events](../reference/hook-events.md) |
| Codex | `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`, `Interrupt`, `SessionEnd` |
| Antigravity | `SessionStart`, `PreInvocation`, `PostToolUse`, `Stop` |
| GitHub Copilot | `SessionStart`, `UserPromptSubmit`, `PostToolUse`, `PostToolUseFailure`, `Stop`, `SessionEnd` |

The Codex, Antigravity and GitHub Copilot handlers run a `powershell.exe -NoProfile -NonInteractive` command (Copilot: a direct `exec` entry) that calls the helper copy in `%LOCALAPPDATA%\Beacon\bin\<provider>`. Each handler has a timeout of 5 seconds, except the Codex `SessionEnd` and `Interrupt` handlers, which have 3 seconds. A helper path that contains `%`, `"` or a line break is rejected for Codex and Antigravity.

## Installing and removing hooks

- In the panel: **Settings > Session integrations**. Install shows the planned changes first; **Apply** writes them.
- From a terminal: `beacon install [--provider <name>] [--yes]` and `beacon uninstall [--provider <name>] [--yes]`. Without `--yes` the command prints the changes only. See [Command line](../reference/cli.md).

Existing settings are preserved: the installer keeps the file's indentation, line endings and byte-order mark, and backs the file up into `%LOCALAPPDATA%\Beacon\backups`.

## Claude Code accounts

Beacon detects Claude Code configuration folders: `%USERPROFILE%\.claude` (named Default), the folder in `CLAUDE_CONFIG_DIR`, each folder under `%USERPROFILE%\.claude-profiles` that contains `settings.json`, `.claude.json`, `.credentials.json` or `projects`, and any folder added in **Settings > Accounts**. Hooks are installed per account with `--account <name or folder>`, and a session shows the account it belongs to. Usage is read per account; see [History and usage](history-and-usage.md).

## Custom agents

`beacon track <agent> <event>` reads one JSON object from standard input and reports a session of a custom agent. The agent identifier is lowercase letters, digits and hyphens, starts with a letter and has at most 32 characters; `claude`, `codex`, `antigravity` and `copilot` are reserved. See [Command line](../reference/cli.md#beacon-track).
