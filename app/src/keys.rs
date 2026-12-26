//! Shortcuts at work: registering them with Windows, two-step keys, actions in a row, and the list of everything.
//! Windows reports only the exact combinations registered here. Nothing reads other typing.
use crate::{app::*, desk::*, gfx::*, ui::{access::Role, *}, util::*, widgets::audio, wintools};
use ls_core::{action, config::{Hotkey, WidgetKind}, keys::{self, Entry}};
use std::{collections::VecDeque, time::{Duration, Instant}};
use windows::Win32::{Foundation::*, Graphics::Gdi::*, System::Registry::HKEY_CURRENT_USER, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
const FIRST: i32 = 1000; const SECOND: i32 = 3000; const ESC: i32 = 2999;
#[derive(Default)] pub struct Keys { hot: Vec<Vec<Entry>>, wait: Vec<Entry>, second: i32, steps: VecDeque<String>, sent: Option<Instant>, pub exe: String, pub off: bool, pub bad: Vec<Hotkey>, pub q: String, /// Rows opened up on the shortcuts page
    pub open: Option<usize>, pub hint_key: String, pub apps: Vec<String> }

impl App {
    /// Registers what should work right now. Runs again when settings, the front program or a game change that.
    pub fn hotkeys(&mut self) {
        self.keys_free(); let rest = self.ks.off || self.cfg.shortcuts.rest && self.screen.any_fullscreen; self.hotkey_bad.clear(); self.ks.bad.clear(); let mut hot: Vec<Vec<Entry>> = vec![];
        for e in keys::entries(&self.cfg) { let own = e.own.is_some(); let app = !e.app.is_empty(); if own && rest && e.act != "quiet" || app && !keys::app_is(&e.app, &self.ks.exe) { continue; } match hot.iter_mut().find(|h| h[0].key == e.key) { Some(h) => if app { h.insert(0, e) } else { h.push(e) }, None => hot.push(vec![e]) } }
        for (i, h) in hot.iter().enumerate() { let e = &h[0]; let again = e.then.is_none() && action::repeats(&e.act); if !reg(self.hub, FIRST + i as i32, e.key, again) { self.ks.bad.push(e.key); self.hotkey_bad.push(format!("{} ({})", e.name, e.key.label())); } } self.ks.hot = hot;
    }
    /// Lets go of every combination, for example while a new one is being pressed in Settings.
    pub fn keys_free(&mut self) { self.end_wait(); unsafe { for i in 0..self.ks.hot.len() as i32 { let _ = UnregisterHotKey(Some(self.hub), FIRST + i); } } self.ks.hot.clear(); }
    pub fn keys_front(&mut self, h: HWND) { if !self.cfg.keys.iter().any(|k| k.live() && !k.app.is_empty()) { return; } let e = audio::exe_path(crate::shell::pid_of(h)); if e != self.ks.exe { self.ks.exe = e; self.hotkeys(); } }
    pub fn on_hotkey(&mut self, id: i32) {
        // Keys this app presses itself must not come back around as a new shortcut.
        if self.ks.sent.is_some_and(|t| t.elapsed() < Duration::from_millis(120)) { return; }
        if id == ESC { return self.end_wait(); }
        if id >= SECOND { let e = self.ks.wait.get((id - SECOND) as usize / 2).cloned(); self.end_wait(); if let Some(e) = e { self.fire_key(&e); } return; }
        let Some(h) = self.ks.hot.get((id - FIRST) as usize).cloned() else { return }; if h[0].then.is_none() { self.end_wait(); return self.fire_key(&h[0]); }
        self.end_wait(); let mods = h[0].key.mods; let l: Vec<Entry> = h.into_iter().filter(|e| e.then.is_some()).collect();
        for (i, e) in l.iter().enumerate() { let t = e.then.unwrap(); reg(self.hub, SECOND + i as i32 * 2, t, false); if t.mods == 0 { reg(self.hub, SECOND + i as i32 * 2 + 1, Hotkey { mods, vk: t.vk }, false); } } reg(self.hub, ESC, Hotkey { mods: 0, vk: VK_ESCAPE.0 }, false);
        self.ks.second = l.len() as i32 * 2; self.ks.hint_key = l[0].key.label(); self.ks.wait = l; self.timer(T_CHORD, (self.cfg.shortcuts.hint_secs * 1000.) as u32); if self.cfg.shortcuts.hint { self.timer(T_HINT, 220); }
    }
    pub fn hint_rows(&self) -> f32 { self.ks.wait.len().div_ceil(2) as f32 }
    pub fn ks_apps(&self) -> Vec<String> { self.ks.apps.clone() }
    /// Programs with a window open right now, by file name.
    pub fn ks_scan(&mut self) { let mut v: Vec<String> = wintools::tasks().iter().filter_map(|t| t.exe.rsplit('\\').next().map(String::from)).filter(|s| !s.is_empty()).collect(); v.sort_by_key(|s| s.to_lowercase()); v.dedup(); self.ks.apps = v; }
    pub fn end_wait(&mut self) { if self.ks.wait.is_empty() { return; } self.ks.wait.clear(); unsafe { let _ = KillTimer(Some(self.hub), T_CHORD); let _ = KillTimer(Some(self.hub), T_HINT); for i in 0..self.ks.second { let _ = UnregisterHotKey(Some(self.hub), SECOND + i); } let _ = UnregisterHotKey(Some(self.hub), ESC); } self.ks.second = 0; self.acts.push(Act::CloseHint); }
    fn fire_key(&mut self, e: &Entry) {
        let l = match e.own { Some(i) => match self.cfg.keys.get(i) { Some(k) => k.steps(), None => return }, None => vec![e.act.clone()] }; if self.cfg.shortcuts.tell && e.own.is_some() { self.brief(&e.name, &e.key.label()); } self.run_steps(l);
    }
    /// Runs actions one after another. A new run replaces one that is still waiting.
    pub fn run_steps(&mut self, l: Vec<String>) { self.ks.steps = l.into(); self.next_step(); }
    pub fn next_step(&mut self) { while let Some(s) = self.ks.steps.pop_front() { if s.starts_with("wait:") { if let Some(ms) = action::number(&s) { return self.timer(T_STEP, (ms as u32).max(10)); } continue; } self.do_action(&s); } }

    // ---- actions with a value ------------------------------------------------------------------
    pub fn do_value(&mut self, p: &str, v: &str, id: &str) {
        if let Some(e) = action::problem(id) { return self.notify(&action::label(id), e); } let n = action::number(id).unwrap_or(0.);
        match p {
            "url:" => if let Some(u) = action::web(v) { open_path(&u, "") }, "run:" => { let v = v.trim(); let (a, b) = match v.strip_prefix('"').and_then(|r| r.split_once('"')) { Some((a, b)) => (a, b.trim()), None if std::path::Path::new(v).exists() => (v, ""), None => v.split_once(' ').map(|(a, b)| (a, b.trim())).unwrap_or((v, "")) }; open_path(a, b); }
            "keys:" => if let Some(h) = keys::parse_keys(v) { self.ks.sent = Some(Instant::now()); let mut l = vec![]; for (b, k) in [(MOD_CTRL_, VK_LCONTROL), (MOD_ALT_, VK_LMENU), (MOD_SHIFT_, VK_LSHIFT), (MOD_WIN_, VK_LWIN)] { if h.mods & b != 0 { l.push(k); } } l.push(VIRTUAL_KEY(h.vk)); press(&l); }, "text:" => { self.ks.sent = Some(Instant::now()); type_text(v); }
            "vol:" => { self.nudge_volume(0.); if let Some(m) = &self.mixer { m.send(audio::Cmd::Master(n)); if let Ok(mut d) = m.data.lock() { d.master = n; } } self.brief("Volume", &format!("{n:.0}%")); } "light:" => { self.brightness(Some(n), 0.); self.brief("Brightness", &format!("{n:.0}%")); }
            "see:" => { let h = self.target(); if wintools::solid(h, n).is_none() { self.notify(&action::label(id), "This window can't be made see-through"); } } "size:" => if let Some((w, t)) = action::size(v) { wintools::resize(self.target(), w, t); }, "desk:" => match go_desktop(n as usize) { Ok(()) => {} Err(e) => self.notify(&action::label(id), &e) },
            "dock:" => { let i = self.cfg.docks[0].items.iter().enumerate().filter(|i| !i.1.kind.blank()).nth(n as usize - 1).map(|i| i.0); match i { Some(i) => if self.docks_on() && self.cfg.docks[0].on { self.dock_click(0, i) } else { let it = self.cfg.docks[0].items[i].clone(); self.dock_open(&it) }, None => self.notify("Dock", "There's no icon with that number") } }
            "layout:" => match self.cfg.layouts.iter().position(|l| l.name.eq_ignore_ascii_case(v.trim())) { Some(i) => self.use_layout(i), None => self.notify("Layout", "There's no layout with that name") }, "zone:" => self.zone_action("", n as usize), "setup:" => match ls_core::setups::SETUPS.iter().position(|s| s.name.eq_ignore_ascii_case(v.trim())) { Some(i) => self.use_setup(i), None => self.notify("Setup", "There's no setup with that name") }, "timer:" => { self.clock.add(n as f64 * 60., now_f()); self.clock_changed(); self.notify("Timer started", &format!("{} minutes", n)); } "profile:" => match self.cfg.profiles.iter().position(|p| p.name.eq_ignore_ascii_case(v.trim())) { Some(i) => self.do_act(Act::Profile(i)), None => self.notify("Profile", "There's no profile with that name") }, "say:" => crate::tools::speak(v.chars().take(400).collect()), _ => {}
        }
    }
    /// The app's own newer actions. False when the id belongs to someone else.
    pub fn more_action(&mut self, id: &str) -> bool {
        let n = self.cfg.profiles.len(); let i = self.cfg.active;
        match id { "keysheet" => self.open_sheet(), "nextprofile" => { self.do_act(Act::Profile((i + 1) % n)); self.brief("Profile", &self.cfg.profile().name.clone()); } "prevprofile" => { self.do_act(Act::Profile((i + n - 1) % n)); self.brief("Profile", &self.cfg.profile().name.clone()); }
            "island" => { let o = self.cfg.clone(); self.cfg.island.enabled = !o.island.enabled; self.reconcile(o); } "pills" => { let o = self.cfg.clone(); self.cfg.strip.enabled = !o.strip.enabled; self.reconcile(o); }
            "media" | "mixer" | "calendar" | "clipboard" | "notes" | "todo" | "system" | "clock" => { if let Some(k) = WidgetKind::ALL.iter().find(|k| k.id() == id) { if self.cfg.widgets.get(*k).enabled { self.open_card(*k); } else { self.notify(k.label(), "This widget is off. You can turn it on in Settings, Widgets."); } } }
            "stopwatch" => { self.clock.sw_toggle(now_f()); self.clock_changed(); let (on, e) = (self.clock.sw_start.is_some(), self.clock.elapsed(now_f())); self.brief("Stopwatch", &if on { "Running".to_string() } else { format!("Stopped at {}", hms(e.floor())) }); } "quiet" => { self.ks.off = !self.ks.off; self.hotkeys(); let off = self.ks.off; self.notify("Your shortcuts", if off { "Paused until you use this action again or restart the app" } else { "Back on" }); }
            "nextzone" | "prevzone" | "zones" => self.zone_action(id, 0), "wallstyle" => self.wall_style(), "saver" => unsafe { let _ = PostMessageW(Some(self.hub), WM_SYSCOMMAND, WPARAM(SC_SCREENSAVE as usize), LPARAM(0)); }, "lift" => { let r = wintools::rect(self.target()); if r.right > r.left { unsafe { let _ = SetCursorPos((r.left + r.right) / 2, (r.top + r.bottom) / 2); } } }
            "date" => { self.ks.sent = Some(Instant::now()); type_text(&self.date_text()); } "paste" => { if let Some(t) = clip_get() { clip_set(&t); self.ks.sent = Some(Instant::now()); press(&[VK_LCONTROL, VK_V]); } else { self.notify("Clipboard", "There's no text on the clipboard"); } } _ => return false } true
    }
    /// Opens a widget's card from the pills, or by the taskbar when there are none.
    pub fn open_card(&mut self, k: WidgetKind) { let at = self.wins.iter().flatten().find(|w| matches!(w.kind, Kind::Strip(_)) && w.visible).map(|w| window_rect(w.hwnd)); let r = at.or_else(|| crate::shell::trays().first().map(|t| window_rect(*t))).unwrap_or_else(|| { let v = virtual_screen(); RECT { top: v.bottom - 48, ..v } }); self.card_at(k, (r.left + r.right) / 2, (r.top + r.bottom) / 2); }

    // ---- the two windows -------------------------------------------------------------------------
    fn screen_mid(&self) -> (i32, i32) { let h = self.target(); let m = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTOPRIMARY) }; let a = monitor_info(m).rcWork; ((a.left + a.right) / 2, (a.top + a.bottom) / 2) }
    pub fn open_sheet(&mut self) { if let Some(i) = self.find(Kind::Sheet) { if self.wins[i].as_ref().unwrap().visible { return self.hide(i); } } self.ks.q.clear(); self.ks.exe = audio::exe_path(crate::shell::pid_of(self.target())); let (x, y) = self.screen_mid(); self.popup(Kind::Sheet, 940., x, y); }
    pub fn open_hint(&mut self) { if self.ks.wait.is_empty() { return; } let (x, y) = self.screen_mid(); self.popup(Kind::Hint, 540., x, y); }
}
const MOD_ALT_: u8 = ls_core::config::MOD_ALT; const MOD_CTRL_: u8 = ls_core::config::MOD_CTRL; const MOD_SHIFT_: u8 = ls_core::config::MOD_SHIFT; const MOD_WIN_: u8 = ls_core::config::MOD_WIN;
fn reg(h: HWND, id: i32, k: Hotkey, again: bool) -> bool { let mut m = if again { HOT_KEY_MODIFIERS(0) } else { MOD_NOREPEAT }; for (b, f) in [(MOD_ALT_, MOD_ALT), (MOD_CTRL_, MOD_CONTROL), (MOD_SHIFT_, MOD_SHIFT), (MOD_WIN_, MOD_WIN)] { if k.mods & b != 0 { m |= f; } } unsafe { RegisterHotKey(Some(h), id, m, k.vk as u32).is_ok() } }
/// Windows has no public call for this, so it reads which desktop is current and steps over with Windows' own keys.
fn go_desktop(n: usize) -> Result<(), String> {
    let p = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops"; let all = crate::shell::reg_bytes(HKEY_CURRENT_USER, p, "VirtualDesktopIDs").unwrap_or_default(); let cur = crate::shell::reg_bytes(HKEY_CURRENT_USER, p, "CurrentVirtualDesktop").unwrap_or_default(); let c = all.len() / 16; if c < 2 { return if n == 1 { Ok(()) } else { Err("There's only one desktop".into()) }; } if n > c { return Err(format!("There are only {c} desktops")); }
    let at = all.chunks_exact(16).position(|x| x == cur.as_slice()).ok_or("Windows didn't say which desktop this is")? as i32; let d = n as i32 - 1 - at; for _ in 0..d.abs() { press(&[VK_LCONTROL, VK_LWIN, if d > 0 { VK_RIGHT } else { VK_LEFT }]); } Ok(())
}

/// Keys drawn as little caps. Returns the width.
pub fn caps(ui: &mut Ui, x: f32, y: f32, s: &str, right: bool) -> f32 {
    let parts: Vec<&str> = s.split(" + ").flat_map(|p| { let v: Vec<&str> = p.split(", ").collect(); let n = v.len(); v.into_iter().enumerate().flat_map(move |(i, q)| if i + 1 < n { vec![q, ">"] } else { vec![q] }) }).collect(); let w: Vec<f32> = parts.iter().map(|p| if *p == ">" { 16. } else { (ui.text_w(p, 11., 600) + 14.).max(23.) + 3. }).collect(); let sum: f32 = w.iter().sum(); let mut x = if right { x - sum } else { x }; let (t, s) = (ui.c.text, ui.c.sub);
    for (p, w) in parts.iter().zip(&w) { if *p == ">" { ui.icon("right", R::new(x + 1., y + 5., 12., 12.), s); } else { let r = R::new(x, y, w - 3., 22.); let c = ui.c.ctl; ui.lens(r, 6., c, 0.1); ui.raw(r, p, 11., 600, t, 1); } x += w; } sum
}
pub fn sheet(ui: &mut Ui, a: &mut App, w: R) -> (f32, f32) {
    let (t, s) = (ui.c.text, ui.c.sub); ui.icon("keyboard", R::new(w.x + 24., w.y + 21., 22., 22.), t); ui.text(R::new(w.x + 56., w.y + 18., 260., 28.), "Your shortcuts", 18., 650, t, 0);
    if ui.icon_btn(0xE101, R::new(w.r() - 48., w.y + 17., 32., 32.), "close", "Close") { a.act(Act::CloseSheet); } if ui.button_id(0xE102, R::new(w.r() - 164., w.y + 18., 104., 30.), "Change", Some("sliders"), Btn::Plain) { a.act(Act::CloseSheet); a.act(Act::Go(Page::Shortcuts)); }
    let mut sub = false; let mut q = a.ks.q.clone(); if ui.st.editing().is_none() { ui.focus_edit(0xE103, &q, false); } if ui.field(0xE103, R::new(w.r() - 400., w.y + 17., 224., 32.), "Find a shortcut", &mut q, "Type to find", false, Some("search"), &mut sub) { a.ks.q = q; ui.st.scroll_to_top("sheet"); ui.busy = true; }
    let q = a.ks.q.trim().to_lowercase(); let mut g = keys::sheet(&a.cfg, &a.ks.exe); if !q.is_empty() { for (_, l) in &mut g { l.retain(|(k, n)| n.to_lowercase().contains(&q) || k.to_lowercase().contains(&q)); } g.retain(|x| !x.1.is_empty()); }
    let cols = 2usize; let gap = 26.; let cw = (w.w - 48. - gap - 8.) / cols as f32; let rh = 31.; let mut h = [0f32; 2]; let mut put = vec![]; for (n, l) in &g { let c = if h[0] <= h[1] { 0 } else { 1 }; put.push((c, h[c], n, l)); h[c] += 34. + l.len() as f32 * rh + 14.; } let full = h[0].max(h[1]).max(60.);
    let view = R::new(w.x + 24., w.y + 64., w.w - 40., (w.h - 78.).max(40.)); let o = ui.scroll_begin("sheet", view); if g.is_empty() { ui.text(R::new(view.x, view.y, view.w, 60.), "No shortcut matches that.", 13.5, 500, s, 1); }
    for (c, y, n, l) in put { let x = view.x + c as f32 * (cw + gap); let y = view.y + y - o; let ac = rgba(ui.c.accent, 1.); let ac = if ui.c.dark { [ac[0] + (1. - ac[0]) * 0.45, ac[1] + (1. - ac[1]) * 0.45, ac[2] + (1. - ac[2]) * 0.45, 1.] } else { fade(t, 0.8) }; ui.text(R::new(x, y + 6., cw, 22.), n, 12.5, 650, ac, 0);
        for (i, (k, n)) in l.iter().enumerate() { let q = R::new(x, y + 32. + i as f32 * rh, cw, rh); if q.b() < view.y || q.y > view.b() { continue; } if i > 0 { let ln = ui.c.line; ui.fill(R::new(q.x, q.y, q.w, 1.), 0., ln); } let kw = caps(ui, q.r(), q.y + 4.5, k, true); ui.act(0xE200 + hash_str(k) % 0xFFFF * 4, q, &format!("{n}, {k}"), Role::Option); ui.raw(R::new(q.x, q.y, q.w - kw - 10., q.h), ls_core::lang::tr(ui.lang, n), 12.5, 450, t, 0); } }
    ui.scroll_end("sheet", view, full); (940., (full + 84.).max(180.).min(760.))
}
pub fn hint(ui: &mut Ui, a: &mut App, w: R) -> (f32, f32) {
    let (t, s) = (ui.c.text, ui.c.sub); let l = a.ks.wait.clone(); let k = a.ks.hint_key.clone(); let kw = caps(ui, w.x + 20., w.y + 15., &k, false); ui.text(R::new(w.x + 28. + kw, w.y + 14., 240., 24.), "then…", 13., 500, s, 0); let cw = (w.w - 40.) / 2.; let n = l.len().div_ceil(2);
    for (i, e) in l.iter().enumerate() { let (c, r) = (i / n.max(1), i % n.max(1)); let (x, y) = (w.x + 20. + c as f32 * cw, w.y + 48. + r as f32 * 30.); let k = e.then.map(|t| t.label()).unwrap_or_default(); let kw = caps(ui, x, y + 4., &k, false).max(30.); ui.raw(R::new(x + kw + 6., y, cw - kw - 14., 30.), ls_core::lang::tr(ui.lang, &e.name), 12.5, 500, t, 0); }
    (540., 48. + n as f32 * 30. + 16.)
}
