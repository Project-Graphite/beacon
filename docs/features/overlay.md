# Overlay

The overlay is the always-available surface of Beacon: an edge tab or a pill that shows whether any session needs attention and opens the panel.

## Styles

| Style | Description |
| :--- | :--- |
| Edge tab (`tab`) | A thin strip on a screen edge. |
| Pill (`pill`) | A floating bar with one mark per session (up to 10, then `+N`), a count of sessions that need attention and an arrow that opens the panel. It is moved by dragging. |

Both follow the Windows light or dark theme. The pill can have a solid background or none, in which case only the session marks float on the desktop.

## Visibility

**Show it** sets when the overlay is on screen.

| Value | Behaviour |
| :--- | :--- |
| Always | Stays on its screen edge. |
| While sessions are active (default) | Shows while a session is working or needs attention, and hides when all sessions are idle. |
| Only when a session needs you | Hidden until a session waits on the user. |
| Never | Tray icon only. |

With **Reveal on hover**, resting the pointer on the overlay's spot or screen edge brings a hidden overlay back. The overlay yields to a fullscreen window in front of it.

## Opening the panel

The panel opens from:

- the edge tab or the pill's arrow, on hover (**Open panel on hover**, on by default for the tab) or on click;
- the tray icon (**Open Beacon**);
- the shortcut `Ctrl+Alt+Space`, changed under **Settings > Behaviour > Shortcut**.

**Pin panel during activity** opens the panel without taking focus while a session is working or needs attention, and keeps it open for 5 seconds after work stops.

## Attention

When a session needs the user, the overlay shows the **Attention** style:

| Style | Behaviour |
| :--- | :--- |
| Colour only | The overlay changes colour. |
| Pulse | The overlay pulses. |
| Pulse and label (default) | The overlay pulses and a label names the session for **Label stays for** (2 to 10 seconds). |

**Remind me** repeats the pulse every 30, 60, 120 or 300 seconds until the panel is opened, or never when set to Off.

## Placement

**Display** chooses the display, **Never show on** lists displays that Beacon never uses, and **Position** chooses the edge (Left, Right, Top, Bottom) for the tab or the corner for the pill. Positions are remembered per display layout. **Size** is Small, Medium or Large, and **Idle opacity** (0.2 to 1) sets the opacity while nothing needs attention.

## Tray icon

The tray icon summarises the state of all sessions, shows a tooltip, and is tinted when Claude Code usage is near a limit. Its menu mirrors the overlay settings; see [Configuration](../configuration.md#tray-menu).

## Startup and exit

**Start Beacon** chooses between starting when a connected app starts a session (the helper launches the app), starting at Windows sign-in, or starting only when opened. When a session launched the app, **Close when unused for** quits Beacon after 5, 15 or 60 minutes without a live session, or never.
