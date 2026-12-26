use crate::{color::Rgb, material::{Material, Overrides, Surface, P}};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Bump when a stored field changes meaning, and add a step to `store::MIGRATIONS`.
pub const SCHEMA: u32 = 1;

macro_rules! choice { ($(#[$m:meta])* $n:ident { $($v:ident = $l:literal),* $(,)? } default $d:ident) => {
    $(#[$m])* #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "snake_case")]
    pub enum $n { $($v),* }
    impl Default for $n { fn default() -> Self { $n::$d } }
    impl $n { pub const ALL: &'static [$n] = &[$($n::$v),*]; pub fn label(self) -> &'static str { match self { $($n::$v => $l),* } } }
} }
choice!(Mode { System = "Follow Windows", Light = "Light", Dark = "Dark" } default System);
choice!(AccentSource { Manual = "Manual", Windows = "Windows accent", Wallpaper = "From wallpaper" } default Windows);
choice!(Shape { Bar = "Full bar", Floating = "Floating bar", Pills = "Pills" } default Floating);
choice!(Align { Unchanged = "Leave as is", Left = "Left", Center = "Center" } default Unchanged);
choice!(Maximized { Same = "No change", Solid = "More solid", Full = "Full bar", Native = "Windows bar" } default Same);
choice!(PerfMode { Quality = "Quality", Balanced = "Balanced", Efficiency = "Efficiency", Paused = "Paused" } default Balanced);
choice!(AutoMode { Nothing = "Do nothing", Efficiency = "Efficiency", Pause = "Pause" } default Efficiency);
choice!(BackdropSource { Wallpaper = "Wallpaper", Snapshot = "Snapshot", Live = "Live" } default Snapshot);
choice!(WidgetKind { Media = "Music", Mixer = "Volume mixer", Calendar = "Calendar", Clipboard = "Clipboard", Notes = "Notes", Todo = "To-do", System = "System monitor", Clock = "Clock and timers", Battery = "Batteries", Home = "Smart home", Weather = "Weather" } default Media);
choice!(Side { Auto = "Automatic", Left = "Left", Right = "Right" } default Auto);
choice!(Engine { Google = "Google", Bing = "Bing", DuckDuckGo = "DuckDuckGo", Brave = "Brave" } default Google);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub mode: Mode,
    pub accent_source: AccentSource,
    pub accent: Rgb,
    pub font: String,
    /// 85..=140 percent
    pub text_scale: f32,
    pub auto_contrast: bool,
    pub readable: bool,
    pub reduce_transparency: bool,
    pub reduce_motion: bool,
}
impl Default for Theme {
    fn default() -> Self { Theme { mode: Mode::System, accent_source: AccentSource::Windows, accent: Rgb(0x3D, 0x8B, 0xFF), font: "Segoe UI Variable Text".into(), text_scale: 100., auto_contrast: true, readable: false, reduce_transparency: false, reduce_motion: false } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskbarLayout {
    pub shape: Shape,
    pub inset_x: f32,
    pub inset_top: f32,
    pub inset_bottom: f32,
    pub pill_padding: f32,
}
impl Default for TaskbarLayout { fn default() -> Self { TaskbarLayout { shape: Shape::Floating, inset_x: 10., inset_top: 3., inset_bottom: 3., pill_padding: 8. } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitorTaskbar { pub enabled: bool, pub custom: bool, pub layout: TaskbarLayout }
impl Default for MonitorTaskbar { fn default() -> Self { MonitorTaskbar { enabled: true, custom: false, layout: TaskbarLayout::default() } } }

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Taskbar {
    pub enabled: bool,
    pub layout: TaskbarLayout,
    pub maximized: Maximized,
    pub align: Align,
    pub monitors: BTreeMap<String, MonitorTaskbar>,
}

/// Everything a theme file carries. Never contains accounts, notes or clipboard data.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub theme: Theme,
    pub glass: Overrides,
    pub surfaces: BTreeMap<Surface, Overrides>,
    pub taskbar: Taskbar,
    pub start_enabled: bool,
    pub flyouts_enabled: bool,
}
impl Profile {
    pub fn material(&self, s: Surface) -> Material { Material::resolve(&self.glass, self.surfaces.get(&s)) }
    pub fn layout_for(&self, monitor: &str) -> Option<&TaskbarLayout> {
        match self.taskbar.monitors.get(monitor) {
            Some(m) if !m.enabled => None,
            Some(m) if m.custom => Some(&m.layout),
            _ => Some(&self.taskbar.layout),
        }
    }
    pub fn validate(&mut self) {
        self.name = self.name.chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string();
        if self.name.is_empty() { self.name = "Untitled".into(); }
        if !self.theme.text_scale.is_finite() { self.theme.text_scale = 100.; }
        self.theme.text_scale = self.theme.text_scale.clamp(85., 140.);
        if self.theme.font.is_empty() || self.theme.font.len() > 80 { self.theme.font = Theme::default().font; }
        self.glass.validate();
        self.surfaces.values_mut().for_each(|o| o.validate());
        self.surfaces.retain(|_, o| !o.is_empty());
        let fix = |l: &mut TaskbarLayout| {
            let c = |v: f32, hi: f32, d: f32| if v.is_finite() { v.clamp(0., hi) } else { d };
            l.inset_x = c(l.inset_x, 600., 10.); l.inset_top = c(l.inset_top, 12., 3.); l.inset_bottom = c(l.inset_bottom, 12., 3.); l.pill_padding = c(l.pill_padding, 24., 8.);
        };
        fix(&mut self.taskbar.layout);
        self.taskbar.monitors.values_mut().for_each(|m| fix(&mut m.layout));
    }
    pub fn overrides_mut(&mut self, s: Option<Surface>) -> &mut Overrides { match s { None => &mut self.glass, Some(s) => self.surfaces.entry(s).or_default() } }
    /// Sheds effects the current conditions don't allow. `quality` 0 = efficiency, 1 = balanced, 2 = quality.
    pub fn effective(&self, s: Surface, quality: u8, dark: bool) -> Material {
        let mut m = self.material(s);
        if quality == 0 { for p in [P::Refraction, P::Dispersion, P::Noise, P::Reflection] { m.s(p, 0.); } m.s(P::Blur, m.g(P::Blur).min(16.)); }
        if quality < 2 { m.s(P::Dispersion, m.g(P::Dispersion) * 0.5); }
        if self.theme.readable { m.s(P::Opacity, m.g(P::Opacity).max(78.)); m.s(P::Blur, m.g(P::Blur).max(24.)); m.s(P::Refraction, m.g(P::Refraction).min(20.)); }
        if self.theme.reduce_transparency { m.s(P::Opacity, 100.); m.s(P::Refraction, 0.); m.s(P::Reflection, 0.); m.s(P::Noise, 0.); }
        let _ = dark;
        m
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey { pub mods: u8, pub vk: u16 }
pub const MOD_ALT: u8 = 1; pub const MOD_CTRL: u8 = 2; pub const MOD_SHIFT: u8 = 4; pub const MOD_WIN: u8 = 8;
impl Hotkey {
    pub fn label(self) -> String {
        let mut s = String::new();
        for (m, n) in [(MOD_CTRL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift"), (MOD_WIN, "Win")] { if self.mods & m != 0 { s += n; s += " + "; } }
        s + &match self.vk {
            0x30..=0x39 | 0x41..=0x5A => (self.vk as u8 as char).to_string(),
            0x70..=0x87 => format!("F{}", self.vk - 0x6F),
            0x20 => "Space".into(), 0x25 => "Left".into(), 0x26 => "Up".into(), 0x27 => "Right".into(), 0x28 => "Down".into(),
            0x21 => "Page Up".into(), 0x22 => "Page Down".into(), 0x23 => "End".into(), 0x24 => "Home".into(), 0x2D => "Insert".into(), 0x2E => "Delete".into(),
            0xBC => ",".into(), 0xBE => ".".into(), 0xBA => ";".into(), 0xBF => "/".into(), 0xC0 => "`".into(), 0xBD => "-".into(), 0xBB => "=".into(),
            0x0D => "Enter".into(), 0x08 => "Backspace".into(), 0x09 => "Tab".into(), 0x1B => "Esc".into(), 0x13 => "Pause".into(), 0x14 => "Caps Lock".into(), 0x90 => "Num Lock".into(), 0x91 => "Scroll Lock".into(), 0x2C => "Print Screen".into(), 0x5D => "Menu".into(),
            0x60..=0x69 => format!("Num {}", self.vk - 0x60), 0x6A => "Num *".into(), 0x6B => "Num Plus".into(), 0x6D => "Num Minus".into(), 0x6E => "Num .".into(), 0x6F => "Num /".into(), 0xDB => "[".into(), 0xDC => "\\".into(), 0xDD => "]".into(), 0xDE => "'".into(), 0xE2 => "<".into(),
            0xAD => "Mute key".into(), 0xAE => "Volume Down key".into(), 0xAF => "Volume Up key".into(), 0xB0 => "Next Track key".into(), 0xB1 => "Previous Track key".into(), 0xB2 => "Stop key".into(), 0xB3 => "Play key".into(), 0xB4 => "Mail key".into(), 0xB5 => "Media key".into(), 0xB6 => "App 1 key".into(), 0xB7 => "Calculator key".into(), 0xA6 => "Browser Back".into(), 0xA7 => "Browser Forward".into(), 0xA8 => "Browser Refresh".into(), 0xAC => "Browser Home".into(), 0xAA => "Browser Search".into(),
            v => format!("Key {v}"),
        }
    }
    /// A global shortcut must not swallow ordinary typing.
    pub fn valid(self) -> bool { self.vk != 0 && ((self.mods & (MOD_ALT | MOD_CTRL | MOD_WIN)) != 0 || (0x70..=0x87).contains(&self.vk) || (0xA6..=0xB7).contains(&self.vk) || [0x13, 0x91].contains(&self.vk)) }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts { pub settings: Option<Hotkey>, pub search: Option<Hotkey>, pub pause: Option<Hotkey>, pub restore: Option<Hotkey>, pub widgets: Option<Hotkey>, /// Shows the list of every shortcut
    pub sheet: Option<Hotkey>, pub profiles: BTreeMap<String, Hotkey>, /// Own shortcuts rest while a fullscreen app is in front
    pub rest: bool, /// Say on screen what a shortcut did
    pub tell: bool, /// Show the choices after the first of two keys
    pub hint: bool, pub hint_secs: f32 }
impl Default for Shortcuts {
    fn default() -> Self {
        let k = |m, c: char| Some(Hotkey { mods: m, vk: c as u16 });
        Shortcuts { settings: k(MOD_CTRL | MOD_ALT, 'G'), search: Some(Hotkey { mods: MOD_ALT, vk: 0x20 }), pause: k(MOD_CTRL | MOD_ALT, 'P'), restore: k(MOD_CTRL | MOD_ALT | MOD_SHIFT, 'R'), widgets: k(MOD_CTRL | MOD_ALT, 'W'), sheet: Some(Hotkey { mods: MOD_CTRL | MOD_ALT, vk: 0xBF }), profiles: BTreeMap::new(), rest: false, tell: false, hint: true, hint_secs: 3. }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Perf { pub mode: PerfMode, pub fullscreen: AutoMode, pub battery: AutoMode, pub remote: AutoMode, pub backdrop: BackdropSource, pub live_fps: f32 }
impl Default for Perf { fn default() -> Self { Perf { mode: PerfMode::Balanced, fullscreen: AutoMode::Pause, battery: AutoMode::Efficiency, remote: AutoMode::Efficiency, backdrop: BackdropSource::Snapshot, live_fps: 12. } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Widget { pub enabled: bool, pub detached: bool, pub x: i32, pub y: i32, pub w: f32, pub h: f32, pub opacity: Option<f32> }
impl Default for Widget { fn default() -> Self { Widget { enabled: true, detached: false, x: 80, y: 80, w: 320., h: 0., opacity: None } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Widgets {
    pub items: BTreeMap<String, Widget>,
    pub order: Vec<WidgetKind>,
    pub locked: bool,
    pub gap: f32,
    pub columns: f32,
    pub sample_secs: f32,
    pub show_gpu: bool, pub show_net: bool, pub show_disk: bool,
    pub clip_days: f32, pub clip_items: f32, pub clip_kb: f32, pub clip_images: bool,
    pub week_starts_monday: bool,
    /// Clicking a clipboard item also pastes it into the app you were using.
    pub clip_paste: bool,
    /// Detached widgets sit on the desktop, under other windows.
    pub behind: bool,
    pub google_client_id: String,
    pub google_calendars: Vec<String>,
    pub google_connected: bool,
}
impl Default for Widgets {
    fn default() -> Self {
        let mut items = BTreeMap::new();
        for k in WidgetKind::ALL { items.insert(k.id().to_string(), Widget { enabled: !matches!(k, WidgetKind::Clipboard | WidgetKind::Home | WidgetKind::Weather), ..Default::default() }); }
        Widgets { items, order: WidgetKind::ALL.to_vec(), locked: false, gap: 12., columns: 2., sample_secs: 2., show_gpu: true, show_net: true, show_disk: true, clip_days: 7., clip_items: 100., clip_kb: 256., clip_images: true, clip_paste: true, behind: true, week_starts_monday: false, google_client_id: String::new(), google_calendars: vec![], google_connected: false }
    }
}
impl WidgetKind { pub fn id(self) -> &'static str { match self { WidgetKind::Media => "media", WidgetKind::Mixer => "mixer", WidgetKind::Calendar => "calendar", WidgetKind::Clipboard => "clipboard", WidgetKind::Notes => "notes", WidgetKind::Todo => "todo", WidgetKind::System => "system", WidgetKind::Clock => "clock", WidgetKind::Battery => "battery", WidgetKind::Home => "home", WidgetKind::Weather => "weather" } } }
impl Widgets {
    pub fn get(&self, k: WidgetKind) -> Widget { self.items.get(k.id()).cloned().unwrap_or_default() }
    pub fn get_mut(&mut self, k: WidgetKind) -> &mut Widget { self.items.entry(k.id().into()).or_default() }
}

/// The row of small glass buttons on the taskbar itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Strip { pub enabled: bool, pub search: bool, pub pills: Vec<WidgetKind>, pub side: Side, pub all_monitors: bool, /// Buttons that run an action
    pub acts: Vec<String>, pub gap: f32, /// Icons without words
    pub compact: bool, pub size: f32 }
impl Default for Strip { fn default() -> Self { Strip { enabled: true, search: true, pills: vec![WidgetKind::Media, WidgetKind::Calendar, WidgetKind::System, WidgetKind::Clipboard, WidgetKind::Notes, WidgetKind::Todo, WidgetKind::Clock], side: Side::Auto, all_monitors: false, acts: vec![], gap: 6., compact: false, size: 100. } } }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Island { pub enabled: bool, pub toasts: bool, pub hover: bool, pub secs: f32, pub sound: usize, pub sound_on: bool, pub volume: f32, /// -100 to 100 along the top edge
    pub offset: f32, /// What it says when nothing is going on; empty = the time
    pub idle: String, pub glow: bool, pub slim: crate::extra::Slim, pub height: f32, pub wide: f32, /// Tabs that show, in order; numbers match `ISLAND_TABS`
    pub tabs: Vec<u8>, /// Buttons on its shortcuts tab
    pub acts: Vec<String> }
pub const ISLAND_TABS: [(&str, &str); 7] = [("Now", "clock"), ("Music", "music"), ("System", "pulse"), ("Volume", "speaker"), ("Shortcuts", "bolt"), ("Alerts", "bell"), ("File shelf", "folder")];
impl Default for Island { fn default() -> Self { Island { enabled: false, toasts: true, hover: true, secs: 6., sound: 1, sound_on: false, volume: 45., offset: 0., idle: String::new(), glow: false, slim: Default::default(), height: 30., wide: 440., tabs: (0..7).collect(), acts: ["search", "widgets", "settings", "lock", "taskbar", "pause", "timer5", "taskmgr"].map(String::from).to_vec() } } }
choice!(Opening { Liquid = "Liquid", Grow = "Grow", Slide = "Slide", Fade = "Fade", Plain = "None" } default Liquid);
choice!(TrayIcon { Color = "Color", White = "White", Black = "Black" } default Color);
choice!(Spot { Middle = "Upper middle", Top = "Top", Center = "Center" } default Middle);
/// How the app itself moves and behaves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feel { /// Percent of normal
    pub speed: f32, pub open: Opening, pub tray_icon: TrayIcon, pub tray_click: String, pub tray_middle: String, pub tips: bool, /// Rows, buttons and text in Settings
    pub roomy: bool, /// A dated copy of the settings once a day
    pub copies: bool }
impl Default for Feel { fn default() -> Self { Feel { speed: 100., open: Opening::Liquid, tray_icon: TrayIcon::Color, tray_click: "settings".into(), tray_middle: "widgets".into(), tips: true, roomy: false, copies: true } } }
/// A word for quick search: "yt cats" opens the address with the rest in place of {q}; an action just runs.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)] #[serde(default)] pub struct Word { pub word: String, pub to: String }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Find { pub rows: f32, pub width: f32, pub spot: Spot, pub words: Vec<Word>, pub keys: bool }
impl Default for Find { fn default() -> Self { let w = |w: &str, t: &str| Word { word: w.into(), to: t.into() }; Find { rows: 8., width: 640., spot: Spot::Middle, keys: true, words: vec![w("yt", "https://www.youtube.com/results?search_query={q}"), w("w", "https://en.wikipedia.org/w/index.php?search={q}"), w("gh", "https://github.com/search?q={q}"), w("maps", "https://www.google.com/maps/search/{q}")] } } }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extras { pub dock: bool, pub dock_size: f32, pub terminal: bool, pub search_files: bool, pub search_web: bool, pub engine: Engine, pub language: usize, pub check_updates: bool, /// Version that ran last, to say when an update went in
    pub last_version: String, pub timer_sound: usize, pub timer_volume: f32, pub timer_rising: bool, pub timer_repeat: f32, pub clock_24h: bool }
impl Default for Extras { fn default() -> Self { Extras { dock: false, dock_size: 130., terminal: false, search_files: true, search_web: true, engine: Engine::Google, language: 0, check_updates: true, last_version: String::new(), timer_sound: 2, timer_volume: 70., timer_rising: true, timer_repeat: 5., clock_24h: false } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub schema: u32,
    pub first_run_done: bool,
    pub start_with_windows: bool,
    pub restore_on_exit: bool,
    /// Draw glass even though transparency effects are switched off in Windows.
    pub glass_anyway: bool,
    pub enabled: bool,
    pub perf: Perf,
    pub shortcuts: Shortcuts,
    pub widgets: Widgets,
    pub strip: Strip,
    pub island: Island,
    pub extras: Extras,
    pub feel: Feel, pub find: Find,
    pub zones: crate::layouts::Zones, pub layouts: Vec<crate::layouts::Layout>,
    pub docks: Vec<crate::desk::Dock>, pub mouse: crate::desk::Mouse, pub keys: Vec<crate::desk::KeyAction>, pub frames: crate::desk::Frames, pub bar: crate::desk::Bar, pub place: crate::desk::Place, pub desktop: crate::extra::Desktop, pub day: crate::extra::Day, pub tools: crate::extra::Tools,
    pub devices: Vec<crate::home::Device>,
    pub rules: Vec<crate::automation::Rule>,
    /// Which batch of starting styles this file has already received.
    pub preset_batch: u32,
    pub profiles: Vec<Profile>,
    pub active: usize,
}
impl Default for Config {
    fn default() -> Self { Config { schema: SCHEMA, first_run_done: false, start_with_windows: false, restore_on_exit: true, glass_anyway: false, enabled: true, perf: Perf::default(), shortcuts: Shortcuts::default(), widgets: Widgets::default(), strip: Strip::default(), island: Island::default(), extras: Extras::default(), feel: Feel::default(), find: Find::default(), zones: Default::default(), layouts: vec![], docks: vec![Default::default()], mouse: Default::default(), keys: vec![], frames: Default::default(), bar: Default::default(), place: Default::default(), desktop: Default::default(), day: Default::default(), tools: Default::default(), devices: vec![], rules: vec![], preset_batch: crate::presets::BATCH, profiles: crate::presets::all(), active: 0 } }
}
impl Config {
    pub fn validate(&mut self) {
        self.schema = SCHEMA;
        if self.profiles.is_empty() { self.profiles = crate::presets::all(); }
        self.profiles.iter_mut().for_each(|p| p.validate());
        for i in 0..self.profiles.len() {
            let n = unique_name(&self.profiles[..i], &self.profiles[i].name); self.profiles[i].name = n;
        }
        if self.active >= self.profiles.len() { self.active = 0; }
        let w = &mut self.widgets;
        let c = |v: &mut f32, lo: f32, hi: f32, d: f32| *v = if v.is_finite() { v.clamp(lo, hi) } else { d };
        c(&mut w.gap, 0., 40., 12.); c(&mut w.columns, 1., 3., 2.); c(&mut w.sample_secs, 1., 30., 2.);
        c(&mut w.clip_days, 0., 30., 7.); c(&mut w.clip_items, 10., 500., 100.); c(&mut w.clip_kb, 16., 2048., 256.);
        c(&mut self.perf.live_fps, 4., 30., 12.);
        for i in w.items.values_mut() { c(&mut i.w, 240., 640., 320.); c(&mut i.h, 0., 900., 0.); if let Some(o) = &mut i.opacity { c(o, 0., 100., 24.); } }
        w.order.dedup();
        for k in WidgetKind::ALL { w.items.entry(k.id().into()).or_insert_with(|| Widget { enabled: !matches!(k, WidgetKind::Clipboard | WidgetKind::Home | WidgetKind::Weather), ..Default::default() }); if !w.order.contains(k) { w.order.push(*k); } }
        let mut seen = vec![]; w.order.retain(|k| { let n = !seen.contains(k); seen.push(*k); n });
        if self.docks.is_empty() { self.docks.push(Default::default()); } self.docks.truncate(4); self.docks.iter_mut().for_each(|d| d.validate()); crate::keys::clean(&mut self.keys); self.zones.validate(); crate::layouts::clean(&mut self.layouts); self.mouse.combos.truncate(40);
        c(&mut self.mouse.volume_step, 1., 10., 2.); c(&mut self.mouse.corner_ms, 0., 1500., 250.); c(&mut self.frames.dim_by, 5., 85., 35.); c(&mut self.bar.clock_size, 9., 20., 12.); c(&mut self.bar.icon, 60., 140., 100.); c(&mut self.bar.round, 0., 24., 10.); c(&mut self.bar.tray, 20., 44., 32.); for t in [&mut self.bar.clock_top, &mut self.bar.clock_bottom] { if t.len() > 200 { *t = t.chars().take(100).collect(); } }
        let mut seen = vec![]; self.strip.pills.retain(|k| { let n = !seen.contains(k); seen.push(*k); n });
        c(&mut self.island.secs, 2., 20., 6.); c(&mut self.island.volume, 0., 100., 45.); self.island.sound = self.island.sound.min(7);
        let e = &mut self.extras; c(&mut e.dock_size, 105., 160., 130.); c(&mut e.timer_volume, 0., 100., 70.); c(&mut e.timer_repeat, 1., 20., 5.); e.timer_sound = e.timer_sound.min(7); if e.language >= crate::lang::LANGS.len() { e.language = 0; }
        { let f = &mut self.feel; c(&mut f.speed, 40., 300., 100.); let f = &mut self.find; c(&mut f.rows, 4., 12., 8.); c(&mut f.width, 480., 960., 640.); f.words.truncate(60); for w in &mut f.words { w.word = w.word.chars().filter(|c| !c.is_whitespace() && !c.is_control()).take(20).collect(); if w.to.len() > 500 { w.to.clear(); } } c(&mut self.shortcuts.hint_secs, 1., 10., 3.); let s = &mut self.strip; c(&mut s.gap, 0., 24., 6.); c(&mut s.size, 80., 120., 100.); s.acts.truncate(12); let i = &mut self.island; c(&mut i.wide, 400., 640., 440.); let mut seen = vec![]; i.tabs.retain(|t| { let n = *t < 7 && !seen.contains(t); seen.push(*t); n }); if i.tabs.is_empty() { i.tabs.push(0); } i.acts.resize(8, String::new()); }
        self.desktop.validate(); self.tools.validate(); { let i = &mut self.island; c(&mut i.offset, -100., 100., 0.); c(&mut i.height, 24., 44., 30.); if i.idle.len() > 200 { i.idle = i.idle.chars().take(100).collect(); } } self.rules.truncate(40); self.devices.truncate(80);
        let names: Vec<String> = self.profiles.iter().map(|p| p.name.clone()).collect();
        self.shortcuts.profiles.retain(|n, h| names.contains(n) && h.valid());
    }
    /// Adds styles introduced since this file was written, once, using the current on/off choices.
    pub fn add_new_presets(&mut self) { if self.preset_batch >= crate::presets::BATCH { return; } self.preset_batch = crate::presets::BATCH; let c = self.profile().taskbar.enabled; let (s, f) = (self.profile().start_enabled, self.profile().flyouts_enabled); for mut p in crate::presets::all() { if !self.profiles.iter().any(|x| x.name == p.name) { p.taskbar.enabled = c; p.start_enabled = s; p.flyouts_enabled = f; self.profiles.push(p); } } }
    pub fn profile(&self) -> &Profile { &self.profiles[self.active.min(self.profiles.len() - 1)] }
}
pub fn unique_name(existing: &[Profile], want: &str) -> String {
    let taken = |n: &str| existing.iter().any(|p| p.name.eq_ignore_ascii_case(n));
    if !taken(want) { return want.into(); }
    (2..).map(|i| format!("{want} ({i})")).find(|n| !taken(n)).unwrap()
}

#[derive(Serialize, Deserialize)]
struct ProfileFile { format: String, version: u32, profile: Profile }
pub fn export_profile(p: &Profile) -> String {
    let mut p = p.clone();
    p.taskbar.monitors.clear(); // hardware identifiers stay on this PC
    serde_json::to_string_pretty(&ProfileFile { format: "liquid-glass-profile".into(), version: 1, profile: p }).unwrap()
}
pub fn import_profile(s: &str) -> Result<Profile, String> {
    if s.len() > 1 << 20 { return Err("That file is too large to be a profile.".into()); }
    let f: ProfileFile = serde_json::from_str(s.trim_start_matches('\u{feff}')).map_err(|e| format!("That file isn't a readable profile ({e})."))?;
    if f.format != "liquid-glass-profile" { return Err("That file isn't a glass profile.".into()); }
    if f.version > 1 { return Err("That profile was made by a newer version of the app.".into()); }
    let mut p = f.profile; p.validate(); Ok(p)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn defaults_are_valid_and_stable() { let mut c = Config::default(); let d = c.clone(); c.validate(); assert_eq!(c, d); }
    #[test] fn roundtrip() { let c = Config::default(); let s = serde_json::to_string(&c).unwrap(); assert_eq!(serde_json::from_str::<Config>(&s).unwrap(), c); }
    #[test] fn profile_roundtrip() { for p in crate::presets::all() { assert_eq!(import_profile(&export_profile(&p)).unwrap(), p); } }
    #[test] fn import_rejects() { assert!(import_profile("{}").is_err()); assert!(import_profile(r#"{"format":"x","version":1,"profile":{}}"#).is_err()); assert!(import_profile(r#"{"format":"liquid-glass-profile","version":9,"profile":{}}"#).is_err()); }
    #[test] fn export_has_no_private_data() {
        let mut c = Config::default(); c.widgets.google_client_id = "SECRET-ID".into();
        c.profiles[0].taskbar.monitors.insert("MONITOR-SERIAL".into(), Default::default());
        let s = export_profile(c.profile()); assert!(!s.contains("SECRET-ID") && !s.contains("MONITOR-SERIAL"));
    }
    #[test] fn hostile_values() {
        let mut c: Config = serde_json::from_str(r#"{"active":99,"profiles":[{"name":"","theme":{"text_scale":9000}},{"name":"A"},{"name":"a"}]}"#).unwrap();
        c.validate(); assert_eq!(c.active, 0); assert_eq!(c.profiles[0].theme.text_scale, 140.); assert_ne!(c.profiles[1].name, c.profiles[2].name);
    }
    #[test] fn old_files_gain_new_styles_once() { let mut c: Config = serde_json::from_str(r#"{"schema":1,"preset_batch":0,"profiles":[{"name":"Mine"}]}"#).unwrap(); c.validate(); c.add_new_presets(); let n = c.profiles.len(); assert!(n > 10 && c.profiles[0].name == "Mine"); c.profiles.pop(); c.add_new_presets(); assert_eq!(c.profiles.len(), n - 1); }
    #[test] fn hotkeys() { assert!(!Hotkey { mods: MOD_SHIFT, vk: 65 }.valid()); assert_eq!(Shortcuts::default().settings.unwrap().label(), "Ctrl + Alt + G"); }
    #[test] fn reduced_transparency_is_opaque() { let mut p = Profile::default(); p.theme.reduce_transparency = true; assert_eq!(p.effective(Surface::Widgets, 2, true).g(P::Opacity), 100.); }
}
