# Connecting another program

This page describes the connection that other programs on the same PC can use to follow Beacon's sessions and answer their requests. [Duet](https://github.com/Project-Graphite/duet), [Lattice](https://github.com/Project-Graphite/lattice), [Slate](https://github.com/Project-Graphite/slate) and `beacon.exe` itself use it.

To report sessions of an agent Beacon does not know, use [`beacon track`](cli.md#beacon-track) instead; it needs no connection of its own.

## Is Beacon there?

Everything is found through Beacon's home folder: `BEACON_HOME` when it is set, otherwise `%LOCALAPPDATA%\Beacon`.

| Question | How to tell |
| :--- | :--- |
| Is an agent connected? | Check whether `bin\beacon-hook.exe` (Claude Code) or `bin\<provider>\beacon-hook.exe` exists in the home folder. The folder alone is not enough, because it can remain after Beacon is uninstalled. |
| Is Beacon running? | Try opening the pipe named in `endpoint`. The file alone is not enough, because it remains after Beacon stops. |

Beacon runs as the Beacon app, as `beacon daemon`, or inside Lattice. All three answer the same way, and one runs at a time for each home folder.

## Opening the connection

`endpoint` is a text file with one value on each line. It is written each time Beacon starts, so read it again before every connection.

| Line | Value |
| :--- | :--- |
| 1 | Name of the pipe, such as `\\.\pipe\beacon-1f0c...`. |
| 2 | Token: 64 hexadecimal characters. |
| 3 | [Version of the connection](#version), a whole number. Beacon 0.2.3 and earlier do not write it, which means version `1`. |

Ignore any line after those.

1. Open the pipe for reading and writing. When it is busy, wait for it and try again.
2. Send the 4 characters `BCC1` followed by the 64 characters of the token, with nothing between or after them. Beacon closes the connection when the token is wrong or takes longer than 5 seconds.
3. Send one request on each line and read one reply on each line. Both are JSON in UTF-8 and end with a line feed. A request can be up to 16 MiB long.

The pipe opens only for the Windows user who runs Beacon. Keep the token out of logs.

### Example

This PowerShell script prints the title and state of every session.

```powershell
$beacon = if ($env:BEACON_HOME) { $env:BEACON_HOME } else { "$env:LOCALAPPDATA\Beacon" }
$name, $token = Get-Content "$beacon\endpoint" -TotalCount 2
$pipe = New-Object IO.Pipes.NamedPipeClientStream '.', $name.Substring(9), 'InOut'
$pipe.Connect(2000)
$utf8 = New-Object Text.UTF8Encoding $false
$bytes = $utf8.GetBytes("BCC1$token" + '{"op":"snapshot"}' + "`n")
$pipe.Write($bytes, 0, $bytes.Length)
$reply = (New-Object IO.StreamReader $pipe, $utf8).ReadLine() | ConvertFrom-Json
$reply.snapshot.sessions | Select-Object state, display_title
$pipe.Dispose()
```

## Requests

A request is an object with its name in `op`.

| `op` | Fields | Effect |
| :--- | :--- | :--- |
| `snapshot` | none | Replies with the current `snapshot`. |
| `subscribe` | none | Replies with a `snapshot` now and another after every change, until the connection closes. See [Following changes](#following-changes). |
| `detail` | `session_id` | Replies with `detail`. See [Details of a session](#details-of-a-session). |
| `ended` | none | Replies with `ended`: every ended session Beacon still holds, newest first. |
| `history` | `limit` (up to 5000) | Replies with `history`: past sessions, newest first. |
| `decide` | `id`, `decision` | Answers a waiting request. See [Decisions](#decisions). |
| `queue_prompt` | `session_id`, `text` (up to 16 000 characters) | Sends a prompt to a Claude Code session. Replies with `prompt_path`: `at_turn_end` when queued, or `wake` when it woke the session. Fails if Beacon cannot reach the session. |
| `cancel_prompt` | `id` | Removes a queued prompt. |
| `acknowledge` | `session_id` | Marks a session as seen, which clears its alert. |
| `acknowledge_finished` | none | Acknowledges every finished session. |
| `dismiss`, `undismiss` | `session_id` | Hides a session, or brings it back. |
| `snooze` | `session_id` or `null` for all, `minutes` | Silences alerts. |
| `unsnooze` | `session_id` or `null` for the global snooze | Ends a snooze. |
| `notify` | `message`, optional `title` | Shows a notification. Fails when no app is following Beacon. |

The other requests (`reconcile`, `refresh_usage`, `set_config` and `shutdown`) are Beacon's own housekeeping. They can change without a new version, so do not use them.

Every reply has `ok`. When it is `false`, `error` holds a sentence for the user. A request Beacon does not know fails this way and the connection stays open.

```json
{"op":"acknowledge","session_id":"5f0c"}
{"ok":false,"error":"no session 5f0c"}
```

`decide` and `queue_prompt` are refused when the calling program was started from inside a Claude Code session, so that an agent cannot answer its own requests.

### Following changes

After `subscribe`, the connection becomes read-only; open a second connection for other requests. Each line is a full snapshot rather than a diff, so the latest line is always complete. Updates arrive at least 250 ms apart, except when a session starts or stops needing attention, which is sent immediately. `notices` appears beside `snapshot` when `notify` was used, each with an `id`, `title` (or `null`) and `message`.

When the connection closes, Beacon has stopped. Another one may start with a new pipe, so read `endpoint` again and reconnect.

### Decisions

`decision` is an object with its kind in `type`.

| `type` | Fields | Effect |
| :--- | :--- | :--- |
| `allow` | none | Allows the tool call, or approves the plan. |
| `allow_with_input` | `input` | Allows the call with these arguments in place of the original ones. |
| `allow_always` | `permissions` | Allows the call and saves Claude Code permission rules, in the format of `permission_suggestions`. |
| `answer` | `answers` | Answers a question: an object with the text of each question as the name and the chosen label as the value. |
| `deny` | optional `message` | Denies the call. The message goes to the session. |
| `deny_and_stop` | optional `message` | Denies the call and stops the turn. |

A question accepts only `answer`, `deny` and `deny_and_stop`; anything else accepts everything but `answer`. A request that was answered elsewhere or has expired fails.

## What a snapshot holds

| Field | Value |
| :--- | :--- |
| `sessions` | Every open session and the 5 that ended last. |
| `pending` | Requests that wait for an answer. |
| `resolved` | Requests answered recently, with `id`, `session_id`, `tool_name`, `resolution` (`decided`, `allowed_in_session`, `denied_in_session` or `expired`) and `resolved_ms`. |
| `ended_count` | How many ended sessions `ended` would return, without hidden ones. |
| `snoozed_until_ms` | End of the global snooze, or `null`. |

Fields that end in `_ms` are milliseconds since 1 January 1970 UTC, except durations.

### Sessions

Only the fields in bold are always present. The others are left out when they are empty, unknown or `false`.

| Field | Value |
| :--- | :--- |
| **`session_id`** | Identifier to use in requests. Claude Code sessions use the agent's own identifier. The others put a prefix before it: `codex:`, `antigravity:`, `copilot:`, or `agent:<name>:` for an agent reported with `beacon track`. |
| **`provider`** | `claude`, `codex`, `antigravity`, `copilot`, or `external` for a tracked agent. |
| **`state`** | One of the [session states](../features/sessions.md#states). |
| **`display_title`** | Title to show. |
| **`last_event_ms`** | When Beacon last heard from the session. |
| **`tasks_created`**, **`tasks_completed`** | Progress of the session's task list. |
| `project`, `branch`, `cwd` | Name of the project, Git branch and working folder. |
| `model` | Model the session uses. |
| `account` | Name of the Claude Code account. |
| `transcript_path` | The agent's own record of the conversation. |
| `activity` | What the session is doing now, in a few words. |
| `last_message_preview`, `last_error` | Start of the last answer, and the error that stopped the turn. |
| `turn_started_ms`, `turn_ended_ms`, `ended_ms` | When the last turn started and ended, and when the session closed. |
| `attended` | `false` for a [headless or delegated run](../features/sessions.md#unattended-sessions). |
| `attention` | `true` while the session has something for the user. |
| `alerting` | `true` while Beacon alerts for it: `attention`, without the sessions that are hidden, snoozed or in view. |
| `in_view` | `true` while the user is [looking at the session](../features/sessions.md#sessions-in-view), so a program can hold its own notification. |
| `can_wake` | `true` when `queue_prompt` can wake the session now. |
| `dismissed`, `snoozed_until_ms` | Whether it is hidden, and until when it is snoozed. |

Beacon sends more fields than these. The ones not listed here belong to its own panel and can change without a new version.

### Waiting requests

| Field | Value |
| :--- | :--- |
| `id` | Number to use in `decide`. |
| `session_id` | Session that waits. |
| `kind` | `tool`, `question` or `plan`. |
| `tool_name` | Tool the agent wants to use. |
| `preview` | The command, path or subject in one line, with [secrets masked](../features/requests.md#secrets). |
| `tool_input` | The tool's arguments exactly as the agent sent them. **Secrets in it are not masked.** Questions are in `tool_input.questions`. |
| `plan` | Text of the plan, for a `plan`. |
| `permission_suggestions` | Rules Claude Code suggests for `allow_always`. |
| `cwd` | Folder the agent works in, or `null`. |
| `created_ms`, `expires_ms` | When it was asked, and when it can no longer be answered. |

### Details of a session

`detail` holds what `snapshot` leaves out for one session.

| Field | Value |
| :--- | :--- |
| `steps` | What the agent did, oldest first, each with `id`, `t_ms`, `kind` (such as `read`, `edit`, `run` or `search`), `label`, `status` (`running`, `done`, `failed` or `stopped`) and `duration_ms` (`null` while it runs). |
| `tasks` | The session's task list, each with `id`, `subject` and `done`. |
| `timeline` | The events Beacon received, each with `t_ms`, `event` and `label`. |
| `last_message` | The agent's last answer, or `null`. |

## Version

The version covers everything on this page. It goes up only when something here is removed or changes its meaning.

- Beacon can add requests, fields, providers and kinds of activity at any time without a new version. Ignore a field you do not know, and show a session from a provider you do not know like any other.
- When line 3 of `endpoint` is higher than the version you were written for, tell the user that your program needs an update instead of guessing.

| Version | Beacon | Change |
| :--- | :--- | :--- |
| 1 | Every release so far | First version. |
