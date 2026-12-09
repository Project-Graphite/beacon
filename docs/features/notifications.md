# Notifications

Beacon notifies the user with Windows toast notifications, sounds and the recent alerts list when a session needs attention.

## When a notification is raised

A notification is raised when a session enters one of these states while it is alerting (not snoozed, hidden or acknowledged): `needs_permission`, `needs_answer`, `needs_plan_approval`, `needs_mcp_input`, `error`, `stalled`, and, if **Also when finished** is on, `done`. An [unattended session](sessions.md#unattended-sessions) raises a notification only for the `needs_*` states.

| Behaviour | Detail |
| :--- | :--- |
| Batching | Alerts arriving within 2 seconds are combined. Several sessions give one toast, "N sessions need you" or "N sessions finished". |
| Focused sessions | A session whose window is in focus is left out of the toast. |
| Body | The request or the latest activity, at most 120 characters. |
| Snooze | A snoozed session raises no toast. |

## Toast buttons

A toast for a single pending tool request has **Allow** and **Deny** buttons. Selecting the toast body opens the panel. A toast has no buttons when:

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
| **Notifications** (`toasts_enabled`) | Turns toasts on or off. |
| **Also when finished** (`toast_on_finished`) | Adds a toast when a session finishes. |
| **Sounds** (`sounds_enabled`) | Turns sounds on or off. |
| **Preview** | Shows the attention style on the overlay once. |

`beacon notify "<message>" [--title <text>]` shows a Beacon toast through the running app and respects the **Notifications** setting. See [Command line](../reference/cli.md).
