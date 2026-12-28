# Overlay

The overlay is the always-available surface of Beacon: an edge tab or a pill that shows whether any session needs attention and opens the panel.

## Styles

| Style | Description |
| :--- | :--- |
| Edge tab (`tab`) | A thin strip on a screen edge. |
| Pill (`pill`) | A floating bar with one status icon per session (up to 10, then `+N`), a count of sessions that need attention and an arrow that opens the panel. Drag it anywhere to reposition. |

Both follow the Windows light or dark theme. The pill can have a solid background or none, in which case only the status icons float on the desktop.

## Visibility

**Show overlay** controls when the overlay is visible.

| Value | Behaviour |
| :--- | :--- |
| Always | Always stays visible on screen. |
| While sessions are active (default) | Shows while a session is working or needs attention, and hides when all sessions are idle. |
| Only when a session needs you | Hidden until a session needs attention. |
| Never | Tray icon only. |

With **Reveal on hover**, moving the pointer to the overlay's edge or corner shows it while hidden. The overlay hides behind full-screen windows.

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
| Pulse and label (default) | The overlay pulses and shows a label with the session name for **Label duration** (2 to 10 seconds). |

**Repeat pulse** repeats the pulse every 30, 60, 120 or 300 seconds until you open the panel, or turns off repeating when set to **Off**.

## Placement

**Display** chooses the display, **Never show on** lists displays that Beacon never uses, and **Position** chooses the edge (Left, Right, Top, Bottom) for the tab or the corner for the pill. Positions are remembered per display layout. **Size** is Small, Medium or Large, and **Idle opacity** (0.2 to 1) sets the opacity while nothing needs attention.

## Tray icon

The tray icon summarises the state of all sessions, shows a tooltip, and is tinted when Claude Code usage is near a limit. [Configuration](../configuration.md#tray-menu) lists what its menu holds.

## Startup and exit

**Start Beacon** chooses whether Beacon starts automatically when a session starts, when you sign in to Windows, or only when you open it manually. When started by a session, **Auto-close after** closes Beacon after 5, 15 or 60 minutes with no open sessions, or keeps it open when set to **Never**.
