//! Shell module. Windows loads this into Explorer / Start through its documented
//! XAML diagnostics interface (`InitializeXamlDiagnosticsEx`). It patches no code:
//! it sets a handful of XAML properties, remembers the previous values, and puts them
//! back when asked, or when the app disappears.
#![cfg(windows)]
#![allow(non_snake_case, clippy::missing_safety_doc)]
mod xaml;
#[allow(warnings, clippy::all)] #[rustfmt::skip] mod xamlrt;

use ls_core::protocol::{Bar, Brush, Style, COPYDATA_CLOCK, COPYDATA_STYLE, HUB_CLASS, TAP_CLASS, TAP_CLSID};
use std::{cell::RefCell, collections::HashMap, ffi::c_void, panic::catch_unwind, sync::{atomic::*, Mutex, OnceLock}};
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, DataExchange::COPYDATASTRUCT, LibraryLoader::*, Ole::*, SystemServices::DLL_PROCESS_ATTACH, Threading::*}, UI::WindowsAndMessaging::*}};
use xaml::*;
use xamlrt::{Control, FrameworkElement, Shape, TextBlock, Visibility, AcrylicBrush, Border, Brush as XBrush, Color, CornerRadius, DependencyObject, DependencyProperty, FrameworkElementAutomationPeer, Grid, Panel, ScaleTransform, SolidColorBrush, Thickness, Transform, UIElement};

const WM_APPLY: u32 = WM_APP + 1;
/// wParam 0: matched | applied << 16. wParam 1: last failure HRESULT. wParam 2: which step failed.
const WM_QUERY: u32 = WM_APP + 2;
const WM_HOST_GONE: u32 = WM_APP + 3;
const TIMER_WATCH: usize = 1;
const TIMER_DOCK: usize = 2;
const TIMER_CLOCK: usize = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Arrow, Corner, Time, Date, Dot, Icon, TrayIcon, Button, BarFill, BarStroke, StartPanel, StartLayer, FlyoutPanel }

impl Kind { /// Small parts of the bar, as opposed to backgrounds.
    fn part(self) -> bool { matches!(self, Kind::Arrow | Kind::Corner | Kind::Time | Kind::Date | Kind::Dot | Kind::Icon | Kind::TrayIcon | Kind::Button) } }
/// Clock lines the app wants, and whether they are on the bar now.
static CLOCK: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
struct Service(IVisualTreeService2);
unsafe impl Send for Service {}
unsafe impl Sync for Service {}

static SERVICE: OnceLock<Service> = OnceLock::new();
static STYLE: Mutex<Option<Style>> = Mutex::new(None);
static WINDOWS: Mutex<Vec<isize>> = Mutex::new(Vec::new());
static MODULE: AtomicIsize = AtomicIsize::new(0);
struct Diag(IXamlDiagnostics);
unsafe impl Send for Diag {}
unsafe impl Sync for Diag {}
static DIAG: OnceLock<Diag> = OnceLock::new();
static LAST_STEP: AtomicU32 = AtomicU32::new(0);
static LAST_ERR: AtomicI32 = AtomicI32::new(0);
static WATCHED_PID: AtomicU32 = AtomicU32::new(0);

struct Target { handle: u64, kind: Kind, saved: Vec<(DependencyProperty, Option<IInspectable>)> }
#[derive(Default)]
struct Tree {
    hwnd: isize,
    /// handle -> (parent, is_taskbar_background) for the few element types we follow
    rel: HashMap<u64, (u64, bool)>,
    /// Background rectangles whose ancestry isn't known yet
    pending: Vec<(u64, u64, Kind)>,
    targets: Vec<Target>,
    queued: bool,
}
thread_local! { static TREE: RefCell<Tree> = RefCell::new(Tree::default()); }

fn guard<R>(default: R, f: impl FnOnce() -> R + std::panic::UnwindSafe) -> R { catch_unwind(f).unwrap_or(default) }
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
fn note<T>(r: Result<T>) -> Option<T> { match r { Ok(v) => Some(v), Err(e) => { LAST_ERR.store(e.code().0, Ordering::Relaxed); None } } }

// ---- applying -----------------------------------------------------------------
// Everything below runs on the thread that owns the elements.

/// Remembers where a call failed, for the diagnostics page.
fn at<T>(step: u32, r: Result<T>) -> Option<T> { match r { Ok(v) => Some(v), Err(e) => { LAST_ERR.store(e.code().0, Ordering::Relaxed); LAST_STEP.store(step, Ordering::Relaxed); None } } }
fn color(s: &str) -> Color { let n = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0); Color { A: (n >> 24) as u8, R: (n >> 16) as u8, G: (n >> 8) as u8, B: n as u8 } }
fn element(h: u64) -> Option<IInspectable> {
    let d = DIAG.get()?; let mut p = std::ptr::null_mut();
    at(1, unsafe { d.0.GetIInspectableFromHandle(h, &mut p) }.ok())?; if p.is_null() { return None; }
    Some(unsafe { IInspectable::from_raw(p) })
}
/// Notes the element's own value for a property the first time it is touched.
fn keep(t: &mut Target, o: &DependencyObject, dp: Result<DependencyProperty>) -> Option<()> {
    let dp = at(2, dp)?; if t.saved.iter().any(|s| s.0 == dp) { return Some(()); }
    let old = o.ReadLocalValue(&dp).ok(); let unset = DependencyProperty::UnsetValue().ok();
    t.saved.push((dp, old.filter(|v| Some(v) != unset.as_ref()))); Some(())
}
fn restore(t: &mut Target) {
    if t.saved.is_empty() { return; } let Some(o) = element(t.handle).and_then(|e| e.cast::<DependencyObject>().ok()) else { t.saved.clear(); return };
    // A value the element had itself goes back; otherwise clearing returns it to its template or theme.
    for (dp, old) in t.saved.drain(..).rev() { let r = match old { Some(v) => o.SetValue(&dp, &v), None => o.ClearValue(&dp) }; at(3, r); }
}
fn hide(t: &mut Target) -> Option<()> { let e = element(t.handle)?; let o: DependencyObject = at(4, e.cast())?; let u: UIElement = at(4, e.cast())?; keep(t, &o, UIElement::OpacityProperty())?; at(5, u.SetOpacity(0.)) }
fn brush(b: &Brush) -> Option<XBrush> {
    let tint = color(&b.tint);
    if !b.solid { if let Some(a) = at(6, AcrylicBrush::new()) {
        let ok = a.SetTintColor(tint).and_then(|_| a.SetTintOpacity(b.tint_opacity as f64)); let _ = a.SetFallbackColor(tint);
        if let (Ok(dp), Ok(v)) = (AcrylicBrush::TintLuminosityOpacityProperty(), windows::Foundation::PropertyValue::CreateDouble(b.luminosity as f64)) { at(13, a.SetValue(&dp, &v)); }
        if at(7, ok).is_some() { return a.cast().ok(); }
    } }
    // Without blur, whatever is behind competes with the text, so keep this mostly solid.
    let alpha = (b.tint_opacity.max(0.86) * 255.) as u8; at(8, SolidColorBrush::CreateInstanceWithColor(Color { A: alpha, ..tint }))?.cast().ok()
}
fn panel(t: &mut Target, b: &Brush) -> Option<()> {
    let e = element(t.handle)?; let o: DependencyObject = at(4, e.cast())?; let fill = brush(b)?; let line: Option<XBrush> = at(8, SolidColorBrush::CreateInstanceWithColor(color(&b.border))).and_then(|x| x.cast().ok());
    let r = b.radius as f64; let w = b.border_width as f64; let cr = CornerRadius { TopLeft: r, TopRight: r, BottomRight: r, BottomLeft: r }; let th = Thickness { Left: w, Top: w, Right: w, Bottom: w };
    if let Ok(x) = e.cast::<Border>() {
        keep(t, &o, Border::BackgroundProperty())?; at(9, x.SetBackground(&fill))?; if let Some(l) = &line { keep(t, &o, Border::BorderBrushProperty()); at(10, x.SetBorderBrush(l)); } keep(t, &o, Border::BorderThicknessProperty()); at(11, x.SetBorderThickness(th)); keep(t, &o, Border::CornerRadiusProperty()); at(12, x.SetCornerRadius(cr));
    } else {
        let x: Grid = at(4, e.cast())?; keep(t, &o, Panel::BackgroundProperty())?; at(9, x.SetBackground(&fill))?; if let Some(l) = &line { keep(t, &o, Grid::BorderBrushProperty()); at(10, x.SetBorderBrush(l)); } keep(t, &o, Grid::BorderThicknessProperty()); at(11, x.SetBorderThickness(th)); keep(t, &o, Grid::CornerRadiusProperty()); at(12, x.SetCornerRadius(cr));
    } Some(())
}
fn corners(t: &mut Target, r: f32) -> Option<()> { let e = element(t.handle)?; let o: DependencyObject = at(4, e.cast())?; let r = r as f64; let x: Border = at(4, e.cast())?; keep(t, &o, Border::CornerRadiusProperty())?; at(12, x.SetCornerRadius(CornerRadius { TopLeft: r, TopRight: r, BottomRight: r, BottomLeft: r })) }
fn apply_all() {
    let style = STYLE.lock().map(|s| s.clone().unwrap_or_default()).unwrap_or_default();
    // Take the list out so that re-entrant tree callbacks can't hit a borrowed cell.
    let mut list = TREE.with(|t| { let mut t = t.borrow_mut(); t.queued = false; std::mem::take(&mut t.targets) });
    for t in &mut list {
        let on = match t.kind { Kind::BarFill | Kind::BarStroke => style.taskbar, Kind::StartPanel | Kind::StartLayer => style.start, Kind::FlyoutPanel => style.flyouts, _ => { continue; } };
        if !on { restore(t); continue; }
        match t.kind { Kind::BarFill | Kind::BarStroke => hide(t), Kind::StartPanel => panel(t, &style.start_brush), Kind::StartLayer => corners(t, style.start_brush.radius), Kind::FlyoutPanel => panel(t, &style.flyout_brush), _ => None };
    }
    let bar = if list.iter().any(|t| t.kind == Kind::BarFill) { style.bar.clone() } else { Bar::default() }; for t in list.iter_mut().filter(|t| t.kind.part()) { part(t, &bar); } if let Some(h) = my_window() { unsafe { if bar.clock > 0. { SetTimer(Some(h), TIMER_CLOCK, 1000, None); } else { let _ = KillTimer(Some(h), TIMER_CLOCK); } } }
    dock_enable(style.dock > 1.01 && list.iter().any(|t| t.kind == Kind::BarFill));
    TREE.with(|t| { let mut t = t.borrow_mut(); let newer = std::mem::take(&mut t.targets); list.extend(newer); t.targets = list; });
}

// ---- small parts of the bar ---------------------------------------------------------
fn part(t: &mut Target, b: &Bar) -> Option<()> {
    let show = |t: &mut Target, hide: bool| -> Option<()> { if !hide { restore(t); return Some(()); } let e = element(t.handle)?; let o: DependencyObject = at(4, e.cast())?; let u: UIElement = at(4, e.cast())?; keep(t, &o, UIElement::VisibilityProperty())?; at(30, u.SetVisibility(Visibility(1))) };
    match t.kind {
        Kind::Arrow => show(t, b.hide & 2 != 0), Kind::Corner => show(t, b.hide & 4 != 0),
        Kind::Date if b.hide & 8 != 0 => show(t, true),
        Kind::Time | Kind::Date => { if b.clock <= 0. { if !t.saved.is_empty() { restore(t); clock_line(t, true); } return Some(()); } let e = element(t.handle)?; let o: DependencyObject = at(4, e.cast())?; let x: TextBlock = at(4, e.cast())?; if let Ok(u) = e.cast::<UIElement>() { let _ = u.SetVisibility(Visibility(0)); } keep(t, &o, TextBlock::FontSizeProperty())?; at(31, x.SetFontSize(b.clock as f64)); clock_line(t, false) }
        Kind::Dot => { if b.dots.is_empty() { restore(t); return Some(()); } let e = element(t.handle)?; let o: DependencyObject = at(4, e.cast())?; let x: Shape = at(4, e.cast())?; keep(t, &o, Shape::FillProperty())?; let f = at(8, SolidColorBrush::CreateInstanceWithColor(color(&b.dots)))?; at(32, x.SetFill(&f)) }
        Kind::Icon => { if (b.icon - 1.).abs() < 0.01 { restore(t); return Some(()); } let e = element(t.handle)?; let o: DependencyObject = at(4, e.cast())?; let u: UIElement = at(4, e.cast())?; keep(t, &o, UIElement::RenderTransformProperty())?; let s = u.ActualSize().unwrap_or_default(); let (w, h) = (if s.X > 4. { s.X } else { 24. }, if s.Y > 4. { s.Y } else { 24. }); let tf = at(24, ScaleTransform::new())?; let _ = tf.SetCenterX(w as f64 / 2.); let _ = tf.SetCenterY(h as f64 / 2.); let _ = tf.SetScaleX(b.icon as f64); let _ = tf.SetScaleY(b.icon as f64); at(33, u.SetRenderTransform(&tf)) }
        Kind::TrayIcon => { if b.tray < 1. { restore(t); return Some(()); } let e = element(t.handle)?; let o: DependencyObject = at(4, e.cast())?; let x: FrameworkElement = at(4, e.cast())?; keep(t, &o, FrameworkElement::MinWidthProperty())?; at(34, x.SetMinWidth(b.tray as f64)) }
        Kind::Button => { let e = element(t.handle)?; let start = b.hide & 1 != 0 && e.cast::<UIElement>().ok().and_then(|u| FrameworkElementAutomationPeer::CreatePeerForElement(&u).ok()).and_then(|p| p.GetAutomationId().ok()).is_some_and(|n| n == "StartButton");
            if b.round < 0. && !start { restore(t); return Some(()); } let o: DependencyObject = at(4, e.cast())?; if start { let u: UIElement = at(4, e.cast())?; keep(t, &o, UIElement::VisibilityProperty())?; at(30, u.SetVisibility(Visibility(1))); } else if t.saved.iter().any(|s| UIElement::VisibilityProperty().is_ok_and(|v| v == s.0)) { restore(t); }
            if b.round >= 0. { let x: Control = at(4, e.cast())?; keep(t, &o, Control::CornerRadiusProperty())?; let r = b.round as f64; at(35, x.SetCornerRadius(CornerRadius { TopLeft: r, TopRight: r, BottomRight: r, BottomLeft: r })); } Some(()) }
        _ => None,
    }
}
/// Windows rewrites the clock once a minute, so ours is put back whenever it differs.
fn clock_line(t: &Target, normal: bool) -> Option<()> {
    let x: TextBlock = element(t.handle)?.cast().ok()?; let want = if normal { windows_clock(t.kind == Kind::Time) } else { let c = CLOCK.lock().ok()?; if c.0.is_empty() && c.1.is_empty() { return None; } if t.kind == Kind::Time { c.0.clone() } else { c.1.clone() } };
    if x.Text().map(|s| s != want.as_str()).unwrap_or(true) { at(36, x.SetText(&HSTRING::from(want)))?; } Some(())
}
fn windows_clock(time: bool) -> String { use windows::Win32::Globalization::*; let mut b = [0u16; 80]; let n = unsafe { if time { GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, None, PCWSTR::null(), Some(&mut b)) } else { GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, None, PCWSTR::null(), Some(&mut b), PCWSTR::null()) } }; String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]) }
fn clock_tick() { let hide = STYLE.lock().ok().and_then(|s| s.as_ref().map(|s| s.bar.hide & 8 != 0)).unwrap_or(false); TREE.with(|t| { let Ok(mut t) = t.try_borrow_mut() else { return }; let l = std::mem::take(&mut t.targets); drop(t); for x in l.iter().filter(|x| x.kind == Kind::Time || x.kind == Kind::Date && !hide) { clock_line(x, false); } TREE.with(|t| { let mut t = t.borrow_mut(); let new = std::mem::take(&mut t.targets); t.targets = l; t.targets.extend(new); }); }); }

// ---- dock effect -----------------------------------------------------------------
/// Where a taskbar button is on screen, and how large it is drawn right now.
struct Icon { handle: u64, el: UIElement, tf: ScaleTransform, old: Option<Transform>, rect: RECT, scale: f32 }
impl Icon { fn put_back(&self) { let _ = self.el.SetRenderTransform(self.old.as_ref()); } }
#[derive(Default)] struct Dock { on: bool, icons: Vec<Icon>, fast: bool, quiet: u32 }
thread_local! { static DOCK: RefCell<Dock> = RefCell::new(Dock::default()); }
fn my_window() -> Option<HWND> { TREE.with(|t| t.try_borrow().ok().filter(|t| t.hwnd != 0).map(|t| HWND(t.hwnd as _))) }
fn dock_enable(on: bool) {
    let Some(h) = my_window() else { return }; let was = DOCK.with(|d| std::mem::replace(&mut d.borrow_mut().on, on)); if on == was { return; }
    unsafe { if on { SetTimer(Some(h), TIMER_DOCK, 90, None); } else { let _ = KillTimer(Some(h), TIMER_DOCK); } }
    if !on { let l = DOCK.with(|d| { let mut d = d.borrow_mut(); d.fast = false; std::mem::take(&mut d.icons) }); for i in l { i.put_back(); } }
}
fn in_bar(p: POINT) -> Option<RECT> {
    unsafe { let mut h = FindWindowW(w!("Shell_TrayWnd"), None).ok(); let mut prev = None;
        loop { let Some(x) = h else { return None }; let mut r = RECT::default(); let _ = GetWindowRect(x, &mut r); if p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom && r.bottom - r.top > 8 { return Some(r); } h = FindWindowExW(None, prev, w!("Shell_SecondaryTrayWnd"), None).ok(); if h == prev { return None; } prev = h; } }
}
/// Runs about 11 times a second while the option is on, and at full speed only while the pointer is on the bar.
fn dock_tick() {
    let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } let bar = in_bar(p); let max = STYLE.lock().ok().and_then(|s| s.as_ref().map(|s| s.dock)).unwrap_or(1.);
    let (fast, have) = DOCK.with(|d| { let d = d.borrow(); (d.fast, !d.icons.is_empty()) }); if bar.is_none() && !have { return; }
    if bar.is_some() && !have {
        let hs: Vec<u64> = TREE.with(|t| t.try_borrow().map(|t| t.targets.iter().filter(|t| t.kind == Kind::Button).map(|t| t.handle).collect()).unwrap_or_default());
        // The automation peer reports real screen positions, so each monitor's bar reacts to its own pointer.
        let icons = hs.into_iter().filter_map(|h| { let el: UIElement = at(20, element(h)?.cast())?; let peer = at(21, FrameworkElementAutomationPeer::CreatePeerForElement(&el))?; let r = at(22, peer.GetBoundingRectangle())?; if r.Width <= 4. || r.Width >= 400. { return None; }
            // A render transform, because Windows refuses the newer Scale property on these buttons.
            let s = el.ActualSize().unwrap_or_default(); let tf = at(24, ScaleTransform::new())?; let _ = tf.SetCenterX(s.X as f64 / 2.); let _ = tf.SetCenterY(s.Y as f64 * 0.9); let old = el.RenderTransform().ok(); at(23, el.SetRenderTransform(&tf))?;
            Some(Icon { handle: h, el, tf, old, rect: RECT { left: r.X as i32, top: r.Y as i32, right: (r.X + r.Width) as i32, bottom: (r.Y + r.Height) as i32 }, scale: 1. }) }).collect();
        DOCK.with(|d| { let mut d = d.borrow_mut(); d.icons = icons; d.quiet = 0; });
    }
    if !fast { DOCK.with(|d| d.borrow_mut().fast = true); if let Some(h) = my_window() { unsafe { SetTimer(Some(h), TIMER_DOCK, 10, None); } } }
    let mut list = DOCK.with(|d| std::mem::take(&mut d.borrow_mut().icons)); let mut still = true;
    for i in &mut list {
        let to = match bar { Some(b) if i.rect.left < b.right && i.rect.right > b.left => { let (c, w) = ((i.rect.left + i.rect.right) as f32 / 2., (i.rect.right - i.rect.left).max(1) as f32); let d = ((p.x as f32 - c) / (w * 1.9)).abs().min(1.); 1. + (max - 1.) * 0.5 * (1. + (d * std::f32::consts::PI).cos()) } _ => 1. };
        let s = i.scale + (to - i.scale) * 0.34; let s = if (s - to).abs() < 0.004 { to } else { s }; if s != i.scale { still = false; i.scale = s; if at(25, i.tf.SetScaleX(s as f64).and_then(|_| i.tf.SetScaleY(s as f64))).is_none() { i.put_back(); i.handle = 0; } }
    }
    list.retain(|i| i.handle != 0);
    let done = bar.is_none() && still; let mut list = list; DOCK.with(|d| { let mut d = d.borrow_mut(); if !done && d.on { d.icons = std::mem::take(&mut list); } else { d.fast = false; } }); for i in &list { i.put_back(); }
    if done { if let Some(h) = my_window() { unsafe { SetTimer(Some(h), TIMER_DOCK, 90, None); } } }
}

// ---- tree tracking --------------------------------------------------------------

fn classify(ty: &str, name: &str) -> Option<Kind> {
    let short = ty.rsplit('.').next().unwrap_or(ty);
    if ty == "Taskbar.TaskListButton" || ty == "Taskbar.ExperienceToggleButton" { return Some(Kind::Button); }
    if ty == "SystemTray.ChevronIconView" { return Some(Kind::Arrow); } if ty == "SystemTray.Stack" && name == "ShowDesktopStack" { return Some(Kind::Corner); } if ty == "SystemTray.NotifyIconView" { return Some(Kind::TrayIcon); }
    Some(match (short, name) {
        ("TextBlock", "TimeInnerTextBlock") => Kind::Time, ("TextBlock", "DateInnerTextBlock") => Kind::Date, ("Rectangle", "RunningIndicator") => Kind::Dot, ("Image", "Icon") => Kind::Icon,
        ("Rectangle", "BackgroundFill") => Kind::BarFill,
        ("Rectangle", "BackgroundStroke") => Kind::BarStroke,
        ("Border", "AcrylicBorder") => Kind::StartPanel,
        ("Border", "AcrylicOverlay" | "StartDropShadow" | "RootGridDropShadow" | "DropShadow") => Kind::StartLayer,
        ("Grid", "NotificationCenterGrid" | "CalendarCenterGrid" | "ControlCenterRegion") => Kind::FlyoutPanel,
        ("Border", "OverflowFlyoutBackgroundBorder") => Kind::FlyoutPanel,
        _ => return None,
    })
}
impl Tree {
    fn under_bar(&self, mut h: u64) -> Option<bool> {
        for _ in 0..4 { let (p, bg) = *self.rel.get(&h)?; if bg { return Some(true); } h = p; }
        Some(false)
    }
    fn add(&mut self, h: u64, parent: u64, ty: &str, name: &str) -> bool {
        // The hover-preview pop-up uses the same control; leave that one alone.
        let bg = ty == "Taskbar.TaskbarBackground" && name != "HoverFlyoutBackgroundControl";
        if bg || ty.ends_with(".Grid") { self.rel.insert(h, (parent, bg)); }
        match classify(ty, name) {
            Some(k @ (Kind::BarFill | Kind::BarStroke)) => self.pending.push((h, parent, k)),
            Some(k) => { self.targets.retain(|t| t.handle != h); self.targets.push(Target { handle: h, kind: k, saved: vec![] }); return !k.part() || STYLE.lock().ok().and_then(|s| s.as_ref().map(|s| s.bar != Bar::default())).unwrap_or(false); }
            None if !bg && !ty.ends_with(".Grid") => return false,
            None => {}
        }
        let mut hit = false;
        let pend = std::mem::take(&mut self.pending);
        for (h, p, k) in pend {
            match self.under_bar(p) { Some(true) => { self.targets.retain(|t| t.handle != h); self.targets.push(Target { handle: h, kind: k, saved: vec![] }); hit = true; } _ => self.pending.push((h, p, k)) }
        }
        if self.pending.len() > 256 { self.pending.drain(..128); }
        hit
    }
    fn remove(&mut self, h: u64) { self.rel.remove(&h); self.pending.retain(|p| p.0 != h); self.targets.retain(|t| t.handle != h); }
}

fn on_change(rel: &ParentChildRelation, el: &VisualElement, added: bool) {
    let (h, ty, name) = unsafe { (el.Handle, bstr(el.Type), bstr(el.Name)) };
    TREE.with(|t| {
        let Ok(mut t) = t.try_borrow_mut() else { return };
        if !added { t.remove(h); DOCK.with(|d| if let Ok(mut d) = d.try_borrow_mut() { d.icons.retain(|i| i.handle != h); }); return; }
        if t.hwnd == 0 { t.hwnd = make_window(); }
        if t.add(h, rel.Parent, &ty, &name) && !t.queued {
            t.queued = true;
            unsafe { let _ = PostMessageW(Some(HWND(t.hwnd as _)), WM_APPLY, WPARAM(0), LPARAM(0)); }
        }
    });
}
unsafe fn bstr(p: *const u16) -> String {
    if p.is_null() { return String::new(); }
    let n = (*(p as *const u32).sub(1) / 2) as usize;
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n.min(512)))
}

// ---- message window -------------------------------------------------------------

fn make_window() -> isize {
    unsafe {
        let class = wide(TAP_CLASS);
        let inst = HINSTANCE(MODULE.load(Ordering::Relaxed) as _);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: PCWSTR(class.as_ptr()), ..Default::default() });
        match CreateWindowExW(Default::default(), PCWSTR(class.as_ptr()), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst), None) {
            Ok(h) => { if let Ok(mut w) = WINDOWS.lock() { w.push(h.0 as isize); } h.0 as isize }
            Err(_) => 0,
        }
    }
}
fn broadcast(msg: u32) {
    if let Ok(w) = WINDOWS.lock() { for h in w.iter() { unsafe { let _ = PostMessageW(Some(HWND(*h as _)), msg, WPARAM(0), LPARAM(0)); } } }
}
unsafe extern "system" fn host_exited(_: *mut c_void, _: bool) { WATCHED_PID.store(0, Ordering::SeqCst); broadcast(WM_HOST_GONE); }
fn find_hub() -> Option<HWND> { let c = wide(HUB_CLASS); unsafe { FindWindowW(PCWSTR(c.as_ptr()), None).ok() } }

/// Arrange for Windows' own look to return if the app crashes or is killed.
fn watch_host(hwnd: HWND) {
    let Some(hub) = find_hub() else { return }; // can't see it from this sandbox: nothing reliable to watch
    unsafe {
        let mut pid = 0u32; GetWindowThreadProcessId(hub, Some(&mut pid));
        if pid == 0 || WATCHED_PID.swap(pid, Ordering::SeqCst) == pid { return; }
        if let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let mut wait = HANDLE::default();
            if RegisterWaitForSingleObject(&mut wait, p, Some(host_exited), None, INFINITE, WT_EXECUTEONLYONCE).is_ok() { return; }
        }
        SetTimer(Some(hwnd), TIMER_WATCH, 3000, None);
    }
}
unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let r = guard(None, move || unsafe {
        match m {
            WM_COPYDATA => {
                let c = &*(l.0 as *const COPYDATASTRUCT);
                if c.dwData == COPYDATA_CLOCK && c.cbData <= 2048 && !c.lpData.is_null() { if let Ok(s) = std::str::from_utf8(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize)) { let (a, b) = s.split_once('\n').unwrap_or((s, "")); if let Ok(mut k) = CLOCK.lock() { *k = (a.into(), b.into()); } let _ = PostMessageW(Some(h), WM_TIMER, WPARAM(TIMER_CLOCK), LPARAM(0)); } return Some(1); }
                if c.dwData != COPYDATA_STYLE || c.cbData > 4096 || c.lpData.is_null() { return Some(0); }
                let s = std::str::from_utf8(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize)).ok().and_then(Style::decode);
                let Some(s) = s else { return Some(0) };
                let on = s.taskbar || s.start || s.flyouts || s.dock > 1.01 || s.bar != Bar::default();
                if let Ok(mut st) = STYLE.lock() { *st = Some(s); }
                if on { watch_host(h); }
                broadcast(WM_APPLY);
                Some(1)
            }
            WM_APPLY => { apply_all(); Some(0) }
            WM_HOST_GONE => { if let Ok(mut st) = STYLE.lock() { *st = Some(Style::default()); } let _ = KillTimer(Some(h), TIMER_WATCH); apply_all(); Some(0) }
            WM_TIMER if w.0 == TIMER_CLOCK => { clock_tick(); Some(0) }
            WM_TIMER if w.0 == TIMER_DOCK => { dock_tick(); Some(0) }
            WM_TIMER if w.0 == TIMER_WATCH => { if find_hub().is_none() { WATCHED_PID.store(0, Ordering::SeqCst); broadcast(WM_HOST_GONE); } Some(0) }
            WM_QUERY => Some(if w.0 == 2 { LAST_STEP.load(Ordering::Relaxed) as isize } else if w.0 == 1 { LAST_ERR.load(Ordering::Relaxed) as u32 as isize } else {
                TREE.with(|t| t.try_borrow().map(|t| t.targets.iter().filter(|x| !x.kind.part()).count() as isize | (t.targets.iter().filter(|x| !x.kind.part() && !x.saved.is_empty()).count() as isize) << 16).unwrap_or(0))
            }),
            _ => None,
        }
    });
    match r { Some(v) => LRESULT(v), None => DefWindowProcW(h, m, w, l) }
}

// ---- COM entry points -------------------------------------------------------------

#[implement(IObjectWithSite, IVisualTreeServiceCallback2)]
struct Module_;
impl IObjectWithSite_Impl for Module__Impl {
    fn SetSite(&self, site: Ref<'_, IUnknown>) -> Result<()> {
        let Ok(site) = site.ok() else { return Ok(()) };
        let diag: IXamlDiagnostics = site.cast()?;
        let svc: IVisualTreeService2 = site.cast()?;
        unsafe {
            let mut data: *mut u16 = std::ptr::null_mut();
            if diag.GetInitializationData(&mut data).is_ok() && !data.is_null() {
                let b = BSTR::from_raw(data);
                if let Some(s) = Style::decode(&b.to_string()) { if let Ok(mut st) = STYLE.lock() { *st = Some(s); } }
            }
        }
        if SERVICE.set(Service(svc)).is_err() { return Ok(()); }
        let _ = DIAG.set(Diag(diag));
        let me: IVisualTreeServiceCallback2 = self.to_interface();
        let raw = me.into_raw() as usize;
        // Advising replays the tree on the UI thread, so it must be requested from another one.
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let cb = IVisualTreeServiceCallback2::from_raw(raw as _);
            if let Some(s) = SERVICE.get() { let r = s.0.AdviseVisualTreeChange(cb.as_raw()); if r.is_err() { LAST_ERR.store(r.0, Ordering::Relaxed); } }
            std::mem::forget(cb);
        });
        Ok(())
    }
    fn GetSite(&self, _: *const GUID, out: *mut *mut c_void) -> Result<()> { unsafe { *out = std::ptr::null_mut(); } Err(E_FAIL.into()) }
}
impl IVisualTreeServiceCallback_Impl for Module__Impl {
    unsafe fn OnVisualTreeChange(&self, rel: ParentChildRelation, el: VisualElement, kind: i32) -> HRESULT {
        guard((), std::panic::AssertUnwindSafe(|| on_change(&rel, &el, kind == 0)));
        S_OK
    }
}
impl IVisualTreeServiceCallback2_Impl for Module__Impl {
    unsafe fn OnElementStateChanged(&self, _: u64, _: i32, _: PCWSTR) -> HRESULT { S_OK }
}

#[implement(IClassFactory)]
struct Factory;
impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<'_, IUnknown>, iid: *const GUID, out: *mut *mut c_void) -> Result<()> {
        if !outer.is_null() { return Err(CLASS_E_NOAGGREGATION.into()); }
        let o: IUnknown = Module_.into();
        unsafe { o.query(iid, out).ok() }
    }
    fn LockServer(&self, _: BOOL) -> Result<()> { Ok(()) }
}
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(clsid: *const GUID, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    if *clsid != GUID::from_u128(TAP_CLSID) { return CLASS_E_CLASSNOTAVAILABLE; }
    let f: IUnknown = Factory.into();
    f.query(iid, out)
}
#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT { S_FALSE }
#[no_mangle]
pub unsafe extern "system" fn DllMain(m: HINSTANCE, reason: u32, _: *mut c_void) -> BOOL {
    if reason == DLL_PROCESS_ATTACH { MODULE.store(m.0 as isize, Ordering::Relaxed); let _ = DisableThreadLibraryCalls(m.into()); std::panic::set_hook(Box::new(|_| {})); }
    TRUE
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn finds_bar_in_any_order() {
        for order in [[0, 1, 2], [2, 1, 0], [1, 2, 0]] {
            let mut t = Tree::default();
            let mut hit = false;
            for i in order { hit |= match i { 0 => t.add(1, 9, "Taskbar.TaskbarBackground", ""), 1 => t.add(2, 1, "Windows.UI.Xaml.Controls.Grid", ""), _ => t.add(3, 2, "Windows.UI.Xaml.Shapes.Rectangle", "BackgroundFill") }; }
            assert!(hit); assert_eq!(t.targets.len(), 1);
            t.remove(3); assert!(t.targets.is_empty());
        }
    }
    #[test] fn leaves_previews_alone() {
        let mut t = Tree::default();
        t.add(1, 9, "Taskbar.TaskbarBackground", "HoverFlyoutBackgroundControl"); t.add(2, 1, "Windows.UI.Xaml.Controls.Grid", ""); t.add(3, 2, "Windows.UI.Xaml.Shapes.Rectangle", "BackgroundFill");
        assert!(t.targets.is_empty());
    }
}
