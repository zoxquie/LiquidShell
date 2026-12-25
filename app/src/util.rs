use std::{io::Write, path::PathBuf, sync::Mutex};
use windows::{core::*, Win32::{Foundation::*, Graphics::Gdi::*, System::{Com::CoTaskMemFree, SystemInformation::GetLocalTime}, UI::{HiDpi::*, WindowsAndMessaging::*}}};

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub fn from_wide(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]) }
pub unsafe fn take_pwstr(p: PWSTR) -> String { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }
pub fn hash_str(s: &str) -> u64 { s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) }
/// Settings, notes and logs all live here; LS_DATA redirects it for tests and portable use.
pub fn local_dir() -> PathBuf {
    if let Ok(p) = std::env::var("LS_DATA") { return p.into(); }
    // Portable mode: a file called portable.txt next to the program keeps everything beside it.
    static PORTABLE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    if let Some(p) = PORTABLE.get_or_init(|| std::env::current_exe().ok().and_then(|e| { let d = e.parent()?; d.join("portable.txt").exists().then(|| d.join("data")) })) { return p.clone(); }
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join(ls_core::brand::ID)
}
static LOG: Mutex<()> = Mutex::new(());
const LOG_MAX: u64 = 256 * 1024;
/// Appends to a log that is capped at two files of 256 KB.
pub fn log(s: &str) {
    let _g = LOG.lock(); let d = local_dir(); let p = d.join("log.txt"); let _ = std::fs::create_dir_all(&d);
    if std::fs::metadata(&p).map(|m| m.len() > LOG_MAX).unwrap_or(false) { let _ = std::fs::rename(&p, d.join("log.old.txt")); }
    let t = unsafe { GetLocalTime() };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, s); }
}
pub fn unix_now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }
pub fn monitor_info(m: HMONITOR) -> MONITORINFO { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; unsafe { let _ = GetMonitorInfoW(m, &mut i); } i }
pub fn monitor_name(m: HMONITOR) -> String { let mut i = MONITORINFOEXW::default(); i.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32; unsafe { let _ = GetMonitorInfoW(m, &mut i.monitorInfo); } from_wide(&i.szDevice) }
pub fn monitor_scale(m: HMONITOR) -> f32 { let (mut x, mut y) = (96, 96); unsafe { let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y); } x as f32 / 96. }
pub fn virtual_screen() -> RECT { unsafe { let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN)); RECT { left: x, top: y, right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN), bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN) } } }
pub fn window_rect(h: HWND) -> RECT { let mut r = RECT::default(); unsafe { let _ = GetWindowRect(h, &mut r); } r }
pub fn class_name(h: HWND) -> String { let mut b = [0u16; 128]; let n = unsafe { GetClassNameW(h, &mut b) }; String::from_utf16_lossy(&b[..n as usize]) }
/// Seconds since 1970 with a fraction, for timers.
pub fn now_f() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.) }
pub fn hms(s: f64) -> String { let s = s.max(0.) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
