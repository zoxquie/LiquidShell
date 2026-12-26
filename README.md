# LiquidShell

Liquid glass for your Windows 11 desktop: the taskbar, Start menu, widgets, a dock, quick search and more.

**[Download the newest version](https://github.com/zoxquie/LiquidShell/releases/latest)** and run `LiquidShell-Setup`. It installs just for you and needs no administrator rights.

- Needs 64-bit Windows 11.
- The installer isn't signed yet, so Windows may warn you. Choose **More info**, then **Run anyway**.
- Nothing on your desktop changes until you turn it on inside the app. **Restore Windows appearance** in the tray menu undoes it.
- Updates: the app looks here after start and every six hours, downloads a new version quietly and offers “Restart to update”. You can turn that off under Settings, General.

Each release includes `SHA256SUMS.txt`. The app checks every update against it before installing.

LiquidShell is not made by or connected to Microsoft.

## About the code

A small native Windows 11 utility that gives the real taskbar, Start menu and system flyouts a liquid-glass look, and adds taskbar pills, widgets, quick search, a notification island and smart-home control. It also has its own dock, mouse and window tools, and switches for Windows' hidden options, a desktop clock and effects, and screen tools. One small program, one tray icon, no service, no .NET, no embedded browser.

| Document | What's in it |
|---|---|
| [docs/INSTALL.md](docs/INSTALL.md) | Installing, uninstalling, getting Windows back if something looks wrong |
| [docs/WINDOWS.md](docs/WINDOWS.md) | Window layouts, snap zones, setups and the to-do list |
| [docs/SHORTCUTS.md](docs/SHORTCUTS.md) | Every kind of shortcut, action and mouse combination |
| [docs/FEATURES.md](docs/FEATURES.md) | WinGlass comparison: what was verified, what this app does, what it doesn't |
| [docs/WINDHAWK-NEXUS.md](docs/WINDHAWK-NEXUS.md) | What it covers from Windhawk and Winstep Nexus, and what it doesn't |
| [docs/COMPATIBILITY.md](docs/COMPATIBILITY.md) | Supported surfaces, known limits, what was tested and where |
| [docs/PERFORMANCE.md](docs/PERFORMANCE.md) | Measurements and conditions |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Technology choice, structure, what is temporary and what is persistent |
| [docs/FORMATS.md](docs/FORMATS.md) | Settings and profile file formats |
| [docs/ACCEPTANCE.md](docs/ACCEPTANCE.md) | Every acceptance check and its result |

## Build

**On Windows** (current stable Rust; built with 1.97, Visual Studio Build Tools, optional NSIS):

    powershell -ExecutionPolicy Bypass -File scripts\package.ps1

**On Linux** (Rust, `g++-mingw-w64-x86-64`, `nsis`):

    rustup target add x86_64-pc-windows-gnu
    scripts/package.sh

Results land in `dist/`. `Cargo.lock` pins every dependency. The shipped files were built with the Linux script; the Windows script has not been run yet.

Tests: `cargo test -p ls-core` runs anywhere. `LiquidShell.exe --selftest` and `tests/accept.c` need a Windows desktop.

## Rename it

Edit `brand.toml` and rebuild. The app, installer, window titles, data folder and registry names all follow. The icon is drawn by `scripts/make_icons.py`.

## Releasing an update

Works like Batware: `.github/workflows/release.yml` publishes a release whenever `main` has a version that hasn't been released yet. Pushes that don't change the version publish nothing.

1. Raise `version` in `brand.toml` and `Cargo.toml`, and write what's new in `NOTES.md`. The app shows those notes before updating.
2. Push to `main`. GitHub runs the tests, builds the installer and publishes release `vX.Y.Z` with the installer and `SHA256SUMS.txt`.

The app looks in the repository named by `updates` in `brand.toml`.

## Command line

`--settings`, `--widgets`, `--search`, `--pause`, `--restore`, `--exit` act on the running copy. `--tray` starts without a window, `--safe` starts with desktop styling off, `--selftest` records evidence and exits. A file named `portable.txt` next to the program keeps all data beside it.

## Dependencies

`windows`, `windows-core`, `windows-numerics`, `windows-collections` (Microsoft's Windows bindings), `serde`, `serde_json`, `accesskit`, `accesskit_windows` (screen-reader support), `qrcodegen`. `tap/src/xamlrt.rs` is generated from Microsoft metadata by `scripts/bindings`. All are MIT and/or Apache-2.0.
