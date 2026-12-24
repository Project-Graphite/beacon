# Development

This page describes the repository layout, the commands to build and test Beacon, the CI checks and how a release is produced.

## Requirements

| Component | Version |
| :--- | :--- |
| Windows | 11 |
| Rust | 1.100 or later (edition 2024) |
| Node.js | 22.18 or later with npm (CI uses Node 24) |
| Visual Studio Build Tools | C++ workload |

## Repository layout

| Path | Purpose |
| :--- | :--- |
| `crates/protocol` | `beacon-protocol`: the wire format. |
| `crates/hook` | `beacon-hook`: `beacon-hook.exe`, the helper that connected apps run for each hook event. |
| `crates/core` | `beacon-core`: session registry, state machine, decision broker, pipe server, history, accounts and usage. |
| `crates/cli` | `beacon-cli`: `beacon.exe`, the command line, hook installers and doctor. |
| `app/` | The panel: React, TypeScript, Tailwind CSS and Vite. `app/preview` holds the browser preview with sample sessions. |
| `app/src-tauri/` | `beacon-app`: `beacon-app.exe`, the Tauri host with the tray, overlay, notifications, away alerts, settings and the installer definition (`installer\hooks.nsh`). |
| `fixtures/hook-payloads` | Sanitised hook payloads used by the tests. |
| `scripts/release.ps1` | Builds the installer, the portable zip and `SHA256SUMS.txt`. |
| `.github/workflows/quality.yml` | The CI workflow. |
| `docs/` | This documentation. |

## Commands

Run the commands from the repository root unless a folder is given.

| Command | Description |
| :--- | :--- |
| `npm install` (in `app`) | Installs the panel's packages. |
| `npx tauri build --no-bundle -- --profile fast` (in `app`) | Builds `beacon-app.exe` without an installer, with the `fast` profile. |
| `cargo build --profile fast -p beacon-cli -p beacon-hook` | Builds `beacon.exe` and `beacon-hook.exe`. |
| `npm run dev` (in `app`) | Starts the Vite development server. |
| `npm run preview:panel` (in `app`) | Opens the panel in a browser with sample sessions. |
| `npm run build` (in `app`) | Type-checks the panel (`tsc --noEmit`) and builds it with Vite. |
| `cargo fmt --all -- --check` | Checks Rust formatting. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Lints the workspace; warnings fail. |
| `cargo test -p <crate>` | Runs the tests of one crate: `beacon-protocol`, `beacon-hook`, `beacon-core`, `beacon-cli` or `beacon-app`. |
| `npm --prefix app test` | Runs the panel's unit tests (`node --test src/lib/*.test.ts`). |
| `.\scripts\release.ps1` | Builds the release artefacts into `dist\`. |

The `fast` profile inherits `release` with `opt-level = 1`, no link-time optimisation and 16 code-generation units. Binaries land in `target\fast\`.

## Tests

Point Beacon's, Claude Code's and WebView2's folders at temporary ones so that the real profile is untouched.

```powershell
$env:BEACON_HOME = "$env:TEMP\beacon-test\home"
$env:CLAUDE_CONFIG_DIR = "$env:TEMP\beacon-test\claude"
$env:WEBVIEW2_USER_DATA_FOLDER = "$env:TEMP\beacon-test\webview"
cargo test -p beacon-core
npm --prefix app test
```

Tests live beside the code (`#[cfg(test)]` modules and `*.test.ts` files) and in `crates/core/tests`, `crates/cli/tests` and `crates/hook/tests`.

## Linux

`beacon-protocol`, `beacon-core`, `beacon-cli` and `beacon-hook` also build and run on Linux, for programs that embed them; the panel in `app/` is Windows only. Build and test them there with the crates named, so that `beacon-app` is left out:

```sh
cargo test -p beacon-protocol -p beacon-core -p beacon-cli -p beacon-hook
cargo clippy -p beacon-protocol -p beacon-core -p beacon-cli -p beacon-hook --all-targets -- -D warnings
```

Tests whose data or behaviour is specific to Windows are marked `#[cfg(windows)]`. CI runs on Windows only.

## Continuous integration

The `Quality` workflow runs on every pull request and on pushes to `main`, on `windows-2025`, with Rust 1.100 and Node 24. It runs, in order:

1. `npm ci` and `npm run build` in `app`;
2. `cargo fmt --all -- --check`;
3. `cargo clippy --workspace --all-targets --locked -- -D warnings`;
4. `cargo test --workspace --locked`, with `BEACON_HOME`, `CLAUDE_CONFIG_DIR` and `WEBVIEW2_USER_DATA_FOLDER` pointing at temporary folders;
5. `npm test` in `app`.

## Releases

`scripts\release.ps1` refuses a working tree with uncommitted or untracked changes and takes the version from the workspace `Cargo.toml`. It builds `beacon-cli` and `beacon-hook` in release mode, builds the NSIS installer with Tauri, and writes to `dist\`:

| File | Content |
| :--- | :--- |
| `Beacon-<version>-setup.exe` | The installer. |
| `beacon-<version>-windows-x64.zip` | `beacon.exe`, `beacon-app.exe`, `beacon-hook.exe`, `LICENSE` and `README.md`. |
| `SHA256SUMS.txt` | SHA-256 hashes of the files above. |
