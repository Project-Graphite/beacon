# Configuration

This page lists Beacon's settings, configuration files, environment variables and the folders where it keeps its data.

Most settings are changed in the panel under **Settings** or from the tray menu. Both write the files described below; editing the files by hand is not required.

## Folders and files

Beacon's home folder is `%LOCALAPPDATA%\Beacon`, or the folder in `BEACON_HOME` when that variable is set.

| Path | Written by | Purpose |
| :--- | :--- | :--- |
| `config.json` | core | Core settings (see [Core settings](#core-settings)). Missing keys take their defaults. |
| `ui.json` | app | App settings, overlay positions and the chosen display. A file that cannot be parsed is renamed to `ui.json.bad` before the next save. |
| `away.json` | app | [Away alerts](features/away-alerts.md) settings, including the bearer token. |
| `state.json` | core | Sessions, queued prompts and snoozes, so that they survive a restart. |
| `history.jsonl` | core | Ended-session history used by the history and statistics views. |
| `alerts.json` | app | The recent alerts list (up to 50 entries). |
| `accounts.json` | core | Custom Claude Code account folders added in **Settings > Accounts**. |
| `install.json` | CLI | Record of the Claude Code hook installation. |
| `endpoint` | core | Pipe name, a 64-character hexadecimal token and the version of the [connection](reference/connection.md), read by the helper, the CLI and other programs. |
| `autostart` | app | Path of the app that the helper starts when a session starts. Present while **Start Beacon** is **When a session starts**. When it names another installed app, such as Lattice, Beacon leaves it alone and shows **Only when I open it**. |
| `launching` | helper | Throttle marker: the helper starts the app at most once every 20 seconds. |
| `bin\beacon-hook.exe` | CLI | Helper copy used by the Claude Code hooks. |
| `bin\<provider>\beacon-hook.exe` | CLI | Helper copy used by the Codex, Antigravity or GitHub Copilot hooks. |
| `beacon-hook.version` beside each helper | CLI | The Beacon version the helper came from. An older Beacon, or an app built with an older one such as Lattice, leaves a newer helper in place. |
| `backups\` | CLI | Backups of hook settings files, up to 10 per kind. |
| `logs\core.log`, `logs\app.log` | core, app | Logs. The core log rotates at 5 MiB. |

The panel's WebView2 profile is stored in `%LOCALAPPDATA%\com.project-graphite.beacon`.

Hook entries are written to the connected app's own files:

| App | File |
| :--- | :--- |
| Claude Code | `%USERPROFILE%\.claude\settings.json`, or `settings.json` in `CLAUDE_CONFIG_DIR`, or the file passed with `--settings` |
| Codex | `hooks.json` in `CODEX_HOME`, or `%USERPROFILE%\.codex\hooks.json` |
| Antigravity | `%USERPROFILE%\.gemini\config\hooks.json` |
| GitHub Copilot | `hooks\project-graphite-beacon.json` in `COPILOT_HOME`, or `%USERPROFILE%\.copilot\hooks\project-graphite-beacon.json` |

## Environment variables

| Name | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `BEACON_HOME` | path | `%LOCALAPPDATA%\Beacon` | Beacon's home folder. Used by the app, the core, the CLI and the helper. |
| `BEACON_UNATTENDED` | `1` or unset | unset | Set by a script or agent in the environment of a run it starts, such as a delegated job. The helper forwards it, and Beacon treats the session as [unattended](features/sessions.md#unattended-sessions): it goes to **Background** and does not alert. |
| `CLAUDE_CONFIG_DIR` | path | `%USERPROFILE%\.claude` | Claude Code configuration folder whose `settings.json` receives the hooks. |
| `CODEX_HOME` | path | `%USERPROFILE%\.codex` | Codex configuration folder. |
| `COPILOT_HOME` | path | `%USERPROFILE%\.copilot` | GitHub Copilot configuration folder. |
| `WEBVIEW2_USER_DATA_FOLDER` | path | `%LOCALAPPDATA%\com.project-graphite.beacon` | WebView2 profile folder of the panel. The CI workflow and the development guide point it at a temporary folder. |

The helper also reads `CLAUDE_CODE_SESSION_ATTENDED` and `CLAUDE_PID`, and forwards a fixed set of terminal and editor variables (for example `WT_SESSION`, `VSCODE_PID`, `TERM_PROGRAM`) to the core so that Beacon can find a session's window. These are set by the connected app and are not configuration.

## Core settings

Stored in `config.json`. **Stalled after**, **Answer headless runs** and **Clear finished after** are changeable in **Settings > Behaviour** while the core runs.

| Key | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `stall_minutes` | integer, 1 to 240 | `10` | A working session with no transcript growth and no event for this long becomes stalled (**Stalled after**). |
| `clear_finished_minutes` | integer, minutes | `10` | A finished session is acknowledged after this long. `0` never acknowledges (**Clear finished after**; choices are Never, 5 min, 10 min, 30 min, 1 hour). |
| `answer_unattended` | boolean | `false` | When `false`, a permission request from an unattended run (`claude -p` with nobody attached, or a run with `BEACON_UNATTENDED=1`) is passed straight through and never waits on Beacon (**Answer headless runs**). |
| `reconcile_seconds` | integer | `300` | Interval of the reconciliation against `claude agents --json`. File only. |
| `log_level` | `error`, `warn`, `info`, `debug` | `info` | Log verbosity. File only. |

## App settings

Stored in `ui.json`. A value of the wrong type or outside its allowed set is replaced by its default.

### Overlay

| Key | Label | Values | Default |
| :--- | :--- | :--- | :--- |
| `style` | Style | `tab` (Edge tab), `pill` | `tab` |
| `pill_background` | Pill background | `solid`, `none` | `solid` |
| `visibility` | Show it | `always`, `active` (While sessions are active), `attention` (Only when a session needs you), `never` | `active` |
| `reveal_on_hover` | Reveal on hover | boolean | `true` |
| `open_on_hover` | Open panel on hover | boolean | `true` for the edge tab, `false` for the pill |
| `size` | Size | `small`, `medium`, `large` | `medium` |
| `idle_opacity` | Idle opacity | 0.2 to 1 | `0.6` |
| `display`, `avoid_displays` | Display, Never show on | display identifiers | No display chosen, none avoided |
| `tab_positions`, `display_positions`, `pill_positions` | Position | per display or layout | Set by dragging or by **Position** |
| `pin_while_active` | Pin panel during activity | boolean | `false` |

### Attention, notifications and startup

| Key | Label | Values | Default |
| :--- | :--- | :--- | :--- |
| `attention_style` | Attention > Style | `colour`, `pulse`, `pulse_peek` | `pulse_peek` |
| `attention_repeat_seconds` | Remind me | `0` (Off), `30`, `60`, `120`, `300` | `60` |
| `peek_seconds` | Label stays for | 2 to 10 seconds | `4` |
| `toasts_enabled` | Notifications | boolean | `true` |
| `toast_on_finished` | Also when finished | boolean | `true` |
| `sounds_enabled` | Sounds | boolean | `false` |
| `start_mode` | Start Beacon | `claude` (When a session starts), `login` (When I sign in to Windows), `manual` (Only when I open it) | `claude` |
| `quit_when_idle_minutes` | Close when unused for | `0` (Never), `5`, `15`, `60` | `15` |
| `hotkey` | Shortcut | key combination | `Ctrl+Alt+Space` |

Where notifications show, how long they stay and whether they cover full-screen games is shared with the other Graphite apps, in `%LOCALAPPDATA%\Graphite\notifications.json`. See [Notifications](features/notifications.md#settings).

`quit_when_idle_minutes` applies when a session launched the app: Beacon quits after that long without a live session.

The **Login** start mode writes the `Beacon` value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. The settings that change the start mode apply only to an installed copy, not to a build run from a `target` folder.

## Away alerts settings

Stored in `away.json`. See [Away alerts](features/away-alerts.md).

| Key | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `enabled` | boolean | `false` | Turns away alerts on. Requires a URL. |
| `service` | `ntfy`, `webhook` | `ntfy` | Delivery method. |
| `url` | string | empty | Must start with `http://` or `https://`. For ntfy, the full topic URL, for example `https://ntfy.sh/my-topic`. |
| `token` | string | empty | Sent as `Authorization: Bearer <token>`. Never shown again after saving. |
| `idle_minutes` | `1`, `2`, `5`, `10`, `15`, `30` | `5` | Idle time after which the user counts as away (**Away after**). |

## Tray menu

The tray menu holds **Open Beacon**, **Acknowledge finished (N)**, **Snooze** (5 minutes, 15 minutes, 1 hour, **End snooze**), **Overlay** (Style, Pill background for the pill, Show it, Size, Display, Never show on, Position, Reveal on hover, Open panel on hover), **Attention** (Notifications, Also when finished, Sounds), **Settings...** and **Quit Beacon**. Its entries change the same `ui.json` settings as the panel.
