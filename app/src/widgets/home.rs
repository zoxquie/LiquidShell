//! Talks to saved smart-home devices off the UI thread.
use super::*;
use crate::secret;
use ls_core::home::{self, Brand, Cmd, Device, State as Dev};
use std::{collections::HashMap, sync::{mpsc::*, Arc, Mutex}, time::Duration};
pub enum Job { Poll(Vec<Device>), Send(Device, Cmd), Pair(Brand, String, String), Find, Stop }
#[derive(Default)] pub struct State { pub dev: HashMap<String, Dev>, pub errors: HashMap<String, String>, pub found: Option<Vec<(Brand, String)>>, pub busy: bool, pub note: Option<Result<Vec<Device>, String>> }
pub struct Home { pub data: Arc<Mutex<State>>, tx: Sender<Job> }
pub fn key_name(d: &Device) -> String { format!("home-{:?}-{}", d.brand, d.addr) }
impl Home {
    pub fn start(n: Notify) -> Home { let data = Arc::new(Mutex::new(State::default())); let (tx, rx) = channel::<Job>(); let d = data.clone(); std::thread::spawn(move || { let mut later: Option<Job> = None; loop { let Some(j) = later.take().or_else(|| rx.recv().ok()) else { return };
        match j { Job::Stop => return, Job::Find => { let f = home::discover(); if let Ok(mut s) = d.lock() { s.found = Some(f); s.busy = false; } }
            Job::Pair(b, a, t) => { let r = home::pair(b, &a, &t).and_then(|(l, k)| { if l.is_empty() { return Err("Connected, but it has no devices to control.".into()); } if let Some(k) = k { if !secret::put(&key_name(&l[0]), &k) { return Err("Windows Credential Manager refused to store the key.".into()); } } Ok(l) }); if let Ok(mut s) = d.lock() { s.note = Some(r); s.busy = false; } }
            Job::Send(dev, mut c) => { // Dragging a slider queues many values; only the newest matters.
                while let Ok(x) = rx.recv_timeout(Duration::from_millis(60)) { match x { Job::Send(e, k) if e.key == dev.key && std::mem::discriminant(&k) == std::mem::discriminant(&c) => c = k, o => { later = Some(o); break; } } } let k = secret::get(&key_name(&dev)).unwrap_or_default(); let r = home::send(&dev, &k, c); if let Ok(mut s) = d.lock() { match r { Ok(()) => { s.errors.remove(&dev.key); let x = s.dev.entry(dev.key.clone()).or_default(); x.online = true; match c { Cmd::Power(o) => x.on = o, Cmd::Level(l) => { x.level = Some(l); x.on = l > 0.; } Cmd::Target(t) => x.target = Some(t), _ => {} } } Err(e) => { s.errors.insert(dev.key.clone(), e); } } } }
            Job::Poll(l) => { let mut dead: Vec<String> = vec![]; for dev in l { if dead.contains(&dev.addr) { continue; } let k = secret::get(&key_name(&dev)).unwrap_or_default(); let r = home::read(&dev, &k); if let Ok(mut s) = d.lock() { match r { Ok(v) => { s.errors.remove(&dev.key); s.dev.insert(dev.key, v); } Err(e) => { dead.push(dev.addr.clone()); s.dev.entry(dev.key.clone()).or_default().online = false; s.errors.insert(dev.key, e); } } } } } } n.send(D_HOME); } }); Home { data, tx } }
    pub fn send(&self, j: Job) { if matches!(j, Job::Find | Job::Pair(..)) { if let Ok(mut s) = self.data.lock() { s.busy = true; s.note = None; } } let _ = self.tx.send(j); }
}
impl Drop for Home { fn drop(&mut self) { let _ = self.tx.send(Job::Stop); } }
