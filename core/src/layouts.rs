//! Where windows go: arrangements to bring back, and zones to drop a window on.
use crate::keys::app_is;
use serde::{Deserialize, Serialize};
macro_rules! choice { ($n:ident { $($v:ident = $l:literal),* $(,)? } default $d:ident) => {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "snake_case")] pub enum $n { $($v),* }
    impl Default for $n { fn default() -> Self { $n::$d } }
    impl $n { pub const ALL: &'static [$n] = &[$($n::$v),*]; pub fn label(self) -> &'static str { match self { $($n::$v => $l),* } } }
} }
/// One window's place, as parts of its monitor's free area, so it still fits after a change of resolution.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)] #[serde(default)] pub struct Place { pub app: String, pub title: String, pub monitor: usize, pub at: [f32; 4], pub max: bool, pub min: bool }
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)] #[serde(default)] pub struct Layout { pub name: String, pub places: Vec<Place>, /// Start programs that aren't running
    pub start: bool, /// Minimize windows that aren't part of it
    pub tidy: bool }
/// Which open window (exe, title) belongs in each place. The same title wins; no window is used twice.
pub fn assign(p: &[Place], open: &[(String, String)]) -> Vec<Option<usize>> {
    let mut used = vec![false; open.len()]; let mut r = vec![None; p.len()]; let near = |a: &str, b: &str| { let e = |s: &str| s.rsplit([" - ", " — ", " – "].iter().find(|x| s.contains(*x)).copied().unwrap_or("\0")).next().unwrap_or("").to_string(); a == b || !a.is_empty() && a.len() > 6 && (b.starts_with(a) || a.starts_with(b) && b.len() > 6) || (e(a) == e(b) && a.split(' ').next() == b.split(' ').next() && a.split(' ').next().is_some_and(|w| w.len() > 3)) };
    for step in 0..3 { for (i, x) in p.iter().enumerate() { if r[i].is_some() { continue; } if let Some(k) = open.iter().enumerate().position(|(k, o)| !used[k] && app_is(&x.app, &o.0) && match step { 0 => o.1 == x.title, 1 => near(&x.title, &o.1), _ => true }) { used[k] = true; r[i] = Some(k); } } } r
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)] pub struct Col { pub w: f32, pub rows: Vec<f32> }
impl Default for Col { fn default() -> Self { Col { w: 1., rows: vec![1.] } } }
/// Columns, each split into rows. Widths and heights are shares, not percent.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)] #[serde(default)] pub struct Grid { pub name: String, pub cols: Vec<Col> }
pub const MOST: usize = 6; const LEAST: f32 = 0.08;
impl Grid {
    pub fn of(name: &str, c: &[(f32, &[f32])]) -> Grid { Grid { name: name.into(), cols: c.iter().map(|(w, r)| Col { w: *w, rows: r.to_vec() }).collect() } }
    pub fn clean(&mut self) { self.name = self.name.chars().filter(|c| !c.is_control()).take(40).collect(); self.cols.truncate(MOST); if self.cols.is_empty() { self.cols.push(Col::default()); } let fix = |v: &mut Vec<f32>| { v.truncate(MOST); if v.is_empty() { v.push(1.); } for x in v.iter_mut() { if !x.is_finite() || *x <= 0. { *x = 1.; } } let s: f32 = v.iter().sum(); for x in v.iter_mut() { *x = (*x / s).max(LEAST); } let s: f32 = v.iter().sum(); v.iter_mut().for_each(|x| *x /= s); }; let mut w: Vec<f32> = self.cols.iter().map(|c| c.w).collect(); fix(&mut w); for (c, w) in self.cols.iter_mut().zip(w) { c.w = w; fix(&mut c.rows); } }
    /// (column, row, x, y, width, height), all 0 to 1, left to right and then down.
    pub fn zones(&self) -> Vec<(usize, usize, [f32; 4])> { let mut v = vec![]; let sw: f32 = self.cols.iter().map(|c| c.w).sum::<f32>().max(0.001); let mut x = 0.; for (i, c) in self.cols.iter().enumerate() { let w = c.w / sw; let sh: f32 = c.rows.iter().sum::<f32>().max(0.001); let mut y = 0.; for (j, h) in c.rows.iter().enumerate() { let h = h / sh; v.push((i, j, [x, y, w, h])); y += h; } x += w; } v }
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> { self.zones().iter().position(|(_, _, z)| x >= z[0] && x < z[0] + z[2] && y >= z[1] && y < z[1] + z[3]) }
    /// Moves the line after column `i` (or after a row of it) to `at`, 0 to 1, keeping both sides usable.
    pub fn drag(&mut self, col: usize, row: Option<usize>, at: f32) { self.clean(); let slide = |v: &mut Vec<f32>, i: usize| { if i + 1 >= v.len() { return; } let from: f32 = v[..i].iter().sum(); let both = v[i] + v[i + 1]; if both < LEAST * 2. { return; } let a = (at - from).clamp(LEAST, both - LEAST); v[i] = a; v[i + 1] = both - a; }; match row { Some(r) => if let Some(c) = self.cols.get_mut(col) { slide(&mut c.rows, r) }, None => { let mut w: Vec<f32> = self.cols.iter().map(|c| c.w).collect(); slide(&mut w, col); for (c, w) in self.cols.iter_mut().zip(w) { c.w = w; } } } }
    pub fn split(&mut self, col: usize, row: usize, down: bool) { self.clean(); if down { let c = &mut self.cols[col]; if c.rows.len() < MOST && c.rows[row] >= LEAST * 2. { let h = c.rows[row] / 2.; c.rows[row] = h; c.rows.insert(row + 1, h); } } else if self.cols.len() < MOST && self.cols[col].w >= LEAST * 2. { let w = self.cols[col].w / 2.; self.cols[col].w = w; self.cols.insert(col + 1, Col { w, rows: vec![1.] }); } }
    pub fn remove(&mut self, col: usize, row: usize) { self.clean(); let c = &mut self.cols[col]; if c.rows.len() > 1 { c.rows.remove(row); } else if self.cols.len() > 1 { self.cols.remove(col); } self.clean(); }
}
choice!(ZoneKey { Shift = "Shift", Ctrl = "Ctrl", Alt = "Alt", Always = "None" } default Shift);
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)] pub struct Zones { pub on: bool, pub key: ZoneKey, pub active: usize, pub grids: Vec<Grid>, /// Monitor name to the grid it uses, when not the active one
    pub per: std::collections::BTreeMap<String, usize> }
impl Default for Zones { fn default() -> Self { let mut z = Zones { on: false, key: ZoneKey::Shift, active: 0, per: Default::default(), grids: vec![Grid::of("Wide middle", &[(1., &[1.]), (2., &[1.]), (1., &[1.])]), Grid::of("Main and side", &[(2., &[1.]), (1., &[1., 1.])]), Grid::of("Thirds", &[(1., &[1.]), (1., &[1.]), (1., &[1.])]), Grid::of("Four corners", &[(1., &[1., 1.]), (1., &[1., 1.])]), Grid::of("Six", &[(1., &[1., 1.]), (1., &[1., 1.]), (1., &[1., 1.])])] }; z.validate(); z } }
impl Zones {
    pub fn validate(&mut self) { self.grids.truncate(20); if self.grids.is_empty() { self.grids.push(Grid::of("Halves", &[(1., &[1.]), (1., &[1.])])); } self.grids.iter_mut().for_each(|g| g.clean()); self.active = self.active.min(self.grids.len() - 1); let n = self.grids.len(); self.per.retain(|_, v| *v < n); }
    pub fn for_monitor(&self, m: &str) -> &Grid { &self.grids[self.per.get(m).copied().unwrap_or(self.active).min(self.grids.len() - 1)] }
    pub fn drop_grid(&mut self, i: usize) { if self.grids.len() < 2 || i >= self.grids.len() { return; } self.grids.remove(i); if self.active >= i && self.active > 0 { self.active -= 1; } self.per.retain(|_, v| *v != i); self.per.values_mut().for_each(|v| if *v > i { *v -= 1; }); self.validate(); }
}
pub fn clean(l: &mut Vec<Layout>) { l.truncate(30); for x in l.iter_mut() { x.name = x.name.chars().filter(|c| !c.is_control()).take(40).collect(); x.places.truncate(60); x.places.retain(|p| p.at.iter().all(|v| v.is_finite()) && p.at[2] > 0.01 && p.at[3] > 0.01); for p in &mut x.places { p.at = p.at.map(|v| v.clamp(-1., 2.)); } } }
#[cfg(test)] mod t { use super::*;
    fn p(a: &str, t: &str) -> Place { Place { app: a.into(), title: t.into(), at: [0., 0., 0.5, 1.], ..Default::default() } } fn o(a: &str, t: &str) -> (String, String) { (a.into(), t.into()) }
    #[test] fn windows_find_their_place() { let l = [p("chrome.exe", "Mail"), p("chrome.exe", "Docs"), p("code.exe", "x")]; let w = [o("C:\\chrome.exe", "Docs"), o("C:\\chrome.exe", "News"), o("C:\\a.exe", "x")]; assert_eq!(assign(&l, &w), [Some(1), Some(0), None]); assert_eq!(assign(&l, &[]), [None, None, None]); }
    #[test] fn zones_cover_the_screen() { for g in &Zones::default().grids { let a: f32 = g.zones().iter().map(|z| z.2[2] * z.2[3]).sum(); assert!((a - 1.).abs() < 0.001, "{}", g.name); for (i, (_, _, z)) in g.zones().iter().enumerate() { assert_eq!(g.hit(z[0] + z[2] / 2., z[1] + z[3] / 2.), Some(i)); } } }
    #[test] fn editing() { let mut g = Grid::of("a", &[(1., &[1.]), (1., &[1.])]); g.split(0, 0, true); assert_eq!(g.zones().len(), 3); g.split(1, 0, false); assert_eq!(g.zones().len(), 4); g.drag(0, None, 0.7); assert!((g.cols[0].w - 0.67).abs() < 0.03, "{}", g.cols[0].w); g.drag(0, None, -5.); assert!(g.cols[0].w >= LEAST - 0.001); g.drag(0, Some(0), 0.25); assert!((g.cols[0].rows[0] - 0.25).abs() < 0.001); while g.zones().len() > 1 { g.remove(0, 0); } g.remove(0, 0); assert_eq!(g.zones().len(), 1); for _ in 0..20 { g.split(0, 0, true); g.split(0, 0, false); } assert!(g.cols.len() <= MOST); }
    #[test] fn bad_files_are_repaired() { let mut z = Zones { grids: vec![Grid { name: "x".into(), cols: vec![Col { w: f32::NAN, rows: vec![] }, Col { w: -3., rows: vec![0., 9999.] }] }], active: 9, ..Default::default() }; z.validate(); assert_eq!(z.active, 0); assert!((z.grids[0].cols.iter().map(|c| c.w).sum::<f32>() - 1.).abs() < 0.001); let mut l = vec![Layout { places: vec![Place { at: [f32::NAN, 0., 1., 1.], ..Default::default() }], ..Default::default() }]; clean(&mut l); assert!(l[0].places.is_empty()); }
    #[test] fn removing_keeps_monitors_right() { let mut z = Zones::default(); z.per.insert("a".into(), 3); z.per.insert("b".into(), 1); z.active = 2; z.drop_grid(1); assert_eq!((z.per.get("a"), z.per.get("b"), z.active), (Some(&2), None, 1)); }
}
