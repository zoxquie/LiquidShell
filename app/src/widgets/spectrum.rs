//! Listens to what the speakers are playing, for the visualizer. Nothing is recorded or kept.
use super::*;
use crate::util::*;
use std::sync::{atomic::*, Arc, Mutex};
use windows::{core::*, Win32::{Media::{Audio::*, KernelStreaming::*, Multimedia::*}, System::Com::*}};
#[derive(Default)] pub struct Heard { pub bands: Vec<f32>, pub loud: bool, pub error: Option<String> }
pub struct Spectrum { pub data: Arc<Mutex<Heard>>, stop: Arc<AtomicBool> }
impl Drop for Spectrum { fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); } }
impl Spectrum { pub fn start(n: Notify, bands: usize) -> Spectrum { let data: Arc<Mutex<Heard>> = Default::default(); let stop = Arc::new(AtomicBool::new(false)); let (d, s) = (data.clone(), stop.clone());
    if std::env::var_os("LS_FAKE_SOUND").is_some() { std::thread::spawn(move || { let t0 = std::time::Instant::now(); while !s.load(Ordering::Relaxed) { let t = t0.elapsed().as_secs_f32(); if let Ok(mut d) = d.lock() { d.bands = (0..bands).map(|i| { let x = i as f32 / bands as f32; ((t * 3. + x * 9.).sin() * 0.3 + (t * 7. + x * 23.).sin() * 0.2 + 0.55 - x * 0.3).clamp(0., 1.) }).collect(); if !d.loud { d.loud = true; n.send(D_SOUND); } } std::thread::sleep(std::time::Duration::from_millis(30)); } }); return Spectrum { data, stop }; }
    std::thread::spawn(move || unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); while !s.load(Ordering::Relaxed) { if let Err(e) = listen(&d, &s, n, bands) { if let Ok(mut d) = d.lock() { d.error = Some(format!("Windows didn't share the sound output ({:08X}).", e.code().0)); d.bands.clear(); d.loud = false; } } for _ in 0..20 { if s.load(Ordering::Relaxed) { break; } std::thread::sleep(std::time::Duration::from_millis(100)); } } }); Spectrum { data, stop } } }
unsafe fn default_id(e: &IMMDeviceEnumerator) -> Result<(IMMDevice, String)> { let d = e.GetDefaultAudioEndpoint(eRender, eConsole)?; let id = take_pwstr(d.GetId()?); Ok((d, id)) }
/// Runs until stopped, or until the default device changes.
unsafe fn listen(data: &Arc<Mutex<Heard>>, stop: &AtomicBool, n: Notify, bands: usize) -> Result<()> {
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?; let (dev, id) = default_id(&e)?; let c: IAudioClient = dev.Activate(CLSCTX_ALL, None)?; let f = c.GetMixFormat()?; let w = std::ptr::read_unaligned(f); let (ch, rate) = (w.nChannels.max(1) as usize, w.nSamplesPerSec as f32); let bits = w.wBitsPerSample; let tag = w.wFormatTag as u32; let float = tag == WAVE_FORMAT_IEEE_FLOAT || tag == WAVE_FORMAT_EXTENSIBLE && std::ptr::addr_of!((*(f as *const WAVEFORMATEXTENSIBLE)).SubFormat).read_unaligned() == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
    let r = c.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 2_000_000, 0, f, None); CoTaskMemFree(Some(f as _)); r?; let cap: IAudioCaptureClient = c.GetService()?; c.Start()?; if let Ok(mut d) = data.lock() { d.error = None; }
    let mut mono: Vec<f32> = vec![0.; 2048]; let mut quiet = 0u32; let mut tick = 0u32;
    while !stop.load(Ordering::Relaxed) { std::thread::sleep(std::time::Duration::from_millis(if quiet > 40 { 120 } else { 28 })); tick += 1; if tick % 80 == 0 && default_id(&e).map(|x| x.1 != id).unwrap_or(true) { break; } let mut got = false;
        while cap.GetNextPacketSize()? > 0 { let (mut p, mut k, mut fl) = (std::ptr::null_mut(), 0u32, 0u32); cap.GetBuffer(&mut p, &mut k, &mut fl, None, None)?; let k2 = k as usize; if fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 && !p.is_null() { for i in 0..k2 { let mut v = 0.; for j in 0..ch.min(2) { let o = i * ch + j; v += if float && bits == 32 { *(p as *const f32).add(o) } else if bits == 16 { *(p as *const i16).add(o) as f32 / 32768. } else if bits == 32 { *(p as *const i32).add(o) as f32 / 2147483648. } else { 0. }; } mono.push(v / ch.min(2) as f32); } got = true; } cap.ReleaseBuffer(k)?; }
        if !got { mono.extend(std::iter::repeat_n(0., 700)); } let l = mono.len(); if l > 2048 { mono.drain(..l - 2048); } let peak = mono.iter().fold(0f32, |a, b| a.max(b.abs())); let loud = peak > 0.0008; quiet = if loud { 0 } else { quiet.saturating_add(1) }; if quiet > 3 { if let Ok(mut d) = data.lock() { d.loud = false; d.bands = vec![0.; bands]; } continue; }
        let b = ls_core::extra::spectrum(&mono, rate, bands); if let Ok(mut d) = data.lock() { d.bands = b; let was = d.loud; d.loud = true; if !was { n.send(D_SOUND); } } }
    let _ = c.Stop(); Ok(())
}
