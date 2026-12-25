# Architecture

## Why this technology
| Option | Memory | Rendering | Shell access | Verdict |
|---|---|---|---|---|
| **Rust + Win32 + Direct3D 11 / Direct2D** | about 70 MB, mostly graphics driver | Custom glass shader, GPU composition | Direct | Chosen |
| C++ with the same APIs | Same | Same | Same | Equal, but less memory safety in code that runs inside Explorer |
| WinUI 3 | Higher, adds a runtime | No custom refraction without extra work | Needs a native module anyway | Heavier |
| .NET WPF / Electron | Much higher | Limited / browser | Needs a native module anyway | Ruled out by the brief |

Memory figures for the alternatives are general expectations, not measurements.

## Pieces
- `core/` settings, profiles, material model, storage, notes, clipboard, calendar, search, timer, automation, smart-home and language logic. No Windows code; 59 tests.
- `app/` the program. `gfx/` renderer and shader, `ui/` controls and accessibility, `app.rs` windows and events, `pages.rs` settings, `board.rs` widgets, `shell.rs` Windows integration, `widgets/` data sources.
- `tap/` the shell module, embedded in the program and written to the data folder when needed.

## How the taskbar works
Windows' `InitializeXamlDiagnosticsEx`, the interface Visual Studio uses to inspect XAML, loads the module into Explorer. The module sets the opacity of two background rectangles to zero and remembers their earlier values. The app draws a click-through glass sheet directly behind the bar. No Explorer code is patched.

## Nothing runs when nothing changes
Windows are drawn on input, data or setting changes. Animations stop when they settle. Data sources start when a widget becomes visible and stop when it hides. Exceptions, each while switched on: clipboard history, notifications for the island, the system pill (every 2 seconds), the dock effect (checks the pointer 11 times a second inside Explorer), temperature rules, and animated wallpapers (picture re-read up to every 20 seconds).

## What is temporary, what persists
| Change | Lifetime |
|---|---|
| Taskbar, Start and flyout look | Ends with the app, including after a crash |
| Taskbar button alignment | A Windows setting. The original is recorded first and restored on exit, Restore or uninstall |
| Hide the taskbar automatically | A Windows setting, recorded and restored the same way |
| Windows options | Per-user registry values. The value found first is recorded; put back from its page, on Restore or on uninstall, **not** on exit |
| Window outlines, corners, dimming | End with the app. Windows you made see-through or kept on top stay that way until closed |
| Terminal glass | One file in Terminal's Fragments folder; removed on exit, when switched off, or on uninstall |
| Smart-home keys | Windows Credential Manager; removed with the device or on uninstall |
| Start with Windows | A registry entry for your account; removed on uninstall |
| Google sign-in | Windows Credential Manager; removed on disconnect or uninstall |
