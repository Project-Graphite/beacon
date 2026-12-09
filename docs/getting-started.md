# Getting started

## Requirements

- Windows 11.
- At least one supported app: Claude Code (version 2.1.328 or later), Codex or Antigravity. Codex and Antigravity need versions that support local lifecycle hooks.

## Install

1. Download `Beacon-<version>-setup.exe` from the [releases page](https://github.com/Project-Graphite/beacon/releases). To check it, compare `Get-FileHash .\Beacon-<version>-setup.exe` with its line in `SHA256SUMS.txt`.
2. Run it. It installs for your user only, so no administrator rights are needed. The installer is not code-signed yet, so Windows SmartScreen may warn: choose **More info**, then **Run anyway**.
3. If you use Claude Code, answer **Yes** to *Connect Beacon to Claude Code now?* Beacon adds its hooks to `%USERPROFILE%\.claude\settings.json` (or the settings file in `CLAUDE_CONFIG_DIR`) and keeps a backup.
4. For Codex or Antigravity, open **Settings > Session integrations**, choose the app, select **Install**, review the changes and select **Apply**. In Codex, use `/hooks` to review and trust Beacon's commands.
5. Open a new session to start monitoring.

Beacon installs into `%LOCALAPPDATA%\Beacon\app` and starts in the tray. `beacon.exe` is not on your PATH. A silent install (`Beacon-<version>-setup.exe /S`) connects Claude Code without asking.

The portable zip holds the same three executables. Keep them together, start `beacon-app.exe` and connect your apps from **Settings > Session integrations**.

## Uninstall

Use **Settings > Apps > Installed apps > Beacon > Uninstall**. The uninstaller removes Beacon's hooks from connected apps, its startup entry and its notification registration, and, if you choose, its data folder.
