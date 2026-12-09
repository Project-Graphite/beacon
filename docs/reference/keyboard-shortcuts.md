# Keyboard shortcuts

This page lists the keys the Beacon panel responds to.

Single-letter keys act only when no text field has focus and no modifier key is held. Keys that answer a request are ignored for 0.4 seconds after the marked request changes.

## Global

| Keys | Action |
| :--- | :--- |
| `Ctrl+Alt+Space` | Opens or closes the panel from anywhere. Changed under **Settings > Behaviour > Shortcut**. |
| `Esc` | Leaves a text field, closes the settings, alerts or history view, goes back from a session, clears the filter, or closes the panel, in that order. |

## Session list

| Keys | Action |
| :--- | :--- |
| `Up`, `Down` | Select the previous or next session. |
| `Enter` | Open the selected session. |
| `Ctrl+F`, or any printable character | Open the filter and start typing. |
| `A` | Acknowledge the selected session, when it can be acknowledged. |
| `S` | Snooze the selected session for 5 minutes, or end its snooze. |
| `Shift+S` | Snooze the selected session for 60 minutes. |
| `J` | Jump to the selected session's window. |
| `X` | Hide the selected session, when it has no pending request. |
| `/` | Open the session and focus its prompt box, for a Claude Code session that takes prompts. |

## Open session

| Keys | Action |
| :--- | :--- |
| `Left`, `Backspace` | Go back to the list. |
| `[`, `]` | Open the previous or next session in the list. |
| `/` | Focus the prompt box. |

## Marked request

When a session has a pending request, one request is marked. The keys below act on it, in the list and in the open session.

| Request | `A` | `D` | `M` |
| :--- | :--- | :--- | :--- |
| Permission request | Allow | Deny | Deny with message |
| Question | Submit the answer | Dismiss | none |
| Plan | Approve plan | Keep planning | Reject with feedback |

`Tab` and `Shift+Tab` mark the next or previous request when several are pending. For `A`, `D` and `M`, when the marked request is not fully visible the key scrolls it into view instead, and when its session is not open the key opens the session.
