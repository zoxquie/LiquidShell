//! Integration with the real Windows shell: finding taskbars, loading the shell module,
//! sending it styles, measuring the bar, and the one registry value this app can change.
use crate::util::*;
use ls_core::{config::*, material::{Material, Surface, P}, protocol::*};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::{Arc, Mutex}};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, Security::{Authorization::*, *}, System::{Com::*, DataExchange::COPYDATASTRUCT, Diagnostics::ToolHelp::*, LibraryLoader::*, Registry::*, Threading::*}, UI::{Accessibility::*, WindowsAndMessaging::*}}};

pub const WM_INJECTED: u32 = WM_APP + 42;
pub const WM_LAYOUT: u32 = WM_APP + 43;
static TAP: &[u8] = include_bytes!(env!("TAP_DLL"));

// ---- processes -------------------------------------------------------------------
const START: &str = "startmenuexperiencehost.exe";
const FLYOUTS: [&str; 2] = ["shellexperiencehost.exe", "shellhost.exe"];
/// (pid, lower-case name) for the shell processes this app may style, in this session only.
pub fn shell_processes() -> Vec<(u32, String)> {
    let mut v = vec![]; let (mut mine, mut s) = (0, 0);
    unsafe {
        let _ = windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(GetCurrentProcessId(), &mut mine);
        let Ok(h) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v }; let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(h, &mut e); while ok.is_ok() { let n = from_wide(&e.szExeFile).to_lowercase(); if (n == START || FLYOUTS.contains(&n.as_str())) && windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(e.th32ProcessID, &mut s).is_ok() && s == mine { v.push((e.th32ProcessID, n)); } ok = Process32NextW(h, &mut e); } let _ = CloseHandle(h);
    } v
}
/// Other programs known to restyle the taskbar or Start; two at once draw over each other.
pub fn rivals() -> Vec<String> {
    const KNOWN: [(&str, &str); 9] = [("translucenttb.exe", "TranslucentTB"), ("roundedtb.exe", "RoundedTB"), ("winglass.exe", "WinGlass"), ("windhawk.exe", "Windhawk"), ("glassline.exe", "Glassline"), ("taskbarx.exe", "TaskbarX"), ("taskbarxi.exe", "TaskbarXI"), ("startallbackcfg.exe", "StartAllBack"), ("start11_64.exe", "Start11")];
    let mut v: Vec<String> = vec![];
    unsafe { if let Ok(h) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) { let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() }; let mut ok = Process32FirstW(h, &mut e); while ok.is_ok() { let n = from_wide(&e.szExeFile).to_lowercase(); if let Some(k) = KNOWN.iter().find(|k| k.0 == n) { if !v.iter().any(|x| x == k.1) { v.push(k.1.into()); } } ok = Process32NextW(h, &mut e); } let _ = CloseHandle(h); }
        // A clipped taskbar window is a sure sign of a shaping tool, whatever it is called.
        if v.is_empty() && trays().iter().any(|t| { let r = CreateRectRgn(0, 0, 0, 0); let k = GetWindowRgn(*t, r); let _ = DeleteObject(r.into()); k != RGN_ERROR }) { v.push("Another program".into()); } } v
}
pub fn trays() -> Vec<HWND> {
    let mut v = vec![]; unsafe { if let Ok(h) = FindWindowW(w!("Shell_TrayWnd"), None) { v.push(h); } let mut p = None; while let Ok(h) = FindWindowExW(None, p, w!("Shell_SecondaryTrayWnd"), None) { v.push(h); p = Some(h); } } v
}
pub fn pid_of(h: HWND) -> u32 { let mut p = 0; unsafe { GetWindowThreadProcessId(h, Some(&mut p)); } p }
/// Does this Windows version draw its taskbar with XAML?
pub fn build_number() -> (u32, u32) { let k = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"; (reg_str(HKEY_LOCAL_MACHINE, k, "CurrentBuildNumber").and_then(|s| s.parse().ok()).unwrap_or(0), reg_dword(HKEY_LOCAL_MACHINE, k, "UBR").unwrap_or(0)) }
pub const MIN_BUILD: u32 = 22621;

// ---- module loading ----------------------------------------------------------------
fn tap_path() -> std::result::Result<std::path::PathBuf, String> {
    // The name carries a content hash, so an update never collides with a copy still loaded in Explorer.
    let h = TAP.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)); let p = local_dir().join("module").join(format!("shell-{h:016x}.dll"));
    if std::fs::metadata(&p).map(|m| m.len() != TAP.len() as u64).unwrap_or(true) { ls_core::store::write_atomic(&p, TAP).map_err(|e| format!("couldn't write the shell module: {e}"))?; }
    // Start and the flyouts run sandboxed and need explicit read access to this one file.
    unsafe {
        let mut sd = PSECURITY_DESCRIPTOR::default(); let (mut dacl, mut a, mut b) = (std::ptr::null_mut(), BOOL(0), BOOL(0));
        ConvertStringSecurityDescriptorToSecurityDescriptorW(w!("D:(A;;0x1200a9;;;S-1-15-2-1)(A;;0x1200a9;;;S-1-15-2-2)(A;;0x1200a9;;;BU)(A;;FA;;;OW)(A;;FA;;;SY)(A;;FA;;;BA)"), SDDL_REVISION_1, &mut sd, None).map_err(|e| e.message())?;
        let _ = GetSecurityDescriptorDacl(sd, &mut a, &mut dacl, &mut b); let w = wide(&p.display().to_string());
        let r = SetNamedSecurityInfoW(PCWSTR(w.as_ptr()), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, None, None, Some(dacl), None); let _ = LocalFree(Some(HLOCAL(sd.0))); if r.is_err() { log(&format!("module permissions: {r:?}")); }
    }
    if let Ok(d) = std::fs::read_dir(p.parent().unwrap()) { for f in d.flatten() { if f.path() != p { let _ = std::fs::remove_file(f.path()); } } }
    Ok(p)
}
type Ixde = unsafe extern "system" fn(PCWSTR, u32, PCWSTR, PCWSTR, GUID, PCWSTR) -> HRESULT;
unsafe fn inject(pid: u32, style: &str, p: std::result::Result<std::path::PathBuf, String>) -> std::result::Result<(), String> {
    let p = p?; let lib = LoadLibraryExW(w!("Windows.UI.Xaml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).map_err(|e| format!("this Windows has no system XAML ({:08X})", e.code().0))?;
    let r = (|| { let f: Ixde = std::mem::transmute(GetProcAddress(lib, s!("InitializeXamlDiagnosticsEx")).ok_or("XAML diagnostics isn't available on this Windows")?);
        let (dll, init) = (wide(&p.display().to_string()), wide(style)); let mut hr = E_FAIL;
        // Another tool may already hold a connection name, so walk to the first free one.
        for i in 1..=32 { let n = wide(&format!("VisualDiagConnection{i}")); hr = f(PCWSTR(n.as_ptr()), pid, w!(""), PCWSTR(dll.as_ptr()), GUID::from_u128(TAP_CLSID), PCWSTR(init.as_ptr())); if hr != HRESULT::from_win32(ERROR_NOT_FOUND.0) { break; } }
        if hr.is_ok() { Ok(()) } else { Err(match hr.0 as u32 { 0x80070005 => "Windows denied access".to_string(), 0x80070490 => "its interface isn't ready yet".into(), 0x800711C7 | 0x800704EC => "blocked by Smart App Control or an administrator policy".into(), c => format!("Windows returned {c:08X}: {}", hr.message()) }) } })();
    let _ = FreeLibrary(lib); r
}
pub fn module_windows() -> Vec<(HWND, u32)> { let c = wide(TAP_CLASS); let mut v = vec![]; let mut p = None; unsafe { while let Ok(h) = FindWindowExW(Some(HWND_MESSAGE), p, PCWSTR(c.as_ptr()), None) { v.push((h, pid_of(h))); p = Some(h); if v.len() > 64 { break; } } } v }
fn ask(h: HWND, w: usize) -> u32 { let mut r = 0usize; unsafe { SendMessageTimeoutW(h, WM_APP + 2, WPARAM(w), LPARAM(0), SMTO_ABORTIFHUNG, 300, Some(&mut r)); } r as u32 }
/// (elements found, elements styled, last error) across a process.
pub fn module_step(pid: u32) -> u32 { module_windows().iter().filter(|w| w.1 == pid).map(|w| ask(w.0, 2)).max().unwrap_or(0) }
pub fn module_status(pid: u32) -> (u32, u32, u32) { module_windows().iter().filter(|w| w.1 == pid).fold((0, 0, 0), |a, w| { let s = ask(w.0, 0); (a.0 + (s & 0xffff), a.1 + (s >> 16), ask(w.0, 1)) }) }

#[derive(Clone, PartialEq, Debug)] pub enum Link { Loading, Ready, Failed(String) }
pub struct Shell { hub: isize, pub links: Arc<Mutex<HashMap<u32, (Link, u32)>>>, sent: String, pub style: Style, pub layout: Arc<Mutex<HashMap<isize, Vec<(i32, i32)>>>>, measuring: Arc<std::sync::atomic::AtomicBool> }

fn brush(m: &Material, body: ls_core::color::Rgb) -> Brush {
    let base = body.mix(m.tint, m.n(P::TintIntensity)); let o = m.n(P::Opacity).max(m.n(P::TintIntensity) * 0.6);
    let f = |c: ls_core::color::Rgb, a: f32| format!("#{:02X}{:02X}{:02X}{:02X}", (a.clamp(0., 1.) * 255.) as u8, c.0, c.1, c.2);
    Brush { tint: f(base, 1.), tint_opacity: o, luminosity: (o * 0.9 + 0.05).min(1.), border: f(m.border, m.n(P::BorderOpacity)), border_width: m.g(P::BorderWidth), radius: m.g(P::Radius), solid: !transparency_on() }
}
impl Shell {
    pub fn new(hub: HWND) -> Shell { Shell { hub: hub.0 as isize, links: Default::default(), sent: String::new(), style: Style::default(), layout: Default::default(), measuring: Default::default() } }
    pub fn style_for(p: &Profile, on: bool, q: u8, dark: bool, body: ls_core::color::Rgb) -> Style {
        Style { taskbar: on && p.taskbar.enabled, start: on && p.start_enabled, flyouts: on && p.flyouts_enabled, start_brush: brush(&p.effective(Surface::Start, q, dark), body), flyout_brush: brush(&p.effective(Surface::Flyouts, q, dark), body), dock: 1., bar: Default::default() }
    }
    /// Makes Windows match `s`: loads the module where it is missing and updates it everywhere else.
    pub fn apply(&mut self, s: Style, force: bool) {
        let e = s.encode(); let changed = e != self.sent; self.style = s; self.sent = e;
        let have = module_windows(); if changed || force { for (h, _) in &have { send(*h, &self.sent, HWND(self.hub as _)); } }
        if build_number().0 < MIN_BUILD { return; }
        let mut want: Vec<u32> = vec![]; if self.style.taskbar || self.style.flyouts { if let Some(t) = trays().first() { want.push(pid_of(*t)); } }
        for (pid, n) in shell_processes() { if (n == START && self.style.start) || (n != START && self.style.flyouts) { want.push(pid); } }
        let mut file = None; let Ok(mut l) = self.links.lock() else { return }; l.retain(|p, _| want.contains(p) || have.iter().any(|h| h.1 == *p));
        for pid in want {
            if have.iter().any(|h| h.1 == pid) { l.insert(pid, (Link::Ready, 0)); continue; }
            let tries = match l.get(&pid) { Some((Link::Loading, _)) => continue, Some((Link::Ready, _)) => continue, Some((Link::Failed(_), n)) if *n >= 4 && !force => continue, Some((_, n)) if force => { let _ = n; 0 } Some((_, n)) => *n, None => 0 };
            l.insert(pid, (Link::Loading, tries + 1)); let (hub, st, links) = (self.hub, self.sent.clone(), self.links.clone()); let path = file.get_or_insert_with(tap_path).clone();
            std::thread::spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED); if tries > 0 { std::thread::sleep(std::time::Duration::from_millis(1500 << tries.min(4))); }
                let r = inject(pid, &st, path); if let Err(e) = &r { log(&format!("shell module, process {pid}: {e}")); } else { log(&format!("shell module loaded into process {pid}")); }
                if let Ok(mut l) = links.lock() { l.insert(pid, (match r { Ok(()) => Link::Ready, Err(e) => Link::Failed(e) }, tries + 1)); } let _ = PostMessageW(Some(HWND(hub as _)), WM_INJECTED, WPARAM(pid as usize), LPARAM(0));
            });
        }
    }
    /// Puts Windows' own look back everywhere the module is loaded.
    pub fn restore(&mut self) { self.style = Style::default(); self.sent = self.style.encode(); for (h, _) in module_windows() { send(h, &self.sent, HWND(self.hub as _)); } }
    pub fn failure(&self) -> Option<String> { self.links.lock().ok()?.values().find_map(|l| match &l.0 { Link::Failed(e) => Some(e.clone()), _ => None }) }
    /// Reads where the taskbar's buttons are (through UI Automation, off the UI thread) for the pill shape.
    pub fn measure(&self) {
        use std::sync::atomic::Ordering::*; if self.measuring.swap(true, SeqCst) { return; } let (hub, out, busy) = (self.hub, self.layout.clone(), self.measuring.clone());
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let mut m = HashMap::new();
            if let Ok(a) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) { for t in trays() { if let Ok(v) = extents(&a, t) { m.insert(t.0 as isize, v); } } }
            let ch = out.lock().map(|mut o| { let c = *o != m; *o = m; c }).unwrap_or(false); busy.store(false, SeqCst); if ch { let _ = PostMessageW(Some(HWND(hub as _)), WM_LAYOUT, WPARAM(0), LPARAM(0)); }
        });
    }
}
fn send(h: HWND, s: &str, hub: HWND) { let c = COPYDATASTRUCT { dwData: COPYDATA_STYLE, cbData: s.len() as u32, lpData: s.as_ptr() as _ }; unsafe { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(hub.0 as usize), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 800, None); } }
unsafe fn extents(a: &IUIAutomation, tray: HWND) -> Result<Vec<(i32, i32)>> {
    let rq = a.CreateCacheRequest()?; rq.AddProperty(UIA_BoundingRectanglePropertyId)?; let c = a.CreatePropertyCondition(UIA_ControlTypePropertyId, &windows::Win32::System::Variant::VARIANT::from(UIA_ButtonControlTypeId.0))?;
    let l = a.ElementFromHandle(tray)?.FindAllBuildCache(TreeScope_Descendants, &c, &rq)?; let mut v = vec![]; let t = window_rect(tray);
    for i in 0..l.Length()? { let r = l.GetElement(i)?.CachedBoundingRectangle()?; if r.right > r.left && r.left >= t.left && r.right <= t.right && r.right - r.left < (t.right - t.left) * 2 / 3 { v.push((r.left, r.right)); } } Ok(v)
}
/// Groups buttons that sit close together into one pill each.
pub fn cluster(mut v: Vec<(i32, i32)>, gap: i32) -> Vec<(i32, i32)> { v.sort(); let mut o: Vec<(i32, i32)> = vec![]; for (a, b) in v { match o.last_mut() { Some(l) if a - l.1 <= gap => l.1 = l.1.max(b), _ => o.push((a, b)) } } o }

// ---- other windows --------------------------------------------------------------------
#[derive(Default, Clone, PartialEq, Debug)] pub struct Screen { pub maximized: Vec<isize>, pub fullscreen: Vec<isize>, pub any_fullscreen: bool }
pub fn survey(mine: u32) -> Screen {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let (s, mine) = &mut *(l.0 as *mut (Screen, u32)); if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || pid_of(h) == *mine { return TRUE; }
        let mut c = 0u32; let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut _ as _, 4); if c != 0 { return TRUE; } let m = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize;
        if IsZoomed(h).as_bool() { if !s.maximized.contains(&m) { s.maximized.push(m); } } TRUE
    }
    let mut d = (Screen::default(), mine);
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut d as *mut _ as isize)); let f = GetForegroundWindow();
        if !f.is_invalid() && pid_of(f) != mine && !["Progman", "WorkerW", "Shell_TrayWnd", "XamlExplorerHostIslandWindow", "Windows.UI.Core.CoreWindow"].contains(&class_name(f).as_str()) {
            let mon = MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST); let (r, m) = (window_rect(f), monitor_info(mon).rcMonitor); let style = GetWindowLongPtrW(f, GWL_STYLE) as u32;
            if r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom && (style & WS_CAPTION.0 != WS_CAPTION.0 || !IsZoomed(f).as_bool()) { d.0.fullscreen.push(mon.0 as isize); d.0.any_fullscreen = true; }
        }
        if let Ok(q) = windows::Win32::UI::Shell::SHQueryUserNotificationState() { if q == windows::Win32::UI::Shell::QUNS_RUNNING_D3D_FULL_SCREEN { d.0.any_fullscreen = true; } }
    } d.0.maximized.sort(); d.0
}

// ---- registry and recovery ---------------------------------------------------------------
pub fn reg_dword(k: HKEY, p: &str, n: &str) -> Option<u32> { let (p, n) = (wide(p), wide(n)); let (mut v, mut s) = (0u32, 4u32); unsafe { RegGetValueW(k, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut s)).is_ok().then_some(v) } }
pub fn reg_str(k: HKEY, p: &str, n: &str) -> Option<String> { let (p, n) = (wide(p), wide(n)); let mut b = [0u16; 1024]; let mut s = 2048; unsafe { RegGetValueW(k, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut s)).is_ok().then(|| from_wide(&b)) } }
pub fn reg_bytes(k: HKEY, p: &str, n: &str) -> Option<Vec<u8>> { let (p, n) = (wide(p), wide(n)); let mut b = vec![0u8; 4096]; let mut s = 4096u32; unsafe { RegGetValueW(k, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut s)).ok().ok()?; } b.truncate(s as usize); Some(b) }
fn reg_set(p: &str, n: &str, v: Option<u32>) -> bool { let (p, n) = (wide(p), wide(n)); unsafe { match v { Some(v) => RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()), REG_DWORD.0, Some(&v as *const _ as _), 4).is_ok(), None => RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr())).is_ok() } } }
const ADV: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced"; const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[derive(Serialize, Deserialize, Default, Clone)] #[serde(default)]
pub struct Recovery { /// Set while running; still set at the next start means the last run ended badly.
    pub running: bool, pub bad_starts: u32, /// Taskbar alignment before this app first changed it (None inside = value was absent).
    pub taskbar_al: Option<Option<u32>>, /// Whether the taskbar was set to auto-hide before this app changed it.
    pub autohide: Option<bool>, /// Windows switches this app changed, with what was there before (None = nothing).
    pub tweaks: std::collections::BTreeMap<String, Option<String>>, /// The wallpaper from before this app painted one
    pub wallpaper: Option<String> }
pub fn wall_path() -> String { unsafe { let mut b = [0u16; 520]; let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, 520, Some(b.as_mut_ptr() as _), Default::default()); from_wide(&b) } }
pub fn set_wall(p: &str) -> Result<()> { unsafe { let w = wide(p); SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(w.as_ptr() as _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) } }
pub fn undo_wall() -> bool { let mut r = recovery(); let Some(p) = r.wallpaper.take() else { return false }; if !p.is_empty() && !std::path::Path::new(&p).exists() { log("the earlier wallpaper file is gone"); } if set_wall(&p).is_err() { return false; } save_recovery(&r); let _ = std::fs::remove_dir_all(local_dir().join("wallpapers")); true }
pub fn recovery_path() -> std::path::PathBuf { local_dir().join("recovery.json") }
pub fn recovery() -> Recovery { ls_core::store::load_json(&recovery_path()) }
pub fn save_recovery(r: &Recovery) -> bool { ls_core::store::save_json(&recovery_path(), r).is_ok() }
fn poke_taskbar() { unsafe { let w = w!("TraySettings"); SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w.0 as isize), SMTO_ABORTIFHUNG, 200, None); } }
pub fn set_align(a: Align) {
    let want = match a { Align::Unchanged => return undo_align(), Align::Left => 0, Align::Center => 1 }; let now = reg_dword(HKEY_CURRENT_USER, ADV, "TaskbarAl"); if now == Some(want) { return; }
    let mut r = recovery(); if r.taskbar_al.is_none() { r.taskbar_al = Some(now); if !save_recovery(&r) { log("alignment left unchanged: the restore record could not be written"); return; } } reg_set(ADV, "TaskbarAl", Some(want)); poke_taskbar();
}
pub fn undo_align() { let mut r = recovery(); if let Some(v) = r.taskbar_al.take() { reg_set(ADV, "TaskbarAl", v); poke_taskbar(); save_recovery(&r); } }
fn appbar() -> windows::Win32::UI::Shell::APPBARDATA { windows::Win32::UI::Shell::APPBARDATA { cbSize: size_of::<windows::Win32::UI::Shell::APPBARDATA>() as u32, hWnd: trays().first().copied().unwrap_or_default(), ..Default::default() } }
pub fn autohide() -> bool { if std::env::var_os("LS_FORCE").is_some() { return false; } unsafe { windows::Win32::UI::Shell::SHAppBarMessage(windows::Win32::UI::Shell::ABM_GETSTATE, &mut appbar()) as u32 & windows::Win32::UI::Shell::ABS_AUTOHIDE != 0 } }
fn set_autohide(on: bool) { let mut d = appbar(); d.lParam = LPARAM((if on { windows::Win32::UI::Shell::ABS_AUTOHIDE } else { windows::Win32::UI::Shell::ABS_ALWAYSONTOP }) as isize); unsafe { windows::Win32::UI::Shell::SHAppBarMessage(windows::Win32::UI::Shell::ABM_SETSTATE, &mut d); } }
pub fn toggle_autohide() { let now = autohide(); let mut r = recovery(); if r.autohide.is_none() { r.autohide = Some(now); if !save_recovery(&r) { return; } } set_autohide(!now); }
pub fn undo_autohide() { let mut r = recovery(); if let Some(v) = r.autohide.take() { if autohide() != v { set_autohide(v); } save_recovery(&r); } }
/// Windows Terminal reads "fragment" files from other programs, so its own settings file is never touched.
pub fn terminal(on: bool, p: &Profile) -> String {
    let d = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("Microsoft\\Windows Terminal\\Fragments").join(ls_core::brand::ID); if !on { let _ = std::fs::remove_dir_all(&d); return String::new(); }
    let m = p.material(Surface::Menus); let o = (m.g(P::Opacity) as u32).clamp(20, 95); let l: Vec<_> = ["{61c54bbd-c2c6-5271-96e7-009a87ff44bf}", "{0caa0dad-35be-5f56-a8ff-afceeeaa6101}", "{574e775e-4f2a-5b96-ac1e-a2962a402336}"].iter().map(|g| serde_json::json!({"updates": g, "useAcrylic": true, "opacity": o})).collect();
    match ls_core::store::write_atomic(&d.join("glass.json"), serde_json::json!({"profiles": l}).to_string().as_bytes()) { Ok(()) => "On. Close every Terminal window and open it again to see it.".into(), Err(e) => format!("Couldn't write the Terminal file: {e}") }
}
fn tweak_get(t: &ls_core::tweak::Tweak) -> Option<String> { match t.on { ls_core::tweak::Val::Num(_) => reg_dword(HKEY_CURRENT_USER, t.key, t.name).map(|v| v.to_string()), ls_core::tweak::Val::Text(_) => reg_str(HKEY_CURRENT_USER, t.key, t.name) } }
fn tweak_put(t: &ls_core::tweak::Tweak, v: Option<&str>) -> bool {
    let menu = t.id == "oldmenu"; let (k, n) = (wide(t.key), wide(t.name)); unsafe { match (v, t.on) {
        (None, _) if menu => { let p = wide(t.key.rsplit_once('\\').unwrap().0); let r = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr())); r.is_ok() || r == ERROR_FILE_NOT_FOUND }
        (None, _) => { let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(n.as_ptr())); r.is_ok() || r == ERROR_FILE_NOT_FOUND }
        (Some(v), ls_core::tweak::Val::Num(_)) => reg_set(t.key, t.name, v.parse().ok()), (Some(v), _) => { let d = wide(v); RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), if menu { PCWSTR::null() } else { PCWSTR(n.as_ptr()) }, REG_SZ.0, Some(d.as_ptr() as _), (d.len() * 2) as u32).is_ok() } } }
}
pub fn tweak_on(t: &ls_core::tweak::Tweak) -> bool { match t.on { ls_core::tweak::Val::Num(n) => tweak_get(t) == Some(n.to_string()), ls_core::tweak::Val::Text(x) => tweak_get(t).as_deref() == Some(x) } }
/// Switches one of Windows' own settings, recording what was there first.
pub fn tweak(t: &ls_core::tweak::Tweak, on: bool) -> bool {
    use ls_core::tweak::Val; let mut r = recovery(); let old = tweak_get(t); if on && !r.tweaks.contains_key(t.id) { r.tweaks.insert(t.id.into(), old.clone()); if !save_recovery(&r) { return false; } }
    let s = |v: Val| match v { Val::Num(n) => n.to_string(), Val::Text(x) => x.to_string() }; let ok = if on { tweak_put(t, Some(&s(t.on))) } else { let offv = s(t.off); match r.tweaks.remove(t.id) { Some(v) if v.as_deref() != Some(&s(t.on)) => { let k = tweak_put(t, v.as_deref()); save_recovery(&r); k } _ => { let ok = tweak_put(t, if t.id == "oldmenu" { None } else { Some(offv.as_str()) }); save_recovery(&r); ok } } }; tell_shell(); ok
}
pub fn undo_tweaks() -> usize { let mut r = recovery(); let l = std::mem::take(&mut r.tweaks); let n = l.len(); if n == 0 { return 0; } let mut keep = std::collections::BTreeMap::new(); for (id, v) in l { if let Some(t) = ls_core::tweak::get(&id) { if !tweak_put(t, v.as_deref()) { keep.insert(id, v); } } } r.tweaks = keep; save_recovery(&r); tell_shell(); n }
fn tell_shell() { unsafe { for a in ["TraySettings", "ImmersiveColorSet"] { let w = wide(a); let _ = SendNotifyMessageW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w.as_ptr() as isize)); std::thread::sleep(std::time::Duration::from_millis(5)); } windows::Win32::UI::Shell::SHChangeNotify(windows::Win32::UI::Shell::SHCNE_ASSOCCHANGED, windows::Win32::UI::Shell::SHCNF_IDLIST, None, None); } }
/// Windows starts its shell again by itself.
pub fn restart_explorer() -> bool { unsafe { let Some(t) = trays().first().copied() else { return false }; let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid_of(t)) else { return false }; let ok = TerminateProcess(p, 1).is_ok(); let _ = CloseHandle(p); ok } }
pub fn dark_mode(on: bool) { let k = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"; for n in ["AppsUseLightTheme", "SystemUsesLightTheme"] { reg_set(k, n, Some(!on as u32)); } tell_shell(); }
/// Sends the two clock lines to the module in Explorer.
pub fn send_clock(a: &str, b: &str) { let s = format!("{a}\n{b}"); let c = COPYDATASTRUCT { dwData: ls_core::protocol::COPYDATA_CLOCK, cbData: s.len() as u32, lpData: s.as_ptr() as _ }; let bar = trays().first().map(|t| pid_of(*t)).unwrap_or(0); for (h, p) in module_windows() { if p == bar { unsafe { SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 200, None); } } } }
pub fn autostart() -> bool { reg_str(HKEY_CURRENT_USER, RUN, ls_core::brand::ID).is_some() }
pub fn set_autostart(on: bool) { unsafe { let (p, n) = (wide(RUN), wide(ls_core::brand::ID)); if on { let Ok(e) = std::env::current_exe() else { return }; let v = wide(&format!("\"{}\" --tray", e.display())); let _ = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr()), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2); } else { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(p.as_ptr()), PCWSTR(n.as_ptr())); } } }
pub fn apps_dark() -> bool { reg_dword(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme") == Some(0) }
pub fn system_dark() -> bool { reg_dword(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "SystemUsesLightTheme") != Some(1) }
pub fn transparency_on() -> bool { reg_dword(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "EnableTransparency") != Some(0) }
pub fn windows_accent() -> Option<ls_core::color::Rgb> { reg_dword(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\DWM", "AccentColor").map(|c| ls_core::color::Rgb(c as u8, (c >> 8) as u8, (c >> 16) as u8)) }
#[cfg(test)] mod t { #[test] fn pills() { assert_eq!(super::cluster(vec![(100, 140), (145, 185), (900, 940), (0, 40)], 20), [(0, 40), (100, 185), (900, 940)]); } }
