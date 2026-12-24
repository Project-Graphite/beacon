# Hook events

This page lists the hook entries Beacon registers in a Claude Code `settings.json` and how each is configured.

Each entry is a command hook that runs `beacon-hook.exe` (the copy in `%LOCALAPPDATA%\Beacon\bin`) with the event name as its argument. `beacon install` writes 22 entries; entries that Beacon owns are recognised by the helper's file name, and other hooks in the file are left untouched.

## Configuration shapes

| Shape | Setting | Behaviour |
| :--- | :--- | :--- |
| Async | `async: true` | Claude Code does not wait for the helper. |
| Blocking with timeout | `timeout: <seconds>` | Claude Code waits for the helper's output, up to the timeout. |
| Blocking, default timeout | none | Claude Code waits for the helper with its default timeout. |
| Rewake | `asyncRewake: true`, `timeout: 86400` | Runs in the background and wakes the session when the helper exits with code 2. |

## Registered entries

| Event | Shape | Purpose |
| :--- | :--- | :--- |
| `PermissionRequest` | Blocking, 3600 seconds | Holds a tool permission request for the user's decision. |
| `Elicitation` | Blocking, 3600 seconds | Holds an MCP input request. |
| `Stop` | Blocking, 10 seconds | Types a queued prompt when a turn ends, or adds it as follow-up context. |
| `StopWaiter` (registered under `Stop`) | Rewake, 86 400 seconds | Waits for a prompt to an idle session and types it, or wakes the session with it. |
| `SessionEnd`, `StopFailure` | Blocking, default timeout | Records the end of a session or a failed turn. |
| `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `PostToolBatch`, `Notification`, `SubagentStart`, `SubagentStop`, `TaskCreated`, `TaskCompleted`, `PreCompact`, `PostCompact`, `CwdChanged`, `PostModelSwitch`, `ElicitationResult` | Async | Observation of the session's state, progress and activity. |

Codex, Antigravity and GitHub Copilot use shorter event lists; see [Supported apps](../features/supported-apps.md#hook-events).

## Preconditions

| Condition | Effect |
| :--- | :--- |
| `disableAllHooks` is `true` in the settings | No hook runs. `beacon doctor` reports `fail`. |
| A managed settings file in `C:\Program Files\ClaudeCode` sets `allowManagedHooksOnly` | Beacon's hooks do not run. `beacon doctor` reports it. A registry-delivered managed policy is not checked. |
