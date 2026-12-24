# History and usage

Beacon records ended sessions, aggregates time and usage statistics, and reads Claude Code usage and limits per account.

## History

Ended sessions are appended to `history.jsonl` in the Beacon home folder, which is trimmed at 2 MiB. Up to 5000 rows are loaded. Each row holds the session identifier, provider, title, account, project, folder, branch, start and end times, working and waiting time, tokens, cost and an excerpt of at most 200 characters of the last message. The history view groups rows by day and has a search field.

## Statistics

The statistics view totals the sessions that ended in the last 7 or 30 days: session count, working time, time spent waiting on the user, tokens and cost, per day and per project.

## Session usage

`beacon usage` shows, per Claude Code session, the model, context tokens, input and output tokens, cache writes and reads, subagent tokens and cost. Usage is read from the session transcript after the `Stop`, `SubagentStop`, `PostToolBatch` and `SessionEnd` events.

## Account usage and limits

Claude Code stores the plan limits of the 5-hour and 7-day windows in each account's `.claude.json`; Beacon reads them from there. The panel header shows a usage ring, and **Settings > Accounts** shows each account with its usage.

Selecting the usage ring in the header, **Refresh** in **Settings > Accounts** or `beacon usage --refresh` asks for a new reading by running one `claude -p --model haiku` request with hooks disabled and no session persistence. It spends a small request on the account and has a timeout of 60 seconds. Beacon makes no other network connections of its own, apart from [away alerts](away-alerts.md) and **Check for updates** in **Settings > About**.

## Usage warnings

When a window reaches 80 percent of its limit, Beacon raises a warning ("Approaching the limit"); at 95 percent, a critical warning ("Almost at the limit"). Each crossing raises a notification, when notifications are on, and an entry in **Recent alerts**. The tray icon is tinted by the highest level.

## Accounts

**Settings > Accounts** lists detected Claude Code configuration folders and accounts added manually (**Add folder**). Accounts that share one `settings.json` are shown as sharing it. See [Supported apps](supported-apps.md#claude-code-accounts).
