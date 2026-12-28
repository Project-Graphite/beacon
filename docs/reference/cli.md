# Command line

`beacon.exe` is the command line of Beacon: it lists sessions, answers requests, sends prompts, installs the hooks and checks the installation.

`beacon.exe` sits next to the app in `%LOCALAPPDATA%\Beacon\app` and is not on `PATH`; run it from that folder or by full path. Commands that talk to the core need the core running (the app, or `beacon daemon`). `beacon` with no arguments, `beacon help`, `beacon --help` and `beacon -h` print the usage text.

`<session>` is a session identifier or a unique prefix of it, including the provider prefix shown by `beacon status`. A prefix that matches several sessions is an error that lists them.

## Commands

| Command | Options | Description |
| :--- | :--- | :--- |
| `beacon status` | `--watch`, `--json`, `--all`, `--account <name>` | Lists sessions and pending requests. `--watch` redraws every second, `--json` prints the snapshot with secrets masked, `--all` includes hidden sessions, `--account` limits the list to one Claude Code account. |
| `beacon decide <id> allow` | none | Allows request `<id>`. |
| `beacon decide <id> deny` | `--message <text>`, `--stop` | Denies the request. `--message` sends text to the session; `--stop` also stops the turn. |
| `beacon decide <id> answer "<question>=<label>" ...` | one or more pairs | Answers a question request with the chosen label for each question. |
| `beacon decide <id> always "<rule>"` | `--scope session\|local\|project\|user` | Allows the request and saves a permission rule such as `Bash` or `Bash(npm test *)`. The scope defaults to `session`; `local`, `project` and `user` map to `localSettings`, `projectSettings` and `userSettings`. |
| `beacon prompt <session> "<text>"` | none | Queues a prompt for the end of the turn, or wakes an idle session with it. See [Prompts](../features/prompts.md). |
| `beacon ack <session>` | none | Acknowledges a session. |
| `beacon dismiss <session>` | none | Hides a session. |
| `beacon undismiss <session>` | none | Brings a hidden session back. |
| `beacon jump <session>` | none | Brings the session's window to the front. |
| `beacon where <session>` | none | Locates the session's window. |
| `beacon snooze <session\|all> <minutes>` | positive integer | Snoozes one session or all sessions. |
| `beacon unsnooze <session\|all>` | none | Ends a snooze. `all` clears the global snooze and keeps session snoozes. |
| `beacon wait <session>` | `--until done\|needs-you\|ended`, `--timeout <seconds>` | Blocks until the session reaches the state. See [beacon wait](#beacon-wait). |
| `beacon notify "<message>"` | `--title <text>` | Shows a notification through the running app. Fails when no app is running and respects the **Notifications** setting. |
| `beacon track <agent> <event>` | none | Reports a custom agent's event. See [beacon track](#beacon-track). |
| `beacon usage` | `--refresh` | Prints account limits and token use per session. `--refresh` asks Claude Code for a new reading. |
| `beacon install` | `--provider claude\|codex\|antigravity\|copilot`, `--settings <path>`, `--account <name>`, `--yes` | Previews the hook changes; `--yes` applies them. The provider defaults to `claude`. |
| `beacon install --connected` | `--yes` | Refreshes hooks for every already-connected app and Claude Code account without connecting new ones. |
| `beacon uninstall` | same as `install` | Previews hook removal; `--yes` applies it. |
| `beacon uninstall --all` | `--yes` | Previews or removes hooks for every connected app and Claude Code account. |
| `beacon doctor` | `--settings <path>`, `--account <name>` | Checks the hooks of every connected app, the core and a helper round trip. With an option, checks that Claude Code account only. |
| `beacon daemon` | none | Runs the core without the app. |
| `beacon stop` | none | Stops the core. |

`--settings` and `--account` apply to Claude Code only and cannot be combined. `beacon decide` and `beacon prompt` are refused when run from inside a Claude Code session.

## beacon wait

`beacon wait <session> [--timeout <seconds>] [--until done|needs-you|ended]` blocks until the session is in the requested state, and returns at once when it already is. Without `--timeout` it waits indefinitely.

| `--until` value | Reached when the session is |
| :--- | :--- |
| `done` (default) | `done` or `idle` |
| `needs-you` | waiting on a permission, question, plan or MCP input, or `stalled`, or in `error` |
| `ended` | `ended` |

| Exit code | Meaning |
| :--- | :--- |
| `0` | The state was reached. |
| `1` | An error, such as no running core or no matching session. |
| `2` | The timeout passed. |
| `3` | The session ended before it reached the state. |
| `4` | The turn stopped with an API error while waiting for `done`. |

## beacon track

`beacon track <agent> <event>` reads one JSON object from standard input and forwards it to the core through the helper.

| Item | Rule |
| :--- | :--- |
| `<agent>` | Lowercase agent identifier of letters, digits and hyphens, starting with a letter, at most 32 characters. `claude`, `codex`, `antigravity` and `copilot` are reserved. |
| `<event>` | `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `Stop`, `StopFailure`, `Interrupt` or `SessionEnd`. |
| Input | A JSON object with a string `session_id`, and optionally `cwd` and `model`. Use `prompt` with `UserPromptSubmit`, `tool_name` with tool events, `error` with `StopFailure` and `last_assistant_message` with `Stop`. |

```powershell
'{"session_id":"build-1","cwd":"C:\\work\\app"}' | beacon track my-agent SessionStart
```

## Exit codes

Commands exit with `0` on success and `1` on failure, with the error on standard error. `beacon doctor` exits with `1` when any check is `fail`. `beacon wait` uses the codes above.
