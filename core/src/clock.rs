use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timer { pub id: u64, pub total: f64, /// Wall-clock end while running
    pub ends: Option<f64>, pub left: f64, #[serde(default)] pub rang: bool }
impl Timer {
    pub fn left(&self, now: f64) -> f64 { self.ends.map(|e| e - now).unwrap_or(self.left).max(0.) }
    pub fn toggle(&mut self, now: f64) { match self.ends.take() { Some(e) => self.left = (e - now).max(0.), None => self.ends = Some(now + self.left) } }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)] #[serde(default)]
pub struct Clock { pub timers: Vec<Timer>, next: u64, pub sw_start: Option<f64>, pub sw_acc: f64, pub laps: Vec<f64> }
impl Clock {
    pub fn add(&mut self, secs: f64, now: f64) { self.next += 1; if self.timers.len() < 12 { self.timers.push(Timer { id: self.next, total: secs, ends: Some(now + secs), left: secs, rang: false }); } }
    /// Timers that ran out since the last call.
    pub fn due(&mut self, now: f64) -> Vec<Timer> { let mut v = vec![]; for t in &mut self.timers { if !t.rang && t.ends.is_some_and(|e| e <= now) { t.rang = true; v.push(t.clone()); } } v }
    pub fn next_due(&self) -> Option<f64> { self.timers.iter().filter(|t| !t.rang).filter_map(|t| t.ends).min_by(|a, b| a.total_cmp(b)) }
    pub fn elapsed(&self, now: f64) -> f64 { self.sw_acc + self.sw_start.map(|s| now - s).unwrap_or(0.) }
    pub fn sw_toggle(&mut self, now: f64) { match self.sw_start.take() { Some(s) => self.sw_acc += now - s, None => self.sw_start = Some(now) } }
    pub fn lap(&mut self, now: f64) { let e = self.elapsed(now); if self.laps.len() < 99 { self.laps.push(e); } }
    pub fn sw_reset(&mut self) { self.sw_start = None; self.sw_acc = 0.; self.laps.clear(); }
    pub fn running(&self) -> bool { self.sw_start.is_some() || self.timers.iter().any(|t| t.ends.is_some() && !t.rang) }
}
pub const SOUNDS: [&str; 8] = ["Glass", "Drop", "Chime", "Bells", "Pulse", "Rise", "Marimba", "Soft"];
/// Builds an original sound as 16-bit mono WAV; nothing is loaded from disk.
pub fn sound(which: usize, volume: f32, rising: bool, repeat: u32) -> Vec<u8> {
    const SR: f32 = 32000.; let notes: &[(f32, f32, f32)] = match which % 8 { // start, frequency, decay
        0 => &[(0., 1318.5, 5.), (0.09, 1975.5, 5.), (0.2, 2637., 4.)], 1 => &[(0., 880., 16.), (0.1, 1174.7, 14.)], 2 => &[(0., 784., 3.), (0.22, 987.8, 3.), (0.44, 1174.7, 3.)], 3 => &[(0., 659.3, 2.2), (0.3, 523.3, 2.2), (0.6, 587.3, 2.2), (0.9, 392., 2.)],
        4 => &[(0., 987.8, 22.), (0.14, 987.8, 22.), (0.28, 987.8, 22.)], 5 => &[(0., 523.3, 9.), (0.1, 659.3, 9.), (0.2, 784., 9.), (0.3, 1046.5, 5.)], 6 => &[(0., 523.3, 11.), (0.13, 784., 11.), (0.26, 659.3, 11.), (0.39, 1046.5, 9.)], _ => &[(0., 440., 4.), (0.25, 554.4, 4.)] };
    let one = 1.7f32; let gap = (one * SR) as usize; let n = gap * repeat.max(1) as usize; let mut b = vec![0f32; n];
    for r in 0..repeat.max(1) as usize { let v = volume * if rising && repeat > 1 { 0.25 + 0.75 * r as f32 / (repeat - 1) as f32 } else { 1. };
        for (s, f, d) in notes { let st = r * gap + (s * SR) as usize; for i in 0..((one - s) * SR) as usize { let t = i as f32 / SR; let e = (-d * t).exp() * (t * 400.).min(1.); let w = std::f32::consts::TAU * f * t; let x = w.sin() + 0.32 * (2.01 * w).sin() * (-d * t).exp() + 0.12 * (3.98 * w).sin() * (-2. * d * t).exp(); if let Some(o) = b.get_mut(st + i) { *o += x * e * v * 0.32; } } } }
    let bytes = (n * 2) as u32; let mut o = b"RIFF".to_vec(); o.extend((36 + bytes).to_le_bytes()); o.extend(b"WAVEfmt "); o.extend(16u32.to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend((SR as u32).to_le_bytes()); o.extend((SR as u32 * 2).to_le_bytes()); o.extend(2u16.to_le_bytes()); o.extend(16u16.to_le_bytes()); o.extend(b"data"); o.extend(bytes.to_le_bytes());
    for x in b { o.extend(((x.clamp(-1., 1.) * 32000.) as i16).to_le_bytes()); } o
}
#[cfg(test)] mod t { use super::*;
    #[test] fn timers() { let mut c = Clock::default(); c.add(10., 0.); assert_eq!(c.timers[0].left(4.), 6.); c.timers[0].toggle(4.); assert_eq!(c.timers[0].left(100.), 6.); c.timers[0].toggle(100.); assert_eq!(c.next_due(), Some(106.)); assert!(c.due(105.).is_empty()); assert_eq!(c.due(106.).len(), 1); assert!(c.due(107.).is_empty() && !c.running()); }
    #[test] fn stopwatch() { let mut c = Clock::default(); c.sw_toggle(1.); c.lap(3.); c.sw_toggle(5.); assert_eq!((c.elapsed(50.), c.laps[0]), (4., 2.)); c.sw_toggle(50.); assert_eq!(c.elapsed(51.), 5.); c.sw_reset(); assert_eq!(c.elapsed(9.), 0.); }
    #[test] fn sounds() { for i in 0..8 { let w = sound(i, 0.8, true, 2); assert!(w.starts_with(b"RIFF") && w[44..].iter().any(|b| *b != 0)); } }
}
