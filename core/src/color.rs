use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// sRGB color, serialized as `#RRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn hex(self) -> String { format!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2) }
    pub fn parse(s: &str) -> Option<Rgb> {
        let s = s.trim().trim_start_matches('#');
        if s.len() != 6 || !s.is_ascii() { return None; }
        let n = u32::from_str_radix(s, 16).ok()?;
        Some(Rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
    }
    pub fn f(self) -> [f32; 3] { [self.0 as f32 / 255., self.1 as f32 / 255., self.2 as f32 / 255.] }
    pub fn from_f(c: [f32; 3]) -> Rgb {
        let q = |x: f32| (x.clamp(0., 1.) * 255.).round() as u8;
        Rgb(q(c[0]), q(c[1]), q(c[2]))
    }
    pub fn mix(self, o: Rgb, t: f32) -> Rgb {
        let (a, b) = (self.f(), o.f());
        Rgb::from_f([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t))
    }
    /// WCAG relative luminance.
    pub fn luminance(self) -> f32 {
        let l = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
        let c = self.f();
        0.2126 * l(c[0]) + 0.7152 * l(c[1]) + 0.0722 * l(c[2])
    }
    pub fn contrast(self, o: Rgb) -> f32 {
        let (a, b) = (self.luminance(), o.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    pub fn to_hsv(self) -> [f32; 3] {
        let [r, g, b] = self.f();
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let d = mx - mn;
        let h = if d == 0. { 0. } else if mx == r { ((g - b) / d).rem_euclid(6.) } else if mx == g { (b - r) / d + 2. } else { (r - g) / d + 4. } / 6.;
        [h, if mx == 0. { 0. } else { d / mx }, mx]
    }
    pub fn from_hsv(h: f32, s: f32, v: f32) -> Rgb {
        let k = |n: f32| { let k = (n + h * 6.).rem_euclid(6.); v - v * s * k.min(4. - k).clamp(0., 1.) };
        Rgb::from_f([k(5.), k(3.), k(1.)])
    }
}
impl Serialize for Rgb { fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> { s.serialize_str(&self.hex()) } }
impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgb::parse(&s).ok_or_else(|| serde::de::Error::custom("expected a #RRGGBB color"))
    }
}

/// Picks a representative vivid color from BGRA pixels (used for wallpaper accents).
pub fn dominant(bgra: &[u8]) -> Rgb {
    let mut bins = [(0f32, 0f32, 0f32, 0f32); 24];
    let step = (bgra.len() / 4 / 4096).max(1) * 4;
    for p in bgra.chunks_exact(4).step_by(step / 4) {
        let c = Rgb(p[2], p[1], p[0]);
        let [h, s, v] = c.to_hsv();
        let w = s * s * v + 0.0005;
        let b = &mut bins[((h * 24.) as usize).min(23)];
        let f = c.f();
        b.0 += f[0] * w; b.1 += f[1] * w; b.2 += f[2] * w; b.3 += w;
    }
    let b = bins.iter().fold(bins[0], |a, b| if b.3 > a.3 { *b } else { a });
    if b.3 <= 0. { return Rgb(0x4C, 0x9A, 0xFF); }
    let [h, s, _] = Rgb::from_f([b.0 / b.3, b.1 / b.3, b.2 / b.3]).to_hsv();
    if s < 0.08 { return Rgb(0x8A, 0x94, 0xA6); }
    Rgb::from_hsv(h, s.clamp(0.45, 0.8), 0.92)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn hsv_roundtrip() {
        for c in [Rgb(255, 0, 0), Rgb(12, 200, 99), Rgb(0, 0, 0), Rgb(250, 250, 250), Rgb(80, 20, 240)] {
            let [h, s, v] = c.to_hsv(); assert_eq!(Rgb::from_hsv(h, s, v), c);
        }
    }
    #[test] fn hex() { assert_eq!(Rgb::parse("#0a0B0c"), Some(Rgb(10, 11, 12))); assert_eq!(Rgb::parse("#zzz"), None); }
    #[test] fn wcag() { assert!((Rgb(0, 0, 0).contrast(Rgb(255, 255, 255)) - 21.).abs() < 0.01); }
}
