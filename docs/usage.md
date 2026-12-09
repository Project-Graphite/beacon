# Using the panel

## The overlay

By default Beacon shows an edge tab, a 4 px strip on a screen edge. Hover to open the panel or click to keep it open. The other style is the pill: one mark per session (up to ten, then `+N`), a count of sessions that need you, and an arrow that opens the panel. Drag it to move it. Both follow the Windows light or dark theme and hide while a fullscreen window is in front.

**Show it** chooses when the overlay is on screen: Always, While sessions are active (the default), Only when a session needs you, or Never (tray icon only).

## The panel

Open it from the edge tab, the pill's arrow, the tray icon or the shortcut, `Ctrl+Alt+Space` by default (change it under **Settings > Behaviour > Shortcut**). Sessions are grouped by state. Select a row, or focus it and press `Enter`, for details.

## Answering requests

- **Allow**, **Deny** or **Deny with message**. **More** adds **Deny and stop Claude**.
- **Always allow...** saves an ordinary Claude Code permission rule for this session, this project or all your projects. Beacon keeps no rules of its own.
- Destructive-looking requests are flagged and need a second deliberate press.
- Secrets in a request stay masked until you press **Show unmasked**.
- Questions show their options plus **Other**. Plans offer **Approve plan**, **Keep planning** and **Reject with feedback**.

## Sending a prompt

| Session | What happens |
|---|---|
| Working or waiting on you | The prompt is queued and handed to Claude when the turn ends |
| Idle | Beacon wakes the session and Claude starts a new turn |
| Idle in VS Code, and it cannot be woken | The session opens in VS Code with the text in its prompt box and on your clipboard |
| Idle elsewhere, and it cannot be woken | The text goes to your clipboard and Beacon jumps to the window |

## Keyboard

| Where | Keys |
|---|---|
| The marked request | `A` allow, `D` deny, `M` deny with message, `Tab` next request |
| The list | `Up` `Down` select, `Enter` open, `S` snooze 5 minutes, `J` jump, `X` hide, `/` prompt, `Esc` close |

Keys and request buttons are ignored for 0.4 seconds after the marked request changes, so an answer cannot land on a request that just took another's place.

## Limits

Codex and Antigravity are monitored only. MCP input forms are shown but answered in the session window. Notifications have no action buttons.
