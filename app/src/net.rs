//! HTTPS through Windows, and the update check.
use crate::util::*;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use windows::{core::*, Win32::Networking::WinHttp::*};
type Res<T> = std::result::Result<T, String>;
struct H(*mut std::ffi::c_void); impl Drop for H { fn drop(&mut self) { if !self.0.is_null() { unsafe { let _ = WinHttpCloseHandle(self.0); } } } }
/// HTTPS only, with Windows' own certificate checks and proxy settings.
pub fn https(host: &str, method: &str, path: &str, bearer: Option<&str>, form: Option<&str>) -> Res<Value> {
    let (code, out) = raw(host, method, path, bearer, form, 8 << 20)?;
    let v: Value = serde_json::from_slice(&out).unwrap_or(Value::Null); if code == 200 { return Ok(v); } if host == "api.github.com" { return Err(match code { 404 => "No version has been published yet.".into(), 403 | 429 => "GitHub is limiting requests. Try again in an hour.".to_string(), _ => format!("GitHub answered {code}. Try again later.") }); }
    let e = v["error_description"].as_str().or(v["error"]["message"].as_str()).or(v["error"].as_str()).unwrap_or("no details"); Err(if code == 401 || e.contains("invalid_grant") || v["error"] == "invalid_grant" { "AUTH".into() } else { format!("{host} answered {code}: {e}") })
}
pub fn raw(host: &str, method: &str, path: &str, bearer: Option<&str>, form: Option<&str>, max: usize) -> Res<(u32, Vec<u8>)> {
    unsafe {
        let off = |w: &str| format!("Couldn't reach the internet ({w})."); let agent = HSTRING::from(ls_core::brand::NAME);
        let s = H(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0)); if s.0.is_null() { return Err(off("start")); } let _ = WinHttpSetTimeouts(s.0, 8000, 8000, 12000, 15000);
        let c = H(WinHttpConnect(s.0, &HSTRING::from(host), 443, 0)); if c.0.is_null() { return Err(off("connect")); }
        let r = H(WinHttpOpenRequest(c.0, &HSTRING::from(method), &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE)); if r.0.is_null() { return Err(off("request")); }
        let mut h = format!("User-Agent: {}\r\n", ls_core::brand::ID); if let Some(b) = bearer { h += &format!("Authorization: Bearer {b}\r\n"); } if form.is_some() { h += "Content-Type: application/x-www-form-urlencoded\r\n"; } let hw: Vec<u16> = h.encode_utf16().collect();
        let b = form.unwrap_or("").as_bytes(); WinHttpSendRequest(r.0, if hw.is_empty() { None } else { Some(&hw) }, if b.is_empty() { None } else { Some(b.as_ptr() as _) }, b.len() as u32, b.len() as u32, 0).map_err(|e| off(&format!("{:X}", e.code().0)))?; WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(|e| off(&format!("{:X}", e.code().0)))?;
        let (mut code, mut n) = (0u32, 4u32); let _ = WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut());
        let mut out = vec![]; loop { let mut b = [0u8; 16384]; let mut n = 0; WinHttpReadData(r.0, b.as_mut_ptr() as _, 16384, &mut n).map_err(|_| off("read"))?; if n == 0 || out.len() > max { break; } out.extend(&b[..n as usize]); }
        Ok((code, out))
    }
}

/// Updates work like this: look 10 seconds after start and every six hours, download the installer quietly, check it, then offer
/// "Restart to update". Without a click it goes in the next time the app starts.
#[derive(Clone, Default, Debug)] pub struct Update { pub busy: bool, pub failed: bool, pub note: String, pub version: String, /// What the release says is new
    pub news: String, pub file: Option<std::path::PathBuf>, found: Option<Found> }
impl Update { pub fn ready(&self) -> bool { self.file.is_some() } }
use ls_core::{brand, update::{self, Found}};
pub fn newer(a: &str, b: &str) -> bool { update::version_in(a) > update::version_in(b) }
fn split(u: &str) -> Res<(String, String)> { let r = u.strip_prefix("https://").ok_or("The update address isn't secure.")?; let (h, p) = r.split_once('/').ok_or("The update address is incomplete.")?; if h != "github.com" && h != "api.github.com" && !h.ends_with(".githubusercontent.com") { return Err("The update isn't hosted on GitHub.".into()); } Ok((h.into(), format!("/{p}"))) }
/// Only a copy put there by the installer can be replaced by it. Portable copies get a link instead.
pub fn installed() -> bool { std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("Uninstall.exe").exists())).unwrap_or(false) }
fn spot(n: &str) -> std::path::PathBuf { local_dir().join("cache").join(n) }
fn hex(b: &[u8]) -> String { crate::secret::sha256(b).iter().map(|x| format!("{x:02x}")).collect() }
#[cfg(not(feature = "fake-updates"))] fn get(u: &str, max: usize) -> Res<Vec<u8>> { let (h, p) = split(u)?; let (c, b) = raw(&h, "GET", &p, None, None, max)?; match c { 200 => Ok(b), 404 => Err("No version has been published yet.".into()), 403 | 429 => Err("GitHub is limiting requests. It will try again later.".into()), _ => Err(format!("GitHub answered {c}. It will try again later.")) } }
/// Test builds read a pretend GitHub from a folder. Never part of a normal build.
#[cfg(feature = "fake-updates")] fn get(u: &str, _: usize) -> Res<Vec<u8>> { split(u)?; std::fs::read(std::path::Path::new("C:\\fakehub").join(if u.contains("/releases?") { "releases.json" } else { u.rsplit('/').next().unwrap_or("") })).map_err(|_| "Couldn't reach the internet (fake).".into()) }
fn find() -> Res<Option<Found>> { let b = get(&format!("https://api.github.com/repos/{}/releases?per_page=20", brand::UPDATES), 8 << 20)?; update::pick(&serde_json::from_slice(&b).unwrap_or(Value::Null), brand::VERSION) }
fn fetch(f: &Found) -> Res<std::path::PathBuf> {
    let sums = if f.sums.is_empty() { None } else { Some(String::from_utf8_lossy(&get(&f.sums, 1 << 16)?).to_string()) }; let b = get(&f.url, 64 << 20)?; let h = hex(&b); if !update::matches(f, sums.as_deref(), f.url.rsplit('/').next().unwrap_or(""), &h) { return Err("The download was damaged, so it was thrown away.".into()); }
    let p = spot("update.exe"); ls_core::store::write_atomic(&p, &b).map_err(|e| format!("The update couldn't be saved: {e}"))?; ls_core::store::write_atomic(&spot("update.json"), serde_json::json!({"version": f.version, "sha256": h}).to_string().as_bytes()).map_err(|e| format!("The update couldn't be saved: {e}"))?; Ok(p)
}
/// Looks for a newer version, and with `get_it` downloads it as well.
pub fn check(d: Arc<Mutex<Update>>, n: crate::widgets::Notify, get_it: bool) {
    if brand::UPDATES.is_empty() { return; } if let Ok(mut u) = d.lock() { if u.busy || u.ready() { return; } u.busy = true; u.failed = false; u.note = "Checking for updates…".into(); }
    std::thread::spawn(move || {
        let r = find(); let mut u = Update::default(); match r { Err(e) => { u.note = e; u.failed = true; } Ok(None) => u.note = format!("You have the latest version ({}).", brand::VERSION), Ok(Some(f)) => { u.version = f.version.clone(); u.news = f.news.clone(); u.note = format!("Version {} is available.", f.version);
            if get_it && installed() { if let Ok(mut x) = d.lock() { *x = Update { busy: true, note: format!("Downloading version {}…", f.version), ..u.clone() }; } n.send(crate::widgets::D_UPDATE); match fetch(&f) { Ok(p) => { u.file = Some(p); u.note = format!("Version {} is ready. Restart {} to use it.", f.version, brand::NAME); } Err(e) => { u.note = e; u.failed = true; } } } u.found = Some(f); } }
        log(&format!("updates: {}", u.note)); if let Ok(mut x) = d.lock() { *x = u; } n.send(crate::widgets::D_UPDATE);
    });
}
/// Starts the installer quietly. It closes this copy, puts Windows back, swaps the program and opens it again.
pub fn install(p: &std::path::Path) { let _ = std::fs::remove_file(spot("update.json")); log("installing an update"); crate::app::open_path(&p.display().to_string(), "/S /RUN"); }
/// At start: puts in an update that was downloaded earlier. The note about it is removed first, so a failing one is never tried twice.
pub fn install_waiting() -> bool {
    let (j, p) = (spot("update.json"), spot("update.exe")); let Ok(s) = std::fs::read(&j) else { let _ = std::fs::remove_file(&p); return false }; let _ = std::fs::remove_file(&j); let v: Value = serde_json::from_slice(&s).unwrap_or(Value::Null); let ok = installed() && newer(v["version"].as_str().unwrap_or(""), brand::VERSION) && std::fs::read(&p).is_ok_and(|b| v["sha256"].as_str() == Some(&hex(&b))); if ok { install(&p); } else { let _ = std::fs::remove_file(&p); } ok
}
#[cfg(test)] mod t { use super::*; #[test] fn versions() { assert!(newer("v0.2.0", "0.1.9") && !newer("0.1.0", "0.1.0") && newer("0.10.0", "0.9.0") && !newer("LiquidShell", "0.1.0")); assert!(split("https://github.com/a/b").is_ok() && split("https://evil.com/a").is_err() && split("http://github.com/a").is_err()); } }
