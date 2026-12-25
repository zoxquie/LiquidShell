# Windhawk and Winstep Nexus comparison

Checked 24 December 2026, version 0.4.0, against Windhawk's public mod repository (1,125 mods, names and descriptions only; no mod code was copied) and Winstep's Nexus pages (feature list, 25.9 and 26.9 notes; the 26.4 and 26.11 change logs could not be opened, only summaries). This app has its own version of the ideas below. It is **not** a replacement for all of Windhawk: most mods change one specific program or patch code inside Windows, which this app doesn't do.

Everything here was checked in a Windows emulator. **Confirmed on PC** = also seen on a real Windows 11 PC (0.3.0). **PC pending** = needs a real PC and has not been confirmed there.

## From Winstep Nexus and Nexus Ultimate
| Feature | Here |
|---|---|
| Dock on any edge and monitor, several docks | Up to 4 |
| Effects under the pointer | 8: magnify, lift, pop, swing, wobble, spin, jelly, glow |
| Effects when opening | 7: bounce, pulse, fade, spin, flip, jelly, fly off |
| Effect when removing | A puff of smoke |
| Reflections, names, gray or tinted icons, 4 kinds of running marks, own dock color, edge-to-edge dock, spacing to 64 px | Yes |
| Live window previews | Yes. The pictures themselves: PC pending, the emulator has none |
| Middle-click and wheel choices | Yes |
| Open apps, grouping, minimize and switch, attention bounce | Confirmed on PC (icons and open apps) |
| Drag to reorder, drag out to remove, drop files to add, drop on the bin | Dropping files is untested |
| Own pictures for icons | PNG, ICO, JPG, BMP, EXE |
| Folder grids with filter (Grid Stacks) | Confirmed on PC |
| Launch Pads (several at once) | Yes |
| Hide never, when covered, always | Yes |
| Modules: clock, weather, Recycle Bin, CPU, memory, network, disk, battery, moon, date | Confirmed on PC, except battery and date |
| 80+ built-in commands | 118 |
| Alarms and scheduled tasks | Timers and automations, with days of the week and hourly |
| Shelves with tabs (apps, folders, recent, Windows Settings, actions) | Yes, without multi-select or dragging between tabs |
| Clocks for several time zones, now playing, volume modules | Yes |
| Talking clock | On request or hourly. PC pending |
| Sub-docks, drawers, clearing temporary files | **No** |
| System tray icons inside the dock | **No.** Winstep says recent Windows 11 versions prevent it |
| Email checker, animated fish, third-party dock skins | **No** |

## From Windhawk
| Idea (mods) | Here |
|---|---|
| Taskbar, Start, notification styling; dock animation; Dynamic Island | Already in 0.2.0 |
| Clock with own text, seconds, CPU, memory, network, weather | Confirmed on PC with time and CPU |
| Icon size, tray spacing, button corners, running-mark color | Confirmed on PC. Icon size only; not bar height |
| Hide Start button, arrow, date, desktop corner | Start and arrow confirmed on PC; rest pending |
| Auto-hide only when maximized | PC pending |
| Scroll for volume, Ctrl + scroll for sound device | PC pending |
| Middle-click to close | PC pending |
| Click actions on empty taskbar, title bars, desktop | Title bar confirmed in the emulator; rest PC pending |
| Hot corners, Alt + drag, scroll to fade a window | Yes |
| Keep on top, center, halves, quarters, thirds, next monitor, gather, force close, same-app switch | Yes, on any shortcut |
| Outline the active window, corner style, dim other windows, center new windows | Dimming confirmed on PC; rest pending |
| Snow, rain, leaves, petals, fireflies, bubbles, stars, string lights, confetti | Yes. PC pending |
| Desktop clock, sound visualizer | Yes. Visualizer drawing was checked with made-up sound; real sound PC pending |
| Rounded screen corners, extra dim, warm evening tint | Yes. PC pending |
| Radial menu, window switcher with previews, QR codes, extra screen edges, shake to find the pointer | Yes |
| Gap around arranged windows, tile, cascade, undo a move, hide a window in the tray menu | Yes |
| Caps Lock notice, charger and low battery notice, monitor brightness | PC pending |
| Light and dark by time of day | Yes. PC pending |
| Mute active app or microphone, color picker, keep awake, find pointer, plain-text clipboard, dark mode switch | Yes. Sound parts: PC pending |
| Labels, end task, seconds, full right-click menu, no web search and 30 more | 35 Windows options, each recorded and reversible. The switching was checked; the visible effect depends on the Windows version |
| Bar height, multiple rows, vertical bar, custom Explorer, Task View and lock screen | **No.** These need patched Windows code |
| Mods for Chrome, Spotify, Office and other programs | **No** |

## Good to know
- Mouse actions use a Windows mouse hook. It never reads the keyboard, runs only while one of those options is on, and is removed while a fullscreen app or game is in front. Anti-cheat makers publish no rules on this, so no promise can be made for a particular game.
- Changing the default sound device uses an interface Microsoft doesn't document. It can stop working after an update; the app then says so.
