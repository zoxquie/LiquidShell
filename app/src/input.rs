//! Mouse actions. A low-level hook runs on its own thread, only while one of these options is on
//! and no fullscreen app is in front. It reads mouse events, never keystrokes, and stores nothing.
use crate::util::*;
use ls_core::desk::{Mouse, Trig};
use std::{cell::RefCell, sync::{atomic::*, mpsc, Mutex}, time::Instant};
use windows::Win32::{Foundation::*, Graphics::Gdi::*, System::Threading::GetCurrentThreadId, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
pub const WM_GESTURE: u32 = WM_APP + 44;
/// What the hook noticed; sent as wParam, with a detail in lParam.
pub const G_VOLUME: usize = 1; pub const G_DEVICE: usize = 2; pub const G_MIDDLE: usize = 3; pub const G_EMPTY2: usize = 4; pub const G_EMPTYM: usize = 5; pub const G_TITLE: usize = 6; pub const G_DESK: usize = 7; pub const G_CORNER: usize = 8; pub const G_FADE: usize = 9; pub const G_SHAKE: usize = 10; pub const G_DESKM: usize = 11; pub const G_COMBO: usize = 12;
static CFG: Mutex<Option<Mouse>> = Mutex::new(None); static HUB: AtomicIsize = AtomicIsize::new(0);
/// Button spans per taskbar (window, left, right), so empty space can be told apart instantly.
static BUTTONS: Mutex<Vec<(isize, i32, i32)>> = Mutex::new(vec![]);
#[derive(Default)] struct Drag { h: isize, size: bool, from: POINT, r: RECT, edge: (bool, bool), last: Option<Instant> }
#[derive(Default)] struct S { m: Mouse, drag: Drag, eat: u32, click: Option<(Instant, POINT, u8)>, corner: Option<(usize, Instant)>, fired: bool, /// The right button is down and kept back until it's clear what it's for
    hold: Option<(POINT, bool)>, shake: (i32, i32, i32, Vec<Instant>) }
thread_local! { static ST: RefCell<S> = RefCell::new(S::default()); }
pub struct Hook { thread: u32 }
impl Hook {
    pub fn start(hub: HWND, m: &Mouse) -> Hook {
        HUB.store(hub.0 as isize, Ordering::Relaxed); set(m); let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let _ = SetThreadDpiAwarenessContext_(); let _ = tx.send(GetCurrentThreadId()); let h = SetWindowsHookExW(WH_MOUSE_LL, Some(hook), None, 0); if let Err(e) = &h { log(&format!("mouse actions: {e}")); }
            let t = SetTimer(None, 0, 60, None); let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() { if m.message == WM_TIMER { corner(); } let _ = DispatchMessageW(&m); } let _ = KillTimer(None, t); if let Ok(h) = h { let _ = UnhookWindowsHookEx(h); }
        });
        Hook { thread: rx.recv().unwrap_or(0) }
    }
}
#[allow(non_snake_case)] unsafe fn SetThreadDpiAwarenessContext_() -> windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT { windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }
impl Drop for Hook { fn drop(&mut self) { unsafe { let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0)); } } }
pub fn set(m: &Mouse) { if let Ok(mut c) = CFG.lock() { *c = Some(m.clone()); } }
pub fn buttons(v: Vec<(isize, i32, i32)>) { if let Ok(mut b) = BUTTONS.lock() { *b = v; } }
fn send(what: usize, l: isize) { unsafe { let _ = PostMessageW(Some(HWND(HUB.load(Ordering::Relaxed) as _)), WM_GESTURE, WPARAM(what), LPARAM(l)); } }
pub fn pack(p: POINT) -> isize { ((p.y as u32 as u64) << 32 | p.x as u32 as u64) as isize }
pub fn unpack(l: isize) -> POINT { POINT { x: l as u64 as u32 as i32, y: (l as u64 >> 32) as u32 as i32 } }
fn down(k: VIRTUAL_KEY) -> bool { unsafe { GetAsyncKeyState(k.0 as i32) < 0 } }
unsafe fn root(p: POINT) -> (HWND, HWND, String) { let h = WindowFromPoint(p); let r = GetAncestor(h, GA_ROOT); (h, r, class_name(r)) }
fn is_bar(c: &str) -> bool { c == "Shell_TrayWnd" || c == "Shell_SecondaryTrayWnd" }
/// None when the taskbar hasn't been measured yet; then nothing is assumed.
fn over_button(bar: HWND, p: POINT) -> Option<bool> { let b = BUTTONS.lock().ok()?; let mut any = false; for (h, l, r) in b.iter() { if *h == bar.0 as isize { any = true; if p.x >= *l && p.x < *r { return Some(true); } } } any.then_some(false) }
fn corner() {
    ST.with(|s| { let mut s = s.borrow_mut(); let Some((i, t)) = s.corner else { return }; let wait = s.m.corner_ms; if !s.fired && t.elapsed().as_secs_f32() * 1000. >= wait { s.fired = true; if !down(VK_LBUTTON) && !down(VK_RBUTTON) { send(G_CORNER, i as isize); } } });
}
unsafe extern "system" fn hook(n: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if n == HC_ACTION as i32 && l.0 != 0 { let i = &*(l.0 as *const MSLLHOOKSTRUCT); let eat = ST.with(|s| s.try_borrow_mut().map(|mut s| on(&mut s, w.0 as u32, i)).unwrap_or(false)); if eat { return LRESULT(1); } }
    CallNextHookEx(None, n, w, l)
}
unsafe fn on(s: &mut S, m: u32, i: &MSLLHOOKSTRUCT) -> bool {
    if i.flags & LLMHF_INJECTED == 0 && !s.m.combos.is_empty() { if let Some(eat) = combos(s, m, i) { return eat; } } on_rest(s, m, i)
}
fn mods() -> u8 { down(VK_MENU) as u8 | (down(VK_CONTROL) as u8) << 1 | (down(VK_SHIFT) as u8) << 2 | ((down(VK_LWIN) || down(VK_RWIN)) as u8) << 3 }
fn right(up: &[bool]) { let l: Vec<INPUT> = up.iter().map(|u| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: if *u { MOUSEEVENTF_RIGHTUP } else { MOUSEEVENTF_RIGHTDOWN }, ..Default::default() } } }).collect(); unsafe { SendInput(&l, size_of::<INPUT>() as i32); } }
/// Buttons and scrolling with keys held, or with the right button held. None = not ours.
unsafe fn combos(s: &mut S, m: u32, i: &MSLLHOOKSTRUCT) -> Option<bool> {
    use ls_core::keys::combo; let p = i.pt; let wheel = (i.mouseData >> 16) as i16; let holds = s.m.combos.iter().any(|c| c.works() && c.on.hold());
    if let Some((from, used)) = s.hold { let t = match m { WM_MOUSEWHEEL => Some(if wheel > 0 { Trig::HoldUp } else { Trig::HoldDown }), WM_LBUTTONDOWN => Some(Trig::HoldLeft), WM_MBUTTONDOWN => Some(Trig::HoldMiddle), _ => None };
        if let Some(t) = t { if let Some(c) = combo(&s.m.combos, t, mods()) { s.hold = Some((from, true)); if m != WM_MOUSEWHEEL { s.eat = if m == WM_LBUTTONDOWN { WM_LBUTTONUP } else { WM_MBUTTONUP }; } send(G_COMBO, c as isize); return Some(true); } if !used { s.hold = None; right(&[false]); } return Some(false); }
        if m == WM_RBUTTONUP { s.hold = None; if !used { right(&[false, true]); } return Some(true); }
        // A drag with the right button is let through from here on.
        if m == WM_MOUSEMOVE && !used && ((p.x - from.x).abs() > 6 || (p.y - from.y).abs() > 6) { s.hold = None; right(&[false]); return Some(false); } if s.eat == m && m != 0 { s.eat = 0; return Some(true); } return None; }
    if m == WM_RBUTTONDOWN && holds && !(s.m.drag && down(VK_MENU)) { s.hold = Some((p, false)); return Some(true); }
    let t = match m { WM_XBUTTONDOWN => if i.mouseData >> 16 == 1 { Trig::Back } else { Trig::Forward }, WM_MBUTTONDOWN => Trig::Middle, WM_MOUSEWHEEL => if wheel > 0 { Trig::Up } else { Trig::Down }, WM_XBUTTONUP if s.eat == m => { s.eat = 0; return Some(true); } _ => return None };
    let c = combo(&s.m.combos, t, mods())?; if m != WM_MOUSEWHEEL { s.eat = if m == WM_XBUTTONDOWN { WM_XBUTTONUP } else { WM_MBUTTONUP }; } send(G_COMBO, c as isize); Some(true)
}
unsafe fn on_rest(s: &mut S, m: u32, i: &MSLLHOOKSTRUCT) -> bool {
    if let Ok(mut c) = CFG.try_lock() { if let Some(c) = c.take() { s.m = c; } } let p = i.pt; if i.flags & LLMHF_INJECTED != 0 { return false; }
    match m {
        WM_MOUSEMOVE => {
            if s.drag.h != 0 { let d = &mut s.drag; if d.last.is_some_and(|t| t.elapsed().as_millis() < 6) { return false; } d.last = Some(Instant::now()); let (dx, dy) = (p.x - d.from.x, p.y - d.from.y); let mut r = d.r; if d.size { if d.edge.0 { r.right = (r.right + dx).max(r.left + 120); } else { r.left = (r.left + dx).min(r.right - 120); } if d.edge.1 { r.bottom = (r.bottom + dy).max(r.top + 80); } else { r.top = (r.top + dy).min(r.bottom - 80); } } else { r.left += dx; r.right += dx; r.top += dy; r.bottom += dy; }
                let _ = SetWindowPos(HWND(d.h as _), None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | if d.size { Default::default() } else { SWP_NOSIZE }); return false; }
            if s.m.shake { let k = &mut s.shake; let dx = p.x - k.0; k.0 = p.x; if dx != 0 { if dx.signum() == k.1 { k.2 += dx.abs(); } else { if k.2 > 90 { k.3.push(Instant::now()); k.3.retain(|t| t.elapsed().as_millis() < 800); if k.3.len() >= 5 { k.3.clear(); send(G_SHAKE, 0); } } k.1 = dx.signum(); k.2 = dx.abs(); } } }
            if s.m.corners.iter().chain(&s.m.edges).any(|c| !c.is_empty()) { let r = monitor_info(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST)).rcMonitor; let (a, b, c, d) = (p.x <= r.left + 1, p.x >= r.right - 2, p.y <= r.top + 1, p.y >= r.bottom - 2); let mx = (r.right - r.left) / 6; let my = (r.bottom - r.top) / 6; let (inx, iny) = (p.x > r.left + mx && p.x < r.right - mx, p.y > r.top + my && p.y < r.bottom - my); let at = match (a, b, c, d) { (true, _, true, _) => Some(0), (_, true, true, _) => Some(1), (true, _, _, true) => Some(2), (_, true, _, true) => Some(3), (true, ..) if iny => Some(4), (_, true, ..) if iny => Some(5), (_, _, true, _) if inx => Some(6), (.., true) if inx => Some(7), _ => None }.filter(|i| !if *i < 4 { &s.m.corners[*i] } else { &s.m.edges[*i - 4] }.is_empty()); match (at, s.corner) { (Some(i), Some((j, _))) if i == j => {} (Some(i), _) => { s.corner = Some((i, Instant::now())); s.fired = false; } (None, _) => s.corner = None } }
            false
        }
        WM_MOUSEWHEEL => {
            let d = (i.mouseData >> 16) as i16 as isize; let ctrl = down(VK_CONTROL);
            if s.m.fade && ctrl && down(VK_MENU) { send(G_FADE, pack(p) ^ if d < 0 { 1isize << 62 } else { 0 }); return true; }
            if s.m.volume || s.m.volume_ctrl_device { let (_, _, c) = root(p); if is_bar(&c) { if ctrl { if s.m.volume_ctrl_device { send(G_DEVICE, d.signum()); return true; } } else if s.m.volume { send(G_VOLUME, d); return true; } } } false
        }
        WM_MBUTTONDOWN => {
            if !(s.m.bar() || !s.m.title_middle.is_empty() || !s.m.desk_middle.is_empty()) { return false; } let (h, r, c) = root(p);
            if is_bar(&c) { let b = over_button(r, p); if b == Some(true) && s.m.middle_close { send(G_MIDDLE, pack(p)); s.eat = WM_MBUTTONUP; return true; } if b == Some(false) && !s.m.empty_middle.is_empty() { send(G_EMPTYM, 0); s.eat = WM_MBUTTONUP; return true; } return false; }
            if !s.m.desk_middle.is_empty() && ["Progman", "WorkerW"].contains(&c.as_str()) { send(G_DESKM, h.0 as isize); return false; }
            if !s.m.title_middle.is_empty() && !["Progman", "WorkerW"].contains(&c.as_str()) { let mut z = 0usize; let q = LPARAM(((p.y as u16 as isize) << 16) | p.x as u16 as isize); if SendMessageTimeoutW(h, WM_NCHITTEST, WPARAM(0), q, SMTO_ABORTIFHUNG, 40, Some(&mut z)).0 != 0 && z == HTCAPTION as usize { send(G_TITLE, r.0 as isize); s.eat = WM_MBUTTONUP; return true; } } false
        }
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            if s.m.drag && down(VK_MENU) && !down(VK_CONTROL) { let (_, r, c) = root(p); let st = GetWindowLongPtrW(r, GWL_STYLE) as u32; let own = crate::shell::pid_of(r) == std::process::id(); let size = m == WM_RBUTTONDOWN;
                if !r.is_invalid() && !own && !is_bar(&c) && !["Progman", "WorkerW", "XamlExplorerHostIslandWindow", "Windows.UI.Core.CoreWindow"].contains(&c.as_str()) && st & WS_CAPTION.0 != 0 && (!size || st & WS_THICKFRAME.0 != 0) {
                    if IsZoomed(r).as_bool() { let _ = ShowWindowAsync(r, SW_RESTORE); return true; } let q = window_rect(r); s.drag = Drag { h: r.0 as isize, size, from: p, r: q, edge: (p.x > (q.left + q.right) / 2, p.y > (q.top + q.bottom) / 2), last: None }; s.eat = if size { WM_RBUTTONUP } else { WM_LBUTTONUP };
                    // A stray key keeps the app's menu from opening when Alt is let go.
                    let k = |up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } }; SendInput(&[k(false), k(true)], size_of::<INPUT>() as i32); return true; } }
            if m == WM_LBUTTONDOWN && !(s.m.empty_double.is_empty() && s.m.desk_double.is_empty()) {
                let (h, r, c) = root(p); let kind = if is_bar(&c) && over_button(r, p) == Some(false) { 1 } else if ["Progman", "WorkerW"].contains(&c.as_str()) && class_name(h) == "SysListView32" { 2 } else { 0 };
                let again = s.click.is_some_and(|(t, q, k)| k == kind && t.elapsed().as_millis() < GetDoubleClickTime() as u128 && (q.x - p.x).abs() < 6 && (q.y - p.y).abs() < 6); if kind != 0 && again { s.click = None; if kind == 1 { if !s.m.empty_double.is_empty() { send(G_EMPTY2, 0); } } else if !s.m.desk_double.is_empty() { send(G_DESK, h.0 as isize); } } else { s.click = (kind != 0).then(|| (Instant::now(), p, kind)); } } false
        }
        WM_MBUTTONUP | WM_LBUTTONUP | WM_RBUTTONUP if s.eat == m => { s.eat = 0; s.drag = Drag::default(); true }
        _ => false,
    }
}
#[cfg(test)] mod t { use super::*; #[test] fn points() { for (x, y) in [(5, 7), (-1900, 1079), (1919, -3)] { let q = unpack(pack(POINT { x, y })); assert_eq!((q.x, q.y), (x, y)); } } }
