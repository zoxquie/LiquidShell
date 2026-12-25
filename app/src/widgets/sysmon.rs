use super::*;
use std::sync::{mpsc::*, Arc, Mutex};
use std::time::Duration;
use windows::{core::*, Win32::System::{Performance::*, SystemInformation::*, Threading::GetSystemTimes}};

#[derive(Clone, Default)]
pub struct Sample { pub cpu: f32, pub mem: f32, pub mem_used: u64, pub mem_total: u64, pub gpu: Option<f32>, pub net_down: Option<f64>, pub net_up: Option<f64>, pub disk: Option<f64> }
pub struct Monitor { pub data: Arc<Mutex<(Sample, Vec<(f32, f32, f32)>)>>, stop: Sender<()> }
const KEEP: usize = 60;

struct Pdh { q: PDH_HQUERY, gpu: Option<PDH_HCOUNTER> }
impl Pdh {
    unsafe fn open(gpu: bool) -> Option<Pdh> {
        let mut q = PDH_HQUERY::default(); if PdhOpenQueryW(None, 0, &mut q) != 0 { return None; }
        let add = |on: bool, p: PCWSTR| { if !on { return None; } let mut c = PDH_HCOUNTER::default(); (PdhAddEnglishCounterW(q, p, 0, &mut c) == 0).then_some(c) };
        let p = Pdh { gpu: add(gpu, w!("\\GPU Engine(*)\\Utilization Percentage")), q };
        PdhCollectQueryData(q); Some(p)
    }
    unsafe fn all(c: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
        let (mut n, mut k) = (0u32, 0u32); PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut n, &mut k, None); if n == 0 { return None; }
        let mut b = vec![0u64; n as usize / 8 + 1]; let p = b.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut n, &mut k, Some(p)) != 0 { return None; }
        Some((0..k as usize).map(|i| { let v = &*p.add(i); (v.szName.to_string().unwrap_or_default(), if v.FmtValue.CStatus <= 1 { v.FmtValue.Anonymous.doubleValue } else { 0. }) }).collect())
    }
    unsafe fn read(&self, s: &mut Sample) {
        if PdhCollectQueryData(self.q) != 0 { return; }
        // Like Task Manager: the busiest engine type is the headline number.
        s.gpu = self.gpu.and_then(|c| Self::all(c)).map(|v| { let mut m = std::collections::HashMap::<String, f64>::new(); for (n, x) in v { *m.entry(n.split("engtype_").nth(1).unwrap_or("").to_string()).or_default() += x; } m.values().cloned().fold(0., f64::max).min(100.) as f32 });
    }
}
impl Drop for Pdh { fn drop(&mut self) { unsafe { PdhCloseQuery(self.q); } } }
fn t(f: FILETIME) -> u64 { (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64 }

/// Bytes received and sent by physical network adapters since they started.
unsafe fn net_total() -> Option<(u64, u64)> {
    use windows::Win32::NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp}; let mut p = std::ptr::null_mut(); if GetIfTable2(&mut p).is_err() || p.is_null() { return None; }
    let t = &*p; let l = std::slice::from_raw_parts(t.Table.as_ptr(), t.NumEntries as usize); let r = l.iter().filter(|r| r.OperStatus == IfOperStatusUp && r.InterfaceAndOperStatusFlags._bitfield & 1 != 0).fold((0u64, 0u64), |a, r| (a.0 + r.InOctets, a.1 + r.OutOctets)); FreeMibTable(p as _); Some(r)
}
/// Bytes read and written by every physical disk. Needs no special rights.
unsafe fn disk_total() -> Option<u64> {
    use windows::Win32::{Storage::FileSystem::*, System::{Ioctl::*, IO::DeviceIoControl}}; let mut sum = None;
    for i in 0..16 { let n = crate::util::wide(&format!("\\\\.\\PhysicalDrive{i}")); let Ok(h) = CreateFileW(PCWSTR(n.as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None) else { continue }; let mut d = DISK_PERFORMANCE::default(); let mut k = 0; if DeviceIoControl(h, IOCTL_DISK_PERFORMANCE, None, 0, Some(&mut d as *mut _ as _), size_of::<DISK_PERFORMANCE>() as u32, Some(&mut k), None).is_ok() { *sum.get_or_insert(0) += d.BytesRead as u64 + d.BytesWritten as u64; } let _ = CloseHandle(h); } sum
}
impl Monitor {
    pub fn start(n: Notify, secs: f32, gpu: bool, net: bool, disk: bool) -> Monitor {
        let data = Arc::new(Mutex::new((Sample::default(), vec![]))); let (stop, rx) = channel(); let d = data.clone();
        std::thread::spawn(move || unsafe {
            let pdh = if gpu { Pdh::open(true) } else { None }; let times = || { let (mut i, mut k, mut u) = Default::default(); let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)); (t(i), t(k) + t(u)) };
            let (mut nl, mut dl, mut tl) = (net_total(), disk_total(), std::time::Instant::now()); let mut last = times(); let mut wait = 0.4f32;
            while matches!(rx.recv_timeout(Duration::from_secs_f32(wait)), Err(RecvTimeoutError::Timeout)) {
                wait = secs; let now = times(); let (di, da) = (now.0.wrapping_sub(last.0), now.1.wrapping_sub(last.1)); last = now;
                let mut s = Sample { cpu: if da > 0 { (100. - di as f32 / da as f32 * 100.).clamp(0., 100.) } else { 0. }, ..Default::default() };
                let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
                if GlobalMemoryStatusEx(&mut m).is_ok() { s.mem = m.dwMemoryLoad as f32; s.mem_total = m.ullTotalPhys; s.mem_used = m.ullTotalPhys - m.ullAvailPhys; }
                if let Some(p) = &pdh { p.read(&mut s); } let dt = tl.elapsed().as_secs_f64().max(0.05); tl = std::time::Instant::now();
                if net { let n = net_total(); if let (Some(a), Some(b)) = (nl, n) { s.net_down = Some(b.0.saturating_sub(a.0) as f64 / dt); s.net_up = Some(b.1.saturating_sub(a.1) as f64 / dt); } nl = n; } if disk { let n = disk_total(); if let (Some(a), Some(b)) = (dl, n) { s.disk = Some(b.saturating_sub(a) as f64 / dt); } dl = n; }
                if let Ok(mut d) = d.lock() { d.1.push((s.cpu, s.mem, s.gpu.unwrap_or(0.))); let x = d.1.len().saturating_sub(KEEP); d.1.drain(..x); d.0 = s; } n.send(D_SYS);
            }
        });
        Monitor { data, stop }
    }
}
impl Drop for Monitor { fn drop(&mut self) { let _ = self.stop.send(()); } }
