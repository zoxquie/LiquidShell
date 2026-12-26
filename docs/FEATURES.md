# WinGlass comparison

Reference: WinGlass 1.0.30 (change log read again on 24 December 2026; first check was 1.0.28) by Gabriel Serejo, Microsoft Store ID 9NJP11JXN4S9. Checked on 23 December 2026 against its Store page, website, press kit and changelog. The app itself was not installed, and the Store text was cut off partway, so exact control ranges are **unverified**. "Covered" below means the same kind of feature exists here, not that it behaves identically.

**Confirmed** = seen working on a real Windows 11 PC. **Built** = written and checked in automated tests or a Windows emulator only.

| WinGlass feature | LiquidShell | Status |
|---|---|---|
| Glass on the real taskbar | Full bar, floating bar or pills | Confirmed |
| Glass Start menu | Restyles the real one | Confirmed |
| Glass Quick Settings | Restyles the real one | Confirmed |
| Glass notification center, hidden icons | Same method | Built |
| Glass in Windows Terminal | Through Terminal's extension folder | File written on the PC; the look was not checked |
| Widget pills on the taskbar | Reorder, choose side, main or every monitor | Confirmed on the main monitor |
| Liquid opening and closing | Cards flow out of their pill | Confirmed |
| Dock effect | Icons grow under the pointer | Confirmed |
| Hide taskbar button | Uses Windows' own auto-hide, restores your setting | Confirmed |
| Quick search | Apps, files, Windows settings, commands, sums, unit conversion, web; learns what you open | App and file index confirmed; the rest built |
| Island: file shelf, brightness, .lrc lyrics, glow, position, own text | Same ideas | Built. Dragging files out, brightness and real lyrics timing not tested |
| Large glass desktop clock with melting digits | 6 styles, size, position, color | Built |
| Wallpapers | 10 painted styles in 12 color sets, light or dark, instead of a picture library | Built; putting the old one back was tested in the emulator |
| Copy text from the screen, color picker, find the pointer by shaking | Same, plus a ruler and pinned pictures | Built. **Text recognition needs a real PC** |
| Weather for a chosen city | Same | Confirmed |
| Notification island | Now, music, system, volume, shortcuts, recent alerts | Alert and Windows' permission confirmed; real app notifications not yet seen |
| Music, volume mixer, system monitor | Same | Confirmed |
| Clock, timers, stopwatch, laps, sounds, desktop clock | Same | Built |
| Batteries | This PC, Bluetooth, Xbox, PlayStation, Logitech | Built; **no battery device was connected to test** |
| Clipboard with click-to-paste, notes | Same | Built |
| Google Calendar, read-only | You supply your own Google client ID | Built, **never tested with a real account** |
| Smart lights, 10 brands | Hue, WLED, LIFX, Yeelight, WiZ, Nanoleaf, Govee, Shelly, Tasmota, Home Assistant | Built against simulated devices, **no real one**. Govee not even simulated |
| LG TV | Power; volume only through an automation | Built against a simulated TV; turning on is untested |
| LG air conditioner | Only through Home Assistant | **Different** |
| Automations | 16 triggers, 14 actions, one of which runs any of the 118 commands | Built |
| Preset styles | 22, a random style maker, codes to share a style, plus unlimited own profiles | 3 confirmed, rest built |
| 10 languages | Menus, buttons and widgets translated; long explanations stay in English. Translations were not checked by native speakers | Built |
| Automatic updates | Checks GitHub, downloads and verifies in the background, “Restart to update” | Built and tested with a pretend GitHub; the real repository has no installer release yet |
| Multiple monitors | Per-monitor on/off and shape | Confirmed at 100% scale |

## Known differences
- WinGlass suppresses Windows' own pop-ups while its alerts are on. This app doesn't.
- No 3D widget cards and no ready-made wallpaper pictures.
- Windows' own pop-ups still appear beside the island's alerts. Turn on Do Not Disturb to see each once.
- Icon growth is limited by the taskbar's height.
- WinGlass may have details its public pages don't mention.

## Only in LiquidShell, as far as WinGlass's pages say
Per-surface overrides, undo, before/after comparison, settings search, timed confirmation with rollback, safe mode, settings backup, screen-reader support, diagnostics report.
