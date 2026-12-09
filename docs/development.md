# Development

## Prerequisites

Rust 1.100 or later, Node 22.18 or later with npm, and Visual Studio Build Tools with the C++ workload.

## Build

```powershell
cd app
npm install
npx tauri build --no-bundle -- --profile fast
cd ..
cargo build --profile fast -p beacon-cli -p beacon-hook
```

The binaries land in `target\fast\`. `scripts\release.ps1` builds the installer, the zip and `SHA256SUMS.txt` into `dist\`; it refuses a working tree with uncommitted changes and takes the version from the workspace `Cargo.toml`.

## Test

Point Beacon's and Claude Code's folders at temporary ones so your real profile is untouched, then run the tests per crate and for the panel:

```powershell
$env:BEACON_HOME = "$env:TEMP\beacon-test\home"
$env:CLAUDE_CONFIG_DIR = "$env:TEMP\beacon-test\claude"
$env:WEBVIEW2_USER_DATA_FOLDER = "$env:TEMP\beacon-test\webview"
cargo test -p beacon-core
npm --prefix app test
```

`npm --prefix app run preview:panel` opens the panel in a browser with sample sessions.

## Layout

| Path | What it is |
|---|---|
| `crates/protocol` | The wire format |
| `crates/hook` | `beacon-hook.exe` |
| `crates/core` | Session registry, state machine, decision broker, pipe server |
| `crates/cli` | `beacon.exe` |
| `app/` | The React and TypeScript panel |
| `app/src-tauri/` | `beacon-app.exe`: tray, overlay and panel window |
| `fixtures/` | Sanitised hook payloads from real Claude Code runs |
| `docs/` | The design log and spike results |

See [Architecture](architecture.md) for how the parts talk.
