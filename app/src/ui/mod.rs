//! A small immediate-mode toolkit. It only runs when something changes: input, a
//! setting, new widget data, or an animation that hasn't settled.
pub mod access;
use crate::{gfx::*, util::*};
use ls_core::{color::Rgb, config::Hotkey, material::{Material, P}};
use std::collections::HashMap;
use windows::core::BOOL;
use windows::Win32::{Foundation::*, Graphics::DirectWrite::*, System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT}, UI::Input::KeyboardAndMouse::*};

#[derive(Clone, Copy, Debug)]
pub struct Key { pub vk: u16, pub ctrl: bool, pub shift: bool, pub alt: bool, pub win: bool }
#[derive(Clone)]
pub struct Colors { pub text: Color, pub sub: Color, pub faint: Color, pub accent: Rgb, pub on_accent: Color, pub card: Color, pub edge: Color, pub line: Color, pub ctl: Color, pub dark: bool, pub body: Rgb, pub warn: Color, pub bad: Color }
impl Colors {
    /// `over`: average color behind the text, so that contrast can be checked against reality.
    pub fn new(dark: bool, accent: Rgb, over: Rgb, auto: bool) -> Colors {
        let body = if dark { Rgb(28, 30, 38) } else { Rgb(247, 248, 252) };
        let mut ink = if dark { Rgb(255, 255, 255) } else { Rgb(18, 20, 28) };
        if auto { let (w, b) = (Rgb(255, 255, 255), Rgb(18, 20, 28)); if ink.contrast(over) < 4.5 { ink = if w.contrast(over) > b.contrast(over) { w } else { b }; } }
        let light_ink = ink.luminance() > 0.5;
        let sub_a = if auto && ink.contrast(over) < 7. { 0.88 } else { 0.72 };
        let w = Rgb(255, 255, 255); let k = Rgb(0, 0, 0);
        let on = if accent.contrast(w) >= 3. { w } else { Rgb(16, 18, 26) };
        Colors { text: rgba(ink, 0.96), sub: rgba(ink, sub_a), faint: rgba(ink, 0.45), accent, on_accent: rgba(on, 1.), card: if light_ink { rgba(w, 0.065) } else { rgba(w, 0.42) }, edge: if light_ink { rgba(w, 0.11) } else { rgba(w, 0.6) }, line: rgba(ink, 0.09), ctl: if light_ink { rgba(w, 0.12) } else { rgba(k, 0.065) }, dark: light_ink, body, warn: if light_ink { [1., 0.78, 0.35, 1.] } else { [0.62, 0.38, 0., 1.] }, bad: if light_ink { [1., 0.5, 0.48, 1.] } else { [0.76, 0.13, 0.13, 1.] } }
    }
}
#[derive(Clone)]
pub struct Edit { pub id: u64, pub text: String, cur: usize, anchor: usize, multi: bool, scroll: f32 }
#[derive(Clone)]
enum PopKind { List(Vec<String>, usize), Color([f32; 3], String) }
#[derive(Clone)]
struct Pop { id: u64, at: R, kind: PopKind, hi: usize, scroll: f32, /// Typed to narrow a long list down
    q: String, fresh: bool }
#[derive(Clone, Debug)]
pub enum Got { Pick(usize), Color(Rgb) }

#[derive(Default)]
pub struct State {
    pub mouse: (f32, f32), pub inside: bool, pub down: bool, pub pressed: bool, pub released: bool, pub double: bool, pub right: bool, pub middle: bool, pub wheel: f32,
    pub keys: Vec<Key>, pub chars: String, pub active: u64, pub focus: u64, pub focus_vis: bool, pub window_active: bool,
    anims: HashMap<u64, f32>, scroll: HashMap<u64, (f32, f32)>, pub edit: Option<Edit>, pop: Option<Pop>, got: Option<(u64, Got)>,
    pub capture: u64, pub click: u64, pub setval: Option<(u64, f64)>, order: Vec<u64>, drag0: f32, hover_id: u64, hover_t: f64, tip_on: bool, reveal: bool, pub last: f64,
}
impl State {
    pub fn end_input(&mut self) { self.pressed = false; self.released = false; self.right = false; self.middle = false; self.double = false; self.wheel = 0.; self.keys.clear(); self.chars.clear(); self.click = 0; self.setval = None; }
    pub fn popup_open(&self) -> bool { self.pop.is_some() }
    pub fn close_popup(&mut self) { self.pop = None; }
    /// Drops everything that can be rebuilt; called when a window is hidden.
    pub fn reset(&mut self) { let s = std::mem::take(&mut self.scroll); *self = State { scroll: s, ..Default::default() }; }
    pub fn scroll_to_top(&mut self, id: &str) { self.scroll.insert(hash_str(id), (0., 0.)); }
    pub fn editing(&self) -> Option<u64> { self.edit.as_ref().map(|e| e.id) }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Btn { Plain, Accent, Ghost, Danger }
#[derive(Clone, Copy, Default)]
pub struct Resp { pub hover: bool, pub held: bool, pub clicked: bool, pub focus: bool, pub right: bool, pub middle: bool }

struct Card { cmd: usize, y: f32, rows: usize, title: Option<(String, String)>, drawn: bool }
pub struct Ui<'a> {
    pub g: &'a Gpu, pub st: &'a mut State, pub c: Colors, pub mat: Material, pub font: String, pub ts: f32, pub cmds: Vec<Cmd>,
    pub w: f32, pub h: f32, pub now: f64, dt: f32, pub busy: bool, pub motion: bool, pub off: bool, pub nodes: Vec<access::Node>,
    /// earliest moment something wants to be redrawn, in seconds from now
    pub wake: Option<f64>,
    clip: Vec<R>, tip: Option<(String, R)>, pub hand: bool, ibeam: bool, blocked: bool, pub origin: (f32, f32), /// The pointer moved since the last frame
    pub moved: bool, pub lang: usize, bare: f32,
    // page layout
    pub x: f32, pub y: f32, pub cw: f32, pub filter: Option<String>, pub hits: usize, card: Option<Card>, pub taps: f32, /// How fast things settle; 1 = normal
    pub pace: f32, pub tips: bool, pub roomy: bool, /// The next shortcut field takes a key on its own
    pub lone: bool,
}
pub const ROW: f32 = 54.;

impl<'a> Ui<'a> {
    pub fn new(g: &'a Gpu, st: &'a mut State, c: Colors, mat: Material, font: String, ts: f32, w: f32, h: f32, now: f64, motion: bool) -> Ui<'a> {
        let dt = (now - st.last).clamp(0., 0.05) as f32; st.last = now; st.order.clear();
        let blocked = st.pop.is_some();
        Ui { g, st, c, mat, font, ts, cmds: vec![], w, h, now, dt, busy: false, motion, off: false, nodes: vec![], wake: None, clip: vec![], tip: None, hand: false, ibeam: false, blocked, origin: (0., 0.), moved: false, lang: 0, bare: 0., x: 0., y: 0., cw: w, filter: None, hits: 0, card: None, taps: 20., pace: 1., tips: true, roomy: false, lone: false }
    }
    // ---- drawing -------------------------------------------------------------
    pub fn fill(&mut self, r: R, rad: f32, c: Color) { self.cmds.push(Cmd::Fill(r, rad, c)); }
    pub fn stroke(&mut self, r: R, rad: f32, w: f32, c: Color) { self.cmds.push(Cmd::Stroke(r, rad, w, c)); }
    pub fn clip(&mut self, r: R) { let r = self.clip.last().map(|c| c.and(&r)).unwrap_or(r); self.clip.push(r); self.cmds.push(Cmd::Clip(r)); }
    pub fn unclip(&mut self) { self.clip.pop(); self.cmds.push(Cmd::Unclip); }
    fn dim(&self, c: Color) -> Color { if self.off { fade(c, self.mat.n(P::Disabled)) } else { c } }
    pub fn layout(&self, s: &str, size: f32, weight: u32, w: f32, align: u8, wrap: bool) -> IDWriteTextLayout { self.g.text(s, &self.font, size * self.ts, weight, w, align, wrap) }
    /// Single line, vertically centred, trimmed with an ellipsis.
    pub fn text(&mut self, r: R, s: &str, size: f32, weight: u32, c: Color, align: u8) { let l = self.lang; self.raw(r, ls_core::lang::tr(l, s), size, weight, c, align) }
    /// Text that belongs to the person or another program, never translated.
    pub fn raw(&mut self, r: R, s: &str, size: f32, weight: u32, c: Color, align: u8) {
        if s.is_empty() || r.w < 2. { return; }
        let l = self.layout(s, size, weight, r.w, align, false); let h = Gpu::measure(&l).1; let c = self.dim(c);
        self.cmds.push(Cmd::Text(l, r.x, r.y + (r.h - h) / 2., c));
    }
    /// Wrapped text from the top; returns its height.
    pub fn para(&mut self, x: f32, y: f32, w: f32, s: &str, size: f32, weight: u32, c: Color) -> f32 { let l = self.lang; self.para_raw(x, y, w, ls_core::lang::tr(l, s), size, weight, c) }
    pub fn para_raw(&mut self, x: f32, y: f32, w: f32, s: &str, size: f32, weight: u32, c: Color) -> f32 {
        let l = self.layout(s, size, weight, w, 0, true); let h = Gpu::measure(&l).1; let c = self.dim(c); self.cmds.push(Cmd::Text(l, x, y, c)); h
    }
    pub fn para_h(&self, w: f32, s: &str, size: f32) -> f32 { Gpu::measure(&self.layout(ls_core::lang::tr(self.lang, s), size, 400, w, 0, true)).1 }
    pub fn text_w(&self, s: &str, size: f32, weight: u32) -> f32 { Gpu::measure(&self.layout(ls_core::lang::tr(self.lang, s), size, weight, 4000., 0, false)).0 }
    pub fn icon(&mut self, n: &'static str, r: R, c: Color) { let c = self.dim(c); let s = r.w.min(r.h); self.cmds.push(Cmd::Icon(n, R::new(r.x + (r.w - s) / 2., r.y + (r.h - s) / 2., s, s), c, 1.5)); }
    pub fn glass(&mut self, rect: R, mat: Material, body: Rgb, bg: Bg) { let taps = self.taps; self.cmds.push(Cmd::Glass(Box::new(Glass { rect, mat, body, alpha: 1., bg, taps, drops: [[0.; 4]; 2] }))); }

    // ---- interaction ----------------------------------------------------------
    pub fn anim(&mut self, id: u64, to: f32) -> f32 {
        let v = self.st.anims.entry(id).or_insert(to);
        if !self.motion { *v = to; return to; }
        *v += (to - *v) * (1. - (-self.dt * 18. * self.pace).exp());
        if (*v - to).abs() < 0.004 { *v = to; } else { self.busy = true; }
        *v
    }
    pub fn over(&self, r: &R) -> bool { !self.blocked && self.st.inside && r.has(self.st.mouse.0, self.st.mouse.1) && self.clip.last().is_none_or(|c| c.has(self.st.mouse.0, self.st.mouse.1)) }
    pub fn act(&mut self, id: u64, r: R, name: &str, role: access::Role) -> Resp {
        let name = ls_core::lang::tr(self.lang, name);
        if self.off { self.nodes.push(access::Node { id, r, name: name.into(), role, off: true, ..Default::default() }); return Resp::default(); }
        self.st.order.push(id);
        let hover = self.over(&r) && (self.st.active == 0 || self.st.active == id);
        if hover { self.hand = true; }
        let mut out = Resp { hover, ..Default::default() };
        if hover && self.st.pressed { self.st.active = id; self.st.focus = id; self.st.focus_vis = false; self.commit_other(id); }
        if self.st.active == id { out.held = hover && self.st.down; if self.st.released { out.clicked = hover; } }
        out.right = hover && self.st.right; out.middle = hover && self.st.middle;
        out.focus = self.st.focus == id;
        if out.focus && !self.blocked && self.st.editing().is_none() && self.st.capture == 0 {
            if self.st.keys.iter().any(|k| !k.ctrl && !k.alt && (k.vk == VK_RETURN.0 || k.vk == VK_SPACE.0)) && !matches!(role, access::Role::Slider | access::Role::Text) { out.clicked = true; self.st.keys.retain(|k| k.vk != VK_RETURN.0 && k.vk != VK_SPACE.0); }
        }
        if out.focus && self.st.reveal { self.reveal(r); }
        if self.st.click != 0 && self.st.click | 2 == id | 2 { out.clicked = true; }
        self.nodes.push(access::Node { id, r, name: name.into(), role, ..Default::default() });
        out
    }
    fn commit_other(&mut self, id: u64) { if self.st.editing().is_some_and(|e| e != id) { self.st.edit = None; } }
    fn reveal(&mut self, r: R) {
        if let Some(c) = self.clip.last().copied() { let d = if r.y < c.y + 8. { r.y - c.y - 40. } else if r.b() > c.b() - 8. { r.b() - c.b() + 40. } else { 0. }; if d != 0. { if let Some(s) = self.st.scroll.values_mut().last() { s.1 += d; self.busy = true; } } }
        self.st.reveal = false;
    }
    pub fn ring(&mut self, id: u64, r: R, rad: f32) { if self.st.focus == id && self.st.focus_vis { let c = rgba(self.c.accent, 1.); let t = self.c.text; self.stroke(R::new(r.x - 3., r.y - 3., r.w + 6., r.h + 6.), rad + 3., 2., c); self.stroke(R::new(r.x - 1., r.y - 1., r.w + 2., r.h + 2.), rad + 1., 1., fade(t, 0.7)); } }
    pub fn tooltip(&mut self, r: R, s: &str) {
        if s.is_empty() || !self.tips || !self.over(&r) || self.st.down { return; }
        let id = hash_str(s) ^ r.y.to_bits() as u64;
        if self.st.hover_id != id { self.st.hover_id = id; self.st.hover_t = self.now; self.st.tip_on = false; }
        let wait = 0.55 - (self.now - self.st.hover_t);
        if wait > 0. { self.wake = Some(self.wake.unwrap_or(9.).min(wait + 0.02)); } else { self.tip = Some((s.into(), r)); }
    }
    fn tone(&mut self, id: u64, o: &Resp) -> f32 { let t = if o.held { self.mat.n(P::Pressed) } else if o.hover { self.mat.n(P::Hover) } else { 0. }; self.anim(id ^ 0x77, t) }

    // ---- controls -------------------------------------------------------------
    /// The shared control body: a lit, slightly domed piece of glass.
    pub fn lens(&mut self, r: R, rad: f32, base: Color, lit: f32) {
        let b = self.dim(base); let hi = if self.c.dark { 0.30 } else { 0.85 };
        let up = |c: Color, k: f32| [c[0] + (1. - c[0]) * k, c[1] + (1. - c[1]) * k, c[2] + (1. - c[2]) * k, (c[3] + k * 0.28).min(1.)];
        self.cmds.push(Cmd::Grad(r, rad, up(b, 0.12 + lit * 0.55), up(b, lit * 0.45), false));
        let h = self.mat.n(P::Highlight) * 0.6 + 0.4; let k = if self.off { 0.4 } else { 1. };
        self.cmds.push(Cmd::GradStroke(r, rad, 1., [1., 1., 1., hi * h * k], [1., 1., 1., hi * h * 0.28 * k]));
    }
    pub fn button(&mut self, r: R, s: &str, icon: Option<&'static str>, kind: Btn) -> bool {
        let id = hash_str(s) ^ ((r.x as u64) << 32 | (r.y as i64 as u64 & 0xffff)); self.button_id(id, r, s, icon, kind)
    }
    pub fn button_id(&mut self, id: u64, r: R, s: &str, icon: Option<&'static str>, kind: Btn) -> bool {
        let o = self.act(id, r, s, access::Role::Button); let lit = self.tone(id, &o); let rad = r.h.min(36.) / 2.;
        let fg = match kind { Btn::Accent => { let a = rgba(self.c.accent, 0.92); self.lens(r, rad, a, lit * 0.5); self.c.on_accent } Btn::Ghost => { if lit > 0.01 { let c = fade(self.c.text, lit * 0.16); self.fill(r, rad, c); } self.c.text } Btn::Danger => { let c = self.c.ctl; self.lens(r, rad, c, lit); self.c.bad } Btn::Plain => { let c = self.c.ctl; self.lens(r, rad, c, lit); self.c.text } };
        self.ring(id, r, rad);
        if let Some(i) = icon {
            if s.is_empty() { self.icon(i, r.inset(r.h * 0.24), fg); }
            else { let tw = self.text_w(s, 13., 600).min(r.w - 40.); let x = r.x + (r.w - tw - 22.) / 2.; self.icon(i, R::new(x, r.y + (r.h - 16.) / 2., 16., 16.), fg); self.text(R::new(x + 22., r.y, r.r() - x - 24., r.h), s, 13., 600, fg, 0); }
        } else { self.text(R::new(r.x + 8., r.y, r.w - 16., r.h), s, 13., 600, fg, 1); }
        o.clicked
    }
    pub fn icon_btn(&mut self, id: u64, r: R, icon: &'static str, name: &str) -> bool {
        let o = self.act(id, r, name, access::Role::Button); let lit = self.tone(id, &o);
        if lit > 0.01 { let c = fade(self.c.text, lit * 0.2); self.fill(r, r.h / 2., c); }
        self.ring(id, r, r.h / 2.); let c = if o.hover { self.c.text } else { self.c.sub }; self.icon(icon, r.inset((r.h - 17.).max(4.) / 2.), c); self.tooltip(r, name); o.clicked
    }
    pub fn toggle(&mut self, id: u64, r: R, name: &str, on: &mut bool) -> bool {
        let r = R::new(r.r() - 46., r.y + (r.h - 26.) / 2., 46., 26.);
        let o = self.act(id, r, name, access::Role::Switch); if o.clicked { *on = !*on; }
        if let Some(n) = self.nodes.last_mut() { n.on = Some(*on); }
        let t = self.anim(id, *on as u8 as f32); let lit = self.tone(id, &o); let a = self.c.accent.f(); let c = self.c.ctl;
        let mix = [0, 1, 2, 3].map(|i| { let on = [a[0], a[1], a[2], 0.95][i]; c[i] + (on - c[i]) * t });
        self.lens(r, 13., mix, lit * 0.4);
        let k = R::new(r.x + 3. + 18. * t - if o.held { 3. * t } else { 0. }, r.y + 3., 22. + if o.held { 3. } else { 0. }, 20.);
        self.fill(R::new(k.x, k.y + 1., k.w, k.h), 10., [0., 0., 0., 0.18]);
        let w = self.dim([1., 1., 1., 0.97]); self.cmds.push(Cmd::Grad(k, 10., w, fade(w, 0.86), false)); self.ring(id, r, 13.);
        o.clicked
    }
    pub fn slider(&mut self, id: u64, r: R, name: &str, v: &mut f32, lo: f32, hi: f32, step: f32) -> bool {
        let old = *v; let o = self.act(id, r, name, access::Role::Slider);
        let track = R::new(r.x + 10., r.y + r.h / 2. - 3., r.w - 20., 6.);
        if self.st.active == id && self.st.down { *v = lo + ((self.st.mouse.0 - track.x) / track.w).clamp(0., 1.) * (hi - lo); }
        if o.hover && self.st.double { /* handled by the reset button; double-click is left to text fields */ }
        if o.focus && !self.blocked && self.st.editing().is_none() {
            for k in &self.st.keys { let m = if k.shift { 10. } else { 1. }; match VIRTUAL_KEY(k.vk) { VK_LEFT | VK_DOWN => *v -= step * m, VK_RIGHT | VK_UP => *v += step * m, VK_HOME => *v = lo, VK_END => *v = hi, VK_PRIOR => *v += step * 10., VK_NEXT => *v -= step * 10., _ => {} } }
        }
        if let Some((i, x)) = self.st.setval { if i == id { *v = x as f32; } }
        *v = ((*v / step).round() * step).clamp(lo, hi);
        if let Some(n) = self.nodes.last_mut() { n.num = Some((*v as f64, lo as f64, hi as f64, step as f64)); }
        let t = (*v - lo) / (hi - lo); let lit = self.tone(id, &o);
        let c = self.c.ctl; let c2 = self.dim([c[0], c[1], c[2], c[3] * 1.6]); self.fill(track, 3., c2);
        let a = self.dim(rgba(self.c.accent, 1.)); self.fill(R::new(track.x, track.y, (track.w * t).max(6.), 6.), 3., a);
        let kr = 9. + lit * 2.; let kx = track.x + track.w * t; let ky = r.y + r.h / 2.;
        self.cmds.push(Cmd::Circle(kx, ky + 1.5, kr + 0.5, [0., 0., 0., if self.off { 0.08 } else { 0.24 }]));
        let w = self.dim([1., 1., 1., 0.98]); self.cmds.push(Cmd::Grad(R::new(kx - kr - 2., ky - kr, kr * 2. + 4., kr * 2.), kr, w, fade(w, 0.88), false));
        let e = self.dim([0., 0., 0., if self.c.dark { 0. } else { 0.16 }]); self.stroke(R::new(kx - kr - 2., ky - kr, kr * 2. + 4., kr * 2.), kr, 1., e); self.ring(id, R::new(kx - kr - 2., ky - kr, kr * 2. + 4., kr * 2.), kr);
        (*v - old).abs() > 1e-6
    }
    pub fn segmented(&mut self, id: u64, r: R, name: &str, opts: &[&str], i: &mut usize) -> bool {
        let mut ch = false; let c = self.c.ctl; let cc = self.dim(c); self.fill(r, r.h / 2., cc); let w = r.w / opts.len() as f32;
        let t = self.anim(id, *i as f32); let s = R::new(r.x + t * w + 3., r.y + 3., w - 6., r.h - 6.); let a = rgba(self.c.accent, self.mat.n(P::Selected) + 0.25); self.lens(s, s.h / 2., a, 0.);
        for (k, n) in opts.iter().enumerate() {
            let q = R::new(r.x + k as f32 * w, r.y, w, r.h); let kid = id ^ (k as u64 + 1).wrapping_mul(0x9E3779B97F4A7C15);
            let o = self.act(kid, q, &format!("{name}: {n}"), access::Role::Radio); if let Some(n) = self.nodes.last_mut() { n.on = Some(k == *i); }
            if o.clicked && *i != k { *i = k; ch = true; }
            let col = if k == *i { self.c.on_accent } else if o.hover { self.c.text } else { self.c.sub }; self.text(q.inset(4.), n, 12.5, if k == *i { 600 } else { 500 }, col, 1); self.ring(kid, q.inset(3.), q.h / 2. - 3.);
        }
        ch
    }
    pub fn select(&mut self, id: u64, r: R, name: &str, opts: &[String], i: &mut usize) -> bool { let cur = opts.get(*i).map(|s| s.split('\t').next().unwrap_or("").to_string()).unwrap_or_default(); self.select_as(id, r, name, &cur, opts, i) }
    /// Is this list open, or about to be?
    pub fn popup_of(&self, id: u64) -> bool { self.st.pop.as_ref().is_some_and(|p| p.id == id) || matches!(&self.st.got, Some((g, _)) if *g == id) }
    pub fn st_click(&self, id: u64) -> bool { self.st.active == id || self.st.focus == id || self.st.click != 0 && self.st.click | 2 == id | 2 || self.st.pressed || self.st.released }
    /// A small button that stays lit while it's on.
    pub fn chip(&mut self, id: u64, r: R, s: &str, on: bool) -> bool { let o = self.act(id, r, s, access::Role::Switch); if let Some(n) = self.nodes.last_mut() { n.on = Some(on); } let v = self.anim(id, on as u8 as f32); let lit = self.tone(id, &o); let c = self.c.ctl; let a = rgba(self.c.accent, 0.92); let m = [0, 1, 2, 3].map(|k| c[k] + (a[k] - c[k]) * v); self.lens(r, 9., m, lit); let t = if on { self.c.on_accent } else { self.c.sub }; self.text(r, s, 12., 600, t, 1); self.ring(id, r, 9.); o.clicked }
    /// Like `select`, with the shown name given separately so the list can be left empty until it opens.
    pub fn select_as(&mut self, id: u64, r: R, name: &str, cur: &str, opts: &[String], i: &mut usize) -> bool {
        let o = self.act(id, r, name, access::Role::Combo); if let Some(n) = self.nodes.last_mut() { n.value = cur.into(); }
        let lit = self.tone(id, &o); let c = self.c.ctl; self.lens(r, 10., c, lit); self.ring(id, r, 10.);
        let (t, s) = (self.c.text, self.c.sub); self.text(R::new(r.x + 12., r.y, r.w - 38., r.h), cur, 13., 500, t, 0); self.icon("chevron", R::new(r.r() - 26., r.y + (r.h - 16.) / 2., 16., 16.), s);
        if o.clicked && !opts.is_empty() { self.st.pop = Some(Pop { id, at: r, kind: PopKind::List(opts.to_vec(), *i), hi: *i, scroll: 0., q: String::new(), fresh: true }); self.busy = true; }
        if o.focus && self.st.pop.is_none() { let n = opts.len(); for k in &self.st.keys { if k.vk == VK_DOWN.0 && *i + 1 < n { *i += 1; return true; } if k.vk == VK_UP.0 && *i > 0 { *i -= 1; return true; } } }
        if let Some((g, Got::Pick(n))) = self.st.got.clone() { if g == id { self.st.got = None; if *i != n { *i = n; return true; } } }
        false
    }
    pub fn swatch(&mut self, id: u64, r: R, name: &str, c: &mut Rgb) -> bool {
        let o = self.act(id, r, name, access::Role::Button); if let Some(n) = self.nodes.last_mut() { n.value = c.hex(); }
        let lit = self.tone(id, &o); let k = self.c.ctl; self.lens(r, 10., k, lit); let d = R::new(r.x + 6., r.y + 6., r.h - 12., r.h - 12.); let f = self.dim(rgba(*c, 1.)); self.fill(d, 6., f); self.stroke(d, 6., 1., [1., 1., 1., 0.45]);
        let t = self.c.text; self.text(R::new(d.r() + 8., r.y, r.w - d.w - 18., r.h), &c.hex(), 12.5, 500, t, 0); self.ring(id, r, 10.);
        if o.clicked { let mut h = c.to_hsv(); if h[1] == 0. { h[0] = 0.58; } self.st.pop = Some(Pop { id, at: r, kind: PopKind::Color(h, c.hex()), hi: 0, scroll: 0., q: String::new(), fresh: true }); self.busy = true; }
        if let Some((g, Got::Color(n))) = self.st.got.clone() { if g == id { self.st.got = None; if *c != n { *c = n; return true; } } }
        false
    }
    /// A round color button that opens the same picker as `swatch`.
    pub fn dot(&mut self, id: u64, r: R, name: &str, c: &mut Rgb) -> bool { let o = self.act(id, r, name, access::Role::Button); self.fill(r.inset(2.), 20., rgba(*c, 1.)); let e = self.c.edge; self.stroke(r.inset(if o.hover { 0. } else { 1. }), 20., 1.5, e); self.ring(id, r, 14.); if o.clicked { self.st.pop = Some(Pop { id, at: r, kind: PopKind::Color(c.to_hsv(), c.hex()), hi: 0, scroll: 0., q: String::new(), fresh: true }); self.busy = true; } if let Some((g, Got::Color(n))) = self.st.got.clone() { if g == id { self.st.got = None; if *c != n { *c = n; return true; } } } false }
    pub fn hotkey(&mut self, id: u64, r: R, name: &str, k: &mut Option<Hotkey>) -> bool {
        let lone = std::mem::take(&mut self.lone); let o = self.act(id, r, name, access::Role::Button); let cap = self.st.capture == id; let mut ch = false;
        if o.clicked && !cap { self.st.capture = id; self.st.keys.clear(); self.busy = true; }
        if cap {
            if self.st.focus != id { self.st.capture = 0; }
            for key in std::mem::take(&mut self.st.keys) {
                if key.vk == VK_ESCAPE.0 { self.st.capture = 0; break; }
                if (key.vk == VK_BACK.0 || key.vk == VK_DELETE.0) && !key.ctrl && !key.alt { *k = None; ch = true; self.st.capture = 0; break; }
                let h = Hotkey { mods: key.alt as u8 | (key.ctrl as u8) << 1 | (key.shift as u8) << 2 | (key.win as u8) << 3, vk: key.vk };
                if ![VK_SHIFT.0, VK_CONTROL.0, VK_MENU.0, VK_LWIN.0, VK_RWIN.0].contains(&key.vk) && (h.valid() || lone) { *k = Some(h); ch = true; self.st.capture = 0; break; }
            }
        }
        let s = if self.st.capture == id { if r.w < 230. { "Press keys…".into() } else { "Press keys… (Esc cancels, Del clears)".into() } } else { k.map(|k| k.label()).unwrap_or("Not set".into()) };
        if let Some(n) = self.nodes.last_mut() { n.value = s.clone(); }
        let lit = self.tone(id, &o); let c = if cap { rgba(self.c.accent, 0.3) } else { self.c.ctl }; self.lens(r, 10., c, lit); let t = if k.is_some() || cap { self.c.text } else { self.c.sub }; self.text(r.inset(6.), &s, 12.5, 500, t, 1); self.ring(id, r, 10.);
        ch
    }

    // ---- text editing -----------------------------------------------------------
    pub fn focus_edit(&mut self, id: u64, s: &str, multi: bool) { self.st.focus = id; self.st.edit = Some(Edit { id, text: s.into(), cur: s.len(), anchor: 0, multi, scroll: 0. }); }
    /// A large borderless text field.
    pub fn bare_field(&mut self, id: u64, r: R, name: &str, s: &mut String, hint: &str, size: f32, submit: &mut bool) -> bool { let o = std::mem::replace(&mut self.bare, size); let c = self.field(id, r, name, s, hint, false, None, submit); self.bare = o; c }
    /// Returns true whenever the text changed. `submit` is set on Enter in single-line fields.
    pub fn field(&mut self, id: u64, r: R, name: &str, s: &mut String, hint: &str, multi: bool, icon: Option<&'static str>, submit: &mut bool) -> bool {
        let o = self.act(id, r, name, access::Role::Text); if let Some(n) = self.nodes.last_mut() { n.value = s.clone(); }
        if self.over(&r) && !self.off { self.hand = false; self.ibeam = true; }
        let c = self.c.ctl; let lit = if o.focus { 0.12 } else if o.hover { 0.06 } else { 0. };
        if self.bare == 0. { self.lens(r, if multi { 12. } else { 10. }, c, lit); } let pad = if icon.is_some() { 34. } else { 11. };
        if let Some(i) = icon { let f = self.c.sub; self.icon(i, R::new(r.x + 10., r.y + (r.h - 16.) / 2., 16., 16.), f); }
        let inner = R::new(r.x + pad, r.y + if multi { 9. } else { 0. }, r.w - pad - 10., r.h - if multi { 18. } else { 0. }); let size = if self.bare > 0. { self.bare } else { 13. }; let hint = ls_core::lang::tr(self.lang, hint); let mut ch = false;
        if o.focus && self.st.window_active && self.st.editing() != Some(id) && !self.off { self.st.edit = Some(Edit { id, text: s.clone(), cur: s.len(), anchor: if multi || self.st.active == id { s.len() } else { 0 }, multi, scroll: 0. }); }
        let mut ed = self.st.edit.clone().filter(|e| e.id == id);
        if let Some(e) = &mut ed {
            if e.text != *s { e.text = s.clone(); e.cur = floor(&e.text, e.cur); e.anchor = floor(&e.text, e.anchor); }
            let keys = std::mem::take(&mut self.st.keys); let mut keep = vec![];
            for k in keys { match self.edit_key(e, &k, inner.w) { 0 => keep.push(k), 1 => {} _ => *submit = true } }
            self.st.keys = keep;
            for ch in std::mem::take(&mut self.st.chars).chars() { if !ch.is_control() { e.put(&ch.to_string()); } }
            if e.text != *s { *s = e.text.clone(); ch = true; }
        }
        let shown = if s.is_empty() { hint.to_string() } else { s.clone() };
        let l = self.layout(&shown, size, 400, if multi { inner.w } else { 6000. }, 0, multi); let (_, lh) = Gpu::measure(&l);
        self.clip(R::new(inner.x - 2., r.y + 2., inner.w + 4., r.h - 4.));
        let (mut ox, mut oy) = (inner.x, if multi { inner.y } else { r.y + (r.h - lh) / 2. });
        if let Some(e) = &mut ed {
            let caret = |b: usize| -> (f32, f32, f32) { let (mut x, mut y) = (0., 0.); let mut m = DWRITE_HIT_TEST_METRICS::default(); unsafe { let _ = l.HitTestTextPosition(e_u16(s, b), false, &mut x, &mut y, &mut m); } if m.height < 1. && b == s.len() { x = Gpu::measure(&l).0; y = 0.; m.height = lh; } (x, y, m.height) };
            let (cx, cy, chh) = if s.is_empty() { (0., 0., lh) } else { caret(e.cur) };
            if multi { if self.over(&r) && self.st.wheel != 0. { e.scroll = (e.scroll - self.st.wheel * 60.).clamp(0., (lh - inner.h).max(0.)); self.st.wheel = 0.; } else if ch || self.st.pressed { if cy - e.scroll < 0. { e.scroll = cy; } if cy + chh - e.scroll > inner.h { e.scroll = cy + chh - inner.h; } } oy -= e.scroll; }
            else { if cx - e.scroll > inner.w { e.scroll = cx - inner.w; } if cx < e.scroll { e.scroll = cx; } ox -= e.scroll; }
            if self.st.active == id && self.st.down && !s.is_empty() {
                let (mut tr, mut ins) = (BOOL(0), BOOL(0)); let mut m = DWRITE_HIT_TEST_METRICS::default();
                unsafe { let _ = l.HitTestPoint(self.st.mouse.0 - ox, self.st.mouse.1 - oy, &mut tr, &mut ins, &mut m); }
                let p = b_u16(s, m.textPosition + if tr.as_bool() { m.length } else { 0 }); e.cur = p; if self.st.pressed { e.anchor = p; }
                if self.st.double { e.anchor = s[..p].rfind(|c: char| !c.is_alphanumeric()).map(|i| i + s[i..].chars().next().unwrap().len_utf8()).unwrap_or(0); e.cur = s[p..].find(|c: char| !c.is_alphanumeric()).map(|i| p + i).unwrap_or(s.len()); }
            }
            let (a, b) = (e.cur.min(e.anchor), e.cur.max(e.anchor));
            if a != b && !s.is_empty() {
                let mut n = 0; let mut v = vec![DWRITE_HIT_TEST_METRICS::default(); 256];
                unsafe { let _ = l.HitTestTextRange(e_u16(s, a), e_u16(s, b) - e_u16(s, a), 0., 0., Some(&mut v), &mut n); }
                let hc = rgba(self.c.accent, 0.42); for m in &v[..(n as usize).min(256)] { self.fill(R::new(ox + m.left, oy + m.top, m.width.max(3.), m.height), 2., hc); }
            }
            let (cx, cy, chh) = if s.is_empty() { (0., 0., lh) } else { caret(e.cur) };
            let on = (self.now * 1.9) as i64 % 2 == 0 || ch; self.wake = Some(self.wake.unwrap_or(9.).min(0.27));
            if on && self.st.window_active { let t = self.c.text; self.fill(R::new(ox + cx, oy + cy + 1., 1.5, chh - 2.), 0., t); }
        }
        let col = if s.is_empty() { self.c.faint } else { self.c.text }; let col = self.dim(col); self.cmds.push(Cmd::Text(l, ox, oy, col)); self.unclip();
        if o.focus && !self.off && self.bare == 0. { let a = rgba(self.c.accent, 0.9); self.stroke(r, if multi { 12. } else { 10. }, 1.5, a); }
        if let Some(e) = ed { if self.st.focus == id { self.st.edit = Some(e); } else { self.st.edit = None; } }
        ch
    }
    /// 0 = not consumed, 1 = consumed, 2 = submit
    fn edit_key(&self, e: &mut Edit, k: &Key, w: f32) -> u8 {
        let t = &e.text; let prev = |i: usize| t[..i].char_indices().last().map(|(i, _)| i).unwrap_or(0); let next = |i: usize| t[i..].chars().next().map(|c| i + c.len_utf8()).unwrap_or(i);
        let word_l = |i: usize| { let s = t[..i].trim_end(); s.rfind(char::is_whitespace).map(|p| p + s[p..].chars().next().unwrap().len_utf8()).unwrap_or(0) };
        let word_r = |i: usize| { let s = &t[i..]; let a = s.find(char::is_whitespace).unwrap_or(s.len()); i + a + s[a..].find(|c: char| !c.is_whitespace()).unwrap_or(s.len() - a) };
        let line_a = |i: usize| t[..i].rfind('\n').map(|p| p + 1).unwrap_or(0); let line_b = |i: usize| t[i..].find('\n').map(|p| i + p).unwrap_or(t.len());
        let sel = (e.cur.min(e.anchor), e.cur.max(e.anchor)); let has = sel.0 != sel.1;
        let mv = |e: &mut Edit, p: usize| { e.cur = p; if !k.shift { e.anchor = p; } };
        match VIRTUAL_KEY(k.vk) {
            VK_LEFT => { let p = if has && !k.shift { sel.0 } else if k.ctrl { word_l(e.cur) } else { prev(e.cur) }; mv(e, p); }
            VK_RIGHT => { let p = if has && !k.shift { sel.1 } else if k.ctrl { word_r(e.cur) } else { next(e.cur) }; mv(e, p); }
            VK_HOME => { let p = if k.ctrl { 0 } else { line_a(e.cur) }; mv(e, p); }
            VK_END => { let p = if k.ctrl { t.len() } else { line_b(e.cur) }; mv(e, p); }
            VK_UP | VK_DOWN if e.multi => {
                let l = self.layout(t, 13., 400, w, 0, true); let (mut x, mut y) = (0., 0.); let mut m = DWRITE_HIT_TEST_METRICS::default();
                let p = unsafe { let _ = l.HitTestTextPosition(e_u16(t, e.cur), false, &mut x, &mut y, &mut m); let (mut a, mut b) = (BOOL(0), BOOL(0)); let ny = if k.vk == VK_UP.0 { y - 2. } else { y + m.height + 2. }; if ny < 0. { 0 } else { let _ = l.HitTestPoint(x, ny, &mut a, &mut b, &mut m); b_u16(t, m.textPosition + if a.as_bool() { m.length } else { 0 }) } };
                mv(e, p);
            }
            VK_BACK => { if !has { e.anchor = if k.ctrl { word_l(e.cur) } else { prev(e.cur) }; } e.put(""); }
            VK_DELETE => { if !has { e.anchor = if k.ctrl { word_r(e.cur) } else { next(e.cur) }; } e.put(""); }
            VK_RETURN => { if e.multi { e.put("\n"); } else { return 2; } }
            VIRTUAL_KEY(0x41) if k.ctrl => { e.anchor = 0; e.cur = t.len(); }
            VIRTUAL_KEY(0x43) if k.ctrl => { if has { clip_set(&t[sel.0..sel.1]); } }
            VIRTUAL_KEY(0x58) if k.ctrl => { if has { clip_set(&t[sel.0..sel.1]); e.put(""); } }
            VIRTUAL_KEY(0x56) if k.ctrl => { if let Some(s) = clip_get() { let s = s.replace("\r\n", "\n"); let s = if e.multi { s } else { s.replace('\n', " ") }; e.put(&s.chars().take(100_000).collect::<String>()); } }
            VK_TAB | VK_ESCAPE => return 0,
            _ => return if k.ctrl || k.alt { 0 } else { 1 },
        }
        1
    }

    // ---- scrolling -----------------------------------------------------------------
    pub fn scroll_begin(&mut self, id: &str, r: R) -> f32 { let s = *self.st.scroll.entry(hash_str(id)).or_default(); self.clip(r); s.0 }
    pub fn scroll_end(&mut self, id: &str, r: R, content: f32) {
        let k = hash_str(id); let max = (content - r.h).max(0.); let over = self.over(&r); self.unclip(); let mut s = *self.st.scroll.get(&k).unwrap_or(&(0., 0.));
        if over && self.st.wheel != 0. { s.1 -= self.st.wheel * 96.; self.st.wheel = 0.; }
        if self.st.editing().is_none() && self.st.pop.is_none() { for q in &self.st.keys { if q.vk == VK_NEXT.0 { s.1 += r.h * 0.85; } if q.vk == VK_PRIOR.0 { s.1 -= r.h * 0.85; } } }
        s.1 = s.1.clamp(0., max);
        if max > 0. {
            let bar = R::new(r.r() - 9., r.y + 4., 9., r.h - 8.); let th = (bar.h * r.h / content).max(34.); let id = k ^ 0x5C;
            let hov = self.over(&bar) || self.st.active == id; if hov && self.st.pressed { self.st.active = id; let ty = bar.y + (bar.h - th) * s.0 / max; self.st.drag0 = if self.st.mouse.1 >= ty && self.st.mouse.1 <= ty + th { self.st.mouse.1 - ty } else { th / 2. }; }
            if self.st.active == id && self.st.down { s.1 = ((self.st.mouse.1 - self.st.drag0 - bar.y) / (bar.h - th) * max).clamp(0., max); s.0 = s.1; }
            let w = self.anim(id, if hov { 6. } else { 3. }); let c = fade(self.c.text, if hov { 0.45 } else { 0.25 }); let ty = bar.y + (bar.h - th) * s.0 / max; self.fill(R::new(bar.r() - w - 2., ty, w, th), w / 2., c);
        }
        if self.motion { s.0 += (s.1 - s.0) * (1. - (-self.dt * 22.).exp()); if (s.0 - s.1).abs() < 0.4 { s.0 = s.1; } else { self.busy = true; } } else if s.0 != s.1 { s.0 = s.1; self.busy = true; }
        self.st.scroll.insert(k, s);
    }

    // ---- settings-page layout ---------------------------------------------------------
    pub fn section(&mut self, title: &str, sub: &str) { self.end_section(); self.card = Some(Card { cmd: 0, y: 0., rows: 0, title: Some((title.into(), sub.into())), drawn: false }); }
    fn open_card(&mut self) {
        let Some(mut c) = self.card.take() else { return }; if c.drawn { self.card = Some(c); return; } c.drawn = true;
        if let Some((t, s)) = c.title.take() { self.y += 20.; let (a, b) = (self.c.text, self.c.sub); if !t.is_empty() { let r = R::new(self.x + 4., self.y, self.cw, 20.); self.text(r, &t, 14.5, 650, a, 0); self.y += 24.; } if !s.is_empty() { let h = self.para(self.x + 4., self.y - 1., self.cw - 8., &s, 12.5, 400, b); self.y += h + 6.; } self.y += 4.; }
        c.cmd = self.cmds.len(); c.y = self.y; self.cmds.push(Cmd::Unclip); // placeholder, patched in end_section
        self.card = Some(c);
    }
    pub fn end_section(&mut self) {
        let Some(c) = self.card.take() else { return }; if !c.drawn { return; }
        let r = R::new(self.x, c.y, self.cw, self.y - c.y); self.cmds[c.cmd] = Cmd::Fill(r, 16., self.c.card);
        self.cmds.push(Cmd::GradStroke(r, 16., 1., fade(self.c.edge, 1.3), fade(self.c.edge, 0.5)));
    }
    /// Reserves a block inside the card. None when a search is active and `words` don't match.
    pub fn block(&mut self, words: &str, h: f32) -> Option<R> {
        if let Some(f) = &self.filter { let w = format!("{words} {}", ls_core::lang::tr(self.lang, words.split("  ").next().unwrap_or(""))).to_lowercase(); if !f.split_whitespace().all(|t| w.contains(t)) { return None; } self.hits += 1; }
        if self.card.is_none() { self.card = Some(Card { cmd: 0, y: 0., rows: 0, title: None, drawn: false }); }
        self.open_card(); let c = self.card.as_mut().unwrap(); c.rows += 1; let first = c.rows == 1;
        let r = R::new(self.x, self.y, self.cw, h); self.y += h; if !first { let l = self.c.line; self.fill(R::new(r.x + 16., r.y, r.w - 32., 1.), 0., l); }
        Some(r)
    }
    /// A labelled setting. Returns the area for its control.
    pub fn row(&mut self, label: &str, help: &str, w: f32) -> Option<R> {
        let tw = self.cw - w - 48.; let hh = if help.is_empty() { 0. } else { self.para_h(tw, help, 12.) };
        let h = (hh + 20. * self.ts + if self.roomy { 34. } else { 22. }).max(if self.roomy { ROW + 12. } else { ROW }); let r = self.block(&format!("{label} {help}"), h)?;
        let (t, s) = (self.c.text, self.c.sub); let ty = r.y + (h - hh - 19. * self.ts) / 2.;
        self.text(R::new(r.x + 16., ty, tw, 19. * self.ts), label, 13.5, 550, t, 0); if !help.is_empty() { self.para(r.x + 16., ty + 19. * self.ts, tw, help, 12., 400, s); }
        Some(R::new(r.r() - w - 16., r.y + (h - 32.) / 2., w, 32.))
    }
    pub fn row_toggle(&mut self, label: &str, help: &str, on: &mut bool) -> bool { self.row(label, help, 46.).is_some_and(|r| self.toggle(hash_str(label), r, label, on)) }
    pub fn row_segment<T: Copy + PartialEq>(&mut self, label: &str, help: &str, all: &[T], name: fn(T) -> &'static str, v: &mut T) -> bool {
        let n: Vec<&str> = all.iter().map(|x| name(*x)).collect(); let w = n.iter().map(|s| self.text_w(s, 12.5, 600) + 26.).fold(64f32, f32::max) * n.len() as f32; let w = w.min(self.cw * 0.62);
        let Some(r) = self.row(label, help, w) else { return false }; let mut i = all.iter().position(|x| x == v).unwrap_or(0);
        if self.segmented(hash_str(label), r, label, &n, &mut i) { *v = all[i]; true } else { false }
    }
    /// Slider with a number box, used for every numeric setting. `mark` shows the override dot.
    #[allow(clippy::too_many_arguments)]
    pub fn row_slider(&mut self, key: &str, label: &str, help: &str, unit: &str, v: &mut f32, (lo, hi, step): (f32, f32, f32), reset: Option<&str>, mark: bool) -> (bool, bool) {
        let w = (self.cw * 0.5).min(360.); let Some(r) = self.row(label, help, w) else { return (false, false) }; let id = hash_str(key);
        if mark { let a = rgba(self.c.accent, 1.); self.cmds.push(Cmd::Circle(self.x + 7.5, r.y + 16., 2.6, a)); }
        let mut ch = self.slider(id, R::new(r.x, r.y, w - 98., r.h), label, v, lo, hi, step);
        let fid = id ^ 0xF1; let bx = R::new(r.r() - 92., r.y + 2., 62., 28.); let editing = self.st.editing() == Some(fid);
        let plain = |v: f32| if step < 1. { format!("{v:.2}").trim_end_matches('0').trim_end_matches('.').to_string() } else { format!("{v:.0}") };
        let mut s = if editing { self.st.edit.as_ref().unwrap().text.clone() } else { format!("{}{}{unit}", plain(*v), if unit == "px" { " " } else { "" }) }; let mut sub = false;
        if self.field(fid, bx, &format!("{label} value"), &mut s, "", false, None, &mut sub) || sub { if let Ok(n) = s.trim_end_matches(|c: char| !c.is_ascii_digit()).trim().replace(',', ".").parse::<f32>() { let n = n.clamp(lo, hi); if (n - *v).abs() > 1e-4 { *v = n; ch = true; } } if sub { self.st.edit = None; self.st.focus = id; } }
        let mut rs = false; if let Some(t) = reset { rs = self.icon_btn(id ^ 0xF2, R::new(r.r() - 26., r.y + 3., 26., 26.), "reset", t); }
        (ch, rs)
    }
    pub fn note(&mut self, icon: &'static str, s: &str, c: Color) { let h = self.para_h(self.cw - 60., s, 12.5) + 24.; if let Some(r) = self.block(s, h) { self.icon(icon, R::new(r.x + 16., r.y + 11., 18., 18.), c); let t = self.c.sub; self.para(r.x + 44., r.y + 12., r.w - 60., s, 12.5, 400, t); } }

    // ---- finishing -----------------------------------------------------------------------
    pub fn finish(&mut self, body: &Material) {
        self.end_section();
        // Keyboard focus moves in drawing order.
        if self.st.pop.is_none() && self.st.capture == 0 { if let Some(k) = self.st.keys.iter().find(|k| k.vk == VK_TAB.0 && !k.ctrl && !k.alt) { let o = &self.st.order; if !o.is_empty() {
            let i = o.iter().position(|x| *x == self.st.focus); let n = o.len(); let j = match (i, k.shift) { (None, false) => 0, (None, true) => n - 1, (Some(i), false) => (i + 1) % n, (Some(i), true) => (i + n - 1) % n };
            self.st.focus = o[j]; self.st.focus_vis = true; self.st.edit = None; self.st.reveal = true; self.busy = true;
        } } }
        self.popup(body);
        if let Some((s, r)) = self.tip.take() {
            let l = self.layout(&s, 12., 400, 280., 0, true); let (w, h) = Gpu::measure(&l); let bw = w + 20.; let bh = h + 14.;
            let x = (r.x + r.w / 2. - bw / 2.).clamp(self.origin.0 + 6., (self.w - self.origin.0 - bw - 6.).max(6.)); let y = if r.b() + bh + 14. < self.h - self.origin.1 { r.b() + 8. } else { r.y - bh - 8. };
            let mut m = body.clone(); m.s(P::Opacity, 92.); m.s(P::Radius, 9.); m.s(P::ShadowSoftness, 10.); let q = R::new(x, y, bw, bh); let b = self.c.body; self.glass(q, m, b, Bg::None); let t = self.c.text; self.cmds.push(Cmd::Text(l, x + 10., y + 7., t));
        }
        if self.st.released || !self.st.down { self.st.active = 0; }
        self.st.end_input();
    }
    fn popup(&mut self, body: &Material) {
        let Some(mut p) = self.st.pop.take() else { return }; self.blocked = false; self.off = false; self.clip.clear();
        let mut m = body.clone(); m.s(P::Opacity, m.g(P::Opacity).max(90.)); m.s(P::Radius, 14.); m.s(P::ShadowOpacity, 40.); m.s(P::ShadowSoftness, 18.); let bc = self.c.body; let (ox, oy) = self.origin;
        let esc = self.st.keys.iter().any(|k| k.vk == VK_ESCAPE.0); let mut close = esc; self.st.keys.retain(|k| k.vk != VK_ESCAPE.0);
        match &mut p.kind {
            PopKind::List(items, cur) => {
                // Long lists can be narrowed down by typing. "Name\tGroup" shows the group on the right.
                let long = items.len() > 12; let head = if long { 42. } else { 0. }; if long { for c in std::mem::take(&mut self.st.chars).chars() { if p.q.chars().count() < 40 { p.q.push(c); p.scroll = 0.; } } if self.st.keys.iter().any(|k| k.vk == VK_BACK.0) { p.q.pop(); p.scroll = 0.; } }
                let q = p.q.trim().to_lowercase(); let lang = self.lang; let show: Vec<usize> = (0..items.len()).filter(|i| q.is_empty() || { let l = items[*i].to_lowercase(); let t = ls_core::lang::tr(lang, items[*i].split('\t').next().unwrap_or("")).to_lowercase(); q.split_whitespace().all(|w| l.contains(w) || t.contains(w)) }).collect(); if !show.contains(&p.hi) { p.hi = show.first().copied().unwrap_or(usize::MAX); }
                let ih = 32.; let full = show.len().max(1) as f32 * ih + 10.; let most = (items.len() as f32 * ih + 10. + head).min(if long { 392. } else { 330. }).min(self.h - oy * 2. - 20.); let h = most; let w = p.at.w.max(items.iter().map(|s| match s.split_once('\t') { Some((a, b)) => self.text_w(a, 13., 500) + self.text_w(b, 11., 450) + 26., None => self.text_w(s, 13., 500) }).fold(0., f32::max) + 54.).min(if long { 470. } else { 420. });
                let below = p.at.b() + h + 8. < self.h - oy; let y = if below { p.at.b() + 4. } else { (p.at.y - h - 4.).max(oy + 8.) }; let h = if below { h.min(full + head) } else { h }; let x = if p.at.x + w < self.w - ox - 8. { p.at.x } else { (p.at.r() - w).max(ox + 8.) }; let r = R::new(x, y, w, h); self.glass(r, m, bc, Bg::Window);
                if long { let f = R::new(r.x + 8., r.y + 8., r.w - 16., 32.); let (c, t, s) = (self.c.ctl, self.c.text, self.c.sub); self.lens(f, 10., c, 0.); self.icon("search", R::new(f.x + 10., f.y + 8., 16., 16.), s); if p.q.is_empty() { self.text(R::new(f.x + 34., f.y, f.w - 40., f.h), "Type to find", 13., 450, s, 0); } else { let q = p.q.clone(); self.raw(R::new(f.x + 34., f.y, f.w - 46., f.h), &q, 13., 500, t, 0); } let tw = if p.q.is_empty() { 0. } else { self.text_w(&p.q, 13., 500) }; if (self.now * 1.8) as i64 % 2 == 0 { self.fill(R::new((f.x + 35. + tw).min(f.r() - 8.), f.y + 8., 1.5, 16.), 0., t); } self.wake = Some(self.wake.unwrap_or(9.).min(0.28)); }
                let r0 = r; let r = R::new(r.x, r.y + head, r.w, r.h - head); let at = |hi: usize| show.iter().position(|x| *x == hi).unwrap_or(0);
                for k in &self.st.keys { let n = show.len(); if n == 0 { break; } match VIRTUAL_KEY(k.vk) { VK_DOWN => p.hi = show[(at(p.hi) + 1).min(n - 1)], VK_UP => p.hi = show[at(p.hi).saturating_sub(1)], VK_NEXT => p.hi = show[(at(p.hi) + 8).min(n - 1)], VK_PRIOR => p.hi = show[at(p.hi).saturating_sub(8)], VK_HOME => p.hi = show[0], VK_END => p.hi = show[n - 1], VK_RETURN => { self.st.got = Some((p.id, Got::Pick(p.hi))); close = true; } VK_SPACE if !long => { self.st.got = Some((p.id, Got::Pick(p.hi))); close = true; } _ => {} } if matches!(VIRTUAL_KEY(k.vk), VK_UP | VK_DOWN | VK_HOME | VK_END | VK_NEXT | VK_PRIOR) { let t = at(p.hi) as f32 * ih; p.scroll = p.scroll.clamp((t + ih - r.h + 10.).max(0.), t.max(0.)); } }
                if p.fresh { p.fresh = false; p.scroll = (at(p.hi) as f32 * ih - r.h / 2.).max(0.); }
                p.scroll = (p.scroll - self.st.wheel * 64.).clamp(0., (full - r.h).max(0.)); self.clip(r.inset(4.)); if show.is_empty() { let s = self.c.sub; self.text(R::new(r.x, r.y + 6., r.w, 32.), "Nothing found.", 13., 450, s, 1); }
                for (n, i) in show.iter().copied().enumerate() { let s = items[i].clone();
                    let q = R::new(r.x + 5., r.y + 5. + n as f32 * ih - p.scroll, r.w - 10., ih); if q.b() < r.y || q.y > r.b() { continue; } let id = p.id ^ (i as u64 + 77).wrapping_mul(0x9E3779B97F4A7C15);
                    let hov = self.over(&q) && r.has(self.st.mouse.0, self.st.mouse.1); if hov { if self.moved || self.st.pressed || self.st.released { p.hi = i; } if self.st.released { self.st.got = Some((p.id, Got::Pick(i))); close = true; } } if self.st.click != 0 && self.st.click | 2 == id | 2 { self.st.got = Some((p.id, Got::Pick(i))); close = true; }
                    self.nodes.push(access::Node { id, r: q, name: s.replace('\t', ", "), role: access::Role::Option, on: Some(i == *cur), ..Default::default() });
                    let (a, b) = s.split_once('\t').unwrap_or((&s, "")); let bw = if b.is_empty() { 0. } else { self.text_w(b, 11., 450) + 10. };
                    if p.hi == i { let c = fade(self.c.text, 0.13); self.fill(q, 9., c); } let (t, sc) = (self.c.text, self.c.sub); self.text(R::new(q.x + 32., q.y, q.w - 40. - bw, q.h), a, 13., if i == *cur { 600 } else { 450 }, t, 0); if bw > 0. { self.text(R::new(q.r() - bw - 8., q.y, bw, q.h), b, 11., 450, sc, 2); } if i == *cur { self.icon("check", R::new(q.x + 9., q.y + 8., 16., 16.), t); }
                }
                self.unclip(); if self.st.pressed && !r0.has(self.st.mouse.0, self.st.mouse.1) && self.st.inside { close = true; }
            }
            PopKind::Color(hsv, hex) => {
                let (w, h) = (248., 292.); let y = if p.at.b() + h + 8. < self.h - oy { p.at.b() + 4. } else { (p.at.y - h - 4.).max(oy + 8.) }; let r = R::new((p.at.r() - w).max(ox + 8.), y, w, h); self.glass(r, m, bc, Bg::Window);
                let sv = R::new(r.x + 14., r.y + 14., w - 28., 150.); let hue = R::new(sv.x, sv.b() + 14., sv.w, 16.); let (a, b) = (p.id ^ 0xAA1, p.id ^ 0xAA2); let mut ch = false;
                if self.st.pressed { if sv.has(self.st.mouse.0, self.st.mouse.1) { self.st.active = a; } else if hue.inset(-4.).has(self.st.mouse.0, self.st.mouse.1) { self.st.active = b; } else if !r.has(self.st.mouse.0, self.st.mouse.1) { close = true; } }
                if self.st.down { let (mx, my) = self.st.mouse; if self.st.active == a { hsv[1] = ((mx - sv.x) / sv.w).clamp(0., 1.); hsv[2] = 1. - ((my - sv.y) / sv.h).clamp(0., 1.); ch = true; } if self.st.active == b { hsv[0] = ((mx - hue.x) / hue.w).clamp(0., 0.9999); ch = true; } }
                if self.st.editing() != Some(p.id ^ 0xAA3) { for k in &self.st.keys { let d = if k.shift { 0.1 } else { 0.02 }; match VIRTUAL_KEY(k.vk) { VK_LEFT if k.ctrl => hsv[0] = (hsv[0] - d).rem_euclid(1.), VK_RIGHT if k.ctrl => hsv[0] = (hsv[0] + d).rem_euclid(1.), VK_LEFT => hsv[1] = (hsv[1] - d).max(0.), VK_RIGHT => hsv[1] = (hsv[1] + d).min(1.), VK_UP => hsv[2] = (hsv[2] + d).min(1.), VK_DOWN => hsv[2] = (hsv[2] - d).max(0.), VK_RETURN => { close = true; continue; } _ => continue } ch = true; } }
                let pure = rgba(Rgb::from_hsv(hsv[0], 1., 1.), 1.); self.cmds.push(Cmd::Grad(sv, 8., [1.; 4], pure, true)); self.cmds.push(Cmd::Grad(sv, 8., [0., 0., 0., 0.], [0., 0., 0., 1.], false));
                let (cx, cy) = (sv.x + hsv[1] * sv.w, sv.y + (1. - hsv[2]) * sv.h); self.cmds.push(Cmd::Circle(cx, cy, 8., [1.; 4])); self.cmds.push(Cmd::Circle(cx, cy, 6., rgba(Rgb::from_hsv(hsv[0], hsv[1], hsv[2]), 1.)));
                for i in 0..6 { let s = hue.w / 6.; let q = R::new(hue.x + i as f32 * s, hue.y, s + 0.6, hue.h); self.cmds.push(Cmd::Grad(q, 0., rgba(Rgb::from_hsv(i as f32 / 6., 1., 1.), 1.), rgba(Rgb::from_hsv((i + 1) as f32 / 6., 1., 1.), 1.), true)); }
                let hx = hue.x + hsv[0] * hue.w; self.fill(R::new(hx - 4., hue.y - 3., 8., 22.), 4., [1.; 4]); let ec = [0., 0., 0., 0.3]; self.stroke(R::new(hx - 4., hue.y - 3., 8., 22.), 4., 1., ec);
                let sw = [Rgb(255, 255, 255), Rgb(12, 14, 20), Rgb(61, 139, 255), Rgb(108, 92, 246), Rgb(226, 82, 152), Rgb(242, 112, 72), Rgb(245, 188, 62), Rgb(56, 188, 128)];
                for (i, c) in sw.iter().enumerate() { let q = R::new(sv.x + i as f32 * 28., hue.b() + 14., 22., 22.); self.cmds.push(Cmd::Circle(q.x + 11., q.y + 11., 11., rgba(*c, 1.))); self.stroke(q, 11., 1., [0.5, 0.5, 0.5, 0.5]); let o = self.act(p.id ^ (0xB0 + i as u64), q, &format!("Color {}", c.hex()), access::Role::Button); if o.clicked { *hsv = c.to_hsv(); ch = true; } }
                if ch { *hex = Rgb::from_hsv(hsv[0], hsv[1], hsv[2]).hex(); } let mut s = false; let hr = R::new(sv.x, hue.b() + 48., sv.w - 78., 30.);
                if self.field(p.id ^ 0xAA3, hr, "Hex color", hex, "#RRGGBB", false, None, &mut s) { if let Some(c) = Rgb::parse(hex) { *hsv = c.to_hsv(); ch = true; } } if s { close = true; }
                if self.button_id(p.id ^ 0xAA4, R::new(hr.r() + 8., hr.y, 70., 30.), "Done", None, Btn::Accent) { close = true; }
                if ch { self.st.got = Some((p.id, Got::Color(Rgb::from_hsv(hsv[0], hsv[1], hsv[2])))); self.busy = true; }
            }
        }
        if !close { self.st.pop = Some(p); } else { self.busy = true; self.st.edit = None; self.st.pressed = false; self.st.released = false; }
        if self.st.got.is_some() { self.busy = true; }
    }
    pub fn cursor(&self) -> u8 { if self.ibeam { 2 } else if self.hand { 1 } else { 0 } }
}
impl Edit {
    fn put(&mut self, s: &str) { let (a, b) = (self.cur.min(self.anchor), self.cur.max(self.anchor)); self.text.replace_range(a..b, s); self.cur = a + s.len(); self.anchor = self.cur; }
}
fn floor(s: &str, mut i: usize) -> usize { i = i.min(s.len()); while !s.is_char_boundary(i) { i -= 1; } i }
fn e_u16(s: &str, b: usize) -> u32 { s[..floor(s, b)].encode_utf16().count() as u32 }
fn b_u16(s: &str, n: u32) -> usize { let mut c = 0; for (i, ch) in s.char_indices() { if c >= n { return i; } c += ch.len_utf16() as u32; } s.len() }

pub fn clip_get() -> Option<String> {
    unsafe { OpenClipboard(None).ok()?; let r = (|| { let h = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?; let g = HGLOBAL(h.0); let p = GlobalLock(g) as *const u16; if p.is_null() { return None; } let n = GlobalSize(g) / 2; let s = from_wide(std::slice::from_raw_parts(p, n)); let _ = GlobalUnlock(g); Some(s) })(); let _ = CloseClipboard(); r }
}
pub fn clip_set(s: &str) -> bool {
    unsafe {
        if OpenClipboard(None).is_err() { return false; } let _ = EmptyClipboard(); let w = wide(&s.replace("\r\n", "\n").replace('\n', "\r\n")); let mut ok = false;
        if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2) { let p = GlobalLock(g) as *mut u16; if !p.is_null() { std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len()); let _ = GlobalUnlock(g); ok = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(g.0))).is_ok(); } }
        let _ = CloseClipboard(); ok
    }
}
impl State { /// Maps an accessibility node back to the control it came from.
    pub fn resolve(&self, node: u64) -> Option<u64> { self.order.iter().copied().find(|i| i | 2 == node).or(Some(node)) } }
