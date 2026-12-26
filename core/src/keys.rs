//! Shortcuts of one's own: what they hold, ready-made sets, and what gets in the way of what.
use crate::{action, config::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
macro_rules! choice { ($n:ident { $($v:ident = $l:literal),* $(,)? } default $d:ident) => {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "snake_case")] pub enum $n { $($v),* }
    impl Default for $n { fn default() -> Self { $n::$d } }
    impl $n { pub const ALL: &'static [$n] = &[$($n::$v),*]; pub fn label(self) -> &'static str { match self { $($n::$v => $l),* } } }
} }

/// One shortcut. `more` runs after `act`, in order. `then` is a second key pressed after the first combination.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)] #[serde(default)]
pub struct KeyAction { pub key: Option<Hotkey>, pub act: String, pub more: Vec<String>, pub then: Option<Hotkey>, /// Works only while this program is in front ("chrome.exe"); empty = always
    pub app: String, pub off: bool, pub name: String }
impl KeyAction {
    pub fn new(mods: u8, vk: u16, act: &str) -> Self { KeyAction { key: Some(Hotkey { mods, vk }), act: act.into(), ..Default::default() } }
    pub fn title(&self) -> String { if !self.name.trim().is_empty() { return self.name.trim().into(); } let n = self.more.iter().filter(|m| !m.is_empty() && !m.starts_with("wait:")).count(); let l = action::label(&self.act); if n == 0 { l } else { format!("{l} + {n} more") } }
    pub fn keys(&self) -> String { match (self.key, self.then) { (Some(k), Some(t)) => format!("{}, then {}", k.label(), t.label()), (Some(k), None) => k.label(), _ => "Not set".into() } }
    pub fn steps(&self) -> Vec<String> { std::iter::once(&self.act).chain(&self.more).filter(|s| !s.is_empty()).take(MAX_STEPS).cloned().collect() }
    pub fn live(&self) -> bool { !self.off && self.key.is_some() && !self.act.is_empty() }
    pub fn fits(&self, exe: &str) -> bool { self.app.is_empty() || app_is(&self.app, exe) }
}
pub const MAX_STEPS: usize = 12; pub const MAX_KEYS: usize = 200;
/// Does "chrome" or "chrome.exe" name the program at this path?
pub fn app_is(want: &str, exe: &str) -> bool { let f = |s: &str| s.trim().trim_matches('"').rsplit(['\\', '/']).next().unwrap_or("").to_lowercase().trim_end_matches(".exe").to_string(); let (a, b) = (f(want), f(exe)); !a.is_empty() && a == b }

const A: u8 = MOD_ALT; const C: u8 = MOD_CTRL; const S: u8 = MOD_SHIFT;
type Line = (u8, u16, u16, &'static str);
/// Ready-made groups: (name, what it does, lines). A line is modifiers, key, second key (0 = none), action.
pub const SETS: [(&str, &str, &[Line]); 9] = [
    ("Arrange windows", "Ctrl + Alt with the arrows for halves, 1 to 5 for thirds, U I J K for corners, Enter, Backspace and more.", &[(C | A, 0x25, 0, "left"), (C | A, 0x27, 0, "right"), (C | A, 0x26, 0, "upper"), (C | A, 0x28, 0, "lower"), (C | A, 0x31, 0, "third1"), (C | A, 0x32, 0, "third2"), (C | A, 0x33, 0, "third3"), (C | A, 0x34, 0, "two1"), (C | A, 0x35, 0, "two2"), (C | A, 0x55, 0, "tl"), (C | A, 0x49, 0, "tr"), (C | A, 0x4A, 0, "bl"), (C | A, 0x4B, 0, "br"), (C | A, 0x0D, 0, "maximize"), (C | A, 0x43, 0, "center"), (C | A, 0x08, 0, "goback"), (C | A, 0x4E, 0, "nextmon"), (C | A, 0x54, 0, "top")]),
    ("Number pad windows", "Ctrl + Alt with the number pad. Each key sends the window to that part of the screen.", &[(C | A, 0x67, 0, "tl"), (C | A, 0x68, 0, "upper"), (C | A, 0x69, 0, "tr"), (C | A, 0x64, 0, "left"), (C | A, 0x65, 0, "center"), (C | A, 0x66, 0, "right"), (C | A, 0x61, 0, "bl"), (C | A, 0x62, 0, "lower"), (C | A, 0x63, 0, "br"), (C | A, 0x60, 0, "maximize"), (C | A, 0x6B, 0, "grow"), (C | A, 0x6D, 0, "shrink")]),
    ("Nudge windows", "Ctrl + Alt + Shift with the arrows moves a window bit by bit. Plus and minus resize it.", &[(C | A | S, 0x25, 0, "nudgeleft"), (C | A | S, 0x27, 0, "nudgeright"), (C | A | S, 0x26, 0, "nudgeup"), (C | A | S, 0x28, 0, "nudgedown"), (C | A | S, 0xBB, 0, "grow"), (C | A | S, 0xBD, 0, "shrink")]),
    ("Music and sound", "For keyboards without music keys: Ctrl + Shift with F5 to F12.", &[(C | S, 0x76, 0, "prev"), (C | S, 0x77, 0, "play"), (C | S, 0x78, 0, "next"), (C | S, 0x79, 0, "mute"), (C | S, 0x7A, 0, "voldown"), (C | S, 0x7B, 0, "volup"), (C | S, 0x75, 0, "micmute"), (C | S, 0x74, 0, "nextout")]),
    ("Zones", "Ctrl + Alt + Shift with F1 to F6 for zones 1 to 6, Page Up and Page Down to step through them, Home for the next set.", &[(C | A | S, 0x70, 0, "zone:1"), (C | A | S, 0x71, 0, "zone:2"), (C | A | S, 0x72, 0, "zone:3"), (C | A | S, 0x73, 0, "zone:4"), (C | A | S, 0x74, 0, "zone:5"), (C | A | S, 0x75, 0, "zone:6"), (C | A | S, 0x21, 0, "prevzone"), (C | A | S, 0x22, 0, "nextzone"), (C | A | S, 0x24, 0, "zones")]),
    ("Desktops", "Ctrl + Alt with Page Up, Page Down, Home and End.", &[(C | A, 0x21, 0, "prevdesk"), (C | A, 0x22, 0, "nextdesk"), (C | A, 0x24, 0, "newdesk"), (C | A, 0x23, 0, "closedesk")]),
    ("Screen tools", "Ctrl + Alt + Shift with C color, T text, M measure, P pin, Q QR code, L lens on the pointer.", &[(C | A | S, 0x43, 0, "loupe"), (C | A | S, 0x54, 0, "picktext"), (C | A | S, 0x4D, 0, "measure"), (C | A | S, 0x50, 0, "pinshot"), (C | A | S, 0x51, 0, "qr"), (C | A | S, 0x4C, 0, "findmouse")]),
    ("Dock by number", "Ctrl + Alt + Shift with 1 to 9 opens that dock icon.", &[(C | A | S, 0x31, 0, "dock:1"), (C | A | S, 0x32, 0, "dock:2"), (C | A | S, 0x33, 0, "dock:3"), (C | A | S, 0x34, 0, "dock:4"), (C | A | S, 0x35, 0, "dock:5"), (C | A | S, 0x36, 0, "dock:6"), (C | A | S, 0x37, 0, "dock:7"), (C | A | S, 0x38, 0, "dock:8"), (C | A | S, 0x39, 0, "dock:9")]),
    ("Two-step keys", "Press Ctrl + Alt + Space, let go, then one key. A small card shows what's there: S screenshot, E files, T terminal and so on.", &[(C | A, 0x20, 0x53, "snip"), (C | A, 0x20, 0x45, "explorer"), (C | A, 0x20, 0x54, "terminal"), (C | A, 0x20, 0x43, "calc"), (C | A, 0x20, 0x4E, "notepad"), (C | A, 0x20, 0x57, "switcher"), (C | A, 0x20, 0x52, "ring"), (C | A, 0x20, 0x44, "dark"), (C | A, 0x20, 0x4D, "micmute"), (C | A, 0x20, 0x56, "clipboard"), (C | A, 0x20, 0x4C, "lock"), (C | A, 0x20, 0x4B, "keysheet")]),
];
pub fn set_items(i: usize) -> Vec<KeyAction> { SETS.get(i).map(|s| s.2.iter().map(|(m, k, t, a)| KeyAction { then: (*t != 0).then_some(Hotkey { mods: 0, vk: *t }), ..KeyAction::new(*m, *k, a) }).collect()).unwrap_or_default() }
/// Is a set in use? Lines whose keys were already taken when it was added don't count against it.
pub fn has_set(c: &Config, i: usize) -> bool { let l = entries(c); let there = |n: &KeyAction| c.keys.iter().any(|k| k.key == n.key && k.then == n.then && k.act == n.act); let s = set_items(i); s.iter().any(there) && s.iter().all(|n| there(n) || l.iter().any(|e| hits(e, &entry(n)))) }
/// Adds what's missing and leaves taken keys alone. Returns (added, skipped).
pub fn add_set(c: &mut Config, i: usize) -> (usize, usize) { let (mut a, mut s) = (0, 0); for n in set_items(i) { if c.keys.iter().any(|k| k.key == n.key && k.then == n.then && k.act == n.act) { continue; } let busy = entries(c).iter().any(|e| hits(e, &entry(&n))); if busy || c.keys.len() >= MAX_KEYS { s += 1; } else { c.keys.push(n); a += 1; } } (a, s) }
pub fn drop_set(c: &mut Config, i: usize) { let l = set_items(i); c.keys.retain(|k| !l.iter().any(|n| k.key == n.key && k.then == n.then && k.act == n.act)); }

#[derive(Clone, Debug, PartialEq)] pub struct Entry { pub key: Hotkey, pub then: Option<Hotkey>, pub app: String, pub name: String, /// Position in the own list
    pub own: Option<usize>, pub act: String }
fn entry(k: &KeyAction) -> Entry { Entry { key: k.key.unwrap_or(Hotkey { mods: 0, vk: 0 }), then: k.then, app: k.app.clone(), name: k.title(), own: None, act: k.act.clone() } }
/// Every shortcut that is switched on, built-in ones first.
pub fn entries(c: &Config) -> Vec<Entry> {
    let s = &c.shortcuts; let mut v = vec![]; let mut f = |k: Option<Hotkey>, n: &str, a: &str| if let Some(key) = k { v.push(Entry { key, then: None, app: String::new(), name: n.into(), own: None, act: a.into() }); };
    f(s.settings, "Open Settings", "settings"); f(s.search, "Quick search", "search"); f(s.widgets, "Show widgets", "widgets"); f(s.pause, "Pause or resume", "pause"); f(s.restore, "Restore Windows appearance", "restore"); f(s.sheet, "Show all shortcuts", "keysheet");
    for p in &c.profiles { f(s.profiles.get(&p.name).copied(), &format!("Profile “{}”", p.name), &format!("profile:{}", p.name)); }
    for (i, k) in c.keys.iter().enumerate() { if k.live() { v.push(Entry { own: Some(i), ..entry(k) }); } } v
}
/// Can both of these never work at once?
fn hits(a: &Entry, b: &Entry) -> bool { let app = |s: &str| s.trim().to_lowercase().trim_end_matches(".exe").to_string(); a.key == b.key && app(&a.app) == app(&b.app) && match (a.then, b.then) { (Some(x), Some(y)) => x == y, _ => true } }
/// What else in the app uses the same keys as own shortcut `i`.
pub fn clash(c: &Config, i: usize) -> Option<String> { let l = entries(c); let me = l.iter().find(|e| e.own == Some(i))?; l.iter().find(|e| e.own != Some(i) && hits(e, me)).map(|e| e.name.clone()) }
/// The keys that run an action, for showing next to its name.
pub fn keys_for(c: &Config, act: &str) -> Option<String> { let l = entries(c); l.iter().enumerate().filter(|(i, e)| !l[..*i].iter().any(|o| hits(o, e))).map(|x| x.1.clone()).find(|e| e.act == act && e.app.is_empty() && e.own.is_none_or(|i| c.keys[i].more.is_empty())).map(|e| match e.then { Some(t) => format!("{}, {}", e.key.label(), t.label()), None => e.key.label() }) }
/// Says when a combination already means something in Windows or in most programs.
pub fn warn(h: Hotkey) -> Option<String> {
    let k = |c: char| h.vk == c as u16; let w = |s: &str| Some(format!("Windows uses this for {s}, so it may not take.")); let p = |s: &str| Some(format!("Most programs use this for {s}. It will stop working there."));
    match h.mods { 8 => match h.vk { 0x4C => Some("Windows keeps this one for locking the PC. Pick other keys.".into()), 0x44 => w("showing the desktop"), 0x45 => w("File Explorer"), 0x52 => w("the Run box"), 0x56 => w("clipboard history"), 0x49 => w("Settings"), 0x53 => w("search"), 0x41 => w("Quick Settings"), 0x4E => w("notifications"), 0x58 => w("the power user menu"), 0x50 => w("projecting"), 0x25..=0x28 => w("snapping windows"), 0x30..=0x39 => w("taskbar buttons"), 0x09 => w("Task View"), _ => None },
        2 => if k('C') { p("copy") } else if k('V') { p("paste") } else if k('X') { p("cut") } else if k('Z') { p("undo") } else if k('A') { p("select all") } else if k('S') { p("save") } else if k('F') { p("find") } else if k('T') { p("a new tab") } else if k('W') { p("closing a tab") } else if k('N') { p("a new window") } else if k('P') { p("printing") } else if k('Y') { p("redo") } else { None },
        1 => match h.vk { 0x73 => w("closing the window"), 0x09 => Some("Windows keeps this one for switching windows. Pick other keys.".into()), 0x25 | 0x27 => p("going back and forward"), _ => None },
        3 if h.vk == 0x2E => Some("Windows keeps this one for its security screen. Pick other keys.".into()), 6 if h.vk == 0x1B => w("Task Manager"), 6 if k('V') => p("pasting without formatting"), 6 if k('T') => p("reopening a tab"),
        0 => match h.vk { 0x74 => p("reloading"), 0x70 => p("help"), 0x7A => p("full screen"), 0x7B => Some("Windows keeps F12 for debugging tools. Add Ctrl, Alt or Shift.".into()), _ => None }, _ => None }
}

/// Keys by name, for "keys:Ctrl+Shift+T".
pub fn parse_keys(s: &str) -> Option<Hotkey> {
    let mut m = 0; let mut vk = 0u16; let s = s.trim(); let mut parts: Vec<&str> = s.split('+').map(|p| p.trim()).collect(); if s.ends_with('+') { while parts.last().is_some_and(|p| p.is_empty()) { parts.pop(); } parts.push("="); }
    for p in parts { let l = p.to_lowercase(); match l.as_str() { "ctrl" | "control" | "strg" => m |= MOD_CTRL, "alt" => m |= MOD_ALT, "shift" => m |= MOD_SHIFT, "win" | "windows" => m |= MOD_WIN, _ => { if vk != 0 { return None; } vk = key_named(&l)?; } } } (vk != 0).then_some(Hotkey { mods: m, vk })
}
fn key_named(l: &str) -> Option<u16> { let c = l.chars().next()?; if l.len() == 1 && c.is_ascii_alphanumeric() { return Some(c.to_ascii_uppercase() as u16); } (1..=0xFEu16).find(|v| Hotkey { mods: 0, vk: *v }.label().to_lowercase() == l).or(match l { "esc" | "escape" => Some(0x1B), "enter" | "return" => Some(0x0D), "del" => Some(0x2E), "ins" => Some(0x2D), "pgup" => Some(0x21), "pgdn" | "pgdown" => Some(0x22), "printscreen" | "prtsc" => Some(0x2C), "plus" => Some(0xBB), "minus" => Some(0xBD), _ => None }) }

// ---- sharing ------------------------------------------------------------------------------
#[derive(Serialize, Deserialize)] struct File { format: String, version: u32, keys: Vec<KeyAction> }
pub fn export(l: &[KeyAction]) -> String { serde_json::to_string_pretty(&File { format: "glass-shortcuts".into(), version: 1, keys: l.to_vec() }).unwrap() }
/// Reads a shared set. Lines that open files, run commands, or type for you are switched off until looked at.
pub fn import(s: &str) -> Result<(Vec<KeyAction>, usize), String> {
    if s.len() > 1 << 20 { return Err("That file is too large to hold shortcuts.".into()); } let f: File = serde_json::from_str(s.trim_start_matches('\u{feff}')).map_err(|_| "That file doesn't hold shortcuts.".to_string())?; if f.format != "glass-shortcuts" { return Err("That file doesn't hold shortcuts.".into()); } if f.version > 1 { return Err("Those shortcuts were made by a newer version of the app.".into()); }
    let mut n = 0; let mut l = f.keys; l.truncate(MAX_KEYS); clean(&mut l); for k in &mut l { if k.steps().iter().any(|a| action::reaches_out(a)) { k.off = true; n += 1; } } Ok((l, n))
}
pub fn clean(l: &mut Vec<KeyAction>) { l.truncate(MAX_KEYS); for k in l.iter_mut() { if k.key.is_some_and(|h| !h.valid()) { k.key = None; } if k.then.is_some_and(|h| h.vk == 0 || h.vk == 0x1B) { k.then = None; } k.more.truncate(MAX_STEPS - 1); k.name = k.name.chars().filter(|c| !c.is_control()).take(60).collect(); k.app = k.app.chars().filter(|c| !c.is_control()).take(120).collect(); } }

// ---- mouse ----------------------------------------------------------------------------------
choice!(Trig { Back = "Back side button", Forward = "Forward side button", Middle = "Middle button", Up = "Scroll up", Down = "Scroll down", HoldUp = "Hold right button, scroll up", HoldDown = "Hold right button, scroll down", HoldLeft = "Hold right button, left-click", HoldMiddle = "Hold right button, middle-click" } default Back);
impl Trig { pub fn hold(self) -> bool { matches!(self, Trig::HoldUp | Trig::HoldDown | Trig::HoldLeft | Trig::HoldMiddle) } /// Without a key these would take over everyday clicks and scrolling.
    pub fn needs_mod(self) -> bool { matches!(self, Trig::Middle | Trig::Up | Trig::Down) } }
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)] #[serde(default)] pub struct Combo { pub on: Trig, pub mods: u8, pub act: String }
impl Combo { pub fn works(&self) -> bool { !self.act.is_empty() && (!self.on.needs_mod() || self.mods != 0) } pub fn label(&self) -> String { let mut s = String::new(); for (m, n) in [(MOD_CTRL, "Ctrl + "), (MOD_ALT, "Alt + "), (MOD_SHIFT, "Shift + "), (MOD_WIN, "Win + ")] { if self.mods & m != 0 { s += n; } } s + self.on.label() } }
pub fn combo(l: &[Combo], on: Trig, mods: u8) -> Option<usize> { l.iter().position(|c| c.works() && c.on == on && c.mods == mods) }

/// What the cheat sheet shows: group, then (keys, what they do).
pub fn sheet(c: &Config, exe: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut m: BTreeMap<(usize, String), Vec<(String, String)>> = BTreeMap::new(); let mut put = |o: usize, g: &str, k: String, n: String| m.entry((o, g.to_string())).or_default().push((k, n));
    for e in entries(c) { let g = action::group(&e.act); let k = match e.then { Some(t) => format!("{}, {}", e.key.label(), t.label()), None => e.key.label() }; if !e.app.is_empty() { if app_is(&e.app, exe) { put(0, "In this program", k, e.name); } continue; } let o = action::GROUPS.iter().position(|x| *x == g).unwrap_or(99) + 1; put(o, g, k, e.name); }
    for x in &c.mouse.combos { if x.works() { put(200, "Mouse", x.label(), action::label(&x.act)); } } m.into_iter().map(|((_, g), v)| (g, v)).collect()
}

#[cfg(test)] mod t { use super::*;
    #[test] fn sets_are_sound() { let mut c = Config::default(); for i in 0..SETS.len() { let n = set_items(i).len(); for k in set_items(i) { assert!(k.key.unwrap().valid() && action::known(&k.act), "{:?}", k); assert!(warn(k.key.unwrap()).is_none(), "{:?}", k); } assert_eq!(add_set(&mut c, i), (n, 0), "{}", SETS[i].0); assert!(has_set(&c, i)); assert_eq!(add_set(&mut c, i), (0, 0)); } for i in 0..c.keys.len() { assert_eq!(clash(&c, i), None, "{:?}", c.keys[i]); } let n = c.keys.len(); drop_set(&mut c, 0); assert_eq!(c.keys.len(), n - set_items(0).len()); }
    #[test] fn finds_clashes() { let mut c = Config::default(); c.keys.push(KeyAction::new(3, 'G' as u16, "top")); assert_eq!(clash(&c, 0).as_deref(), Some("Open Settings")); c.keys[0].app = "chrome.exe".into(); assert_eq!(clash(&c, 0), None); c.keys.push(KeyAction { app: "Chrome".into(), ..KeyAction::new(3, 'G' as u16, "mute") }); assert!(clash(&c, 1).is_some()); c.keys[1].off = true; assert_eq!(clash(&c, 0), None); }
    #[test] fn two_step_and_plain_clash() { let mut c = Config::default(); let t = |v| Some(Hotkey { mods: 0, vk: v }); c.keys = vec![KeyAction { then: t(65), ..KeyAction::new(3, 0x20, "snip") }, KeyAction { then: t(66), ..KeyAction::new(3, 0x20, "calc") }]; assert_eq!(clash(&c, 0), None); c.keys.push(KeyAction::new(3, 0x20, "mute")); assert!(clash(&c, 0).is_some()); }
    #[test] fn reads_key_names() { assert_eq!(parse_keys("Ctrl+Shift+T"), Some(Hotkey { mods: 6, vk: 'T' as u16 })); assert_eq!(parse_keys("win + left"), Some(Hotkey { mods: 8, vk: 0x25 })); assert_eq!(parse_keys("F5"), Some(Hotkey { mods: 0, vk: 0x74 })); assert_eq!(parse_keys("Ctrl++"), Some(Hotkey { mods: 2, vk: 0xBB })); assert_eq!(parse_keys("ctrl"), None); assert_eq!(parse_keys("ctrl+banana"), None); assert_eq!(parse_keys("a+b"), None); for v in [0x0Du16, 0x1B, 0x25, 0x21, 0x60, 0x6B, 0xBC, 0x7B] { let h = Hotkey { mods: 2, vk: v }; assert_eq!(parse_keys(&h.label()), Some(h), "{}", h.label()); } }
    #[test] fn shared_files_are_safe() { let l = vec![KeyAction::new(3, 65, "top"), KeyAction::new(3, 66, "run:format c:"), KeyAction { more: vec!["open:C:\\x.exe".into()], ..KeyAction::new(3, 67, "mute") }]; let (n, off) = import(&export(&l)).unwrap(); assert_eq!(off, 2); assert!(!n[0].off && n[1].off && n[2].off); assert!(import("{}").is_err() && import("nope").is_err()); }
    #[test] fn programs() { assert!(app_is("chrome", "C:\\Program Files\\Google\\chrome.exe") && app_is("Chrome.EXE", "chrome.exe") && !app_is("", "a.exe") && !app_is("edge", "chrome.exe")); }
    #[test] fn sheet_groups() { let mut c = Config::default(); add_set(&mut c, 0); c.keys.push(KeyAction { app: "a.exe".into(), ..KeyAction::new(3, 90, "mute") }); let s = sheet(&c, "C:\\a.exe"); assert_eq!(s[0].0, "In this program"); assert!(s.iter().any(|g| g.0 == "Arrange")); assert_ne!(sheet(&c, "b.exe")[0].0, "In this program"); }
    #[test] fn mouse_combos() { let l = vec![Combo { on: Trig::Up, mods: 0, act: "volup".into() }, Combo { on: Trig::Up, mods: 2, act: "volup".into() }, Combo { on: Trig::Back, mods: 0, act: "mute".into() }]; assert_eq!(combo(&l, Trig::Up, 0), None); assert_eq!(combo(&l, Trig::Up, 2), Some(1)); assert_eq!(combo(&l, Trig::Back, 0), Some(2)); assert_eq!(l[1].label(), "Ctrl + Scroll up"); }
}
