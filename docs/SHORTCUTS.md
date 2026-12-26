# Shortcuts and actions

## Keys
- **Ready-made sets** (Settings, Shortcuts): arrange windows, number pad windows, nudge windows, music and sound, zones, desktops, screen tools, dock by number, two-step keys. 84 shortcuts in all. Keys already in use are skipped.
- **Keyboard map**: shows what is taken while the chosen keys are held. Click a key to give it an action.
- **Your own**: up to 200. Each can have a second key, work in one program only, run up to 12 actions in a row, carry its own name, and be switched off without deleting it.
- **Two steps**: the first combination waits (3 s unless changed) for one more key. A card lists the choices. The second keys are taken from other programs only during that wait.
- **Warnings**: a line says so when keys clash inside the app, are taken by another program, or already mean something in Windows or most programs.
- **Ctrl + Alt + /** shows every shortcut.

Only the exact combinations are registered with Windows. The app never sees other typing.

## Actions with a value
| Written in files as | Does |
|---|---|
| `url:example.com` | Opens a website (http and https only) |
| `run:notepad C:\list.txt` | Runs a command |
| `open:C:\file.txt` | Opens a file or program |
| `keys:Ctrl+Shift+T` | Presses other keys |
| `text:hello` | Types text. Stored as plain text, so don't use it for passwords |
| `vol:40`, `light:60` | Sets volume or screen brightness |
| `see:80`, `size:1280x720` | Makes the window this solid, or this size |
| `zone:2`, `layout:Work` | Moves the window to a zone, brings back a window layout |
| `setup:Winter` | Switches to a setup |
| `desk:2`, `dock:3` | Goes to a virtual desktop, opens a dock icon |
| `timer:25`, `say:words`, `profile:Ocean` | Timer, speech, glass profile |
| `wait:500` | Waits between actions, in milliseconds |

## Mouse
Side buttons, middle button or scrolling with keys held, and scrolling or clicking while the right button is held. While a right-button action is set, a plain right-click is passed on when you let go, and a right-drag as soon as you move.

## Shared files
In a loaded shortcuts file, lines that open things, run commands, press keys, type text, or shut something down arrive switched off.

## Limits
- Going to a desktop by number reads Windows' own list and steps over with Ctrl + Win + arrows, because Windows has no public way to jump.
- AltGr counts as Ctrl + Alt.
- Shortcuts may not work while a program running as administrator is in front.
