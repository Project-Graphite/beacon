# Notifications

Beacon notifies the user with cards on the screen, sounds and the recent alerts list when a session needs attention. The cards come from [the shared notifications module](https://github.com/Project-Graphite/modules/tree/main/notifications), which Lattice, Duet and Slate use too, so they look the same and share one place on the screen. Beacon does not use Windows notifications.

## When a notification is raised

A notification is raised when a session enters one of these states while it is alerting (not snoozed, hidden, acknowledged or [in view](sessions.md#sessions-in-view)): `needs_permission`, `needs_answer`, `needs_plan_approval`, `needs_mcp_input`, `error`, `stalled`, and, if **Also when finished** is on, `done`. An [unattended session](sessions.md#unattended-sessions) raises a notification only for the `needs_*` states.

| Behaviour | Detail |
| :--- | :--- |
| Batching | Alerts arriving within 2 seconds are combined. Several sessions give one notification, "N sessions need you" or "N sessions finished". |
| Sessions in view | A [session in view](sessions.md#sessions-in-view) raises no notification, sound, peek or away alert. Its alerts are raised when it leaves view while it still needs the user. |
| Body | The request or the latest activity, at most 120 characters. |
| Snooze | A snoozed session raises no notification. |
| Time on screen | A permission request with buttons stays until it is answered, here or anywhere else, or closed. Any other notification goes away by itself, and later the longer its text is. |
| Waiting | Notifications wait during a presentation, while the PC is locked and while its screen is off. They show while Windows' Do Not Disturb is on. |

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
| **Also when finished** (`toast_on_finished`) | Adds a notification when a session finishes. |
| **Notifications show at** | The corner or edge they appear at. Dragging a notification moves them too. |
| **They stay at least** | From 2 to 15 seconds. One you can press stays 6 seconds or more, and longer the more text it has. |
| **Over full-screen games** | Shows notifications over full-screen games and videos. |
| **Sounds** (`sounds_enabled`) | Turns sounds on or off. |
| **Preview** | Shows the attention style on the overlay once. |

The place, the time and the full-screen setting are the same for every Graphite app on the PC and are kept in `%LOCALAPPDATA%\Graphite\notifications.json`.

`beacon notify "<message>" [--title <text>]` shows a notification through the running app and respects the **Notifications** setting. See [Command line](../reference/cli.md).
