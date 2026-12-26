//! Complete looks in one click, mixing two styles, and a style made from the wallpaper.
use crate::{color::Rgb, config::*, desk::*, extra::*, material::{def, Overrides, Surface, DEFS, P}, presets};

pub struct Setup { pub name: &'static str, pub help: &'static str, pub style: &'static str, pub dock: bool, pub scene: &'static str }
/// `scene` only picks the little picture on its card.
pub const SETUPS: [Setup; 8] = [
    Setup { name: "Clean glass", help: "Floating taskbar, pills and the island. Nothing else.", style: "Frosted Glass", dock: false, scene: "" },
    Setup { name: "Dock and island", help: "A magnifying dock and clear glass.", style: "Clear Glass", dock: true, scene: "" },
    Setup { name: "Deep focus", help: "Dark, quiet, and dims windows you're not using.", style: "Midnight", dock: false, scene: "dim" },
    Setup { name: "Neon night", help: "Bright edges, big clock, and bars that move with sound.", style: "Neon", dock: true, scene: "bars" },
    Setup { name: "Cozy evening", help: "Warm glass, fireflies and a thin clock.", style: "Ember", dock: true, scene: "clock" },
    Setup { name: "Winter", help: "Crystal glass, snow and a glass clock.", style: "Crystal", dock: true, scene: "snow" },
    Setup { name: "Paper desk", help: "Light and calm, with the time in words.", style: "Paper", dock: false, scene: "clock" },
    Setup { name: "Light on the PC", help: "Glass taskbar only, with the fewest effects.", style: "Low Resource Usage", dock: false, scene: "" },
];
/// Changes the look and nothing else: shortcuts, widgets' contents, dock icons and Windows options stay.
pub fn apply(c: &mut Config, i: usize) {
    let Some(s) = SETUPS.get(i) else { return }; let k = match c.profiles.iter().position(|p| p.name == s.style) { Some(k) => k, None => { c.profiles.push(presets::all().into_iter().find(|p| p.name == s.style).unwrap()); c.profiles.len() - 1 } };
    c.active = k; let p = &mut c.profiles[k]; (p.taskbar.enabled, p.start_enabled, p.flyouts_enabled) = (true, true, true); p.taskbar.layout.shape = match i { 3 => Shape::Pills, 2 | 7 => Shape::Bar, _ => Shape::Floating }; c.enabled = true;
    c.strip.enabled = !matches!(i, 2 | 7); c.strip.compact = matches!(i, 1 | 6); c.island.enabled = i != 7; let d = &mut c.docks[0]; d.on = s.dock; if s.dock { d.edge = Edge::Bottom; d.hide = DockHide::Smart; (d.hover, d.size, d.reflect, d.mark) = match i { 3 => (Hover::Glow, 46., false, Mark::Glow), 4 => (Hover::Lift, 46., false, Mark::Dots), 5 => (Hover::Jelly, 48., true, Mark::Dots), _ => (Hover::Magnify, 48., false, Mark::Dots) }; }
    let o = c.desktop.clone(); let mut n = Desktop { art: o.art, palette: o.palette, art_dark: o.art_dark, warm: o.warm, warm_by: o.warm_by, warm_timed: o.warm_timed, warm_from: o.warm_from, warm_to: o.warm_to, clock_screen: o.clock_screen, ..Desktop::default() };
    match i { 3 => { n.clock = true; n.look = ClockLook::Bold; n.bars = true; n.bars_look = BarsLook::Mirror; } 4 => { n.clock = true; n.look = ClockLook::Thin; n.fx = Fx::Fireflies; n.warm = true; n.warm_timed = true; } 5 => { n.clock = true; n.look = ClockLook::Glass; n.fx = Fx::Snow; } 6 => { n.clock = true; n.look = ClockLook::Words; } _ => {} } c.desktop = n;
    c.frames.dim = i == 2; c.perf.mode = if i == 7 { PerfMode::Efficiency } else { PerfMode::Balanced }; c.validate();
}

fn val(o: &Overrides, base: &Overrides, p: P) -> f32 { o.get(p).or_else(|| base.get(p)).unwrap_or(def(p).default) }
/// Somewhere between two styles: 0 is all `a`, 1 is all `b`.
pub fn mix(a: &Profile, b: &Profile, t: f32) -> Profile {
    let t = t.clamp(0., 1.); let none = Overrides::default(); let near = if t < 0.5 { a } else { b }; let mut r = near.clone(); let l = |x: f32, y: f32| x + (y - x) * t; for d in DEFS.iter() { r.glass.set(d.p, l(val(&a.glass, &none, d.p), val(&b.glass, &none, d.p))); }
    let w = Rgb(255, 255, 255); let c = |x: Option<Rgb>, y: Option<Rgb>| (x.is_some() || y.is_some()).then(|| x.unwrap_or(w).mix(y.unwrap_or(w), t)); r.glass.tint = c(a.glass.tint, b.glass.tint); r.glass.border = c(a.glass.border, b.glass.border); r.surfaces.clear();
    for s in Surface::ALL { let (x, y) = (a.surfaces.get(&s), b.surfaces.get(&s)); if x.is_none() && y.is_none() { continue; } let (x, y) = (x.unwrap_or(&none), y.unwrap_or(&none)); let mut o = Overrides::default(); for d in DEFS.iter() { if x.get(d.p).is_some() || y.get(d.p).is_some() { o.set(d.p, l(val(x, &a.glass, d.p), val(y, &b.glass, d.p))); } } r.surfaces.insert(s, o); }
    r.theme.accent = a.theme.accent.mix(b.theme.accent, t); if a.theme.accent_source != b.theme.accent_source { r.theme.accent_source = AccentSource::Manual; } r.name = format!("{} + {}", a.name.chars().take(24).collect::<String>(), b.name.chars().take(24).collect::<String>()); r.validate(); r
}
/// A style in the wallpaper's own color. `dark` says how bright the picture is.
pub fn from_wallpaper(c: Rgb, dark: bool) -> Profile {
    let [h, s, _] = c.to_hsv(); let gray = s < 0.12; let all = presets::all(); let mut p = all[0].clone(); let sat = if gray { s } else { s.clamp(0.3, 0.75) }; let t = Rgb::from_hsv(h, if dark { sat } else { sat * 0.5 }, if dark { 0.26 } else { 0.97 });
    for (k, v) in [(P::Opacity, 20.), (P::Blur, 18.), (P::TintIntensity, if gray { 18. } else { 32. }), (P::Refraction, 60.), (P::Highlight, 70.), (P::Saturation, 165.), (P::Dispersion, 20.)] { p.glass.set(k, v); } p.glass.tint = Some(t); p.glass.border = Some(t.mix(Rgb(255, 255, 255), 0.6)); p.theme.mode = if dark { Mode::Dark } else { Mode::Light };
    p.theme.accent_source = AccentSource::Manual; p.theme.accent = if gray { Rgb(110, 140, 190) } else { Rgb::from_hsv(h, s.clamp(0.5, 0.8), 0.95) }; p.name = "From my wallpaper".into(); p.validate(); p
}
#[cfg(test)] mod t { use super::*;
    #[test] fn setups_apply_and_keep_the_rest() { for i in 0..SETUPS.len() { let mut c = Config::default(); c.keys.push(KeyAction::new(3, 65, "mute")); c.docks[0].items.truncate(2); c.desktop.warm_by = 33.; c.profiles.truncate(1); apply(&mut c, i); let n = c.profile(); assert_eq!(n.name, SETUPS[i].style); assert!(n.taskbar.enabled && c.enabled); assert_eq!((c.keys.len(), c.docks[0].items.len(), c.docks[0].on, c.desktop.warm_by), (1, 2, SETUPS[i].dock, 33.)); let k = c.clone(); c.validate(); assert_eq!(c, k, "{i}"); } let mut c = Config::default(); let k = c.clone(); apply(&mut c, 99); assert_eq!(c, k); }
    #[test] fn mixing() { let l = presets::all(); let (a, b) = (&l[1], &l[2]); let m = mix(a, b, 0.5); let g = |p: &Profile| val(&p.glass, &Overrides::default(), P::TintIntensity); assert!((g(&m) - (g(a) + g(b)) / 2.).abs() < 1.1); for s in Surface::ALL { for d in DEFS.iter() { let x = |p: &Profile| p.effective(s, 1, true).g(d.p); assert!((x(&mix(a, b, 0.)) - x(a)).abs() < 1.01, "{:?} {}", s, d.id); assert!((x(&mix(a, b, 1.)) - x(b)).abs() < 1.01); } } }
    #[test] fn wallpaper_styles_are_valid() { for c in [Rgb(200, 30, 40), Rgb(120, 120, 120), Rgb(0, 0, 0), Rgb(255, 255, 255)] { for d in [true, false] { let p = from_wallpaper(c, d); let mut q = p.clone(); q.validate(); assert_eq!(p, q); } } }
}
