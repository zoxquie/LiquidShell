# Performance

**The table is from 0.2.0.** 0.3.0, one run on a two-monitor PC: idle CPU 0.006% with taskbar glass only, and 0.10% with pills, island, dock and weather all on. That second figure included a redraw bug (190 frames in 20 s) fixed in 0.3.1 and not measured since. Private memory: 110 to 114 MB after using everything, 128 MB with the widget board open, over the 100 MB goal.

Version 0.2.0, measured by the app's own self-test and by `tests/accept.c` on Windows 11 build 26300, RTX 4060, two 1080p monitors, Balanced mode. Wallpaper Engine, Discord, Steam and a browser were running. Two runs.

| Measure | Target | Result |
|---|---|---|
| Idle CPU, taskbar glass only, 20 s | under 0.5% of the PC | 0.000% to 0.006% |
| Idle CPU with pills, island and dock effect, 20 s | under 0.5% of the PC | 0.006% to 0.011% |
| Frames drawn while idle | none | 0 to 2 with glass only; 11 to 13 in 20 s with pills, because the system pill updates |
| Private memory, fresh start in the tray | about 100 MB | 74 to 77 MB |
| Private memory after using everything once | about 100 MB | 102 to 104 MB |
| Private memory, widget board open | | 114 to 118 MB, **over the 100 MB goal** |
| Settings opens in | 2 s | 0.04 s |
| Helper processes | none | 0 |
| Program size | | 2.4 MB; installer about 1 MB |

Memory while in use is higher than in 0.1.0 (92 to 95 MB with widgets) because of the added features.

**Not measured:** memory and work added inside Explorer, Start and the flyouts by the shell module, including the dock effect; extra work in Windows' compositor (dwm.exe); GPU load; anything on battery or on integrated graphics. "Idle CPU" covers this app's process only.

Reproduce with `LiquidShell.exe --selftest`; results go to `selftest` in the data folder.

## 0.4.0
Fixed: with the dock on, pointing at an icon could make the dock window jump between two sizes many times a second, because the pointer position went stale when the window grew. In the emulator, 20 idle seconds with pills, island, dock and weather now draw 32 frames; 0.3.0 drew 190 on a real PC, so the two are not directly comparable.

Moving effects (snow and the like, the visualizer, a clock with seconds) redraw about 30 times a second while they are on and will use noticeably more than the idle goal. That cost has **not** been measured on a real PC. They stop in fullscreen, in Efficiency mode, on battery saver by default and while the PC is locked.

## 0.5.0
Emulator, software drawing, two slow cores: 0.4% of one core with taskbar glass only, 11% with pills, island, dock and weather. Not comparable with a real PC. Shortcuts cost nothing while idle. The mouse hook runs only while a mouse action is set.

## 0.6.0
The 0.3.0 self-test on the real PC showed about 190 redraws in 20 idle seconds with pills, island, dock and weather, and 114 MB private memory. Windows whose picture hasn't changed are no longer drawn again, and freed memory is handed back when the last window closes. In the emulator this went from 34 to 27 redraws in 20 seconds. The effect on the real PC hasn't been measured; the self-test now lists which windows drew.
