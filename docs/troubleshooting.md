# Troubleshooting

This page lists symptoms of Beacon problems with their causes and resolutions. Run `beacon.exe doctor` first; its `ok`, `warn` and `fail` lines name most causes below.

| Symptom | Cause | Resolution |
| :--- | :--- | :--- |
| `beacon` is not recognised in a terminal. | `beacon.exe` is not on `PATH`. | Run it from `%LOCALAPPDATA%\Beacon\app` or by full path. |
| SmartScreen warns when running the installer. | The installer is not code-signed. | Choose **More info**, then **Run anyway**. |
| No sessions appear. | The app's hooks are not installed, or Beacon was installed before the app was connected. | Connect the app from **Settings > Session integrations**, or run `beacon install --provider <name> --yes`. Then start a new session. |
| `doctor` reports `core: no endpoint file ... start beacon daemon`. | The core has never run, or the Beacon home differs from the one in `BEACON_HOME`. | Start `beacon-app.exe`, or run `beacon daemon`. |
| `doctor` reports `the endpoint file exists but the core is unreachable`. | The core stopped or crashed and left `endpoint` behind. | Start `beacon-app.exe` or `beacon daemon`; the file is rewritten on start. |
| `doctor` reports `disableAllHooks: true ... so no hook runs`. | The Claude Code settings disable every hook. | Remove `disableAllHooks` or set it to `false` in the settings file named in the message. |
| `doctor` reports a managed policy problem. | A managed settings file in `C:\Program Files\ClaudeCode` sets `allowManagedHooksOnly`. | Change the managed policy. A policy delivered through the registry is not checked by `doctor`; if it sets `allowManagedHooksOnly`, Beacon cannot work. |
| `doctor` reports `helper: missing`. | The helper copy in `%LOCALAPPDATA%\Beacon\bin` was removed. | Run `beacon install --yes` to copy it again. |
| `doctor` warns that `claude.exe` is not on `PATH`. | Beacon cannot run `claude agents --json`, so sessions are not reconciled. | Add Claude Code to `PATH`. |
| `the running Beacon is newer than this program understands`. | An older program, such as a portable `beacon.exe` or Lattice, reached a newer Beacon. | Update that program. |
| `beacon install` reports an error about the settings file. | The settings file is not valid JSON, or its top level is not an object. | Fix the file; Beacon does not rewrite a file it cannot parse. |
| The Codex hooks do not run. | Codex requires hook commands to be reviewed. | Run `/hooks` in Codex and trust Beacon's commands. |
| Installing the Codex or Antigravity hooks fails with a message about the helper path. | The helper path contains `%`, `"` or a line break, which Windows hook shells cannot quote safely. | Use a Beacon home folder (`BEACON_HOME`) whose path has none of these characters. |
| A permission request is not shown in Beacon. | The session is an unattended run (`claude -p`) and **Answer headless runs** is off. | Turn on **Settings > Behaviour > Answer headless runs**. |
| A permission request is not shown in Beacon, and Claude Code asks in its own window. | Beacon was slow, stopped or unreachable, so the helper stepped aside. | Start Beacon. Open the request in Claude Code and answer there. |
| `decisions cannot come from inside a Claude session`, or `prompts cannot ...`. | `beacon decide` or `beacon prompt` ran inside a Claude Code session. | Run the command from a terminal that is not a child of a Claude Code session. |
| `Send the prompt from the session's own app`. | Prompts are available for Claude Code sessions only. | Send the prompt in the session's own app. |
| `session ... is not running a turn, so there is no turn end to wait for`. | `beacon prompt` targeted an idle session that Beacon cannot wake. | Send the prompt from the panel (it opens VS Code with the text, or copies it and jumps), or use `beacon jump <session>`. |
| `the prompt has N characters; the limit is 16000`. | The prompt is too long. | Shorten the prompt. |
| The shortcut does nothing. | Another program has registered `Ctrl+Alt+Space`, so Beacon reports `cannot register <keys>`. | Choose a different key combination under **Settings > Behaviour > Shortcut**. |
| The overlay is not visible. | **Show it** is set to **Never** or **Only when a session needs you**, a fullscreen window is in front, or the display is listed under **Never show on**. | Change the setting, or open the panel from the tray icon. |
| A session shows `stalled`. | A working session had no transcript growth and no event for the **Stalled after** time (10 minutes by default). | Check the session. Raise **Stalled after** (up to 240 minutes) for long silent tasks. |
| A finished session disappears from the **Needs you** group. | **Clear finished after** acknowledged it (10 minutes by default). | Set **Clear finished after** to **Never**. |
| Away alerts are not sent. | The setting is off, the URL is empty, the user is not away, or the session is no longer waiting. | Select **Test** under **Settings > Away alerts**. The URL must start with `http://` or `https://`; an ntfy URL needs a topic, for example `https://ntfy.sh/my-topic`. |
| `usage refresh failed`. | The `claude -p` request did not finish within 60 seconds or Claude Code failed. | Check that `claude.exe` runs and is signed in for the account. |
| Settings are reset after an unreadable `ui.json`. | The file was not valid JSON; Beacon kept it as `ui.json.bad` and wrote a new one. | Copy the values back from `ui.json.bad`. |
| Sessions are missing after a restart. | `state.json` could not be read; Beacon kept it as `state.json.bad` and started with no sessions. | Inspect `state.json.bad` and the `logs\core.log` file. |

Logs are in `%LOCALAPPDATA%\Beacon\logs` (`core.log` and `app.log`); **Settings > About > Open logs folder** opens it. The log level is `log_level` in `config.json`.
