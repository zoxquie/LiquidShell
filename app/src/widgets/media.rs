use super::*;
use std::sync::{mpsc::*, Arc, Mutex};
use windows::{core::*, Foundation::TypedEventHandler, Media::Control::*, Storage::Streams::*, Win32::System::Com::*};
type Mgr = GlobalSystemMediaTransportControlsSessionManager; type Ses = GlobalSystemMediaTransportControlsSession; use GlobalSystemMediaTransportControlsSessionPlaybackStatus as St;

#[derive(Clone, Default)]
pub struct Track { pub app: String, pub title: String, pub artist: String, pub album: String, pub playing: bool, pub art: Option<Arc<Vec<u8>>>, pub art_key: u64, pub can_prev: bool, pub can_next: bool, pub can_toggle: bool, pub can_seek: bool, pub pos: f64, pub len: f64, pub at: f64 }
#[derive(Clone, Default)]
pub struct State { pub tracks: Vec<Track>, pub ready: bool, pub error: Option<String> }
#[derive(Clone, Copy)]
pub enum Cmd { Refresh, Toggle(usize), Next(usize), Prev(usize), Seek(usize, f64), Stop }
pub struct Media { pub data: Arc<Mutex<State>>, tx: Sender<Cmd> }

fn read(s: &Ses, old: &State) -> Result<Track> {
    let i = s.GetPlaybackInfo()?; let c = i.Controls()?; let id = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
    let app = id.split('!').next().unwrap_or("").rsplit(['\\', '.']).find(|p| !p.eq_ignore_ascii_case("exe") && !p.is_empty()).unwrap_or("").split('_').next().unwrap_or("").to_string();
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let mut t = Track { app, title: p.Title()?.to_string(), artist: p.Artist()?.to_string(), album: p.AlbumTitle()?.to_string(), playing: i.PlaybackStatus()? == St::Playing, can_prev: c.IsPreviousEnabled()?, can_next: c.IsNextEnabled()?, can_toggle: c.IsPlayPauseToggleEnabled()? || c.IsPlayEnabled()? || c.IsPauseEnabled()?, can_seek: c.IsPlaybackPositionEnabled().unwrap_or(false), ..Default::default() };
    if let Ok(l) = s.GetTimelineProperties() { let s = |d: windows::Foundation::TimeSpan| d.Duration as f64 / 1e7; t.pos = l.Position().map(s).unwrap_or(0.); t.len = l.EndTime().map(s).unwrap_or(0.); t.at = l.LastUpdatedTime().map(|d| d.UniversalTime as f64 / 1e7 - 11644473600.).unwrap_or(0.); }
    t.art_key = crate::util::hash_str(&format!("{}\n{}\n{}", t.title, t.artist, t.album));
    if let Some(o) = old.tracks.iter().find(|o| o.art_key == t.art_key && o.art.is_some()) { t.art = o.art.clone(); return Ok(t); }
    if let Ok(r) = p.Thumbnail() { if let Ok(b) = (|| -> Result<Vec<u8>> { let st = r.OpenReadAsync()?.join()?; let n = st.Size()?.min(4 << 20) as u32; let d = DataReader::CreateDataReader(&st.GetInputStreamAt(0)?)?; d.LoadAsync(n)?.join()?; let mut v = vec![0; n as usize]; d.ReadBytes(&mut v)?; Ok(v) })() { t.art = Some(Arc::new(b)); } }
    Ok(t)
}
impl Media {
    pub fn start(n: Notify) -> Media {
        let data = Arc::new(Mutex::new(State::default())); let (tx, rx) = channel(); let (d, t) = (data.clone(), tx.clone());
        std::thread::spawn(move || {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            let m = match Mgr::RequestAsync().and_then(|a| a.join()) { Ok(m) => m, Err(e) => { if let Ok(mut d) = d.lock() { d.ready = true; d.error = Some(format!("Windows media controls aren't available ({:08X}).", e.code().0)); } n.send(D_MEDIA); return; } };
            let poke = t.clone(); let a = m.SessionsChanged(&TypedEventHandler::new(move |_, _| { let _ = poke.send(Cmd::Refresh); Ok(()) })).ok();
            let mut subs: Vec<(Ses, [Option<i64>; 3])> = vec![];
            let unsub = |v: &mut Vec<(Ses, [Option<i64>; 3])>| for (s, k) in v.drain(..) { if let Some(k) = k[0] { let _ = s.RemoveMediaPropertiesChanged(k); } if let Some(k) = k[1] { let _ = s.RemovePlaybackInfoChanged(k); } if let Some(k) = k[2] { let _ = s.RemoveTimelinePropertiesChanged(k); } };
            let list = || -> Vec<Ses> { m.GetSessions().map(|v| v.into_iter().collect()).unwrap_or_default() };
            loop {
                let ses = list(); let old = d.lock().map(|x| x.clone()).unwrap_or_default();
                if ses.len() != subs.len() || ses.iter().zip(&subs).any(|(a, b)| *a != b.0) {
                    unsub(&mut subs);
                    for s in &ses { let (p, q, r) = (t.clone(), t.clone(), t.clone()); let k = [s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = p.send(Cmd::Refresh); Ok(()) })).ok(), s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { let _ = q.send(Cmd::Refresh); Ok(()) })).ok(), s.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = r.send(Cmd::Refresh); Ok(()) })).ok()]; subs.push((s.clone(), k)); }
                }
                let tracks = ses.iter().filter_map(|s| read(s, &old).ok()).collect(); if let Ok(mut d) = d.lock() { *d = State { tracks, ready: true, error: None }; } n.send(D_MEDIA);
                let Ok(mut c) = rx.recv() else { break }; let mut stop = false;
                loop {
                    let at = |i: usize| ses.get(i).cloned();
                    match c { Cmd::Stop => { stop = true; break; } Cmd::Refresh => {} Cmd::Toggle(i) => { if let Some(s) = at(i) { let _ = s.TryTogglePlayPauseAsync().and_then(|a| a.join()); } } Cmd::Next(i) => { if let Some(s) = at(i) { let _ = s.TrySkipNextAsync().and_then(|a| a.join()); } } Cmd::Prev(i) => { if let Some(s) = at(i) { let _ = s.TrySkipPreviousAsync().and_then(|a| a.join()); } } Cmd::Seek(i, p) => { if let Some(s) = at(i) { let _ = s.TryChangePlaybackPositionAsync((p * 1e7) as i64).and_then(|a| a.join()); } } }
                    // Players often raise several events for one change; handle them as one.
                    match rx.recv_timeout(std::time::Duration::from_millis(80)) { Ok(x) => c = x, Err(_) => break }
                }
                if stop { break; }
            }
            unsub(&mut subs); if let Some(a) = a { let _ = m.RemoveSessionsChanged(a); }
        });
        Media { data, tx }
    }
    pub fn send(&self, c: Cmd) { let _ = self.tx.send(c); }
}
impl Drop for Media { fn drop(&mut self) { let _ = self.tx.send(Cmd::Stop); } }
