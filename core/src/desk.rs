//! Settings for the dock, mouse actions, window frames and taskbar details.
use crate::color::Rgb;
use serde::{Deserialize, Serialize};
macro_rules! choice { ($n:ident { $($v:ident = $l:literal),* $(,)? } default $d:ident) => {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "snake_case")] pub enum $n { $($v),* }
    impl Default for $n { fn default() -> Self { $n::$d } }
    impl $n { pub const ALL: &'static [$n] = &[$($n::$v),*]; pub fn label(self) -> &'static str { match self { $($n::$v => $l),* } } }
} }
choice!(Edge { Bottom = "Bottom", Top = "Top", Left = "Left", Right = "Right" } default Bottom);
choice!(DockHide { Never = "Never", Smart = "When covered", Always = "Always" } default Smart);
choice!(Hover { Magnify = "Magnify", Lift = "Lift", Pop = "Pop", Swing = "Swing", Wobble = "Wobble", Spin = "Spin", Jelly = "Jelly", Glow = "Glow", Plain = "None" } default Magnify);
choice!(Launch { Bounce = "Bounce", Pulse = "Pulse", Fade = "Fade", Spin = "Spin", Flip = "Flip", Jelly = "Jelly", Rocket = "Fly off", Plain = "None" } default Bounce);
choice!(ItemKind { App = "App", File = "File or folder", Action = "Action", Group = "Launch several", Gap = "Separator", Clock = "Clock", Weather = "Weather", Bin = "Recycle Bin", System = "CPU and memory", Net = "Network speed", Disk = "Disk space", Battery = "Battery", Moon = "Moon phase", Date = "Date", Media = "Now playing", Volume = "Volume", World = "World clock", Shelf = "Shelf", Space = "Empty space" } default App);
choice!(IconLook { Normal = "Original", GrayRest = "Gray until pointed at", Gray = "Gray", Tint = "Accent tint" } default Normal);
choice!(Mark { Dots = "Dots", Line = "Line", Glow = "Glow", Count = "Number", Plain = "None" } default Dots);
choice!(Middle { New = "Open another", Close = "Close", Minimize = "Minimize", Nothing = "Nothing" } default New);
choice!(Wheel { Windows = "Switch windows", Volume = "Volume", Nothing = "Nothing" } default Windows);
impl Edge { pub fn side(self) -> bool { matches!(self, Edge::Left | Edge::Right) } }
impl ItemKind { pub fn module(self) -> bool { !matches!(self, ItemKind::App | ItemKind::File | ItemKind::Action | ItemKind::Group | ItemKind::Shelf) } pub fn blank(self) -> bool { matches!(self, ItemKind::Gap | ItemKind::Space) } pub const MODULES: [ItemKind; 15] = [ItemKind::Gap, ItemKind::Clock, ItemKind::Weather, ItemKind::Bin, ItemKind::System, ItemKind::Net, ItemKind::Disk, ItemKind::Battery, ItemKind::Moon, ItemKind::Date, ItemKind::Media, ItemKind::Volume, ItemKind::World, ItemKind::Shelf, ItemKind::Space]; }

/// `target`: app id, path, action id, or several of them on separate lines for a group.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)] #[serde(default)]
pub struct Item { pub kind: ItemKind, pub target: String, pub name: String, /// Own picture (PNG or ICO)
    pub icon: String }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Dock { pub on: bool, pub edge: Edge, /// Monitor device name; empty = main monitor
    pub monitor: String, pub size: f32, pub zoom: f32, pub gap: f32, /// -100 to 100 along the edge, 0 = centered
    pub offset: f32, pub margin: f32, pub hide: DockHide, pub hover: Hover, pub launch: Launch, pub running: bool, pub labels: bool, pub reflect: bool, pub glass: bool, pub locked: bool, /// Only windows from the dock's own monitor
    pub own: bool, pub icons: IconLook, pub mark: Mark, pub middle: Middle, pub wheel: Wheel, pub poof: bool, /// Stretch the background from edge to edge
    pub wide: bool, /// Its own glass instead of the profile's
    pub skin: bool, pub skin_tint: Rgb, pub skin_amount: f32, pub skin_solid: f32, pub skin_round: f32, pub items: Vec<Item> }
impl Default for Dock { fn default() -> Self { let i = |kind, target: &str, name: &str| Item { kind, target: target.into(), name: name.into(), icon: String::new() };
    Dock { on: false, edge: Edge::Bottom, monitor: String::new(), size: 48., zoom: 1.6, gap: 8., offset: 0., margin: 8., hide: DockHide::Smart, hover: Hover::Magnify, launch: Launch::Bounce, running: true, labels: true, reflect: false, glass: true, locked: false, own: false, icons: IconLook::Normal, mark: Mark::Dots, middle: Middle::New, wheel: Wheel::Windows, poof: true, wide: false, skin: false, skin_tint: Rgb(20, 24, 40), skin_amount: 30., skin_solid: 30., skin_round: 22.,
        items: vec![i(ItemKind::Action, "start", "Start"), i(ItemKind::Action, "search", "Quick search"), i(ItemKind::Action, "explorer", "File Explorer"), i(ItemKind::Gap, "", ""), i(ItemKind::Clock, "", ""), i(ItemKind::System, "", ""), i(ItemKind::Bin, "", "")] } } }
impl Dock { pub fn validate(&mut self) { let c = |v: f32, a: f32, b: f32, d: f32| if v.is_finite() { v.clamp(a, b) } else { d }; self.size = c(self.size, 24., 96., 48.); self.zoom = c(self.zoom, 1., 2.5, 1.6); self.gap = c(self.gap, 0., 64., 8.); self.skin_amount = c(self.skin_amount, 0., 100., 30.); self.skin_solid = c(self.skin_solid, 0., 100., 30.); self.skin_round = c(self.skin_round, 0., 40., 22.); self.offset = c(self.offset, -100., 100., 0.); self.margin = c(self.margin, 0., 60., 8.); self.items.truncate(60); } }
/// Sizes along the dock while the pointer is at `at`: (center, scale) per item. Growth pushes neighbors apart around the pointer.
pub fn layout(sizes: &[f32], gap: f32, zoom: f32, at: Option<f32>, amount: f32) -> (Vec<(f32, f32)>, f32) {
    let base: f32 = sizes.iter().sum::<f32>() + gap * sizes.len().saturating_sub(1) as f32; let mut x = -base / 2.; let mut v = vec![];
    for s in sizes { let c = x + s / 2.; let k = match at { Some(p) => { let d = ((p - c) / 130.).abs().min(1.); 1. + (zoom - 1.) * amount * 0.5 * (1. + (d * std::f32::consts::PI).cos()) } None => 1. }; v.push((c, k)); x += s + gap; }
    let wide: f32 = sizes.iter().zip(&v).map(|(s, (_, k))| s * k).sum::<f32>() + gap * sizes.len().saturating_sub(1) as f32;
    // The point under the pointer keeps its relative place, so icons don't run away from it.
    let f = at.map(|p| ((p + base / 2.) / base.max(1.)).clamp(0., 1.)).unwrap_or(0.5); let mut x = -base / 2. - (wide - base) * f; for (s, i) in sizes.iter().zip(&mut v) { let w = s * i.1; i.0 = x + w / 2.; x += w + gap; } (v, wide)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Mouse { pub volume: bool, pub volume_step: f32, pub volume_ctrl_device: bool, pub middle_close: bool, pub empty_double: String, pub empty_middle: String, pub title_middle: String, pub desk_double: String, pub desk_middle: String, pub edges: [String; 4], pub shake: bool, pub corners: [String; 4], pub corner_ms: f32, pub drag: bool, pub fade: bool, /// Buttons and scrolling with keys held
    pub combos: Vec<Combo> }
impl Default for Mouse { fn default() -> Self { Mouse { volume: false, volume_step: 2., volume_ctrl_device: false, middle_close: false, empty_double: String::new(), empty_middle: String::new(), title_middle: String::new(), desk_double: String::new(), desk_middle: String::new(), edges: Default::default(), shake: false, corners: Default::default(), corner_ms: 250., drag: false, fade: false, combos: vec![] } } }
impl Mouse { pub fn any(&self) -> bool { self.combos.iter().any(|c| c.works()) || self.volume || self.volume_ctrl_device || self.middle_close || self.drag || self.fade || self.shake || self.corners.iter().chain(&self.edges).chain([&self.desk_middle, &self.empty_double, &self.empty_middle, &self.title_middle, &self.desk_double]).any(|s| !s.is_empty()) } pub fn bar(&self) -> bool { self.middle_close || !self.empty_double.is_empty() || !self.empty_middle.is_empty() } }
pub use crate::keys::{Combo, KeyAction, Trig};

choice!(Corner { Windows = "As Windows", Square = "Square", Small = "Slightly round", Round = "Round" } default Windows);
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Frames { pub border: bool, pub accent: bool, pub color: Rgb, pub quiet: bool, pub corner: Corner, pub center_new: bool, pub dim: bool, pub dim_by: f32, pub pin_border: bool }
impl Default for Frames { fn default() -> Self { Frames { border: false, accent: true, color: Rgb(61, 139, 255), quiet: false, corner: Corner::Windows, center_new: false, dim: false, dim_by: 35., pin_border: true } } }

/// Small changes inside the real taskbar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Bar { pub clock: bool, pub clock_top: String, pub clock_bottom: String, pub clock_size: f32, pub hide_date: bool, pub hide_start: bool, pub hide_arrow: bool, pub hide_corner: bool, pub icon: f32, pub round: f32, pub round_on: bool, pub dots: bool, pub dots_accent: bool, pub dots_color: Rgb, pub tray: f32, pub hide_max: bool }
impl Default for Bar { fn default() -> Self { Bar { clock: false, clock_top: "{time}  {ss}".into(), clock_bottom: "{ddd}, {mmm} {d}  ·  CPU {cpu}".into(), clock_size: 12., hide_date: false, hide_start: false, hide_arrow: false, hide_corner: false, icon: 100., round: 10., round_on: false, dots: false, dots_accent: true, dots_color: Rgb(61, 139, 255), tray: 32., hide_max: false } } }
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)] #[serde(default)] pub struct Place { pub name: String, pub lat: f64, pub lon: f64, pub fahrenheit: bool }

/// What the clock can show.
#[derive(Clone, Debug, Default)] pub struct Facts { pub y: i64, pub mo: u32, pub d: u32, pub wd: usize, pub h: u32, pub mi: u32, pub s: u32, pub h24: bool, pub lang: usize, pub cpu: Option<f32>, pub ram: Option<f32>, pub gpu: Option<f32>, pub down: Option<f64>, pub up: Option<f64>, pub weather: Option<String>, pub battery: Option<u8>, pub up_secs: u64, pub moon: &'static str }
pub const TOKENS: [&str; 26] = ["{time}", "{h}", "{hh}", "{H}", "{HH}", "{mm}", "{ss}", "{ampm}", "{day}", "{ddd}", "{d}", "{dd}", "{month}", "{mmm}", "{M}", "{yyyy}", "{week}", "{cpu}", "{ram}", "{gpu}", "{down}", "{up}", "{weather}", "{battery}", "{uptime}", "{moon}"];
pub fn speed(b: f64) -> String { if b >= 1048576. { format!("{:.1} MB/s", b / 1048576.) } else { format!("{:.0} KB/s", b / 1024.) } }
pub fn clock(f: &str, a: &Facts) -> String {
    let h12 = (a.h + 11) % 12 + 1; let day = crate::lang::tr(a.lang, crate::calendar::LONGDAYS[a.wd % 7]); let sd = crate::lang::tr(a.lang, crate::calendar::WEEKDAYS[a.wd % 7]); let mon = crate::calendar::MONTHS[(a.mo.max(1) - 1) as usize % 12]; let pct = |v: Option<f32>| v.map(|v| format!("{v:.0}%")).unwrap_or("–".into()); let sp = |v: Option<f64>| v.map(speed).unwrap_or("–".into());
    let mut o = String::new(); let mut r = f; while let Some(i) = r.find('{') { o += &r[..i]; let Some(j) = r[i..].find('}') else { o += &r[i..]; return o }; let t = &r[i + 1..i + j];
        match t { "time" => o += &if a.h24 { format!("{:02}:{:02}", a.h, a.mi) } else { format!("{h12}:{:02} {}", a.mi, if a.h < 12 { "AM" } else { "PM" }) }, "h" => o += &h12.to_string(), "hh" => o += &format!("{h12:02}"), "H" => o += &a.h.to_string(), "HH" => o += &format!("{:02}", a.h), "mm" => o += &format!("{:02}", a.mi), "ss" => o += &format!("{:02}", a.s), "ampm" => o += if a.h < 12 { "AM" } else { "PM" }, "day" => o += day, "ddd" => o += sd, "d" => o += &a.d.to_string(), "dd" => o += &format!("{:02}", a.d), "month" => o += mon, "mmm" => o += &mon[..3], "M" => o += &a.mo.to_string(), "yyyy" => o += &a.y.to_string(), "week" => o += &iso_week(a.y, a.mo, a.d).to_string(),
            "cpu" => o += &pct(a.cpu), "ram" => o += &pct(a.ram), "gpu" => o += &pct(a.gpu), "down" => o += &sp(a.down), "up" => o += &sp(a.up), "weather" => o += a.weather.as_deref().unwrap_or("–"), "uptime" => { let h = a.up_secs / 3600; if h >= 24 { o += &format!("{}d {}h", h / 24, h % 24); } else { o += &format!("{h}h {:02}m", a.up_secs / 60 % 60); } } "moon" => o += a.moon, "battery" => o += &a.battery.map(|b| format!("{b}%")).unwrap_or("–".into()), _ => { o.push('{'); o += t; o.push('}'); } } r = &r[i + j + 1..]; } o + r
}
/// Needs system numbers, or only the time.
pub fn wants(f: &str) -> (bool, bool) { (["{cpu}", "{ram}", "{gpu}", "{down}", "{up}"].iter().any(|t| f.contains(t)), f.contains("{weather}")) }
pub fn iso_week(y: i64, m: u32, d: u32) -> u32 { let n = crate::calendar::days(y as i32, m, d); let wd = (crate::calendar::weekday(n) as i64 + 6) % 7; let th = n - wd + 3; let (ty, _, _) = crate::calendar::civil(th); let first = crate::calendar::days(ty as i32, 1, 1); ((th - first) / 7 + 1) as u32 }
/// 0 = new moon, 0.5 = full moon.
pub fn moon(unix: i64) -> f32 { let p = (unix as f64 - 947182440.) / (29.530588853 * 86400.); (p - p.floor()) as f32 }
pub fn moon_name(p: f32) -> &'static str { ["New moon", "Waxing crescent", "First quarter", "Waxing gibbous", "Full moon", "Waning gibbous", "Last quarter", "Waning crescent"][((p * 8. + 0.5) as usize) % 8] }

#[cfg(test)] mod t { use super::*;
    fn f() -> Facts { Facts { y: 2026, mo: 12, d: 24, wd: 4, h: 14, mi: 5, s: 9, cpu: Some(12.4), down: Some(2. * 1048576.), ..Default::default() } }
    #[test] fn formats() { assert_eq!(clock("{time}", &f()), "2:05 PM"); assert_eq!(clock("{HH}:{mm}:{ss} {ddd} {d} {mmm}", &f()), "14:05:09 Thu 24 Dec"); assert_eq!(clock("CPU {cpu} ↓{down} {gpu}", &f()), "CPU 12% ↓2.0 MB/s –"); assert_eq!(clock("{what} {", &f()), "{what} {"); assert_eq!(wants("{ram}"), (true, false)); }
    #[test] fn weeks() { assert_eq!(iso_week(2026, 1, 1), 1); assert_eq!(iso_week(2027, 1, 1), 53); assert_eq!(iso_week(2026, 12, 24), 52); }
    #[test] fn moons() { assert_eq!(moon_name(moon(947182440)), "New moon"); assert_eq!(moon_name(moon(947182440 + 1275721)), "Full moon"); }
    #[test] fn dock_layout() { let s = [48.; 5]; let (v, w) = layout(&s, 8., 1.6, None, 1.); assert_eq!(w, 272.); assert_eq!(v[2], (0., 1.)); let (v, w) = layout(&s, 8., 1.6, Some(0.), 1.); assert!(w > 272. && v[2].1 > 1.59 && v[0].1 < v[1].1); assert!((v[2].0).abs() < 0.01); for i in 1..5 { assert!((v[i].0 - v[i - 1].0 - 24. * (v[i].1 + v[i - 1].1) - 8.).abs() < 0.01); } }
}
