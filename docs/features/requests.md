# Requests

A request is a hook event on which a Claude Code session waits for a decision: a permission request for a tool, a question, a plan approval or an MCP input form.

Requests are available for Claude Code sessions only. Beacon holds the hook until the user answers; the hook timeout for `PermissionRequest` and `Elicitation` is 3600 seconds. When Beacon is not running, the helper exits at once and Claude Code asks in its own window.

## Permission requests

| Action | Effect |
| :--- | :--- |
| **Allow** | Allows the tool call once. |
| **Deny** | Denies the tool call. |
| **Deny with message** | Denies the tool call and sends the typed message to the session. |
| **Deny and stop Claude** (under **More**) | Denies the tool call and stops the session's turn. |
| **Always allow...** | Allows the call and saves an ordinary Claude Code permission rule. |

**Always allow...** offers a rule in the form `Tool` or `Tool(specifier)` and a destination: **This session**, **This project, only me** (`localSettings`), **This project, shared** (`projectSettings`) or **All my projects** (`userSettings`). Beacon keeps no permission rules of its own; the rules live in Claude Code's settings.

A request is flagged as destructive when the command or path looks destructive, for example deleting files, writing outside the project folder, or downloading and running a script. **Allow** then needs a second press (**Press again to allow**).

## Secrets

Beacon masks secrets where it first stores request text, including request previews, titles, activity lines, the last assistant message, MCP form messages and API errors. Masked values are keys, tokens and passwords by name, well-known token prefixes (for example `sk-`, `ghp_`, `github_pat_`, `AKIA`), JSON web tokens and PEM blocks. The panel keeps the arguments of a request masked until **Show unmasked** is selected.

## Questions

A question shows its options and **Other** for free text. The answer is sent as the chosen label for each question. From a terminal, `beacon decide <id> answer "<question>=<label>"` does the same.

## Plans

A plan request offers **Approve plan**, **Keep planning** and **Reject with feedback**.

## MCP input forms

An MCP input form (`needs_mcp_input`) is shown with its message, and is answered in the session's own window. Beacon does not fill in MCP forms.

## Request queue

When several requests are pending, one is active; `Tab` and `Shift+Tab` cycle through them. Keys and buttons are ignored for 0.4 seconds after the active request changes so you cannot accidentally answer a new request that just appeared. See [Keyboard shortcuts](../reference/keyboard-shortcuts.md).

## Unattended runs

A permission request from an unattended run (`CLAUDE_CODE_SESSION_ATTENDED=0`, as in `claude -p`) is passed straight through without waiting, unless **Settings > Behaviour > Answer headless runs** (`answer_unattended`) is on.

## Safeguards

- `beacon decide` and `beacon prompt` are refused when run from inside a Claude Code session, so that a session cannot approve its own requests.
- Requests are answered through the core, which sends the decision back to the waiting helper; the answer reaches only the request it was made for.
