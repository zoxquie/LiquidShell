# Install, uninstall, recover

## Install
1. Run `LiquidShell-Setup.exe`. It installs for your account only and doesn't ask for administrator rights.
2. The files aren't code-signed, so Windows SmartScreen may say "Windows protected your PC". Choose More info, then Run anyway. If Smart App Control is on, Windows may block the taskbar and Start styling; the app then says so on its Overview page.
3. Settings opens. Pick what you want and press Turn on. You have 15 seconds to confirm, or it undoes itself.

Needs 64-bit Windows 11 22H2 (build 22621) or later. Close other taskbar tools (TranslucentTB, RoundedTB, WinGlass, Windhawk taskbar mods) first, or the two looks overlap.

Updating from an earlier version: run the new installer over it. Settings, profiles and notes are kept.

## Uninstall
Windows Settings > Apps > Installed apps > LiquidShell > Uninstall. This closes the app, restores Windows' look and button alignment and auto-hide, puts back any Windows options you switched, and removes autostart, stored sign-ins and device keys, the Terminal glass file and the program. It asks before deleting your settings and notes.

Explorer may keep one inactive file open until you sign out. It is deleted at your next sign-in.

## If something looks wrong
Try these in order:
1. Press **Ctrl + Alt + Shift + R**, or choose Restore Windows appearance on the tray menu.
2. Exit the app. All styling ends with it.
3. Hold **Shift** while starting the app for safe mode. It also starts that way by itself after two failed starts in a row.
4. Run `LiquidShell.exe --restore`.
5. In Task Manager, restart Windows Explorer. That discards any styling still in memory.

If the app crashes, the module inside Explorer notices and puts Windows back by itself. That can't be promised for every kind of system failure; step 5 or signing out always clears it.

## Updates
The app looks at GitHub about 10 seconds after it starts and every six hours. A newer version is downloaded in the background and checked against its SHA-256. Then **Restart to update** shows in Settings and in the tray menu. If you don't click it, the update goes in the next time the app starts. It takes a few seconds and keeps your settings. You can switch this off under General, Updates. Portable copies aren't replaced; they show a link to the download page.
