# History and usage

Beacon records ended sessions, aggregates time and usage statistics, and reads Claude Code usage and limits per account.

## History

Ended sessions are saved to `history.jsonl` in the Beacon home folder (trimmed at 2 MiB; up to 5000 entries loaded). Each entry records session details (ID, provider, title, account, project, folder and branch), timing (start, end, working and waiting time), tokens, cost and a 200-character excerpt of the last message. The history view groups sessions by day and supports search.

## Statistics

The statistics view totals the sessions that ended in the last 7 or 30 days: session count, working time, time spent waiting on the user, tokens and cost, per day and per project.

## Session usage

`beacon usage` shows, per Claude Code session, the model, context tokens, input and output tokens, cache writes and reads, subagent tokens and cost. Usage is read from the session transcript after the `Stop`, `SubagentStop`, `PostToolBatch` and `SessionEnd` events.

## Account usage and limits

Claude Code stores the plan limits of the 5-hour and 7-day windows in each account's `.claude.json`; Beacon reads them from there. The panel header shows a usage ring, and **Settings > Accounts** shows each account with its usage.

Clicking the usage ring in the header, clicking **Refresh** in **Settings > Accounts**, or running `beacon usage --refresh` fetches current usage via one `claude -p --model haiku` request (hooks disabled, no session persistence, 60-second timeout). This uses a small Haiku request on that account. Beacon only connects to the network for usage refreshes, [away alerts](away-alerts.md) and **Check for updates**.

## Usage warnings

When a window reaches 80 percent of its limit, Beacon raises a warning ("Approaching the limit"); at 95 percent, a critical warning ("Almost at the limit"). Each crossing raises a notification, when notifications are on, and an entry in **Recent alerts**. The tray icon is tinted by the highest level.

## Accounts

**Settings > Accounts** lists detected Claude Code configuration folders and accounts added manually (**Add folder**). Accounts that share one `settings.json` are shown as sharing it. See [Supported apps](supported-apps.md#claude-code-accounts).
