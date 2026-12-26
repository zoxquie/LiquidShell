# Acceptance results

Results marked PC were repeated with 0.3.0. For 0.3.1, updating a running 0.3.0 in place was tested in Wine (4 seconds, reopened by itself). Downloading an update from GitHub has not been tested by its developer.

**PC** = Windows 11 build 26300, two monitors. **Wine** = compatibility layer only. **Not tested** means exactly that.

| Check | Result | Where |
|---|---|---|
| One instance per session | Pass | PC |
| Exactly one tray icon | One icon is registered and re-registered by ID; not counted by eye | PC |
| No taskbar button at start-up, in Settings, menu or background | Pass | PC |
| Repeated launches open no extra windows | Pass | PC |
| Close and Minimize go to the tray | Pass | PC |
| Global shortcut reopens Settings | Pass for the handler; the physical key press was not automated | PC |
| Tray icon returns after Explorer restarts | Pass for the restart notice; a genuine restart was not tested | PC |
| Appearance changes affect the real surfaces | Pass: taskbar 5 of 5 elements, Start 3 of 3, Quick Settings 1 of 1 | PC |
| Every control does what it says | All 19 rendered values and both colors change the picture. The 5 state values and other switches were not all checked one by one | Wine |
| Profiles survive restart, export and import | Pass | Automated tests |
| Disabled widgets stop their work | Pass: nothing running and no frames drawn once hidden | PC |
| Account connection fails gracefully | Handled in code; not exercised | Not tested |
| Fullscreen apps stay usable | Not tested | |
| Display scaling | 100% only | PC |
| Multiple monitors | Both taskbars found and styled at 100% scale | PC |
| Pause and Restore | Pass: after Restore the taskbar matched the original picture exactly | PC |
| New windows (pills, island, search, cards) add no taskbar button | Pass for pills and island; the check ran with them on | Wine |
| Dock effect | Pass | PC |
| Taskbar auto-hide on and back | Pass | PC |
| Shut down, restart, sign out and empty bin ask twice in search | Pass for shut down | Wine |
| Automation and light control | Pass against a simulated WLED light | Wine |
| Normal exit cleans up | Pass | PC |
| Resource claims are measured | Pass, see PERFORMANCE.md | PC |
| Uninstall restores persistent settings | Pass for button alignment and autostart; auto-hide and Terminal file not checked | Wine |

## 0.4.0
In the emulator: 73 logic tests, install, damaged settings, two crashes in a row leading to safe mode, uninstall, hidden windows coming back after the app is killed, painting a wallpaper and putting the old one back. The self-test covers the new desktop windows, text recognition, the switcher and the ring, and has not been run on a real PC for this version.

## 0.5.0
Checked in the emulator, not on a real PC yet: all ready-made shortcuts register without clashes; two-step card; several actions in a row; window moves and undo; typed text; right button + scroll, with plain right-click still working; search words; custom pills and island buttons; loading a settings copy; list filter. 84 core tests pass.

Not tried: per-program shortcuts with real programs, going to a desktop by number, side buttons, the tray icon colors, the Save and Load windows.

The emulator does not pass the pointer to the island where another program's window lies behind it. 0.4.0 does the same there, and the window order is correct, so this is put down to the emulator. Worth a look on a real PC.

## 0.6.0
Checked in the emulator, not on a real PC yet: setups and their Undo (compared setting by setting); keyboard map assigning a key; zones by shortcut and by dropping a window; a layout remembered and brought back; to-do card; mixing styles. 95 core tests pass.

The emulator doesn't announce when a window drag starts, so for the zone test that announcement was sent by a small helper program. On Windows it comes from the system. Not tried: layouts with real programs, Store apps or several screens; starting missing programs; matching a real wallpaper.

## 0.7.0 updates
Tested in the emulator with a test build that reads a pretend GitHub from a folder: found, downloaded, installed by the button and at the next start, settings kept; a damaged download thrown away; a release with a wrong tag still found by its file name; a portable copy left alone. The download from the real GitHub hasn't been tested, because no release holds an installer yet. 100 core tests pass.
