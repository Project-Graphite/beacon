# Away alerts

Away alerts send a push notification through ntfy or a webhook when a session needs you while you are away from your PC.

## Conditions

Beacon considers you away when the PC has been idle for the **Away after** time (1, 2, 5, 10, 15 or 30 minutes; default 5) or the screen is locked.

An alert is queued when a session enters a `needs_*` or `stalled` state (or when a [session in view](sessions.md#sessions-in-view) leaves view while still waiting). It sends only if you are away and the session is still waiting in that state, subject to these limits:

| Timing | Value |
| :--- | :--- |
| Coalescing | Alerts that arrive together are combined for 5 seconds into one push. |
| Minimum gap | At least 30 seconds between two pushes. |
| Detail length | 160 characters per session. |

## Services

| Service | Request |
| :--- | :--- |
| ntfy | A JSON `POST` to the server base URL with the topic taken from the last segment of the configured URL, `priority` 4 and the tag `bell`. |
| Webhook | A JSON `POST` to the configured URL. |

The webhook body has this shape:

```json
{
  "event": "needs_you",
  "title": "project needs permission",
  "message": "session title\ndetail",
  "sent_at_ms": 0,
  "sessions": [
    {
      "session_id": "",
      "project": null,
      "title": "",
      "needs": "needs permission",
      "detail": ""
    }
  ]
}
```

When a token is set, the request carries `Authorization: Bearer <token>`. Beacon sends the request through `curl.exe` in the Windows `System32` folder, with a connection timeout of 10 seconds and a total timeout of 20 seconds. Errors written to the log have the token and the URL replaced by `***`.

## Settings

Configured under **Settings > Away alerts**; stored in `away.json` (see [Configuration](../configuration.md#away-alerts-settings)).

| Label | Description |
| :--- | :--- |
| **Push when away** | Turns the feature on. Requires a URL. |
| **Service** | ntfy or Webhook. |
| **URL** | Must start with `http://` or `https://`. For ntfy, the full topic URL. |
| **Token** | Optional bearer token. Stored on this PC and never shown again. |
| **Away after** | Idle time that counts as away. A locked screen always counts. |
| **Test** | Sends a test alert using the saved settings. |
