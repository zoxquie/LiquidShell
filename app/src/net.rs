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

#[derive(Clone, Default, Debug)] pub struct Update { pub busy: bool, pub note: String, pub version: String, /// What the release says is new
    pub news: String, asset: String, sums: String, pub file: Option<std::path::PathBuf> }
pub fn newer(a: &str, b: &str) -> bool { let f = |s: &str| -> Vec<u32> { s.trim_start_matches('v').split(['.', '-']).map(|x| x.parse().unwrap_or(0)).collect() }; f(a) > f(b) }
fn split(u: &str) -> Res<(String, String)> { let r = u.strip_prefix("https://").ok_or("The update address isn't secure.")?; let (h, p) = r.split_once('/').ok_or("The update address is incomplete.")?; if h != "github.com" && h != "api.github.com" && !h.ends_with(".githubusercontent.com") { return Err("The update isn't hosted on GitHub.".into()); } Ok((h.into(), format!("/{p}"))) }
/// Looks at the newest GitHub release. Nothing is downloaded or installed without a click.
pub fn check(d: Arc<Mutex<Update>>, n: crate::widgets::Notify) {
    let repo = ls_core::brand::UPDATES; if repo.is_empty() { return; } if let Ok(mut u) = d.lock() { if u.busy { return; } u.busy = true; }
    std::thread::spawn(move || { let r = (|| -> Res<Update> { let v = https("api.github.com", "GET", &format!("/repos/{repo}/releases/latest"), None, None)?; let t = v["tag_name"].as_str().unwrap_or("").to_string(); if !newer(&t, ls_core::brand::VERSION) { return Ok(Update { note: "You have the latest version.".into(), ..Default::default() }); } let f = |e: &str| v["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"].as_str().is_some_and(|n| n.ends_with(e)))).and_then(|x| x["browser_download_url"].as_str()).unwrap_or("").to_string(); let (a, s) = (f(".exe"), f("SHA256SUMS.txt")); if a.is_empty() || s.is_empty() { return Err("The newest release has no installer to download.".into()); } Ok(Update { note: format!("Version {} is available.", t.trim_start_matches('v')), version: t, news: v["body"].as_str().unwrap_or("").chars().filter(|c| *c != '\r').take(400).collect(), asset: a, sums: s, ..Default::default() }) })(); if let Ok(mut u) = d.lock() { *u = r.unwrap_or_else(|e| Update { note: e, ..Default::default() }); } n.send(crate::widgets::D_UPDATE); });
}
/// Downloads the installer and checks it against the published checksum before it may run.
pub fn download(d: Arc<Mutex<Update>>, n: crate::widgets::Notify) {
    let Some(u) = d.lock().ok().and_then(|mut u| { if u.busy || u.asset.is_empty() { return None; } u.busy = true; Some(u.clone()) }) else { return };
    std::thread::spawn(move || { let r = (|| -> Res<std::path::PathBuf> { let get = |u: &str, m: usize| -> Res<Vec<u8>> { let (h, p) = split(u)?; let (c, b) = raw(&h, "GET", &p, None, None, m)?; if c == 200 { Ok(b) } else { Err(format!("The download failed ({c}).")) } }; let sums = String::from_utf8_lossy(&get(&u.sums, 1 << 16)?).to_string(); let b = get(&u.asset, 64 << 20)?; let name = u.asset.rsplit('/').next().unwrap_or(""); let hex: String = crate::secret::sha256(&b).iter().map(|x| format!("{x:02x}")).collect(); if !sums.lines().any(|l| l.contains(name) && l.to_lowercase().starts_with(&hex)) { return Err("The download didn't match its checksum, so it was thrown away.".into()); } let p = local_dir().join("cache").join("update.exe"); ls_core::store::write_atomic(&p, &b).map_err(|e| e.to_string())?; Ok(p) })(); if let Ok(mut u) = d.lock() { u.busy = false; match r { Ok(p) => { u.file = Some(p); u.note = "Ready to install.".into(); } Err(e) => u.note = e } } n.send(crate::widgets::D_UPDATE); });
}
#[cfg(test)] mod t { use super::*; #[test] fn versions() { assert!(newer("v0.2.0", "0.1.9") && !newer("0.1.0", "0.1.0") && newer("0.10.0", "0.9.0")); assert!(split("https://github.com/a/b").is_ok() && split("https://evil.com/a").is_err() && split("http://github.com/a").is_err()); } }
