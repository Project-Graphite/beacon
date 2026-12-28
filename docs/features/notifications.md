# Notifications

Beacon notifies the user with cards on the screen, sounds and the recent alerts list when a session needs attention. The cards come from [the shared notifications module](https://github.com/Project-Graphite/modules/tree/main/notifications), which Lattice, Duet and Slate use too, so they look the same and share one place on the screen. Beacon does not use Windows notifications.

## When a notification is raised

A notification is raised when a session enters one of these states while alerting (not snoozed, hidden, acknowledged or [in view](sessions.md#sessions-in-view)): `needs_permission`, `needs_answer`, `needs_plan_approval`, `needs_mcp_input`, `error`, `stalled`, and, if **Notify when finished** is on, `done`. An [unattended session](sessions.md#unattended-sessions) raises a notification only for the `needs_*` states.

| Behaviour | Detail |
| :--- | :--- |
| Batching | Alerts arriving within 2 seconds are combined. Several sessions give one notification, "N sessions need you" or "N sessions finished". |
| Sessions in view | A [session in view](sessions.md#sessions-in-view) raises no notification, sound, peek or away alert. Its alerts are raised when it leaves view while it still needs the user. |
| Body | The request or the latest activity, at most 120 characters. |
| Snooze | A snoozed session raises no notification. |
| Time on screen | Permission requests with buttons stay on screen until answered or closed. Other notifications close automatically, staying longer for longer messages. |
| Deferred | Notifications pause during presentations, while the PC is locked, or when the screen is off. They still appear when Windows Do Not Disturb is on. |

## Buttons

A notification for a single pending tool request has **Allow** and **Deny** buttons. Clicking the notification itself opens the panel. It has no buttons when:

- several requests are pending, or the request is a question, plan or MCP form;
- the command contains a word Beacon treats as risky (destructive commands, risky `git` subcommands, `mkfs`);
- an `Edit`, `Write` or `NotebookEdit` request targets a path outside the session's folder, or contains `..`.

## Sounds

**Sounds** (off by default) plays a sound when a session needs attention or finishes.

## Recent alerts

The panel keeps the 50 most recent alerts, in **Recent alerts**: sessions that needed the user, finished or failed, and usage warnings. The list is stored in `alerts.json`.

## Settings

| Setting | Effect |
| :--- | :--- |
| **Notifications** (`toasts_enabled`) | Turns notifications on or off. |
| **Notify when finished** (`toast_on_finished`) | Shows a notification when a session finishes. |
| **Notification position** | The corner or edge where notifications appear. You can also drag a notification to move it. |
| **Minimum duration** | From 2 to 15 seconds. Notifications with buttons stay at least 6 seconds, and longer messages stay longer. |
| **Over full-screen apps** | Shows notifications over full-screen games and videos. |
| **Sounds** (`sounds_enabled`) | Turns sounds on or off. |
| **Preview** | Shows the attention style on the overlay once. |

The place, the time and the full-screen setting are the same for every Graphite app on the PC and are kept in `%LOCALAPPDATA%\Graphite\notifications.json`.

`beacon notify "<message>" [--title <text>]` shows a notification through the running app and respects the **Notifications** setting. See [Command line](../reference/cli.md).
