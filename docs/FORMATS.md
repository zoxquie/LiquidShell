# File formats

Everything is in `%LOCALAPPDATA%\LiquidShell`, or `data` beside the program in portable mode.

| File | Contents |
|---|---|
| `config.json` | All settings and profiles, with a `schema` number (now 1) |
| `config.backup.json` | The last version that could be read back |
| `config.unreadable.json` | A damaged file, kept for inspection |
| `notes.json` | Notes, plain text |
| `clipboard.bin` | Clipboard text, encrypted for your Windows account. Pictures are never saved |
| `recovery.json` | Original taskbar alignment, auto-hide and Windows options, start-up state |
| `clock.json` | Timers and stopwatch |
| `search.json` | Which results you open, to order them |
| `log.txt` | Log, at most two files of 256 KB |

Saves go to a temporary file and are swapped in. Older schemas are upgraded step by step (`core/src/store.rs`, `MIGRATIONS`). A file from a newer version is kept aside, not overwritten.

## Profile files (`.glassprofile.json`)

    {
      "format": "liquid-glass-profile",
      "version": 1,
      "profile": {
        "name": "My glass",
        "theme": { "mode": "dark", "accent_source": "manual", "accent": "#3D8BFF", "text_scale": 100 },
        "glass": { "values": { "opacity": 30, "blur": 22 }, "tint": "#FFFFFF" },
        "surfaces": { "taskbar": { "values": { "radius": 20 } } },
        "taskbar": { "enabled": true, "layout": { "shape": "pills" } },
        "start_enabled": true,
        "flyouts_enabled": true
      }
    }

Anything left out uses its default. Out-of-range values are clamped and unknown ones ignored. `glass` is the global look; entries in `surfaces` override it for `taskbar`, `start`, `flyouts`, `menus`, `settings` or `widgets`. Exports never contain accounts, notes, clipboard data or monitor names.

## Glass values

| Key | Name | Range | Default |
|---|---|---|---|
| `opacity` | Opacity | 0 to 100 % | 24 |
| `blur` | Blur | 0 to 60 px | 14 |
| `tint_intensity` | Tint intensity | 0 to 100 % | 8 |
| `saturation` | Saturation | 0 to 250 % | 150 |
| `brightness` | Brightness | 40 to 160 % | 104 |
| `contrast` | Contrast | 40 to 160 % | 100 |
| `border_opacity` | Border opacity | 0 to 100 % | 26 |
| `border_width` | Border thickness | 0 to 4 px | 1 |
| `highlight` | Edge highlight | 0 to 100 % | 62 |
| `inner_shade` | Inner shading | 0 to 100 % | 28 |
| `shadow_opacity` | Shadow opacity | 0 to 100 % | 34 |
| `shadow_softness` | Shadow softness | 0 to 40 px | 18 |
| `shadow_spread` | Shadow spread | 0 to 16 px | 0 |
| `radius` | Corner radius | 0 to 40 px | 20 |
| `reflection` | Reflection | 0 to 100 % | 22 |
| `refraction` | Refraction | 0 to 100 % | 48 |
| `edge_depth` | Lens depth | 2 to 48 px | 18 |
| `dispersion` | Color fringing | 0 to 100 % | 18 |
| `noise` | Grain | 0 to 100 % | 6 |
| `inactive` | Inactive fade | 0 to 100 % | 12 |
| `hover` | Hover strength | 0 to 100 % | 34 |
| `pressed` | Pressed strength | 0 to 100 % | 56 |
| `selected` | Selected strength | 0 to 100 % | 62 |
| `disabled` | Disabled visibility | 15 to 80 % | 40 |

## Shortcut files (`.glasskeys.json`)
`{"format":"glass-shortcuts","version":1,"keys":[…]}`. Each entry has `key` and optional `then` (`mods`: 1 Alt, 2 Ctrl, 4 Shift, 8 Win; `vk`: Windows key code), `act`, `more`, `app`, `name`, `off`. See SHORTCUTS.md for actions.

## Settings copies
`copies/` holds `config.json` as it was on each of the last days. Files saved by hand end in `.glasssettings.json`.
