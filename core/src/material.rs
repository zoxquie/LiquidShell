//! The shared glass material: a table of parameters, inherited globally and
//! overridden per surface.
use crate::color::Rgb;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum P {
    Opacity, Blur, TintIntensity, Saturation, Brightness, Contrast,
    BorderOpacity, BorderWidth, Highlight, InnerShade,
    ShadowOpacity, ShadowSoftness, ShadowSpread, Radius,
    Reflection, Refraction, EdgeDepth, Dispersion, Noise,
    Inactive, Hover, Pressed, Selected, Disabled,
}
pub const N: usize = 24;

pub struct Def {
    pub p: P, pub id: &'static str, pub label: &'static str, pub help: &'static str,
    pub min: f32, pub max: f32, pub step: f32, pub default: f32, pub unit: &'static str, pub group: &'static str,
}
macro_rules! defs { ($($p:ident $id:literal $label:literal $help:literal $min:literal $max:literal $step:literal $def:literal $unit:literal $group:literal;)*) => {
    pub static DEFS: [Def; N] = [$(Def { p: P::$p, id: $id, label: $label, help: $help, min: $min as f32, max: $max as f32, step: $step as f32, default: $def as f32, unit: $unit, group: $group }),*];
} }
defs! {
    Opacity "opacity" "Opacity" "How solid the glass is. At 100% nothing shows through." 0 100 1 24 "%" "Glass";
    Blur "blur" "Blur" "How strongly the background is softened behind the glass." 0 60 1 14 "px" "Glass";
    TintIntensity "tint_intensity" "Tint intensity" "How much of the tint color is mixed into the glass." 0 100 1 8 "%" "Color";
    Saturation "saturation" "Saturation" "Color strength of what shows through. 100% is unchanged." 0 250 1 150 "%" "Color";
    Brightness "brightness" "Brightness" "Lightens or darkens what shows through. 100% is unchanged." 40 160 1 104 "%" "Color";
    Contrast "contrast" "Contrast" "Contrast of what shows through. 100% is unchanged." 40 160 1 100 "%" "Color";
    BorderOpacity "border_opacity" "Border opacity" "Visibility of the thin outline around the glass." 0 100 1 26 "%" "Edges";
    BorderWidth "border_width" "Border thickness" "Width of the outline." 0 4 0.25 1 "px" "Edges";
    Highlight "highlight" "Edge highlight" "Light caught on the rim, which makes the glass look thick." 0 100 1 62 "%" "Edges";
    InnerShade "inner_shade" "Inner shading" "Soft shading just inside the edge." 0 100 1 28 "%" "Edges";
    ShadowOpacity "shadow_opacity" "Shadow opacity" "Darkness of the drop shadow." 0 100 1 34 "%" "Shadow";
    ShadowSoftness "shadow_softness" "Shadow softness" "How far the shadow fades out." 0 40 1 18 "px" "Shadow";
    ShadowSpread "shadow_spread" "Shadow spread" "Grows the shadow before it fades." 0 16 1 0 "px" "Shadow";
    Radius "radius" "Corner radius" "Roundness of the corners." 0 40 1 20 "px" "Edges";
    Reflection "reflection" "Reflection" "A faint sheen across the upper part of the glass." 0 100 1 22 "%" "Light";
    Refraction "refraction" "Refraction" "How far the background bends at the edge, like a lens. Drawn by the app, not by Windows." 0 100 1 48 "%" "Light";
    EdgeDepth "edge_depth" "Lens depth" "Width of the curved band where the bending happens." 2 48 1 18 "px" "Light";
    Dispersion "dispersion" "Color fringing" "Splits light slightly at the edge, like a prism." 0 100 1 18 "%" "Light";
    Noise "noise" "Grain" "Fine texture that hides color banding." 0 100 1 6 "%" "Glass";
    Inactive "inactive" "Inactive fade" "Extra solidity when the window isn't active. 0% keeps it identical." 0 100 1 12 "%" "States";
    Hover "hover" "Hover strength" "How much a control lights up under the pointer." 0 100 1 34 "%" "States";
    Pressed "pressed" "Pressed strength" "How much a control lights up while held down." 0 100 1 56 "%" "States";
    Selected "selected" "Selected strength" "Accent strength on selected items." 0 100 1 62 "%" "States";
    Disabled "disabled" "Disabled visibility" "Opacity of controls that can't be used." 15 80 1 40 "%" "States";
}
pub fn def(p: P) -> &'static Def { &DEFS[p as usize] }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Surface { Taskbar, Start, Flyouts, Menus, Settings, Widgets }
impl Surface {
    pub const ALL: [Surface; 6] = [Surface::Taskbar, Surface::Start, Surface::Flyouts, Surface::Menus, Surface::Settings, Surface::Widgets];
    pub fn label(self) -> &'static str {
        match self { Surface::Taskbar => "Taskbar", Surface::Start => "Start menu", Surface::Flyouts => "System flyouts", Surface::Menus => "Tray menu and pop-ups", Surface::Settings => "Settings window", Surface::Widgets => "Widgets" }
    }
    /// Surfaces drawn by Windows itself only accept what a XAML acrylic brush can express.
    pub fn native(self) -> bool { matches!(self, Surface::Start | Surface::Flyouts) }
    pub fn supports(self, p: P) -> bool {
        use P::*;
        if self.native() { return matches!(p, Opacity | TintIntensity | BorderOpacity | BorderWidth | Radius); }
        match self {
            Surface::Taskbar => !matches!(p, Inactive | Hover | Pressed | Selected | Disabled),
            Surface::Menus => !matches!(p, Inactive),
            _ => true,
        }
    }
}

/// Sparse set of values. Used both for the global theme and for per-surface overrides.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Overrides {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<Rgb>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border: Option<Rgb>,
}
impl Overrides {
    pub fn get(&self, p: P) -> Option<f32> { self.values.get(def(p).id).copied() }
    pub fn set(&mut self, p: P, v: f32) { let d = def(p); self.values.insert(d.id.into(), if v.is_finite() { v.clamp(d.min, d.max) } else { d.default }); }
    pub fn clear(&mut self, p: P) { self.values.remove(def(p).id); }
    pub fn is_empty(&self) -> bool { self.values.is_empty() && self.tint.is_none() && self.border.is_none() }
    pub fn count(&self) -> usize { self.values.len() + self.tint.is_some() as usize + self.border.is_some() as usize }
    pub fn with(mut self, l: &[(P, f32)]) -> Self { for (p, v) in l { self.set(*p, *v); } self }
    pub fn validate(&mut self) {
        self.values.retain(|k, v| match DEFS.iter().find(|d| d.id == k) {
            Some(d) if v.is_finite() => { *v = v.clamp(d.min, d.max); true }
            _ => false,
        });
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Material { pub v: [f32; N], pub tint: Rgb, pub border: Rgb }
impl Material {
    pub fn resolve(global: &Overrides, local: Option<&Overrides>) -> Material {
        let mut m = Material { v: std::array::from_fn(|i| DEFS[i].default), tint: Rgb(255, 255, 255), border: Rgb(255, 255, 255) };
        for o in [Some(global), local].into_iter().flatten() {
            for d in &DEFS { if let Some(v) = o.get(d.p) { m.v[d.p as usize] = v; } }
            if let Some(c) = o.tint { m.tint = c; }
            if let Some(c) = o.border { m.border = c; }
        }
        m
    }
    pub fn g(&self, p: P) -> f32 { self.v[p as usize] }
    /// 0..1 for percentage parameters.
    pub fn n(&self, p: P) -> f32 { self.v[p as usize] / 100. }
    pub fn s(&mut self, p: P, v: f32) { self.v[p as usize] = v; }
}

/// One-click glass characters; they set several values at once.
pub const VARIANTS: [(&str, &str); 4] = [("clear", "Clear"), ("frosted", "Frosted"), ("tinted", "Tinted"), ("smoked", "Smoked")];
pub fn apply_variant(o: &mut Overrides, id: &str, accent: Rgb) {
    use P::*;
    let (vals, tint): (&[(P, f32)], Rgb) = match id {
        "clear" => (&[(Opacity, 6.), (Blur, 3.), (TintIntensity, 3.), (Refraction, 72.), (Highlight, 78.), (Saturation, 125.), (Brightness, 104.), (Noise, 2.)], Rgb(255, 255, 255)),
        "frosted" => (&[(Opacity, 36.), (Blur, 32.), (TintIntensity, 8.), (Refraction, 32.), (Highlight, 52.), (Saturation, 165.), (Brightness, 104.), (Noise, 12.)], Rgb(255, 255, 255)),
        "tinted" => (&[(Opacity, 18.), (Blur, 18.), (TintIntensity, 38.), (Refraction, 46.), (Highlight, 60.), (Saturation, 150.), (Brightness, 100.), (Noise, 6.)], accent),
        _ => (&[(Opacity, 22.), (Blur, 20.), (TintIntensity, 58.), (Refraction, 44.), (Highlight, 40.), (Saturation, 120.), (Brightness, 72.), (Noise, 6.)], Rgb(12, 14, 20)),
    };
    for (p, v) in vals { o.set(*p, *v); }
    o.tint = Some(tint);
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn table_matches_enum() { for (i, d) in DEFS.iter().enumerate() { assert_eq!(d.p as usize, i); assert!(d.min < d.max && d.default >= d.min && d.default <= d.max, "{}", d.id); } }
    #[test] fn inherit() {
        let g = Overrides::default().with(&[(P::Blur, 30.)]);
        let l = Overrides::default().with(&[(P::Opacity, 90.)]);
        let m = Material::resolve(&g, Some(&l));
        assert_eq!((m.g(P::Blur), m.g(P::Opacity), m.g(P::Radius)), (30., 90., def(P::Radius).default));
    }
    #[test] fn validate_drops_junk() {
        let mut o: Overrides = serde_json::from_str(r#"{"values":{"blur":9999,"nope":1}}"#).unwrap();
        o.validate(); assert_eq!(o.get(P::Blur), Some(60.)); assert_eq!(o.values.len(), 1);
    }
}
