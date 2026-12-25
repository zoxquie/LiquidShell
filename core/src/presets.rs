use crate::{color::Rgb, config::*, material::{Overrides, Surface, P}};
use P::*;

fn base(name: &str, vals: &[(P, f32)], tint: Rgb, mode: Mode) -> Profile {
    let mut glass = Overrides::default().with(vals);
    glass.tint = Some(tint);
    let mut p = Profile { name: name.into(), glass, theme: Theme { mode, ..Default::default() }, taskbar: Taskbar { enabled: true, ..Default::default() }, start_enabled: true, flyouts_enabled: true, ..Default::default() };
    // Panels full of text need more body than a bar of icons.
    let o = p.glass.get(Opacity).unwrap_or(24.);
    let b = p.glass.get(Blur).unwrap_or(14.);
    p.surfaces.insert(Surface::Settings, Overrides::default().with(&[(Opacity, (o + 34.).min(100.)), (Blur, b.max(26.)), (Radius, 22.), (ShadowSoftness, 24.), (ShadowOpacity, 42.)]));
    p.surfaces.insert(Surface::Widgets, Overrides::default().with(&[(Opacity, (o + 20.).min(100.)), (Blur, b.max(20.))]));
    p.surfaces.insert(Surface::Menus, Overrides::default().with(&[(Opacity, (o + 34.).min(100.)), (Blur, b.max(22.)), (Radius, 14.)]));
    p.surfaces.insert(Surface::Start, Overrides::default().with(&[(Opacity, (o + 20.).min(100.)), (Radius, 14.)]));
    p.surfaces.insert(Surface::Flyouts, Overrides::default().with(&[(Opacity, (o + 24.).min(100.)), (Radius, 14.)]));
    p
}
/// Raise when adding styles, so existing settings receive the new ones once.
pub const BATCH: u32 = 2;
pub fn all() -> Vec<Profile> {
    let w = Rgb(255, 255, 255);
    let mut v = vec![
        base("Frosted Glass", &[(Opacity, 30.), (Blur, 22.), (TintIntensity, 6.), (Refraction, 40.), (Highlight, 60.), (Saturation, 165.)], w, Mode::System),
        base("Clear Glass", &[(Opacity, 6.), (Blur, 4.), (TintIntensity, 2.), (Refraction, 74.), (EdgeDepth, 22.), (Highlight, 82.), (Dispersion, 28.), (Saturation, 125.), (Noise, 0.)], w, Mode::System),
        base("Dark Smoked Glass", &[(Opacity, 26.), (Blur, 20.), (TintIntensity, 58.), (Refraction, 44.), (Highlight, 42.), (BorderOpacity, 18.), (Brightness, 74.), (Saturation, 120.)], Rgb(12, 14, 20), Mode::Dark),
        base("Light Glass", &[(Opacity, 44.), (Blur, 24.), (TintIntensity, 18.), (Refraction, 40.), (Highlight, 88.), (BorderOpacity, 48.), (Brightness, 114.), (ShadowOpacity, 22.)], w, Mode::Light),
        base("Subtle Everyday", &[(Opacity, 52.), (Blur, 28.), (TintIntensity, 4.), (Refraction, 16.), (EdgeDepth, 10.), (Highlight, 28.), (Reflection, 8.), (Dispersion, 0.), (Saturation, 135.), (BorderOpacity, 16.), (ShadowOpacity, 20.)], w, Mode::System),
        base("Maximum Readability", &[(Opacity, 90.), (Blur, 30.), (TintIntensity, 0.), (Refraction, 0.), (Highlight, 14.), (Reflection, 0.), (Dispersion, 0.), (Noise, 0.), (BorderOpacity, 50.)], w, Mode::System),
        base("Low Resource Usage", &[(Opacity, 62.), (Blur, 10.), (Refraction, 0.), (Dispersion, 0.), (Noise, 0.), (Reflection, 0.), (Highlight, 26.), (ShadowOpacity, 0.), (ShadowSoftness, 0.)], w, Mode::System),
    ];
    v[5].theme.readable = true; v[5].theme.text_scale = 110.;
    v[6].theme.reduce_motion = true;
    v[6].surfaces.values_mut().for_each(|o| { o.clear(ShadowSoftness); o.clear(ShadowOpacity); });
    v[2].glass.border = Some(Rgb(190, 205, 235));
    let tinted = |n: &str, t: Rgb, a: Rgb, k: f32, m: Mode, extra: &[(P, f32)]| { let mut l = vec![(Opacity, 20.), (Blur, 18.), (TintIntensity, k), (Refraction, 56.), (EdgeDepth, 20.), (Highlight, 70.), (Saturation, 165.), (Dispersion, 24.)]; l.extend_from_slice(extra); let mut p = base(n, &l, t, m); p.theme.accent = a; p.theme.accent_source = AccentSource::Manual; p.glass.border = Some(t.mix(Rgb(255, 255, 255), 0.6)); p };
    v.extend([
        tinted("Crystal", Rgb(225, 240, 255), Rgb(70, 150, 255), 6., Mode::System, &[(Opacity, 4.), (Blur, 1.), (Refraction, 92.), (EdgeDepth, 28.), (Highlight, 96.), (Dispersion, 46.), (Reflection, 34.), (Radius, 24.)]),
        tinted("Midnight", Rgb(16, 20, 52), Rgb(118, 128, 255), 54., Mode::Dark, &[(Brightness, 78.)]),
        tinted("Aurora", Rgb(44, 190, 160), Rgb(120, 92, 246), 26., Mode::Dark, &[(Saturation, 200.), (Reflection, 38.)]),
        tinted("Rosé", Rgb(255, 170, 196), Rgb(226, 82, 140), 30., Mode::Light, &[(Opacity, 30.), (Brightness, 112.)]),
        tinted("Ocean", Rgb(20, 92, 168), Rgb(40, 190, 230), 36., Mode::Dark, &[(Refraction, 70.)]),
        tinted("Ember", Rgb(196, 78, 36), Rgb(255, 150, 60), 28., Mode::Dark, &[(Saturation, 180.)]),
        tinted("Lavender", Rgb(196, 178, 255), Rgb(140, 104, 240), 28., Mode::Light, &[(Opacity, 28.), (Brightness, 110.)]),
        tinted("Mint", Rgb(150, 240, 206), Rgb(0, 150, 120), 24., Mode::Light, &[(Opacity, 26.), (Brightness, 110.), (Refraction, 64.)]),
        tinted("Gold", Rgb(120, 84, 24), Rgb(240, 190, 90), 32., Mode::Dark, &[(Reflection, 42.), (Highlight, 88.)]),
        tinted("Cherry", Rgb(120, 12, 40), Rgb(255, 92, 122), 38., Mode::Dark, &[(Brightness, 82.)]),
        tinted("Graphite", Rgb(44, 48, 56), Rgb(150, 164, 190), 52., Mode::Dark, &[(Saturation, 90.), (Dispersion, 4.), (Brightness, 80.)]),
        tinted("Neon", Rgb(38, 6, 74), Rgb(0, 230, 255), 34., Mode::Dark, &[(Saturation, 220.), (Dispersion, 60.), (EdgeDepth, 26.), (Highlight, 90.)]),
        tinted("Paper", Rgb(246, 240, 228), Rgb(170, 96, 48), 40., Mode::Light, &[(Opacity, 62.), (Refraction, 6.), (Dispersion, 0.), (Noise, 26.), (Saturation, 90.), (Reflection, 4.)]),
        tinted("Forest", Rgb(18, 66, 44), Rgb(126, 214, 130), 40., Mode::Dark, &[(Refraction, 62.)]),
        base("Invisible", &[(Opacity, 0.), (Blur, 0.), (TintIntensity, 0.), (Refraction, 0.), (Highlight, 0.), (InnerShade, 0.), (Reflection, 0.), (Dispersion, 0.), (Noise, 0.), (BorderOpacity, 0.), (ShadowOpacity, 0.), (Saturation, 100.), (Brightness, 100.)], w, Mode::System),
    ]);
    // "Invisible" is about the taskbar; panels with text keep a real body.
    let last = v.last_mut().unwrap(); last.theme.auto_contrast = false; for s in [Surface::Settings, Surface::Widgets, Surface::Menus, Surface::Start, Surface::Flyouts] { let o = last.surfaces.entry(s).or_default(); for (p, x) in [(Opacity, 58.), (Blur, 28.), (Highlight, 40.), (BorderOpacity, 24.)] { if s.supports(p) { o.set(p, x); } } }
    v.iter_mut().for_each(|p| p.validate());
    v
}
