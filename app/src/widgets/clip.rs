//! Clipboard history. Text is stored encrypted with the Windows account; pictures stay in memory.
use crate::{secret, ui, util::*};
use ls_core::clipboard::History;
use std::collections::HashMap;
use windows::{core::*, Win32::{Foundation::*, System::{DataExchange::*, Memory::*, Ole::CF_DIB}}};
#[derive(Default)]
pub struct Clips { pub h: History, images: HashMap<u64, Vec<u8>>, pub loaded: bool, dirty: bool, skip: bool }
const IMG_MAX: usize = 16 << 20; const IMG_KEEP: usize = 6;
fn file() -> std::path::PathBuf { local_dir().join("clipboard.bin") }
unsafe fn has(name: PCWSTR) -> Option<u32> { let f = RegisterClipboardFormatW(name); (f != 0 && IsClipboardFormatAvailable(f).is_ok()).then_some(f) }
unsafe fn bytes(fmt: u32, max: usize) -> Option<Vec<u8>> { OpenClipboard(None).ok()?; let r = (|| { let g = HGLOBAL(GetClipboardData(fmt).ok()?.0); let n = GlobalSize(g); if n == 0 || n > max { return None; } let p = GlobalLock(g) as *const u8; if p.is_null() { return None; } let v = std::slice::from_raw_parts(p, n).to_vec(); let _ = GlobalUnlock(g); Some(v) })(); let _ = CloseClipboard(); r }
/// Password managers and private windows set these flags; anything marked is never read.
pub fn excluded() -> bool {
    unsafe {
        if has(w!("ExcludeClipboardContentFromMonitorProcessing")).is_some() || has(w!("Clipboard Viewer Ignore")).is_some() { return true; }
        if let Some(f) = has(w!("CanIncludeInClipboardHistory")) { return bytes(f, 64).is_none_or(|b| b.iter().all(|x| *x == 0)); } false
    }
}
impl Clips {
    pub fn load(&mut self) { if self.loaded { return; } self.loaded = true; if let Some(h) = std::fs::read(file()).ok().and_then(|b| secret::unprotect(&b)).and_then(|b| serde_json::from_slice::<History>(&b).ok()) { self.h = h; } }
    pub fn save(&mut self) { if !self.dirty { return; } self.dirty = false; let mut h = self.h.clone(); h.items.retain(|c| c.image.is_none()); if let Some(b) = serde_json::to_vec(&h).ok().and_then(|b| secret::protect(&b)) { let _ = ls_core::store::write_atomic(&file(), &b); } }
    pub fn unload(&mut self) { self.save(); *self = Clips::default(); }
    pub fn touch(&mut self) { self.dirty = true; }
    pub fn capture(&mut self, w: &ls_core::config::Widgets) -> bool {
        if std::mem::take(&mut self.skip) || excluded() { return false; } let now = unix_now(); let mut got = false;
        if let Some(t) = ui::clip_get() { got = self.h.add(t, None, now, w.clip_kb); }
        else if w.clip_images && unsafe { IsClipboardFormatAvailable(CF_DIB.0 as u32).is_ok() } {
            if let Some(b) = unsafe { bytes(CF_DIB.0 as u32, IMG_MAX) } { let k = b.iter().step_by(97).fold(b.len() as u64 | 1, |h, x| (h ^ *x as u64).wrapping_mul(0x100000001b3)); if self.h.items.first().and_then(|c| c.image) != Some(k) { self.images.insert(k, b); got = self.h.add("Picture".into(), Some(k), now, w.clip_kb); } }
        }
        if got { self.prune(w); self.dirty = true; } got
    }
    pub fn prune(&mut self, w: &ls_core::config::Widgets) {
        let n = self.h.items.len(); self.h.prune(unix_now(), w.clip_days, w.clip_items as usize); let mut k = 0; self.h.items.retain(|c| c.image.is_none() || { k += 1; k <= IMG_KEEP }); if self.h.items.len() != n { self.dirty = true; }
        let live: Vec<u64> = self.h.items.iter().filter_map(|c| c.image).collect(); self.images.retain(|i, _| live.contains(i));
    }
    /// A clipboard picture has no file header; add one so the normal decoder can read it.
    pub fn bmp(&self, k: u64) -> Option<Vec<u8>> {
        let d = self.images.get(&k)?; let u = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap())); let (hs, bpp, comp, used) = (u(0)?, u(12)? >> 16, u(16)?, u(32)?);
        let off = 14 + hs + if hs == 40 && comp == 3 { 12 } else { 0 } + if bpp <= 8 { (if used == 0 { 1u32 << bpp } else { used }) * 4 } else { 0 }; let mut v = b"BM".to_vec(); v.extend((14 + d.len() as u32).to_le_bytes()); v.extend([0; 4]); v.extend(off.to_le_bytes()); v.extend(d); Some(v)
    }
    pub fn copy(&mut self, id: u64) -> bool {
        let Some(c) = self.h.items.iter().find(|c| c.id == id).cloned() else { return false }; self.skip = true;
        match c.image { None => ui::clip_set(&c.text), Some(k) => { let Some(b) = self.images.get(&k) else { return false }; unsafe { if OpenClipboard(None).is_err() { return false; } let _ = EmptyClipboard(); let mut ok = false; if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, b.len()) { let p = GlobalLock(g) as *mut u8; if !p.is_null() { std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len()); let _ = GlobalUnlock(g); ok = SetClipboardData(CF_DIB.0 as u32, Some(HANDLE(g.0))).is_ok(); } } let _ = CloseClipboard(); ok } } }
    }
}
