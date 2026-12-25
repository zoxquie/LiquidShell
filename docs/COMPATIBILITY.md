# Compatibility

## Tested on
| System | What ran |
|---|---|
| Windows 11 build 26300.10251 (Insider), RTX 4060, two 1920x1080 monitors at 100%, transparency effects off, Wallpaper Engine running | Self-test and all 21 window/tray checks, version 0.2.0 |
| Wine 9 (Windows compatibility layer) | Interface, storage, installer, crash recovery, uninstall |

Version 0.3.0 passed the self-test and window checks there too; WINDHAWK-NEXUS.md says which additions were seen. No other Windows build has been tested, including the regular 24H2 and 25H2 releases. One change was made after the last run there: remembering the animated wallpaper while a window covers it. It is unconfirmed.

## Surfaces
| Surface | How it is styled | Adjustable |
|---|---|---|
| Taskbar | Windows' background hidden; app-drawn glass behind it | Every glass value except control states |
| Start menu | Windows' own acrylic, recolored in place | Opacity, tint, outline, corners |
| Quick Settings, notifications, calendar, hidden icons | Same as Start | Same as Start |
| Settings, tray menu, widgets | Drawn by the app | Everything |

"Refraction" on app-drawn glass is a screen-space effect: the picture behind is bent near the edge along a rounded profile. It looks like a lens but is not physically accurate. Start and the flyouts have no refraction.

## Not possible or not done
- **Taskbar height and button spacing:** Windows 11 has no supported setting. Not offered.
- **Blur strength in Start and flyouts:** fixed by Windows.
- **Search panel, right-click menus, other programs' windows:** not restyled.
- **Transparency off in Windows:** Windows then can't blur Start and flyouts, so they are drawn nearly solid. App-drawn glass can still be shown if you choose.
- **Animated wallpapers:** Wallpaper Engine was confirmed by mirroring the strip of desktop next to the taskbar. The glass follows it every 20 seconds or so, not live. If a window covers that strip from the start, Windows' still wallpaper is used until it is visible.
- **Shadow edges:** the soft shadow around the app's own windows takes clicks in a band about 20 px wide.
- **Live picture source:** hides the app's own windows from screenshots and recordings.
- **Future Windows updates** can rename the internal elements this relies on. The app then reports "nothing to style" and Windows looks normal.
- **Other taskbar tools** drawing on the same bar overlap with this one. Detected ones are listed on Overview.

## Games and anti-cheat
The app loads a module only into Windows' own Explorer, Start and flyout processes, never into games. Anti-cheat makers don't publish rules for this, so no promise can be made for any particular game.

## Not yet tested on real Windows
Display scales other than 100%, high-refresh displays, monitor plug/unplug, sleep and resume, a genuine Explorer restart (only the restart notice was simulated), graphics driver reset, Remote Desktop, the glass while the taskbar slides in and out, a real screen reader.

**0.4.0** has only run in the emulator so far. Click-through desktop layers, live window pictures, text recognition, speech, sound listening and monitor brightness depend on parts of Windows the emulator lacks. Some monitors ignore brightness commands (DDC/CI has to be on in the monitor's own menu).
