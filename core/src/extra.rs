//! Settings and pure logic for the desktop layer (clock, effects, visualizer, dimming, wallpapers) and the tools.
use crate::color::Rgb;
use serde::{Deserialize, Serialize};
macro_rules! choice { ($n:ident { $($v:ident = $l:literal),* $(,)? } default $d:ident) => {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "snake_case")] pub enum $n { $($v),* }
    impl Default for $n { fn default() -> Self { $n::$d } }
    impl $n { pub const ALL: &'static [$n] = &[$($n::$v),*]; pub fn label(self) -> &'static str { match self { $($n::$v => $l),* } } }
} }
choice!(Fx { Off = "None", Snow = "Snow", Rain = "Rain", Leaves = "Autumn leaves", Petals = "Petals", Fireflies = "Fireflies", Bubbles = "Bubbles", Stars = "Twinkling stars", Lights = "String lights" } default Off);
choice!(ClockLook { Glass = "Glass digits", Bold = "Bold", Thin = "Thin", Stacked = "Stacked", Words = "In words", Dial = "Dial" } default Glass);
choice!(BarsLook { Bars = "Bars", Mirror = "Mirrored", Dots = "Dots", Wave = "Wave" } default Bars);
choice!(Hourly { Off = "Nothing", Chime = "Chime", Voice = "Say the time" } default Off);
choice!(Art { Mesh = "Soft colors", Aurora = "Aurora", Waves = "Waves", Dunes = "Hills", Silk = "Silk", Rings = "Rings", Bokeh = "Bokeh", Dusk = "Sunset", Prism = "Prism", Bubbles = "Glass drops" } default Mesh);
choice!(Slim { Shrink = "Shrink", Stay = "Stay", Hide = "Hide" } default Shrink);

/// Everything drawn on or over the desktop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Desktop {
    pub clock: bool, pub look: ClockLook, pub clock_size: f32, /// -100 to 100 from the middle of the screen
    pub clock_x: f32, pub clock_y: f32, pub clock_screen: String, pub clock_secs: bool, pub clock_date: bool, pub clock_own: bool, pub clock_color: Rgb, pub clock_alpha: f32,
    pub fx: Fx, pub fx_amount: f32, pub fx_speed: f32, pub fx_size: f32, pub fx_wind: f32, /// Over windows instead of only on the desktop
    pub fx_top: bool,
    pub bars: bool, pub bars_look: BarsLook, pub bars_n: f32, pub bars_h: f32, pub bars_alpha: f32, pub bars_gain: f32, pub bars_own: bool, pub bars_color: Rgb,
    pub round: bool, pub round_by: f32, pub dim: bool, pub dim_by: f32, pub warm: bool, pub warm_by: f32, pub warm_timed: bool, pub warm_from: u32, pub warm_to: u32,
    pub art: Art, pub palette: usize, pub art_dark: bool,
}
impl Default for Desktop { fn default() -> Self { Desktop { clock: false, look: ClockLook::Glass, clock_size: 130., clock_x: 0., clock_y: -45., clock_screen: String::new(), clock_secs: false, clock_date: true, clock_own: false, clock_color: Rgb(255, 255, 255), clock_alpha: 95., fx: Fx::Off, fx_amount: 45., fx_speed: 100., fx_size: 100., fx_wind: 15., fx_top: false, bars: false, bars_look: BarsLook::Bars, bars_n: 64., bars_h: 180., bars_alpha: 70., bars_gain: 100., bars_own: false, bars_color: Rgb(120, 190, 255), round: false, round_by: 16., dim: false, dim_by: 25., warm: false, warm_by: 35., warm_timed: false, warm_from: 21 * 60, warm_to: 7 * 60, art: Art::Mesh, palette: 0, art_dark: true } } }
impl Desktop { pub fn validate(&mut self) { let c = |v: &mut f32, a: f32, b: f32, d: f32| *v = if v.is_finite() { v.clamp(a, b) } else { d }; c(&mut self.clock_size, 40., 360., 130.); c(&mut self.clock_x, -100., 100., 0.); c(&mut self.clock_y, -100., 100., -45.); c(&mut self.clock_alpha, 15., 100., 95.); c(&mut self.fx_amount, 5., 100., 45.); c(&mut self.fx_speed, 25., 250., 100.); c(&mut self.fx_size, 50., 250., 100.); c(&mut self.fx_wind, -100., 100., 15.); c(&mut self.bars_n, 16., 128., 64.); c(&mut self.bars_h, 60., 500., 180.); c(&mut self.bars_alpha, 10., 100., 70.); c(&mut self.bars_gain, 25., 300., 100.); c(&mut self.round_by, 4., 60., 16.); c(&mut self.dim_by, 5., 80., 25.); c(&mut self.warm_by, 5., 100., 35.); self.warm_from %= 1440; self.warm_to %= 1440; self.palette %= PALETTES.len(); }
    /// How dark and how warm the screen should be right now.
    pub fn shade(&self, minute: u32) -> (f32, f32) { (if self.dim { self.dim_by / 100. } else { 0. }, if self.warm && (!self.warm_timed || within(minute, self.warm_from, self.warm_to)) { self.warm_by / 100. } else { 0. }) } }
/// Is `m` between two times of day, also across midnight?
pub fn within(m: u32, a: u32, b: u32) -> bool { if a == b { true } else if a < b { m >= a && m < b } else { m >= a || m < b } }
/// Black and warm layers as one color with one opacity.
pub fn shade_color(dim: f32, warm: f32) -> (Rgb, f32) { let w = warm * 0.42; let a = 1. - (1. - dim) * (1. - w); if a <= 0. { return (Rgb(0, 0, 0), 0.); } let k = w * (1. - dim * 0.5) / a; (Rgb((255. * k) as u8, (118. * k) as u8, 0), a.min(0.88)) }

/// Light by day, dark by night.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Day { pub on: bool, pub light_at: u32, pub dark_at: u32, pub windows: bool, pub light_profile: String, pub dark_profile: String, pub art: bool }
impl Default for Day { fn default() -> Self { Day { on: false, light_at: 7 * 60, dark_at: 19 * 60, windows: true, light_profile: String::new(), dark_profile: String::new(), art: false } } }
impl Day { pub fn dark(&self, minute: u32) -> bool { within(minute, self.dark_at % 1440, self.light_at % 1440) } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Tools { pub ring: Vec<String>, pub ring_size: f32, pub shelf: Vec<String>, pub gap: f32, pub lock_keys: bool, pub power: bool, pub low: f32, pub hourly: Hourly, pub lyrics: String, pub previews: bool, pub preview_size: f32 }
impl Default for Tools { fn default() -> Self { Tools { ring: ["search", "snip", "play", "mute", "taskview", "explorer", "lock", "settings"].map(String::from).to_vec(), ring_size: 150., shelf: ["apps", "desktop", "downloads", "recent", "settings"].map(String::from).to_vec(), gap: 0., lock_keys: false, power: false, low: 20., hourly: Hourly::Off, lyrics: String::new(), previews: true, preview_size: 210. } } }
impl Tools { pub fn validate(&mut self) { let c = |v: &mut f32, a: f32, b: f32, d: f32| *v = if v.is_finite() { v.clamp(a, b) } else { d }; self.ring.resize(8, String::new()); c(&mut self.ring_size, 110., 240., 150.); c(&mut self.gap, 0., 40., 0.); c(&mut self.low, 5., 60., 20.); c(&mut self.preview_size, 130., 360., 210.); self.shelf.truncate(10); if self.shelf.is_empty() { self.shelf = Tools::default().shelf; } } }
/// Tabs a shelf can hold besides folders of your own.
pub const PLACES: [(&str, &str); 8] = [("apps", "All apps"), ("desktop", "Desktop"), ("downloads", "Downloads"), ("documents", "Documents"), ("pictures", "Pictures"), ("recent", "Recent files"), ("settings", "Windows Settings"), ("actions", "Actions")];
pub fn place_name(id: &str) -> String { PLACES.iter().find(|p| p.0 == id).map(|p| p.1.to_string()).unwrap_or_else(|| id.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or(id).to_string()) }

// ---- falling things ------------------------------------------------------------------------
#[derive(Clone, Debug, Default)] pub struct Rng(pub u64);
impl Rng { pub fn f(&mut self) -> f32 { let mut x = self.0 | 1; x ^= x << 13; x ^= x >> 7; x ^= x << 17; self.0 = x; ((x >> 24) & 0xFFFFFF) as f32 / 16777216. } pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() } }
#[derive(Clone, Copy, Debug, Default)] pub struct Bit { pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub size: f32, pub turn: f32, pub spin: f32, pub phase: f32, pub hue: f32, pub life: f32 }
#[derive(Clone, Debug, Default)] pub struct Scene { pub bits: Vec<Bit>, pub paper: Vec<Bit>, rng: Rng, kind: Option<Fx>, t: f32 }
impl Scene {
    pub fn new(seed: u64) -> Scene { Scene { rng: Rng(seed | 1), ..Default::default() } }
    fn spawn(&mut self, d: &Desktop, w: f32, h: f32, anywhere: bool) -> Bit {
        let r = &mut self.rng; let s = d.fx_size / 100.; let mut b = Bit { x: r.range(-0.1, 1.1) * w, y: if anywhere { r.range(-0.05, 1.) * h } else { r.range(-60., -8.) }, turn: r.range(0., 6.28), spin: r.range(-1.6, 1.6), phase: r.range(0., 6.28), hue: r.f(), life: 1., ..Default::default() };
        match d.fx { Fx::Snow => { let k = r.f(); b.size = (1.2 + k * k * 3.8) * s; b.vy = 22. + b.size * 13.; b.vx = r.range(-8., 8.); } Fx::Rain => { b.size = r.range(9., 24.) * s; b.vy = 560. + b.size * 16.; } Fx::Leaves => { b.size = r.range(9., 17.) * s; b.vy = r.range(34., 72.); b.vx = r.range(-14., 14.); } Fx::Petals => { b.size = r.range(5.5, 11.) * s; b.vy = r.range(26., 52.); b.vx = r.range(-10., 10.); }
            Fx::Fireflies => { b.size = r.range(1.4, 2.8) * s; b.y = r.range(0.35, 1.) * h; b.vx = r.range(-14., 14.); b.vy = r.range(-9., 9.); } Fx::Bubbles => { b.size = r.range(5., 24.) * s; b.vy = -r.range(16., 44.); if !anywhere { b.y = h + b.size + r.range(0., 60.); } } Fx::Stars => { b.size = r.range(0.7, 2.1) * s; b.y = r.range(0., 0.75) * h; b.x = r.f() * w; } Fx::Lights | Fx::Off => {} } b
    }
    /// How many pieces suit this screen.
    pub fn count(d: &Desktop, w: f32, h: f32) -> usize { let area = w * h / (1920. * 1080.); let base = match d.fx { Fx::Off | Fx::Lights => 0., Fx::Snow => 260., Fx::Rain => 240., Fx::Leaves => 60., Fx::Petals => 90., Fx::Fireflies => 70., Fx::Bubbles => 46., Fx::Stars => 220. }; (base * d.fx_amount / 100. * area).clamp(0., 420.) as usize }
    pub fn step(&mut self, d: &Desktop, w: f32, h: f32, dt: f32) {
        self.t += dt; let n = Self::count(d, w, h); if self.kind != Some(d.fx) { self.kind = Some(d.fx); self.bits.clear(); } while self.bits.len() < n { let b = self.spawn(d, w, h, true); self.bits.push(b); } self.bits.truncate(n);
        let v = d.fx_speed / 100. * dt; let wind = d.fx_wind; let t = self.t;
        for i in 0..self.bits.len() { let mut b = self.bits[i]; let sway = (t * 0.9 + b.phase).sin();
            match d.fx { Fx::Snow => { b.x += (b.vx + wind * 0.9 + sway * 14.) * v; b.y += b.vy * v; } Fx::Rain => { b.x += wind * 3.2 * v; b.y += b.vy * v; } Fx::Leaves | Fx::Petals => { b.x += (b.vx + wind * 0.8 + sway * 34.) * v; b.y += (b.vy + sway * 10.) * v; b.turn += b.spin * v; } Fx::Fireflies => { b.x += (b.vx + (t * 0.5 + b.phase).sin() * 16.) * v; b.y += (b.vy + (t * 0.7 + b.phase * 2.).cos() * 12.) * v; } Fx::Bubbles => { b.x += (wind * 0.4 + sway * 12.) * v; b.y += b.vy * v; } _ => {} }
            let m = 70.; if b.y > h + m || b.y < -m - 40. && matches!(d.fx, Fx::Bubbles | Fx::Fireflies) { b = self.spawn(d, w, h, false); if d.fx == Fx::Fireflies { b.y = self.rng.range(0.35, 1.) * h; } } if b.x > w * 1.1 + m { b.x = -w * 0.1; } else if b.x < -w * 0.1 - m { b.x = w * 1.1; } self.bits[i] = b; }
        for p in &mut self.paper { p.vy += 520. * dt; p.vx *= 1. - 0.9 * dt; p.vy *= 1. - 0.7 * dt; p.x += (p.vx + (t * 5. + p.phase).sin() * 26.) * dt; p.y += p.vy * dt; p.turn += p.spin * dt * 4.; p.life -= dt / 4.2; } self.paper.retain(|p| p.life > 0. && p.y < h + 40.);
    }
    pub fn confetti(&mut self, w: f32, h: f32) { for side in [0f32, 1.] { for _ in 0..90 { let r = &mut self.rng; let a = r.range(0.9, 1.45); let p = r.range(620., 1500.) * (h / 1080.).sqrt(); self.paper.push(Bit { x: side * w, y: h * 0.86, vx: a.cos() * p * if side == 0. { 1. } else { -1. }, vy: -a.sin() * p, size: r.range(4., 9.), turn: r.range(0., 6.28), spin: r.range(-3., 3.), phase: r.range(0., 6.28), hue: r.f(), life: r.range(0.75, 1.) }); } } }
    pub fn time(&self) -> f32 { self.t }
    pub fn moving(d: &Desktop) -> bool { !matches!(d.fx, Fx::Off) }
}

// ---- clock -----------------------------------------------------------------------------------
/// Which of the seven strokes (top, upper left, upper right, middle, lower left, lower right, bottom) form a digit.
pub fn strokes(d: u32) -> [bool; 7] { let m = [0b1110111, 0b0010010, 0b1011101, 0b1011011, 0b0111010, 0b1101011, 0b1101111, 0b1010010, 0b1111111, 0b1111011][(d % 10) as usize]; std::array::from_fn(|i| m >> (6 - i) & 1 == 1) }
pub fn words(h: u32, m: u32) -> [String; 2] {
    let n = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"]; let r = (m + 2) / 5 * 5; let hour = |h: u32| n[(h % 12) as usize].to_string(); let part = |r: u32| match r { 5 => "five", 10 => "ten", 15 => "a quarter", 20 => "twenty", _ => "twenty-five" };
    match r { 0 => ["It's".into(), format!("{} o'clock", hour(h))], 60 => ["It's".into(), format!("{} o'clock", hour(h + 1))], 30 => ["It's half past".into(), hour(h)], r if r < 30 => [format!("It's {} past", part(r)), hour(h)], r => [format!("It's {} to", part(60 - r)), hour(h + 1)] }
}
pub fn spoken(h: u32, m: u32, h24: bool) -> String { if h24 { if m == 0 { format!("It's {h} o'clock") } else { format!("It's {h} {m:02}") } } else { let p = if h < 12 { "A M" } else { "P M" }; let k = (h + 11) % 12 + 1; if m == 0 { format!("It's {k} {p}") } else if m < 10 { format!("It's {k} oh {m} {p}") } else { format!("It's {k} {m} {p}") } } }

// ---- sound -------------------------------------------------------------------------------------
/// Loudness per band, 0 to 1, from mono samples. Bands are spaced the way ears hear.
pub fn spectrum(s: &[f32], rate: f32, bands: usize) -> Vec<f32> {
    let n = 2048usize; let mut re = vec![0f32; n]; let mut im = vec![0f32; n]; let k = s.len().min(n); for i in 0..k { let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / k as f32).cos(); re[i] = s[s.len() - k + i] * w; }
    let mut j = 0; for i in 1..n { let mut b = n >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { re.swap(i, j); } }
    let mut len = 2; while len <= n { let a = -std::f32::consts::TAU / len as f32; let (cr, ci) = (a.cos(), a.sin()); for st in (0..n).step_by(len) { let (mut wr, mut wi) = (1f32, 0f32); for q in 0..len / 2 { let (x, y) = (st + q, st + q + len / 2); let (tr, ti) = (re[y] * wr - im[y] * wi, re[y] * wi + im[y] * wr); re[y] = re[x] - tr; im[y] = im[x] - ti; re[x] += tr; im[x] += ti; let nw = wr * cr - wi * ci; wi = wr * ci + wi * cr; wr = nw; } } len *= 2; }
    let mag: Vec<f32> = (0..n / 2).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt() / (k.max(1) as f32 / 4.)).collect(); let (lo, hi) = (45f32, 15000f32.min(rate * 0.47)); let f = |i: f32| lo * (hi / lo).powf(i / bands as f32);
    (0..bands).map(|b| { let (a, z) = (f(b as f32) * n as f32 / rate, f(b as f32 + 1.) * n as f32 / rate); let (i0, i1) = (a.floor() as usize, (z.ceil() as usize).max(a.floor() as usize + 1)); let mut m = mag[i0.min(n / 2 - 1)..i1.min(n / 2)].iter().cloned().fold(0f32, f32::max); if z - a < 1. { let t = a.fract(); let i = (a as usize).min(n / 2 - 2); m = mag[i] * (1. - t) + mag[i + 1] * t; } let db = 20. * (m.max(1e-6)).log10() + b as f32 / bands as f32 * 14.; ((db + 58.) / 52.).clamp(0., 1.) }).collect()
}
/// Timed lyric lines from an .lrc file.
pub fn lrc(s: &str) -> Vec<(f64, String)> { let mut v = vec![]; let mut off = 0f64; for l in s.trim_start_matches('\u{feff}').lines() { let mut r = l.trim(); let mut at = vec![]; while let Some(x) = r.strip_prefix('[') { let Some(e) = x.find(']') else { break }; let t = &x[..e]; if let Some(o) = t.strip_prefix("offset:") { off = o.trim().parse::<f64>().unwrap_or(0.) / 1000.; } if let Some((m, sec)) = t.split_once(':') { if let (Ok(m), Ok(sec)) = (m.trim().parse::<f64>(), sec.trim().parse::<f64>()) { at.push(m * 60. + sec); } } r = x[e + 1..].trim_start(); } for t in at { v.push((t, r.trim().to_string())); } } for x in &mut v { x.0 = (x.0 - off).max(0.); } v.sort_by(|a, b| a.0.total_cmp(&b.0)); v }
pub fn lyric_at(l: &[(f64, String)], t: f64) -> Option<usize> { l.iter().rposition(|x| x.0 <= t + 0.15) }
/// File names worth trying for a song, best first.
pub fn lyric_names(artist: &str, title: &str) -> Vec<String> { let c = |s: &str| s.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect::<String>().trim().to_string(); let (a, t) = (c(artist), c(title)); let short = t.split(['(', '[']).next().unwrap_or("").trim().to_string(); let mut v = vec![format!("{a} - {t}"), format!("{t} - {a}"), t, format!("{a} - {short}"), short]; v.retain(|s| !s.trim_matches([' ', '-']).is_empty()); v.dedup(); v }

// ---- windows -----------------------------------------------------------------------------------
/// Even tiles for `n` windows, as fractions of the screen.
pub fn tiles(n: usize, wide: f32) -> Vec<(f32, f32, f32, f32)> { if n == 0 { return vec![]; } let cols = ((n as f32 * wide / 1.4).sqrt().round() as usize).clamp(1, n); let rows = n.div_ceil(cols); let mut v = vec![]; for r in 0..rows { let c = if r + 1 == rows { n - cols * (rows - 1) } else { cols }; for i in 0..c { v.push((i as f32 / c as f32, r as f32 / rows as f32, 1. / c as f32, 1. / rows as f32)); } } v }

// ---- wallpapers ---------------------------------------------------------------------------------
pub const PALETTES: [(&str, [u32; 5]); 12] = [("Lagoon", [0x0B1B3A, 0x14507A, 0x1FA2B8, 0x7FE3D4, 0xF2FBF4]), ("Dusk", [0x1A1033, 0x4B2A7B, 0xB0438F, 0xF7826B, 0xFFD9A0]), ("Forest", [0x0B1F1A, 0x1C4A3A, 0x3F8A5B, 0x9CC97B, 0xF1F2CF]), ("Peach", [0x3A1F2B, 0x9B4A5A, 0xEE8A7A, 0xFFC4A3, 0xFFF1E3]), ("Night", [0x05070F, 0x101A3A, 0x2A3F8F, 0x6C7BE8, 0xC9D2FF]), ("Lavender", [0x211B3D, 0x55498C, 0x9A86D6, 0xD3C2F4, 0xF8F3FF]), ("Ember", [0x170A0A, 0x5A1A16, 0xC2452A, 0xF59B42, 0xFFE2AE]), ("Ice", [0x0E2233, 0x336A8A, 0x7FB9D3, 0xC6E6F1, 0xFAFEFF]), ("Candy", [0x2A1240, 0x8A2F93, 0xF25CA2, 0xFF9FC0, 0xFFE6EF]), ("Olive", [0x1B1E12, 0x4C5530, 0x90985A, 0xCFCF9A, 0xF7F4DF]), ("Graphite", [0x0C0D10, 0x23262D, 0x4C525E, 0x8F97A5, 0xE3E6EC]), ("Neon", [0x080614, 0x2B0B5E, 0x7A1FF0, 0x14C7F2, 0xB7FFEA])];
fn hex(c: u32) -> [f32; 3] { [(c >> 16 & 255) as f32 / 255., (c >> 8 & 255) as f32 / 255., (c & 255) as f32 / 255.] }
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) }
/// Paints a wallpaper as BGR rows, top to bottom. The same numbers always give the same picture.
pub fn paint(art: Art, palette: usize, dark: bool, seed: u64, w: usize, h: usize) -> Vec<u8> {
    let p: Vec<[f32; 3]> = PALETTES[palette % PALETTES.len()].1.iter().map(|c| hex(*c)).collect(); let ramp = |t: f32| { let t = t.clamp(0., 1.) * 4.; let i = (t as usize).min(3); mix(p[i], p[i + 1], t - i as f32) }; let (base, span) = if dark { (0.02, 0.62) } else { (0.42, 0.56) }; let tone = |t: f32| ramp(base + t * span);
    let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xA5A5_1234_5678); for _ in 0..6 { r.f(); } let n: Vec<f32> = (0..64).map(|_| r.f()).collect(); let asp = w as f32 / h as f32; let mut out = vec![0u8; w * h * 3]; let noise = |x: usize, y: usize| { let k = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263); let k = (k ^ k >> 13).wrapping_mul(1274126177); ((k ^ k >> 16) & 1023) as f32 / 1023. - 0.5 };
    for y in 0..h { let v = y as f32 / h as f32; for x in 0..w { let u = x as f32 / w as f32 * asp;
        let c: [f32; 3] = match art {
            Art::Mesh => { let mut c = tone(0.15); for i in 0..6 { let (cx, cy, s) = (n[i * 3] * asp * 1.1 - 0.05 * asp, n[i * 3 + 1], 0.32 + n[i * 3 + 2] * 0.42); let d = ((u - cx).powi(2) + (v - cy).powi(2)) / (s * s); c = mix(c, tone(0.2 + i as f32 * 0.15), (-d * 1.8).exp() * 0.9); } c }
            Art::Aurora => { let mut c = mix(tone(0.), tone(0.22), v); for i in 0..4 { let f = i as f32; let mid = 0.2 + n[i] * 0.36 + ((u * (1.1 + n[i + 4]) + n[i + 8] * 6.).sin() * 0.09) + (u * 3.7 + f * 2.1).sin() * 0.022; let d = v - mid; let g = if d < 0. { (-(d / 0.035).powi(2)).exp() } else { (-d / (0.16 + n[i + 12] * 0.16)).exp() }; let ray = 0.78 + 0.22 * (u * 34. + (u * 9. + f).sin() * 3.).sin(); c = mix(c, tone(0.5 + f * 0.14), g * ray * 0.6); } let st = noise(x * 7 + 3, y * 5 + 1); if st > 0.4985 && v < 0.6 { c = mix(c, [1.; 3], 0.5); } c }
            Art::Waves => { let mut c = mix(tone(0.95), tone(0.75), v); for i in 0..7 { let f = i as f32; let e = 0.2 + f * 0.115 + (u * (1.4 + n[i] * 1.5) + n[i + 8] * 6.3).sin() * (0.05 + n[i + 16] * 0.045) + (u * 0.7 + f).cos() * 0.025; let k = smooth(-0.0016, 0.0016, v - e); let sh = 1. - 0.22 * (-(v - e).max(0.) / 0.05).exp(); let q = tone(0.8 - f * 0.115); c = mix(c, [q[0] * sh, q[1] * sh, q[2] * sh], k); } c }
            Art::Dunes => { let mut c = mix(tone(0.55), tone(0.98), smooth(0., 0.62, v)); let d = ((u - asp * (0.25 + n[0] * 0.5)).powi(2) + (v - 0.32).powi(2)).sqrt(); c = mix(c, tone(1.), smooth(0.085, 0.082, d) * 0.9 + (-d * 7.).exp() * 0.35); for i in 0..5 { let f = i as f32; let a = 0.11 - f * 0.008; let e = 0.46 + f * 0.105 + (u * (1.7 + n[i + 1] * 1.6) + n[i + 9] * 6.).sin() * a * 0.6 + (u * (4.1 + n[i + 2] * 2.) + n[i + 10] * 6.).sin() * a * 0.24 + (u * 11. + f * 3.).sin() * 0.006; let k = smooth(-0.0012, 0.0012, v - e); c = mix(c, mix(tone(0.62 - f * 0.14), tone(0.75 - f * 0.12), (-(v - e).max(0.) * 5.).exp() * 0.5), k); } c }
            Art::Silk => { let q = (u * 2.1 + n[0] * 6. + (v * 2.7 + (u * 1.3 + n[1] * 6.).sin()).sin() * 1.1).sin(); let z = (v * 3.1 + q * 1.4 + (u * 1.9 - v * 1.2 + n[2] * 6.).cos() * 1.2).sin(); tone((0.5 + 0.34 * q + 0.3 * z * (0.6 + 0.4 * (u * 4. + z * 2.).sin())).clamp(0., 1.)) }
            Art::Rings => { let (cx, cy) = (asp * (0.2 + n[0] * 0.6), 0.2 + n[1] * 0.6); let d = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt(); let k = d / 0.115; let i = k.floor(); let f = k - i; let q = tone(0.95 - i * 0.095); let sh = if i < 1. { 1. } else { 1. - 0.3 * (-f * 7.).exp() }; let next = tone(0.95 - (i + 1.) * 0.095); let e = smooth(1. - 0.012, 1., f); mix([q[0] * sh, q[1] * sh, q[2] * sh], [next[0] * 0.7, next[1] * 0.7, next[2] * 0.7], e) }
            Art::Bokeh => { let mut c = mix(tone(0.05), tone(0.35), (u / asp + v) / 2.); for i in 0..18 { let a = |k: usize| n[(i * 5 + k * 11) % 64]; let (cx, cy, rr) = (a(0) * asp, a(1), 0.03 + a(2) * 0.12); let d = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt(); let edge = 0.004 + a(3) * 0.02; let m = smooth(rr, rr - edge, d); c = mix(c, tone(0.45 + a(4) * 0.55), m * (0.1 + 0.2 * a(3)) + m * smooth(rr - edge * 2.5, rr - edge, d) * 0.14); } c }
            Art::Dusk => { let hz = 0.62; let mut c = if v < hz { mix(tone(0.1), tone(1.), (v / hz).powf(1.7)) } else { mix(tone(0.62), tone(0.05), ((v - hz) / (1. - hz)).powf(0.6)) }; let (sx, sy) = (asp * (0.3 + n[0] * 0.4), hz - 0.06); let d = ((u - sx).powi(2) + (v - sy).powi(2)).sqrt(); if v < hz { c = mix(c, mix(tone(1.), [1., 0.96, 0.86], 0.6), smooth(0.1, 0.0985, d) + (-d * 5.5).exp() * 0.4); } else { let band = ((v - hz) * 150. / (0.5 + (v - hz) * 5.)).sin() * 0.5 + 0.5; let wd = 0.05 + (v - hz) * 0.38; let k = (-((u - sx) / wd).powi(2)).exp() * smooth(0.25, 0.8, band + (u * 40.).sin() * 0.12); c = mix(c, tone(1.), k * 0.75); } let e = hz - 0.03 - ((u * 3. + n[1] * 6.).sin() * 0.022 + (u * 7. + n[2] * 6.).sin() * 0.012).abs(); if v > e && v < hz { c = mix(c, tone(0.2), smooth(e, e + 0.002, v) * 0.85); } c }
            Art::Prism => { let mut t = 0.; for i in 0..5 { let a = 0.35 + n[i] * 2.4; let q = u * a.cos() + v * a.sin(); let z = (q * (1.1 + n[i + 6] * 1.6) + n[i + 12]) % 1.; t += if z > 0.5 { 0.16 } else { 0.03 } + z * 0.07; } tone(t) }
            Art::Bubbles => { let mut c = mix(tone(0.12), tone(0.7), v * 0.7 + u / asp * 0.3); for i in 0..11 { let a = |k: usize| n[(i * 7 + k * 13) % 64]; let (cx, cy, rr) = (a(0) * asp, a(1), 0.045 + a(2) * a(2) * 0.17); let (dx, dy) = ((u - cx) / rr, (v - cy) / rr); let d = (dx * dx + dy * dy).sqrt(); if d < 1.02 { let m = smooth(1., 0.985, d); let rim = d.powi(5); let b = mix(tone(0.12), tone(0.75), ((cy - dy * rr * 0.9) * 0.7 + (cx - dx * rr) / asp * 0.3).clamp(0., 1.)); let mut q = mix(b, tone(0.98), rim * 0.55); let hl = (-((dx + 0.38).powi(2) * 9. + (dy + 0.52).powi(2) * 22.)).exp(); q = mix(q, [1.; 3], hl * 0.75); c = mix(c, q, m * 0.92); } else if d < 1.35 { let k = (1.35 - d) / 0.35 * 0.13 * smooth(-0.6, 0.8, dy); c = mix(c, [0.; 3], k); } } c }
        };
        let g = noise(x, y) * 0.012; let o = (y * w + x) * 3; out[o] = ((c[2] + g).clamp(0., 1.) * 255. + 0.5) as u8; out[o + 1] = ((c[1] + g).clamp(0., 1.) * 255. + 0.5) as u8; out[o + 2] = ((c[0] + g).clamp(0., 1.) * 255. + 0.5) as u8; } } out
}
/// A bottom-up 24-bit BMP.
pub fn bmp(px: &[u8], w: usize, h: usize) -> Vec<u8> { let row = (w * 3 + 3) & !3; let n = row * h; let mut b = Vec::with_capacity(n + 54); b.extend(b"BM"); b.extend((54 + n as u32).to_le_bytes()); b.extend([0; 4]); b.extend(54u32.to_le_bytes()); b.extend(40u32.to_le_bytes()); b.extend((w as i32).to_le_bytes()); b.extend((h as i32).to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(24u16.to_le_bytes()); b.extend([0; 24]); for y in (0..h).rev() { b.extend(&px[y * w * 3..(y + 1) * w * 3]); b.resize(b.len() + row - w * 3, 0); } b }

// ---- sharing a look -------------------------------------------------------------------------------
const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
pub fn b64(b: &[u8]) -> String { let mut s = String::new(); for c in b.chunks(3) { let v = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; for i in 0..=c.len() { s.push(B64[(v >> (18 - 6 * i) & 63) as usize] as char); } } s }
pub fn unb64(s: &str) -> Option<Vec<u8>> { let mut o = vec![]; let (mut v, mut n) = (0u32, 0); for c in s.bytes().filter(|c| !c.is_ascii_whitespace()) { let i = B64.iter().position(|x| *x == c)? as u32; v = v << 6 | i; n += 6; if n >= 8 { n -= 8; o.push((v >> n) as u8); v &= (1 << n) - 1; } } Some(o) }
pub fn to_code(p: &crate::config::Profile) -> String { let j = crate::config::export_profile(p); let v: serde_json::Value = serde_json::from_str(&j).unwrap_or_default(); format!("GLASS-{}", b64(v.to_string().as_bytes())) }
pub fn from_code(s: &str) -> Result<crate::config::Profile, String> { let s = s.trim(); if s.len() > 200_000 { return Err("That code is too long.".into()); } let b = s.strip_prefix("GLASS-").and_then(unb64).ok_or("There's no style code on the clipboard. It starts with GLASS-")?; crate::config::import_profile(&String::from_utf8(b).map_err(|_| "That code is damaged.")?).map_err(|_| "That code is damaged or incomplete.".into()) }
/// A random look that still stays readable.
pub fn surprise(seed: u64) -> crate::config::Profile {
    use crate::{config::*, material::{Surface, P}}; let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1); for _ in 0..5 { r.f(); } let all = crate::presets::all(); let mut p = all[0].clone(); let h = r.f(); let dark = r.f() < 0.6; let k = r.range(6., 46.); let t = Rgb::from_hsv(h, r.range(0.35, 0.85), if dark { r.range(0.12, 0.5) } else { r.range(0.8, 1.) }); p.glass.tint = Some(t); p.glass.border = Some(t.mix(Rgb(255, 255, 255), 0.55));
    for (x, a, b) in [(P::Opacity, 6., 40.), (P::Blur, 2., 30.), (P::Refraction, 20., 90.), (P::EdgeDepth, 10., 32.), (P::Highlight, 35., 95.), (P::Saturation, 115., 200.), (P::Dispersion, 0., 45.), (P::Reflection, 8., 40.), (P::Radius, 10., 30.)] { p.glass.set(x, r.range(a, b).round()); } p.glass.set(P::TintIntensity, k.round());
    let o = p.glass.get(P::Opacity).unwrap_or(24.); for (s, by) in [(Surface::Settings, 34.), (Surface::Widgets, 20.), (Surface::Menus, 34.), (Surface::Start, 24.), (Surface::Flyouts, 28.)] { p.surfaces.entry(s).or_default().set(P::Opacity, o + by); } p.theme.mode = if dark { Mode::Dark } else { Mode::Light }; p.theme.accent_source = AccentSource::Manual; p.theme.accent = Rgb::from_hsv((h + r.range(0.08, 0.5)) % 1., r.range(0.55, 0.85), r.range(0.8, 1.)); p.taskbar.layout.shape = *[Shape::Floating, Shape::Pills, Shape::Floating, Shape::Bar].get((r.f() * 4.) as usize).unwrap_or(&Shape::Floating);
    let a = ["Quiet", "Velvet", "Drifting", "Electric", "Misty", "Hidden", "Golden", "Lunar", "Tidal", "Wild"]; let b = ["Harbor", "Orchid", "Comet", "Meadow", "Lantern", "Canyon", "Ripple", "Prism", "Willow", "Signal"]; p.name = format!("{} {}", a[(r.f() * 10.) as usize % 10], b[(r.f() * 10.) as usize % 10]); p.validate(); p
}

#[cfg(test)] mod t { use super::*;
    #[test] fn defaults_hold() { let (mut a, mut b) = (Desktop::default(), Tools::default()); a.validate(); b.validate(); assert_eq!((a, b), (Desktop::default(), Tools::default())); }
    #[test] fn nights() { assert!(within(23 * 60, 1260, 420) && within(60, 1260, 420) && !within(600, 1260, 420) && within(600, 420, 1260)); let d = Day::default(); assert!(d.dark(1200) && !d.dark(600)); }
    #[test] fn shades() { assert_eq!(shade_color(0., 0.).1, 0.); let (c, a) = shade_color(0.5, 0.); assert_eq!((c, a), (Rgb(0, 0, 0), 0.5)); let (c, a) = shade_color(0., 1.); assert!(c.0 > 240 && c.2 == 0 && a < 0.5); }
    #[test] fn digits() { assert_eq!(strokes(8), [true; 7]); assert_eq!(strokes(1).iter().filter(|x| **x).count(), 2); assert_eq!(strokes(7).iter().filter(|x| **x).count(), 3); assert!(strokes(4)[1] && !strokes(4)[4]); let mut v: Vec<_> = (0..10).map(strokes).collect(); v.sort(); v.dedup(); assert_eq!(v.len(), 10); }
    #[test] fn say() { assert_eq!(words(14, 10).join(" "), "It's ten past two"); assert_eq!(words(23, 58).join(" "), "It's twelve o'clock"); assert_eq!(words(9, 46).join(" "), "It's a quarter to ten"); assert_eq!(spoken(15, 5, false), "It's 3 oh 5 P M"); }
    #[test] fn falling() { let d = Desktop { fx: Fx::Snow, ..Default::default() }; let mut s = Scene::new(7); for _ in 0..900 { s.step(&d, 1920., 1080., 0.033); } assert_eq!(s.bits.len(), Scene::count(&d, 1920., 1080.)); assert!(s.bits.iter().all(|b| b.y < 1160. && b.x > -300. && b.x < 2300.)); s.confetti(1920., 1080.); assert_eq!(s.paper.len(), 180); for _ in 0..200 { s.step(&d, 1920., 1080., 0.033); } assert!(s.paper.is_empty()); for f in Fx::ALL { let d = Desktop { fx: *f, ..Default::default() }; for _ in 0..60 { s.step(&d, 800., 600., 0.05); } } }
    #[test] fn tones() { let r = 48000.; let v = |hz: f32| { let s: Vec<f32> = (0..2048).map(|i| (std::f32::consts::TAU * hz * i as f32 / r).sin() * 0.5).collect(); let b = spectrum(&s, r, 48); b.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0 }; assert!(v(100.) < v(1000.) && v(1000.) < v(8000.)); assert!(spectrum(&[0.; 2048], r, 48).iter().all(|x| *x == 0.)); }
    #[test] fn songs() { let l = lrc("[ti:X]\n[00:05.50][01:00.00]Hi\n[00:02]First\n"); assert_eq!(l.len(), 3); assert_eq!(l[0].1, "First"); assert_eq!(lyric_at(&l, 6.), Some(1)); assert_eq!(lyric_at(&l, 0.), None); assert_eq!(lyric_names("A/B", "T (Live)")[0], "AB - T (Live)"); assert!(lyric_names("", "T").contains(&"T".to_string())); }
    #[test] fn tiling() { for n in 1..14 { let t = tiles(n, 1.78); assert_eq!(t.len(), n); let a: f32 = t.iter().map(|x| x.2 * x.3).sum(); assert!((a - 1.).abs() < 0.001); } }
    #[test] fn pictures() { for a in Art::ALL { let p = paint(*a, 2, true, 5, 64, 36); let (lo, hi) = p.iter().fold((255u8, 0u8), |(l, h), v| (l.min(*v), h.max(*v))); assert!(hi - lo > 25, "{a:?}"); assert_eq!(p, paint(*a, 2, true, 5, 64, 36)); let l = paint(*a, 2, false, 5, 64, 36); let s = |v: &[u8]| v.iter().map(|x| *x as u64).sum::<u64>(); assert!(s(&l) > s(&p), "{a:?} light should be lighter"); assert_eq!(bmp(&p, 64, 36).len(), 54 + 192 * 36); } }
    #[test] fn codes() { for p in crate::presets::all() { assert_eq!(from_code(&to_code(&p)).unwrap(), p); } assert!(from_code("hello").is_err() && from_code("GLASS-abcd").is_err()); assert_eq!(unb64(&b64(b"any carnal pleas")).unwrap(), b"any carnal pleas"); }
    #[test] fn surprises() { let v: Vec<_> = (0..40).map(surprise).collect(); for p in &v { let mut q = p.clone(); q.validate(); assert_eq!(&q, p); } assert_ne!(v[0].glass, v[1].glass); }
}
