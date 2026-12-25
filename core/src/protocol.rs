//! Messages from the app to the shell module that runs inside Windows' own
//! Start/taskbar processes. Plain text so it can be parsed without dependencies.
/// Window class of the module's per-thread message window.
pub const TAP_CLASS: &str = concat!(env!("BRAND_ID"), ".ShellModule.", env!("MODULE_REV"));
/// Window class of the app's hub window. When it disappears the module restores Windows.
pub const HUB_CLASS: &str = concat!(env!("BRAND_ID"), ".Hub");
pub const COPYDATA_STYLE: usize = 0x4C53_0001;
/// Two lines of clock text, separated by a newline.
pub const COPYDATA_CLOCK: usize = 0x4C53_0002;
/// {7D1E0C64-3B0B-4B7E-9E0A-5C1A5D6E11F1}
pub const TAP_CLSID: u128 = 0x7D1E0C64_3B0B_4B7E_9E0A_5C1A5D6E11F1;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub taskbar: bool,
    pub start: bool,
    pub flyouts: bool,
    pub start_brush: Brush,
    pub flyout_brush: Brush,
    /// Largest icon size under the pointer, 1.0 = off.
    pub dock: f32,
    pub bar: Bar,
}
/// Small changes to the taskbar's own parts. Defaults change nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar { /// 1 Start button, 2 hidden-icons arrow, 4 show-desktop corner, 8 date
    pub hide: u32, pub icon: f32, /// Button corners; negative = leave alone
    pub round: f32, /// Running marker color as #AARRGGBB, or empty
    pub dots: String, /// Width per tray icon; 0 = leave alone
    pub tray: f32, /// Clock text size while the app writes the clock; 0 = Windows writes it
    pub clock: f32 }
impl Default for Bar { fn default() -> Self { Bar { hide: 0, icon: 1., round: -1., dots: String::new(), tray: 0., clock: 0. } } }
impl Bar { fn enc(&self) -> String { format!("{},{:.2},{:.1},{},{:.1},{:.1}", self.hide, self.icon, self.round, self.dots, self.tray, self.clock) }
    fn dec(s: &str) -> Option<Bar> { let p: Vec<&str> = s.split(',').collect(); if p.len() != 6 { return None; } let f = |s: &str, a: f32, b: f32| s.parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(a, b)); let hex = p[3].is_empty() || p[3].len() == 9 && p[3].starts_with('#') && p[3][1..].bytes().all(|b| b.is_ascii_hexdigit()); if !hex { return None; } Some(Bar { hide: p[0].parse().ok()?, icon: f(p[1], 0.5, 1.5)?, round: f(p[2], -1., 40.)?, dots: p[3].into(), tray: f(p[4], 0., 60.)?, clock: f(p[5], 0., 30.)? }) } }
/// What a XAML acrylic brush plus border can express.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brush { pub tint: String, pub tint_opacity: f32, pub luminosity: f32, pub border: String, pub border_width: f32, pub radius: f32, /// Plain translucent color instead of acrylic, for when Windows has transparency effects off.
    pub solid: bool }
impl Brush {
    fn enc(&self) -> String { format!("{},{:.3},{:.3},{},{:.2},{:.1},{}", self.tint, self.tint_opacity, self.luminosity, self.border, self.border_width, self.radius, self.solid as u8) }
    fn dec(s: &str) -> Option<Brush> {
        let p: Vec<&str> = s.split(',').collect();
        if p.len() != 7 { return None; }
        let hex = |s: &str| s.len() == 9 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit());
        if !hex(p[0]) || !hex(p[3]) { return None; }
        let f = |s: &str, hi: f32| s.parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(0., hi));
        Some(Brush { tint: p[0].into(), tint_opacity: f(p[1], 1.)?, luminosity: f(p[2], 1.)?, border: p[3].into(), border_width: f(p[4], 8.)?, radius: f(p[5], 64.)?, solid: p[6] == "1" })
    }
}
impl Style {
    pub fn encode(&self) -> String { format!("v3|{}|{}|{}|{}|{}|{:.2}|{}", self.taskbar as u8, self.start as u8, self.flyouts as u8, self.start_brush.enc(), self.flyout_brush.enc(), self.dock, self.bar.enc()) }
    pub fn decode(s: &str) -> Option<Style> {
        let p: Vec<&str> = s.split('|').collect();
        if p.len() != 8 || p[0] != "v3" { return None; }
        Some(Style { taskbar: p[1] == "1", start: p[2] == "1", flyouts: p[3] == "1", start_brush: Brush::dec(p[4])?, flyout_brush: Brush::dec(p[5])?, dock: p[6].parse::<f32>().ok().filter(|d| d.is_finite())?.clamp(1., 1.8), bar: Bar::dec(p[7])? })
    }
}
#[cfg(test)]
mod t {
    use super::*;
    #[test] fn roundtrip() {
        let b = Brush { tint: "#FF102030".into(), tint_opacity: 0.25, luminosity: 0.5, border: "#40FFFFFF".into(), border_width: 1., radius: 12., solid: true };
        let s = Style { taskbar: true, start: false, flyouts: true, start_brush: b.clone(), flyout_brush: b, dock: 1.3, bar: Bar { hide: 5, icon: 0.9, round: 8., dots: "#FF102030".into(), tray: 28., clock: 12. } };
        assert_eq!(Style::decode(&s.encode()), Some(s));
        assert_eq!(Style::decode("v1|1|1|1|<x>,1,1,#00000000,1,1|"), None);
        assert_eq!(Style::decode(""), None);
    }
}
