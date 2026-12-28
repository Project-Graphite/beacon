# Installation

This page covers installing Beacon on Windows, connecting it to Claude Code, Codex, Antigravity and GitHub Copilot, verifying the installation and removing it.

## Requirements

| Component | Version |
| :--- | :--- |
| Windows | 11 |
| Claude Code | 2.1.328 or later |
| Codex, Antigravity, GitHub Copilot | A version that supports local lifecycle hooks |

Any one of these apps is enough; Beacon does not need Claude Code. Administrator rights are not required.

## Install with the installer

1. Download `Beacon-<version>-setup.exe` from the [releases page](https://github.com/Project-Graphite/beacon/releases).
2. Optional: compare the file hash with its line in `SHA256SUMS.txt`.

   ```powershell
   Get-FileHash .\Beacon-<version>-setup.exe
   ```

3. Run the installer. It installs for the current user only. The installer is not code-signed, so Windows SmartScreen can warn: choose **More info**, then **Run anyway**.
4. The installer lists the supported apps it finds on the PC and asks whether to connect Beacon to them. **Yes** adds Beacon's hooks to [each app's own file](configuration.md#folders-and-files) and keeps a backup. When it finds none, it asks nothing.
5. To connect an app later, or to see the changes first, open **Settings > Session integrations**, choose the app, select **Install**, review the changes and select **Apply**. In Codex, run `/hooks` to review and trust Beacon's commands.
6. Start a new session in a connected app.

Beacon installs into `%LOCALAPPDATA%\Beacon\app` and starts in the tray. `beacon.exe` is not added to `PATH`.

A silent install (`Beacon-<version>-setup.exe /S`) does not connect any apps. Connect them afterwards with `beacon.exe install --provider <name> --yes`.

## Install the portable zip

The release also provides `beacon-<version>-windows-x64.zip`, which contains `beacon.exe`, `beacon-app.exe` and `beacon-hook.exe`.

1. Extract the zip and keep the three executables in one folder.
2. Connect an app. `<name>` is `claude`, `codex`, `antigravity` or `copilot`.

   ```powershell
   .\beacon.exe install --provider <name> --yes
   ```

3. Start `beacon-app.exe`. Other apps can also be connected from **Settings > Session integrations**.

Without `--yes`, `beacon install` prints the planned changes and applies nothing.

## Verify the installation

```powershell
beacon.exe doctor
```

`doctor` checks the hooks of every connected app, whether the core is reachable and a round trip through the helper. For Claude Code it also checks the helper copy, `disableAllHooks`, managed policy files and whether `claude.exe` is on `PATH`. Each line starts with `ok`, `warn` or `fail`; the command reports failure when any line is `fail`.

`beacon.exe status` lists the sessions the core knows about. See [Command line](reference/cli.md).

## Update

**Settings > About > Check for updates** checks GitHub for the latest version and links to the download page. Beacon does not check automatically.

Run the new installer over the existing installation. The installer stops the running core and app, replaces the files, refreshes the hooks of every connected app and Claude Code account, and asks only about apps it finds that are not connected.

## Uninstall

Use **Settings > Apps > Installed apps > Beacon > Uninstall**. This removes Beacon's startup entry and hooks from every connected app and Claude Code account. You can also choose to delete `%LOCALAPPDATA%\Beacon` and the panel's browser data in `%LOCALAPPDATA%\com.project-graphite.beacon`. If a hook cannot be removed, Beacon keeps its data and hook backups.

[Lattice](https://github.com/Project-Graphite/lattice) shares the same hooks and data folder. While Lattice is installed, the uninstaller leaves both in place; you can disconnect agents from Lattice's settings.

For a portable installation, run `beacon.exe uninstall --all --yes` before deleting the files.
