//! Forecasts from Open-Meteo, only after a place has been chosen. The place's coordinates are all that is sent.
use super::*;
use ls_core::{desk::Place, weather as w};
use std::{sync::{Arc, Mutex}, time::Instant};
#[derive(Default, Clone)] pub struct State { pub now: Option<w::Now>, pub at: Option<Instant>, pub error: Option<String>, pub busy: bool, pub found: Option<Vec<(String, f64, f64)>>, key: String }
pub type Data = Arc<Mutex<State>>;
/// Asks again only when the last answer is older than 20 minutes or the place changed.
pub fn refresh(d: &Data, p: &Place, n: Notify) {
    if p.name.is_empty() { return; } let path = w::path(p.lat, p.lon, p.fahrenheit); { let Ok(mut s) = d.lock() else { return }; let wait = if s.error.is_some() { 120 } else { 1200 }; if s.busy || s.key == path && s.at.is_some_and(|t| t.elapsed().as_secs() < wait) { return; } if s.key != path { s.now = None; } s.busy = true; s.key = path.clone(); }
    let d = d.clone(); std::thread::spawn(move || { let r = crate::net::https("api.open-meteo.com", "GET", &path, None, None).and_then(|v| w::parse(&v).ok_or("The weather service sent an answer this app can't read.".into())); if let Ok(mut s) = d.lock() { s.busy = false; s.at = Some(Instant::now()); match r { Ok(v) => { s.now = Some(v); s.error = None; } Err(e) => s.error = Some(e) } } n.send(D_WEATHER); });
}
pub fn find(d: &Data, q: &str, n: Notify) { let q = crate::widgets::google::enc(q.trim()); if q.is_empty() { return; } let d = d.clone(); std::thread::spawn(move || { let r = crate::net::https("geocoding-api.open-meteo.com", "GET", &format!("/v1/search?count=6&language=en&format=json&name={q}"), None, None); if let Ok(mut s) = d.lock() { match r { Ok(v) => { s.found = Some(w::places(&v)); s.error = None; } Err(e) => { s.found = None; s.error = Some(e); } } } n.send(D_WEATHER); }); }
