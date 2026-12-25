//! Read-only Google Calendar access: OAuth for desktop apps (loopback redirect + PKCE).
//! Tokens live in Windows Credential Manager; events are kept in memory only.
use super::*;
use crate::{net::https, secret, util::*};
use serde_json::Value;
use std::{io::{Read, Write}, sync::{atomic::*, Arc, Mutex}, time::*};
use windows::{core::*, Win32::{UI::Shell::ShellExecuteW}};
#[derive(Clone, Default, Debug)] pub struct Event { pub title: String, pub start: i64, pub end: i64, pub all_day: bool, pub color: String, pub place: String }
#[derive(Clone, Default)] pub struct State { pub busy: bool, pub waiting: bool, pub error: Option<String>, pub connected: bool, pub calendars: Vec<(String, String, String)>, pub events: Vec<Event>, pub fetched: i64 }
pub struct Google { pub data: Arc<Mutex<State>>, cancel: Arc<AtomicBool>, n: Notify }
type Res<T> = std::result::Result<T, String>;
const HOST: &str = "www.googleapis.com";
pub fn enc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn dec(s: &str) -> String { let b = s.as_bytes(); let (mut o, mut i) = (vec![], 0); while i < b.len() { if b[i] == b'%' { if let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(v); i += 3; continue; } } o.push(if b[i] == b'+' { b' ' } else { b[i] }); i += 1; } String::from_utf8_lossy(&o).into() }

fn authorize(id: &str, sec: &str, cancel: &AtomicBool) -> Res<()> {
    let l = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| format!("Couldn't open a local port for sign-in ({e})."))?; l.set_nonblocking(true).ok(); let red = format!("http://127.0.0.1:{}", l.local_addr().map_err(|e| e.to_string())?.port());
    let ver = secret::b64url(&secret::random(48)); let state = secret::b64url(&secret::random(18));
    let url = format!("https://accounts.google.com/o/oauth2/v2/auth?response_type=code&access_type=offline&prompt=consent&scope={}&client_id={}&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={state}", enc("https://www.googleapis.com/auth/calendar.readonly"), enc(id), enc(&red), secret::b64url(&secret::sha256(ver.as_bytes())));
    unsafe { let r = ShellExecuteW(None, w!("open"), &HSTRING::from(&url), None, None, SW_SHOWNORMAL); if r.0 as isize <= 32 { return Err("Couldn't open the web browser for sign-in.".into()); } }
    let t = Instant::now(); let code = loop {
        if cancel.load(Ordering::Relaxed) { return Err("Sign-in was cancelled.".into()); } if t.elapsed() > Duration::from_secs(240) { return Err("Sign-in timed out. Nothing was connected.".into()); }
        let Ok((mut c, _)) = l.accept() else { std::thread::sleep(Duration::from_millis(200)); continue }; c.set_nonblocking(false).ok(); c.set_read_timeout(Some(Duration::from_secs(3))).ok(); let mut b = [0u8; 8192]; let n = c.read(&mut b).unwrap_or(0); let q = String::from_utf8_lossy(&b[..n]).to_string();
        let q = q.split_whitespace().nth(1).and_then(|p| p.split_once('?')).map(|x| x.1.to_string()).unwrap_or_default(); let get = |k: &str| q.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| dec(p.1)); let ok = get("state").as_deref() == Some(&state);
        let m = if ok && get("code").is_some() { "Signed in. You can close this tab." } else if ok { "Sign-in didn't finish. You can close this tab." } else { "Nothing to do here." }; let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n<!doctype html><title>{0}</title><body style='font:18px system-ui;display:grid;place-items:center;height:90vh'>{1}", ls_core::brand::NAME, m);
        if ok { break get("code").ok_or_else(|| if get("error").as_deref() == Some("access_denied") { "Access was declined. Nothing was connected.".to_string() } else { "Google didn't approve the sign-in.".into() })?; }
    };
    let v = https("oauth2.googleapis.com", "POST", "/token", None, Some(&format!("grant_type=authorization_code&code={}&client_id={}&client_secret={}&redirect_uri={}&code_verifier={ver}", enc(&code), enc(id), enc(sec), enc(&red))))?;
    let r = v["refresh_token"].as_str().ok_or("Google didn't return a lasting sign-in. Try again.")?; if !secret::put("google-refresh", r) { return Err("Windows Credential Manager refused to store the sign-in.".into()); } Ok(())
}
fn access(id: &str, sec: &str) -> Res<String> { let r = secret::get("google-refresh").ok_or("AUTH")?; let v = https("oauth2.googleapis.com", "POST", "/token", None, Some(&format!("grant_type=refresh_token&refresh_token={}&client_id={}&client_secret={}", enc(&r), enc(id), enc(sec))))?; v["access_token"].as_str().map(Into::into).ok_or("AUTH".into()) }
pub fn parse_events(v: &Value, color: &str) -> Vec<Event> { v["items"].as_array().map(|a| a.iter().filter(|e| e["status"] != "cancelled").filter_map(|e| { let g = |k: &str| e[k]["dateTime"].as_str().or(e[k]["date"].as_str()).and_then(ls_core::calendar::parse_rfc3339); let (s, all) = g("start")?; Some(Event { title: e["summary"].as_str().unwrap_or("(No title)").into(), start: s, end: g("end").map(|x| x.0).unwrap_or(s), all_day: all, color: color.into(), place: e["location"].as_str().unwrap_or("").into() }) }).collect()).unwrap_or_default() }
type Cals = Vec<(String, String, String)>;
fn fetch(id: &str, sec: &str, pick: &[String]) -> Res<(Cals, Vec<Event>)> {
    let t = access(id, sec)?; let v = https(HOST, "GET", "/calendar/v3/users/me/calendarList?maxResults=100", Some(&t), None)?; let cals: Cals = v["items"].as_array().map(|a| a.iter().filter_map(|c| Some((c["id"].as_str()?.into(), c["summaryOverride"].as_str().or(c["summary"].as_str()).unwrap_or("Calendar").into(), c["backgroundColor"].as_str().unwrap_or("#3D8BFF").into()))).collect()).unwrap_or_default();
    let day = unix_now() / 86400; let f = |d: i64| { let (y, m, d) = ls_core::calendar::civil(d); format!("{y:04}-{m:02}-{d:02}T00:00:00Z") }; let mut ev = vec![];
    for c in cals.iter().filter(|c| pick.is_empty() || pick.contains(&c.0)) { let v = https(HOST, "GET", &format!("/calendar/v3/calendars/{}/events?singleEvents=true&orderBy=startTime&maxResults=100&timeMin={}&timeMax={}", enc(&c.0), enc(&f(day - 1)), enc(&f(day + 30))), Some(&t), None)?; ev.extend(parse_events(&v, &c.2)); }
    ev.sort_by_key(|e| e.start); Ok((cals, ev))
}
impl Google {
    pub fn new(n: Notify, connected: bool) -> Google { Google { data: Arc::new(Mutex::new(State { connected: connected && secret::get("google-refresh").is_some(), ..Default::default() })), cancel: Default::default(), n } }
    fn run(&self, id: String, pick: Vec<String>, sign_in: bool) {
        let (d, c, n) = (self.data.clone(), self.cancel.clone(), self.n); { let Ok(mut s) = d.lock() else { return }; if s.busy { return; } s.busy = true; s.waiting = sign_in; s.error = None; } c.store(false, Ordering::Relaxed);
        std::thread::spawn(move || { let sec = secret::get("google-client-secret").unwrap_or_default(); let r = (if sign_in { authorize(&id, &sec, &c) } else { Ok(()) }).and_then(|_| fetch(&id, &sec, &pick));
            if let Ok(mut s) = d.lock() { s.busy = false; s.waiting = false; s.fetched = unix_now(); match r { Ok((c, e)) => { s.connected = true; s.calendars = c; s.events = e; } Err(e) if e == "AUTH" => { s.connected = false; s.events.clear(); secret::delete("google-refresh"); s.error = Some("The Google sign-in is no longer valid. Connect again to see events.".into()); } Err(e) => { log(&format!("calendar: {e}")); s.error = Some(e); } } } n.send(D_GOOGLE); });
        n.send(D_GOOGLE);
    }
    pub fn connect(&self, id: &str, pick: &[String]) { self.run(id.trim().into(), pick.to_vec(), true); }
    /// At most one request every five minutes unless forced, and only while the calendar is visible.
    pub fn refresh(&self, id: &str, pick: &[String], force: bool) { let due = self.data.lock().map(|s| s.connected && !s.busy && (force || unix_now() - s.fetched > 300)).unwrap_or(false); if due { self.run(id.trim().into(), pick.to_vec(), false); } }
    pub fn cancel(&self) { self.cancel.store(true, Ordering::Relaxed); }
    pub fn disconnect(&self) { self.cancel(); if let Some(t) = secret::get("google-refresh") { std::thread::spawn(move || { let _ = https("oauth2.googleapis.com", "POST", "/revoke", None, Some(&format!("token={}", enc(&t)))); }); } secret::delete("google-refresh"); secret::delete("google-client-secret"); if let Ok(mut s) = self.data.lock() { *s = State::default(); } }
}
#[cfg(test)]
mod t { use super::*;
    #[test] fn url() { assert_eq!(enc("a b/ü"), "a%20b%2F%C3%BC"); assert_eq!(dec("a+b%2F%C3%BC%"), "a b/ü%"); }
    #[test] fn events() { let v: Value = serde_json::from_str(r#"{"items":[{"summary":"A","start":{"date":"2026-12-24"},"end":{"date":"2026-12-25"}},{"status":"cancelled"},{"start":{"dateTime":"2026-12-24T10:00:00-06:00"}}]}"#).unwrap(); let e = parse_events(&v, "#fff"); assert_eq!(e.len(), 2); assert!(e[0].all_day && !e[1].all_day); assert_eq!(e[1].title, "(No title)"); }
    #[test] fn pkce() { assert_eq!(secret::b64url(&secret::sha256(b"dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"); }
}
