# Command line

`beacon.exe` sits next to the app in `%LOCALAPPDATA%\Beacon\app`. Run it from that folder or by full path.

| Command | What it does |
|---|---|
| `beacon status [--watch] [--json] [--all]` | Lists sessions and pending requests |
| `beacon decide <id> allow` or `deny [--message <text>] [--stop]` | Answers a request |
| `beacon decide <id> answer "<question>=<label>" ...` | Answers a question |
| `beacon decide <id> always "<Tool(specifier)>" [--scope session\|local\|project\|user]` | Allows and saves a rule |
| `beacon prompt <session> "<text>"` | Queues a prompt or wakes the session with it |
| `beacon ack`, `dismiss`, `undismiss`, `jump`, `where` `<session>` | Acknowledge, hide, bring back, jump to or locate a session |
| `beacon snooze <session\|all> <minutes>` and `beacon unsnooze <session\|all>` | Snooze or end a snooze |
| `beacon usage [--refresh]` | Token use per session and your account limits |
| `beacon install` and `beacon uninstall [--provider claude\|codex\|antigravity] [--settings <path>] [--yes]` | Previews the hook changes; `--yes` applies them |
| `beacon doctor [--settings <path>]` | Checks the Claude Code hooks, the core and a helper round trip |
| `beacon daemon` and `beacon stop` | Runs or stops the core without the app |

`<session>` is a session ID or a unique prefix, including the provider prefix shown by `beacon status`. Hook commands default to Claude Code. Decisions and prompts are refused from inside a Claude session, so a session cannot approve its own requests.
