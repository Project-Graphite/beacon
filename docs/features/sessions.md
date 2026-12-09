# Sessions

A session is one run of a connected app that Beacon tracks from its hook events, with a state, a title, a project, progress and recent activity.

## States

| State | Meaning |
| :--- | :--- |
| `starting` | The session started and no turn has run yet. |
| `working` | A turn is running. |
| `needs_permission` | A tool request waits for an answer. |
| `needs_answer` | A question waits for an answer. |
| `needs_plan_approval` | A plan waits for approval. |
| `needs_mcp_input` | An MCP server asks for input. |
| `done` | The turn finished. |
| `error` | The turn stopped with an API error. |
| `idle` | The session is open and not running a turn. |
| `stalled` | A working session showed no transcript growth and no event for the **Stalled after** time. |
| `ended` | The session closed. |

The four `needs_*` states need an answer. `needs_*`, `error`, `stalled` and `done` raise attention (an alert) unless the session is snoozed, hidden or acknowledged. An [unattended session](#unattended-sessions) raises attention only in the `needs_*` states.

## Panel groups

Sessions are grouped by state. Empty groups are not shown.

| Group | Contents |
| :--- | :--- |
| Needs you | Sessions that raise an alert. |
| Snoozed | Sessions that would raise an alert but are snoozed, individually or globally. |
| Working | `working` and `starting` sessions. |
| Idle | All other open sessions. |
| Background (N) | Open [unattended sessions](#unattended-sessions) that do not raise an alert. Folded by default. |
| Ended (N) | Closed sessions. Folded by default. |
| Hidden (N) | Sessions hidden with `X` or **Hide**. |

Group headers offer bulk actions: acknowledge all, or hide all finished sessions.

## Unattended sessions

A session is unattended when it runs headless (`claude -p`, which sets `CLAUDE_CODE_SESSION_ATTENDED=0`), or when the process that starts it sets `BEACON_UNATTENDED=1`, as a script or another agent does for a delegated job. `BEACON_UNATTENDED` works for every connected app.

An unattended session is listed under **Background** instead of the state groups. It stays off the overlay, the tray and the header counts, and raises no attention when it is `done`, `error` or `stalled`. It moves to **Needs you** only while it waits on a request, which happens only when **Answer headless runs** is on; otherwise its permission requests pass straight through.

## Session details

Selecting a session opens its view: the plan and task progress, the current step and command, recent activity, pending requests and the prompt box. Each row shows the provider, the account (Claude Code), the surface (`terminal`, `headless`, `desktop` or the editor name) and the project.

## Filtering

Typing in the list, or pressing `Ctrl+F`, opens a filter. A session matches when every word of the query appears in its title, provider, project, path, branch or account. Matches in the project, path, branch or account are shown beside the row.

## Snoozing

A snooze silences alerts for one session or for all sessions for a number of minutes. The panel and the tray menu offer 5 minutes, 15 minutes and 1 hour; `S` snoozes the selected session for 5 minutes and `Shift+S` for 60 minutes. `beacon snooze` accepts any positive number of minutes. A snoozed session stays visible in the **Snoozed** group.

## Jumping to a session

`J`, **Jump** and `beacon jump <session>` bring a Claude Code session's window to the front. Beacon identifies terminals (Windows Terminal, the console host), VS Code, VS Code Insiders, Cursor, Windsurf, Antigravity and the Claude desktop app. Jump is available for Claude Code sessions that have not ended.

## Acknowledging and hiding

- **Acknowledge** clears the attention of a finished session. A finished session is acknowledged automatically after **Clear finished after** (10 minutes by default).
- **Hide** (`X`) moves a session to **Hidden**. A session with a pending request cannot be hidden with `X`.

## How sessions end

- A Claude Code session ends on its `SessionEnd` event, or when it is missing from two consecutive reconciliations against `claude agents --json` (every 300 seconds by default).
- A Codex, Antigravity, GitHub Copilot or custom agent session ends on its end event, or after 30 minutes without an event while it is `starting`, `idle`, `done`, `error` or `stalled`.
- Ended sessions stay listed for 2 hours, at most 20 are kept, and the snapshot carries at most 5.
