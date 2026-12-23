# Installation

This page covers installing Beacon on Windows, connecting it to Claude Code, Codex, Antigravity and GitHub Copilot, verifying the installation and removing it.

## Requirements

| Component | Version |
| :--- | :--- |
| Windows | 11 |
| Claude Code | 2.1.328 or later |
| Codex, Antigravity, GitHub Copilot | A version that supports local lifecycle hooks |

At least one supported app is required for Beacon to show sessions. Administrator rights are not required.

## Install with the installer

1. Download `Beacon-<version>-setup.exe` from the [releases page](https://github.com/Project-Graphite/beacon/releases).
2. Optional: compare the file hash with its line in `SHA256SUMS.txt`.

   ```powershell
   Get-FileHash .\Beacon-<version>-setup.exe
   ```

3. Run the installer. It installs for the current user only. The installer is not code-signed, so Windows SmartScreen can warn: choose **More info**, then **Run anyway**.
4. To connect Claude Code, answer **Yes** to *Connect Beacon to Claude Code now?*. Beacon adds its hooks to `%USERPROFILE%\.claude\settings.json` (or `settings.json` in `CLAUDE_CONFIG_DIR`) and keeps a backup.
5. To connect Codex, Antigravity or GitHub Copilot, open **Settings > Session integrations**, choose the app, select **Install**, review the changes and select **Apply**. In Codex, run `/hooks` to review and trust Beacon's commands.
6. Start a new session in a connected app.

Beacon installs into `%LOCALAPPDATA%\Beacon\app` and starts in the tray. `beacon.exe` is not added to `PATH`.

A silent install (`Beacon-<version>-setup.exe /S`) connects Claude Code without asking.

## Install the portable zip

The release also provides `beacon-<version>-windows-x64.zip`, which contains `beacon.exe`, `beacon-app.exe` and `beacon-hook.exe`.

1. Extract the zip and keep the three executables in one folder.
2. Connect Claude Code.

   ```powershell
   .\beacon.exe install --yes
   ```

3. Start `beacon-app.exe`.
4. Connect other apps from **Settings > Session integrations**, or with `beacon install --provider <name> --yes`.

Without `--yes`, `beacon install` prints the planned changes and applies nothing.

## Verify the installation

```powershell
beacon.exe doctor
```

`doctor` checks the helper copy, the hook entries in the Claude Code settings file, `disableAllHooks`, managed policy files, whether the core is reachable, a round trip through the helper, and whether `claude.exe` is on `PATH`. Each line starts with `ok`, `warn` or `fail`; the command reports failure when any line is `fail`.

`beacon.exe status` lists the sessions the core knows about. See [Command line](reference/cli.md).

## Update

Run the new installer over the existing installation. The installer stops the running core and app, replaces the files, repeats the *Connect Beacon to Claude Code now?* question, and refreshes the hooks of Codex, Antigravity and GitHub Copilot when their helper is already installed.

## Uninstall

Use **Settings > Apps > Installed apps > Beacon > Uninstall**. The uninstaller removes Beacon's hooks from every connected app and Claude Code account, its startup entry and its notification registration, and, if the user chooses, deletes `%LOCALAPPDATA%\Beacon` and the panel's browser data in `%LOCALAPPDATA%\com.project-graphite.beacon`. When a hook cannot be removed, the uninstaller keeps the data and the hook backups.

[Lattice](https://github.com/Project-Graphite/lattice) uses the same hooks and the same folder. While Lattice is installed, the uninstaller leaves both in place, and Lattice's settings disconnect an agent.

For a portable installation, run `beacon.exe uninstall --all --yes` before deleting the files.
