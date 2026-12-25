use super::*;
use crate::util::*;
use std::sync::{mpsc::*, Arc, Mutex};
use windows::{core::*, Win32::{Media::Audio::{Endpoints::*, *}, System::{Com::*, Threading::*}, UI::Shell::*}};

#[derive(Clone, Default, PartialEq)]
pub struct App { pub pid: u32, pub name: String, pub path: String, pub vol: f32, pub mute: bool }
#[derive(Clone, Default, PartialEq)]
pub struct State { pub master: f32, pub mute: bool, pub device: bool, pub apps: Vec<App> }
pub enum Cmd { Master(f32), Mute(bool), App(u32, f32), AppMute(u32, bool), Refresh, Stop }
pub struct Mixer { pub data: Arc<Mutex<State>>, pub tx: Sender<Cmd> }

pub fn exe_path(pid: u32) -> String {
    unsafe { let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() }; let mut b = [0u16; 1024]; let mut n = 1024; let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n); let _ = CloseHandle(h); if r.is_ok() { from_wide(&b) } else { String::new() } }
}
unsafe fn sessions(e: &IMMDeviceEnumerator) -> Result<(IAudioEndpointVolume, Vec<(u32, bool, IAudioSessionControl2)>)> {
    let d = e.GetDefaultAudioEndpoint(eRender, eConsole)?; let v: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?; let m: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
    let l = m.GetSessionEnumerator()?; let mut out = vec![];
    for i in 0..l.GetCount()? { let Ok(c) = l.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue }; if c.GetState().map(|s| s == AudioSessionStateExpired).unwrap_or(true) { continue; } let sys = c.IsSystemSoundsSession() == S_OK; let pid = c.GetProcessId().unwrap_or(0); out.push((if sys { 0 } else { pid }, sys, c)); }
    Ok((v, out))
}
fn friendly(path: &str) -> String {
    unsafe { let mut i = SHFILEINFOW::default(); let w = wide(path); if !path.is_empty() && SHGetFileInfoW(PCWSTR(w.as_ptr()), Default::default(), Some(&mut i), size_of::<SHFILEINFOW>() as u32, SHGFI_DISPLAYNAME) != 0 { let n = from_wide(&i.szDisplayName); let n = n.strip_suffix(".exe").unwrap_or(&n); let mut c = n.chars(); return c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default(); } "Unknown app".into() }
}
unsafe fn read(e: &IMMDeviceEnumerator, names: &mut std::collections::HashMap<u32, (String, String)>) -> State {
    let Ok((v, list)) = sessions(e) else { return State::default() };
    let mut s = State { master: v.GetMasterVolumeLevelScalar().unwrap_or(0.) * 100., mute: v.GetMute().map(|b| b.as_bool()).unwrap_or(false), device: true, apps: vec![] };
    for (pid, sys, c) in list {
        if s.apps.iter().any(|a| a.pid == pid) { continue; } let Ok(sv) = c.cast::<ISimpleAudioVolume>() else { continue };
        let (name, path) = if sys { ("System sounds".into(), String::new()) } else { names.entry(pid).or_insert_with(|| { let p = exe_path(pid); (friendly(&p), p) }).clone() };
        s.apps.push(App { pid, name, path, vol: sv.GetMasterVolume().unwrap_or(1.) * 100., mute: sv.GetMute().map(|b| b.as_bool()).unwrap_or(false) });
    }
    s.apps.sort_by_key(|a| (a.pid == 0, a.name.to_lowercase())); s
}
impl Mixer {
    pub fn start(n: Notify) -> Mixer {
        let data = Arc::new(Mutex::new(State::default())); let (tx, rx) = channel(); let d = data.clone();
        std::thread::spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return }; let mut names = Default::default();
            loop {
                let s = read(&e, &mut names); if let Ok(mut d) = d.lock() { if *d != s { *d = s; n.send(D_AUDIO); } }
                // Volume changes made elsewhere are picked up once a second while the mixer is visible.
                let mut c = match rx.recv_timeout(std::time::Duration::from_secs(1)) { Ok(c) => Some(c), Err(RecvTimeoutError::Timeout) => None, Err(_) => return };
                while let Some(x) = c {
                    if let Ok((v, l)) = sessions(&e) { let each = |pid: u32, f: &dyn Fn(ISimpleAudioVolume)| for (p, _, s) in &l { if *p == pid { if let Ok(v) = s.cast() { f(v); } } };
                        match x { Cmd::Stop => return, Cmd::Master(x) => { let _ = v.SetMasterVolumeLevelScalar(x / 100., std::ptr::null()); } Cmd::Mute(b) => { let _ = v.SetMute(b, std::ptr::null()); } Cmd::App(p, x) => each(p, &|v| { let _ = v.SetMasterVolume(x / 100., std::ptr::null()); }), Cmd::AppMute(p, b) => each(p, &|v| { let _ = v.SetMute(b, std::ptr::null()); }), Cmd::Refresh => {} }
                    } else if matches!(x, Cmd::Stop) { return; }
                    c = rx.try_recv().ok();
                }
            }
        });
        Mixer { data, tx }
    }
    pub fn send(&self, c: Cmd) { let _ = self.tx.send(c); }
}
impl Drop for Mixer { fn drop(&mut self) { let _ = self.tx.send(Cmd::Stop); } }
