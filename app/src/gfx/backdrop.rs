//! Where the glass gets the picture behind it: the wallpaper, or a copy of the screen.
use crate::util::*;
use windows::{core::*, Win32::{Foundation::*, Graphics::{Gdi::*, Imaging::*}, System::Com::*, UI::{Shell::*, WindowsAndMessaging::*}}};

#[derive(Clone, Default)]
pub struct Image { pub px: Vec<u8>, pub w: u32, pub h: u32 }

impl std::fmt::Debug for Image { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{}x{}", self.w, self.h) } }
/// Decodes any picture Windows knows into BGRA, scaled so that neither side exceeds `max`.
pub fn decode(wic: &IWICImagingFactory, src: &IWICBitmapSource, max: u32) -> Result<Image> {
    unsafe {
        let (mut w, mut h) = (0, 0); src.GetSize(&mut w, &mut h)?;
        if w == 0 || h == 0 { return Err(E_FAIL.into()); }
        let k = (max as f32 / w.max(h) as f32).min(1.);
        let (tw, th) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
        let mut s = src.clone();
        if k < 1. { let sc = wic.CreateBitmapScaler()?; sc.Initialize(&s, tw, th, WICBitmapInterpolationModeFant)?; s = sc.cast()?; }
        let c = wic.CreateFormatConverter()?;
        c.Initialize(&s, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0., WICBitmapPaletteTypeCustom)?;
        let mut px = vec![0u8; (tw * th * 4) as usize]; c.CopyPixels(std::ptr::null(), tw * 4, &mut px)?;
        Ok(Image { px, w: tw, h: th })
    }
}
pub fn load_file(wic: &IWICImagingFactory, path: &str, max: u32) -> Result<Image> {
    unsafe { let d = wic.CreateDecoderFromFilename(&HSTRING::from(path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?; decode(wic, &d.GetFrame(0)?.cast()?, max) }
}
pub fn load_bytes(wic: &IWICImagingFactory, b: &[u8], max: u32) -> Result<Image> {
    unsafe { let s = wic.CreateStream()?; s.InitializeFromMemory(b)?; let d = wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?; decode(wic, &d.GetFrame(0)?.cast()?, max) }
}

pub struct Wallpaper { pub path: String, pub color: [u8; 3], pub pos: DESKTOP_WALLPAPER_POSITION, pub mon: RECT }
/// What Windows shows on the monitor that contains `r`.
pub fn wallpaper_for(r: &RECT) -> Wallpaper {
    unsafe {
        let mon = monitor_info(MonitorFromRect(r, MONITOR_DEFAULTTONEAREST)).rcMonitor;
        let c = GetSysColor(COLOR_BACKGROUND); let mut out = Wallpaper { path: String::new(), color: [(c >> 16) as u8, (c >> 8) as u8, c as u8], pos: DWPOS_FILL, mon };
        if let Ok(d) = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL) {
            if let Ok(p) = d.GetPosition() { out.pos = p; }
            if let Ok(c) = d.GetBackgroundColor() { out.color = [(c.0 >> 16) as u8, (c.0 >> 8) as u8, c.0 as u8]; }
            for i in 0..d.GetMonitorDevicePathCount().unwrap_or(0) {
                let Ok(id) = d.GetMonitorDevicePathAt(i) else { continue };
                if d.GetMonitorRECT(PCWSTR(id.0)).map(|x| x.left == mon.left && x.top == mon.top).unwrap_or(false) { if let Ok(p) = d.GetWallpaper(PCWSTR(id.0)) { out.path = take_pwstr(p); } }
                else { CoTaskMemFree(Some(id.0 as _)); }
            }
        }
        if out.path.is_empty() {
            let mut b = [0u16; 520]; let _ = SystemParametersInfoW(SPI_GETDESKWALLPAPER, 520, Some(b.as_mut_ptr() as _), Default::default()); out.path = from_wide(&b);
        }
        out
    }
}
/// Windows that another program put behind the desktop icons, such as animated wallpaper apps.
fn live_windows() -> Vec<HWND> {
    unsafe extern "system" fn kid(h: HWND, l: LPARAM) -> windows::core::BOOL { unsafe { let v = &mut *(l.0 as *mut (u32, Vec<HWND>)); let r = window_rect(h); if IsWindowVisible(h).as_bool() && crate::shell::pid_of(h) != v.0 && r.right - r.left >= 320 && r.bottom - r.top >= 200 { v.1.push(h); } true.into() } }
    unsafe extern "system" fn top(h: HWND, l: LPARAM) -> windows::core::BOOL { unsafe { if ["Progman", "WorkerW"].contains(&crate::util::class_name(h).as_str()) { let _ = EnumChildWindows(Some(h), Some(kid), l); } true.into() } }
    let mut v = (crate::shell::trays().first().map(|t| crate::shell::pid_of(*t)).unwrap_or(0), vec![]); unsafe { let _ = EnumWindows(Some(top), LPARAM(&mut v as *mut _ as isize)); } v.1
}
pub fn has_live() -> bool { !live_windows().is_empty() }
/// The picture an animated wallpaper is showing under `r` right now, and how it was read.
pub fn live_region(r: &RECT) -> Option<(Image, &'static str)> {
    let list = live_windows(); if list.is_empty() { return None; } let (w, h) = (r.right - r.left, r.bottom - r.top); if w <= 0 || h <= 0 { return None; }
    // While a window covers the desktop, keep showing the last picture that could be read.
    static KEPT: std::sync::Mutex<Vec<(RECT, Image)>> = std::sync::Mutex::new(vec![]); let new = read_live(list, r, w, h); let Ok(mut k) = KEPT.lock() else { return new };
    if let Some((i, _)) = &new { if h <= 160 { k.retain(|x| x.0 != *r); if k.len() > 11 { k.remove(0); } k.push((*r, i.clone())); } return new; }
    let c = k.iter().rev().find(|x| x.0.left <= r.left && x.0.right >= r.right && x.0.top <= r.top + 8 && x.0.bottom >= r.bottom - 8)?; Some((c.1.cut(r.left - c.0.left, r.top - c.0.top, w as u32, h as u32), "memory"))
}
fn read_live(list: Vec<HWND>, r: &RECT, w: i32, h: i32) -> Option<(Image, &'static str)> {
    for x in list { let q = window_rect(x); if q.left > r.left + 4 || q.right < r.right - 4 || q.top > r.top + 4 || q.bottom < r.bottom - 60 || unsafe { IsHungAppWindow(x) }.as_bool() { continue; } if let Some(full) = print(x, &q) { if full.px.chunks_exact(4).step_by(97).any(|p| p[0] | p[1] | p[2] != 0) { return Some((full.cut(r.left - q.left, r.top - q.top, w as u32, h as u32), "window")); } } }
    // Otherwise mirror the strip of desktop next to it, if nothing covers that.
    if h > 160 { return None; } let up = RECT { top: r.top - h, bottom: r.top, ..*r }; let clear = (0..12).all(|i| unsafe { let p = POINT { x: r.left + w * (2 * i + 1) / 24, y: r.top - h / 2 }; ["Progman", "WorkerW"].contains(&crate::util::class_name(GetAncestor(WindowFromPoint(p), GA_ROOT)).as_str()) }); if !clear { return None; }
    let mut i = screen_region(&up)?; let n = i.w as usize * 4; let f: Vec<u8> = i.px.chunks_exact(n).rev().flatten().copied().collect(); i.px = f; Some((i, "mirror"))
}
fn print(x: HWND, q: &RECT) -> Option<Image> { draw(q.right - q.left, q.bottom - q.top, |dc, _| unsafe { windows::Win32::Storage::Xps::PrintWindow(x, dc, windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2)).as_bool() }) }
/// Renders the part of the wallpaper lying under `r`, laid out the way Windows does it.
pub fn wallpaper_region(wic: &IWICImagingFactory, r: &RECT) -> Image {
    if let Some((i, _)) = live_region(r) { return i; }
    let wp = wallpaper_for(r); let (w, h) = ((r.right - r.left).max(1) as u32, (r.bottom - r.top).max(1) as u32);
    let mut out = Image { px: [wp.color[0], wp.color[1], wp.color[2], 255].repeat((w * h) as usize), w, h };
    let span = wp.pos == DWPOS_SPAN;
    let area = if span { virtual_screen() } else { wp.mon }; let (aw, ah) = ((area.right - area.left) as f32, (area.bottom - area.top) as f32);
    let Ok(img) = (unsafe { (|| -> Result<Image> {
        let d = wic.CreateDecoderFromFilename(&HSTRING::from(&wp.path), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?; let f = d.GetFrame(0)?;
        let (mut iw, mut ih) = (0, 0); f.GetSize(&mut iw, &mut ih)?;
        if wp.pos == DWPOS_CENTER || wp.pos == DWPOS_TILE { return decode(wic, &f.cast()?, u32::MAX); }
        let need = (aw / iw as f32).max(ah / ih as f32).min(1.); decode(wic, &f.cast()?, ((iw.max(ih) as f32) * need).ceil() as u32)
    })() }) else { return out };
    let (iw, ih) = (img.w as f32, img.h as f32);
    let (sx, sy) = match wp.pos { DWPOS_STRETCH => (aw / iw, ah / ih), DWPOS_FIT => { let k = (aw / iw).min(ah / ih); (k, k) } DWPOS_CENTER | DWPOS_TILE => (1., 1.), _ => { let k = (aw / iw).max(ah / ih); (k, k) } };
    let tile = wp.pos == DWPOS_TILE;
    let (ox, oy) = if tile { (0., 0.) } else { ((aw - iw * sx) / 2., (ah - ih * sy) / 2.) };
    for y in 0..h {
        let fy = ((r.top - area.top) as f32 + y as f32 + 0.5 - oy) / sy; 
        for x in 0..w {
            let fx = ((r.left - area.left) as f32 + x as f32 + 0.5 - ox) / sx;
            let (mut ix, mut iy) = (fx.floor() as i64, fy.floor() as i64);
            if tile { ix = ix.rem_euclid(img.w as i64); iy = iy.rem_euclid(img.h as i64); }
            if ix < 0 || iy < 0 || ix >= img.w as i64 || iy >= img.h as i64 { continue; }
            let s = ((iy as u32 * img.w + ix as u32) * 4) as usize; let d = ((y * w + x) * 4) as usize;
            out.px[d..d + 4].copy_from_slice(&img.px[s..s + 4]);
        }
    }
    out
}

/// Copies the screen under `r`. Windows marked as excluded from capture are skipped by the compositor.
pub fn screen_region(r: &RECT) -> Option<Image> { draw(r.right - r.left, r.bottom - r.top, |dc, sdc| unsafe { BitBlt(dc, 0, 0, r.right - r.left, r.bottom - r.top, Some(sdc), r.left, r.top, SRCCOPY).is_ok() }) }
fn draw(w: i32, h: i32, f: impl Fn(HDC, HDC) -> bool) -> Option<Image> {
    unsafe {
        if w <= 0 || h <= 0 { return None; }
        let sdc = GetDC(None); let dc = CreateCompatibleDC(Some(sdc));
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut(); let mut out = None;
        if let Ok(b) = CreateDIBSection(Some(sdc), &bi, DIB_RGB_COLORS, &mut bits, None, 0) {
            let old = SelectObject(dc, b.into());
            if f(dc, sdc) { let _ = GdiFlush(); let mut px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec(); px.chunks_exact_mut(4).for_each(|p| p[3] = 255); out = Some(Image { px, w: w as u32, h: h as u32 }); }
            SelectObject(dc, old); let _ = DeleteObject(b.into());
        }
        let _ = DeleteDC(dc); ReleaseDC(None, sdc); out
    }
}
impl Image {
    /// Copies a part, repeating the last row or column past the edge.
    pub fn cut(&self, x: i32, y: i32, w: u32, h: u32) -> Image { let mut px = Vec::with_capacity((w * h * 4) as usize); for b in 0..h as i32 { let sy = (y + b).clamp(0, self.h as i32 - 1) as usize; for a in 0..w as i32 { let sx = (x + a).clamp(0, self.w as i32 - 1) as usize; let o = (sy * self.w as usize + sx) * 4; px.extend_from_slice(&self.px[o..o + 4]); } } Image { px, w, h } }
    /// Average color, used for automatic text contrast.
    pub fn average(&self) -> ls_core::color::Rgb {
        let step = (self.px.len() / 4 / 2000).max(1); let (mut s, mut n) = ([0u64; 3], 0u64);
        for p in self.px.chunks_exact(4).step_by(step) { for i in 0..3 { s[i] += p[i] as u64; } n += 1; }
        let n = n.max(1); ls_core::color::Rgb((s[2] / n) as u8, (s[1] / n) as u8, (s[0] / n) as u8)
    }
    /// Average colors of the darkest and brightest parts, so text can stay readable over uneven backgrounds.
    pub fn extremes(&self) -> (ls_core::color::Rgb, ls_core::color::Rgb) {
        use ls_core::color::Rgb; let (nx, ny) = ((self.w / 90).clamp(1, 24) as usize, (self.h / 90).clamp(1, 16) as usize); let (w, h) = (self.w as usize, self.h as usize); let mut t = vec![];
        for j in 0..ny { for i in 0..nx { let (mut s, mut n) = ([0u64; 3], 0u64); for y in (h * j / ny..h * (j + 1) / ny).step_by(7) { for x in (w * i / nx..w * (i + 1) / nx).step_by(7) { let p = &self.px[(y * w + x) * 4..]; for k in 0..3 { s[k] += p[k] as u64; } n += 1; } } let n = n.max(1); t.push(Rgb((s[2] / n) as u8, (s[1] / n) as u8, (s[0] / n) as u8)); } }
        t.sort_by(|a, b| a.luminance().total_cmp(&b.luminance())); (t[0], t[t.len() - 1])
    }
    pub fn hash(&self) -> u64 {
        let mut h = 0xcbf29ce484222325u64;
        for c in self.px.chunks_exact(8) { h = (h ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x100000001b3).rotate_left(5); }
        h
    }
}
