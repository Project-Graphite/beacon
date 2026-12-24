# Prompts

A prompt is text that the user sends to a Claude Code session from Beacon, from the prompt box of a session or with `beacon prompt`.

Prompts are available for Claude Code sessions that have not ended. For any other app, the error is "Send the prompt from the session's own app".

## Delivery paths

| Session | Path | Behaviour |
| :--- | :--- | :--- |
| Working or waiting on the user | At turn end | The prompt is queued and handed to Claude Code when the turn ends. |
| Idle, and Beacon can wake it | Wake | Beacon starts a new turn with the prompt. A session can be woken while its `StopWaiter` hook is registered with the core. |
| Idle in VS Code, and it cannot be woken | Prefill | The session opens in VS Code with the text in its prompt box and on the clipboard. |
| Idle elsewhere, and it cannot be woken | Copy and jump | The text goes to the clipboard and Beacon jumps to the session's window. |

`beacon prompt` supports the at-turn-end and wake paths only. For the other two, it returns an error that names the panel or `beacon jump` as the alternative.

## How a prompt arrives

On Windows, a prompt to a session in a terminal is typed into that terminal, on the at-turn-end and wake paths. Claude Code records it as a message from the user, so it can approve what the session asked for in its last message, and a prompt such as `/compact` runs the command. A draft in the prompt box is set aside with `Ctrl+S` first and is back after the prompt is sent.

In these cases the prompt arrives through the hook instead, as "The user sent this follow-up from Beacon", which Claude Code marks as automated:

- The session does not run in a terminal, such as one in the VS Code panel.
- The terminal does not show Claude Code's prompt box, for example because a menu or a request is open. Beacon never presses Enter there.
- The prompt starts with `!`, which would run it as a shell command.
- Beacon runs on Linux.

## Limits

| Limit | Value |
| :--- | :--- |
| Prompt length | 16 000 characters. An empty prompt is refused. |
| Prompts kept per session | 5 |
| Preview length | 120 characters, secrets masked |

## Prompt status

A prompt is `queued`, `delivered`, `acknowledged` or `failed`. A failed prompt carries a reason:

| Reason | Cause |
| :--- | :--- |
| The session ended before the turn finished. | The session ended with the prompt still queued. |
| The turn was interrupted before it finished. | The turn was interrupted. |
| Claude's hook went away before the prompt reached it. | The hook process exited before delivery. |

Queued prompts are stored in `state.json` and survive a restart of Beacon.
