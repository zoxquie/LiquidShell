//! GPU rendering shared by every window: one D3D11 device, one glass shader, Direct2D for content.
pub mod backdrop;
pub mod icons;
use crate::util::*;
use ls_core::{color::Rgb, material::{Material, P}};
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Direct2D::{Common::*, *}, Direct3D::{Fxc::*, *}, Direct3D11::*, DirectComposition::*, DirectWrite::*, Dxgi::{Common::*, *}, Gdi::*, Imaging::*}, System::Com::*, UI::WindowsAndMessaging::*}};
use windows_numerics::{Matrix3x2, Vector2};

pub type Color = [f32; 4];
pub fn rgba(c: Rgb, a: f32) -> Color { let f = c.f(); [f[0], f[1], f[2], a] }
pub fn fade(c: Color, k: f32) -> Color { [c[0], c[1], c[2], c[3] * k] }
fn cf(c: Color) -> D2D1_COLOR_F { D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] } }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl R {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> R { R { x, y, w, h } }
    pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h }
    pub fn inset(&self, a: f32) -> R { R { x: self.x + a, y: self.y + a, w: (self.w - 2. * a).max(0.), h: (self.h - 2. * a).max(0.) } }
    pub fn r(&self) -> f32 { self.x + self.w }
    pub fn b(&self) -> f32 { self.y + self.h }
    pub fn and(&self, o: &R) -> R { let x = self.x.max(o.x); let y = self.y.max(o.y); R { x, y, w: (self.r().min(o.r()) - x).max(0.), h: (self.b().min(o.b()) - y).max(0.) } }
    fn d(&self) -> D2D_RECT_F { D2D_RECT_F { left: self.x, top: self.y, right: self.r(), bottom: self.b() } }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Bg { Window, Wallpaper(R), None }
#[derive(Clone, Debug, PartialEq)]
pub struct Glass { pub rect: R, pub mat: Material, pub body: Rgb, pub alpha: f32, pub bg: Bg, pub taps: f32, /// Drops (x, y, radius, reach) that melt into the shape.
    pub drops: [[f32; 4]; 2] }
#[derive(PartialEq)]
pub enum Cmd {
    Glass(Box<Glass>), Fill(R, f32, Color), Stroke(R, f32, f32, Color), Grad(R, f32, Color, Color, bool), GradStroke(R, f32, f32, Color, Color),
    Line(f32, f32, f32, f32, f32, Color), Circle(f32, f32, f32, Color), Text(IDWriteTextLayout, f32, f32, Color), Icon(&'static str, R, Color, f32),
    Img(u64, R, f32, f32), /// Upside down, for reflections
    Mirror(u64, R, f32), Wall(R, f32), Poly(Vec<(f32, f32)>, f32, Color, Option<Color>), Clip(R), Unclip, /// Turns and stretches what follows: a 2x3 matrix in window units, until Pop
    Push([f32; 6]), Pop,
}

#[repr(C)] #[derive(Default, Clone, Copy)]
struct Consts { rect: [f32; 4], shape: [f32; 4], tint: [f32; 4], body: [f32; 4], tone: [f32; 4], border: [f32; 4], edge: [f32; 4], lens: [f32; 4], shadow: [f32; 4], map: [f32; 4], target: [f32; 4], blob: [f32; 4], blob2: [f32; 4] }

pub struct Tex { pub srv: ID3D11ShaderResourceView, pub w: f32, pub h: f32 }
/// The part of the desktop behind a window, in window pixels.
pub struct Behind { pub tex: Rc<Tex>, pub ox: f32, pub oy: f32, pub scale: f32 }

pub struct Gpu {
    pub dev: ID3D11Device, pub ctx: ID3D11DeviceContext, pub d2d: ID2D1DeviceContext, factory: ID2D1Factory1, pub dw: IDWriteFactory,
    dcomp: Option<IDCompositionDevice>, pub wic: Option<IWICImagingFactory>, pub hardware: bool, pub adapter: String,
    vs: ID3D11VertexShader, ps: ID3D11PixelShader, cb: ID3D11Buffer, smp: ID3D11SamplerState, blend: ID3D11BlendState, raster: ID3D11RasterizerState,
    round: ID2D1StrokeStyle, formats: RefCell<HashMap<String, IDWriteTextFormat>>, layouts: RefCell<HashMap<(String, u32), IDWriteTextLayout>>,
    images: RefCell<HashMap<u64, ID2D1Bitmap1>>, icons: RefCell<HashMap<&'static str, ID2D1PathGeometry>>,
    pub wall: RefCell<Option<(Rc<Tex>, ID2D1Bitmap1)>>, pub frames: std::cell::Cell<u64>, wine: bool,
}

const SHADER: &str = include_str!("glass.hlsl");
fn compile(entry: &str, target: &str) -> Result<Vec<u8>> {
    // Compiled once per shader version, then loaded from the cache.
    let key = hash_str(&format!("{SHADER}{entry}"));
    let path = local_dir().join("cache").join(format!("{entry}-{key:016x}.cso"));
    if let Ok(b) = std::fs::read(&path) { if b.starts_with(b"DXBC") { return Ok(b); } }
    let e = std::ffi::CString::new(entry).unwrap(); let t = std::ffi::CString::new(target).unwrap();
    let (mut code, mut err) = (None, None);
    unsafe {
        let r = D3DCompile(SHADER.as_ptr() as _, SHADER.len(), None, None, None, PCSTR(e.as_ptr() as _), PCSTR(t.as_ptr() as _), D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut err));
        if let Err(x) = r { if let Some(m) = err { let m: ID3DBlob = m; log(&format!("shader: {}", String::from_utf8_lossy(std::slice::from_raw_parts(m.GetBufferPointer() as _, m.GetBufferSize())))); } return Err(x); }
        let c: ID3DBlob = code.unwrap();
        let b = std::slice::from_raw_parts(c.GetBufferPointer() as *const u8, c.GetBufferSize()).to_vec();
        let _ = ls_core::store::write_atomic(&path, &b);
        Ok(b)
    }
}

impl Gpu {
    pub fn new() -> Result<Gpu> {
        unsafe {
            let mut got = None;
            let forced = std::env::var("LS_WARP").is_ok();
            for ty in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
                if forced && ty == D3D_DRIVER_TYPE_HARDWARE { continue; }
                let (mut dev, mut ctx) = (None, None);
                let r = D3D11CreateDevice(None, ty, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED, Some(&[D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0]), D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx));
                match r { Ok(()) => { got = Some((dev.unwrap(), ctx.unwrap(), ty == D3D_DRIVER_TYPE_HARDWARE)); break; } Err(e) => log(&format!("graphics device {ty:?}: {e}")) }
            }
            let (dev, ctx, hardware): (ID3D11Device, ID3D11DeviceContext, bool) = got.ok_or_else(|| Error::from(E_FAIL))?;
            let dxgi: IDXGIDevice1 = dev.cast()?;
            let _ = dxgi.SetMaximumFrameLatency(1);
            let adapter = dxgi.GetAdapter().and_then(|a| a.GetDesc()).map(|d| from_wide(&d.Description)).unwrap_or_default();
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d = factory.CreateDevice(&dxgi)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            d2d.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let dcomp: Option<IDCompositionDevice> = if std::env::var("LS_LAYERED").is_ok() { None } else { DCompositionCreateDevice(&dxgi).ok() };
            let wic = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok();
            let (vb, pb) = (compile("vs", "vs_4_0")?, compile("ps", "ps_4_0")?);
            let (mut vs, mut ps, mut cb, mut smp, mut blend, mut raster) = (None, None, None, None, None, None);
            dev.CreateVertexShader(&vb, None, Some(&mut vs))?; dev.CreatePixelShader(&pb, None, Some(&mut ps))?;
            dev.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: size_of::<Consts>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut cb))?;
            dev.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_MIRROR, AddressV: D3D11_TEXTURE_ADDRESS_MIRROR, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxLOD: f32::MAX, MaxAnisotropy: 1, ComparisonFunc: D3D11_COMPARISON_NEVER, ..Default::default() }, Some(&mut smp))?;
            let mut bd = D3D11_BLEND_DESC::default();
            bd.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC { BlendEnable: true.into(), SrcBlend: D3D11_BLEND_ONE, DestBlend: D3D11_BLEND_INV_SRC_ALPHA, BlendOp: D3D11_BLEND_OP_ADD, SrcBlendAlpha: D3D11_BLEND_ONE, DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA, BlendOpAlpha: D3D11_BLEND_OP_ADD, RenderTargetWriteMask: 15 };
            dev.CreateBlendState(&bd, Some(&mut blend))?;
            dev.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, ScissorEnable: true.into(), DepthClipEnable: true.into(), ..Default::default() }, Some(&mut raster))?;
            let round = factory.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES1 { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 4., ..Default::default() }, None)?;
            Ok(Gpu { dev, ctx, d2d, factory: factory.clone(), dw, dcomp, wic, hardware, adapter, vs: vs.unwrap(), ps: ps.unwrap(), cb: cb.unwrap(), smp: smp.unwrap(), blend: blend.unwrap(), raster: raster.unwrap(), round: round.into(), formats: Default::default(), layouts: Default::default(), images: Default::default(), icons: Default::default(), wall: Default::default(), frames: Default::default(), wine: windows::Win32::System::LibraryLoader::GetProcAddress(windows::Win32::System::LibraryLoader::GetModuleHandleW(w!("ntdll.dll"))?, s!("wine_get_version")).is_some() })
        }
    }
    pub fn composited(&self) -> bool { self.dcomp.is_some() }
    /// Asks Windows to take back memory the program has freed but still holds.
    pub fn give_back() { #[repr(C)] struct H(u32, u32); let h = H(1, 0); unsafe { let _ = windows::Win32::System::Memory::HeapSetInformation(None, windows::Win32::System::Memory::HeapOptimizeResources, Some(&h as *const _ as _), 8); } }
    pub fn trim(&self) { self.layouts.borrow_mut().clear(); self.images.borrow_mut().clear(); unsafe { self.ctx.ClearState(); self.ctx.Flush(); if let Ok(d) = self.dev.cast::<IDXGIDevice3>() { d.Trim(); } } }

    // ---- text --------------------------------------------------------------
    pub fn text(&self, s: &str, font: &str, size: f32, weight: u32, width: f32, align: u8, wrap: bool) -> IDWriteTextLayout {
        let key = (format!("{s}\u{1}{font}\u{1}{align}{wrap}{}", (width * 2.) as i32), (size * 8.) as u32 * 1000 + weight);
        if let Some(l) = self.layouts.borrow().get(&key) { return l.clone(); }
        let fk = format!("{font}/{size}/{weight}/{align}/{wrap}");
        let fmt = self.formats.borrow_mut().entry(fk).or_insert_with(|| unsafe {
            let f = self.dw.CreateTextFormat(&HSTRING::from(font), None, DWRITE_FONT_WEIGHT(weight as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, w!("en-us")).expect("text format");
            let _ = f.SetTextAlignment(match align { 1 => DWRITE_TEXT_ALIGNMENT_CENTER, 2 => DWRITE_TEXT_ALIGNMENT_TRAILING, _ => DWRITE_TEXT_ALIGNMENT_LEADING });
            let _ = f.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP });
            if !wrap { if let Ok(e) = self.dw.CreateEllipsisTrimmingSign(&f) { let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &e); } }
            f
        }).clone();
        let w: Vec<u16> = s.encode_utf16().collect();
        let l = unsafe { self.dw.CreateTextLayout(&w, &fmt, width.max(1.), 100000.).expect("text layout") };
        let mut m = self.layouts.borrow_mut(); if m.len() > 900 { m.clear(); } if self.formats.borrow().len() > 80 { self.formats.borrow_mut().clear(); }
        m.insert(key, l.clone()); l
    }
    pub fn measure(l: &IDWriteTextLayout) -> (f32, f32) { let mut m = DWRITE_TEXT_METRICS::default(); unsafe { let _ = l.GetMetrics(&mut m); } (m.widthIncludingTrailingWhitespace, m.height) }
    pub fn has_font(&self, name: &str) -> bool {
        unsafe { let mut c = None; let _ = self.dw.GetSystemFontCollection(&mut c, false); let (mut i, mut e) = (0, BOOL(0)); c.is_some_and(|c| c.FindFamilyName(&HSTRING::from(name), &mut i, &mut e).is_ok() && e.as_bool()) }
    }

    // ---- textures ------------------------------------------------------------
    pub fn texture(&self, px: &[u8], w: u32, h: u32) -> Result<Tex> {
        unsafe {
            let d = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 0, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32, CPUAccessFlags: 0, MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32 };
            let mut t = None; self.dev.CreateTexture2D(&d, None, Some(&mut t))?; let t = t.unwrap();
            self.ctx.UpdateSubresource(&t, 0, None, px.as_ptr() as _, w * 4, 0);
            let mut s = None; self.dev.CreateShaderResourceView(&t, None, Some(&mut s))?; let srv = s.unwrap();
            self.ctx.GenerateMips(&srv);
            Ok(Tex { srv, w: w as f32, h: h as f32 })
        }
    }
    /// `px` is BGRA with premultiplied alpha.
    pub fn image(&self, key: u64, px: &[u8], w: u32, h: u32) { if let Ok(b) = self.bitmap(px, w, h) { let mut m = self.images.borrow_mut(); if m.len() > 220 { m.clear(); } m.insert(key, b); } }
    pub fn has_image(&self, key: u64) -> bool { self.images.borrow().contains_key(&key) }
    pub fn bitmap(&self, px: &[u8], w: u32, h: u32) -> Result<ID2D1Bitmap1> {
        if px.len() < (w * h * 4) as usize || w == 0 || h == 0 { return Err(E_INVALIDARG.into()); }
        unsafe { self.d2d.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as _), w * 4, &D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96., ..Default::default() }) }
    }

    // ---- frame ---------------------------------------------------------------
    fn draw(&self, tex: &ID3D11Texture2D, w: u32, h: u32, scale: f32, cmds: &[Cmd], behind: Option<&Behind>) -> Result<()> {
        unsafe {
            let mut rtv = None; self.dev.CreateRenderTargetView(tex, None, Some(&mut rtv))?; let rtv: ID3D11RenderTargetView = rtv.unwrap();
            self.ctx.ClearRenderTargetView(&rtv, &[0.; 4]);
            let surf: IDXGISurface = tex.cast()?;
            let bmp = self.d2d.CreateBitmapFromDxgiSurface(&surf, Some(&D2D1_BITMAP_PROPERTIES1 { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96., bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW, ..Default::default() }))?;
            self.d2d.SetTarget(&bmp);
            let brush = self.d2d.CreateSolidColorBrush(&cf([0.; 4]), None)?;
            let xf = Matrix3x2 { M11: scale, M12: 0., M21: 0., M22: scale, M31: 0., M32: 0. };
            let mut clips: Vec<R> = vec![]; let mut open = false; let mut result = Ok(());
            let mut cur = xf; let mut stack: Vec<Matrix3x2> = vec![]; let begin = |clips: &[R], open: &mut bool, cur: &Matrix3x2| { if !*open { self.d2d.BeginDraw(); self.d2d.SetTransform(cur); for c in clips { self.d2d.PushAxisAlignedClip(&c.d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); } *open = true; } };
            for c in cmds {
                if let Cmd::Glass(g) = c {
                    if open { for _ in &clips { self.d2d.PopAxisAlignedClip(); } result = result.and(self.d2d.EndDraw(None, None)); open = false; }
                    self.glass(&rtv, w, h, scale, g, clips.last(), behind);
                    continue;
                }
                begin(&clips, &mut open, &cur);
                let d = &self.d2d;
                // Wine's Direct2D skips the premultiply step for gradients; real Windows does it.
                let pm = |c: Color| if self.wine { [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]] } else { c };
                let set = |c: &Color| { brush.SetColor(&cf(*c)); &brush };
                let rr = |r: &R, rad: f32| D2D1_ROUNDED_RECT { rect: r.d(), radiusX: rad.min(r.w / 2.).min(r.h / 2.), radiusY: rad.min(r.w / 2.).min(r.h / 2.) };
                let grad = |r: &R, a: &Color, b: &Color, horiz: bool| -> Result<ID2D1LinearGradientBrush> {
                    let rt: ID2D1RenderTarget = d.cast()?; let s = rt.CreateGradientStopCollection(&[D2D1_GRADIENT_STOP { position: 0., color: cf(pm(*a)) }, D2D1_GRADIENT_STOP { position: 1., color: cf(pm(*b)) }], D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
                    d.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { X: r.x, Y: r.y }, endPoint: if horiz { Vector2 { X: r.r(), Y: r.y } } else { Vector2 { X: r.x, Y: r.b() } } }, None, &s)
                };
                match c {
                    Cmd::Fill(r, rad, c) => if *rad < 0.5 { d.FillRectangle(&r.d(), set(c)) } else { d.FillRoundedRectangle(&rr(r, *rad), set(c)) },
                    Cmd::Stroke(r, rad, w, c) => d.DrawRoundedRectangle(&rr(&r.inset(w / 2.), rad - w / 2.), set(c), *w, None),
                    Cmd::Grad(r, rad, a, b, hz) => if let Ok(g) = grad(r, a, b, *hz) { d.FillRoundedRectangle(&rr(r, *rad), &g) },
                    Cmd::GradStroke(r, rad, w, a, b) => if let Ok(g) = grad(r, a, b, false) { d.DrawRoundedRectangle(&rr(&r.inset(w / 2.), rad - w / 2.), &g, *w, None) },
                    Cmd::Line(x, y, x2, y2, w, c) => d.DrawLine(Vector2 { X: *x, Y: *y }, Vector2 { X: *x2, Y: *y2 }, set(c), *w, &self.round),
                    Cmd::Circle(x, y, r, c) => d.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: *x, Y: *y }, radiusX: *r, radiusY: *r }, set(c)),
                    Cmd::Text(l, x, y, c) => d.DrawTextLayout(Vector2 { X: *x, Y: *y }, l, set(c), D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT),
                    Cmd::Icon(n, r, c, w) => {
                        let k = r.w / 24.;
                        if let Some(g) = self.icon(n) {
                            d.SetTransform(&mul(&Matrix3x2 { M11: k, M12: 0., M21: 0., M22: k, M31: r.x, M32: r.y }, &cur));
                            d.DrawGeometry(&g, set(c), *w / k, &self.round); d.SetTransform(&cur);
                        }
                    }
                    Cmd::Img(k, r, rad, a) => if let Some(b) = self.images.borrow().get(k) { self.img(b, r, *rad, *a, None); },
                    Cmd::Mirror(k, r, a) => if let Some(b) = self.images.borrow().get(k) { d.SetTransform(&mul(&Matrix3x2 { M11: 1., M12: 0., M21: 0., M22: -1., M31: 0., M32: 2. * r.y + r.h }, &cur)); self.img(b, r, 0., *a, None); d.SetTransform(&cur); },
                    Cmd::Wall(r, rad) => if let Some((_, b)) = self.wall.borrow().as_ref() { self.img(b, r, *rad, 1., Some(cover(b, r))); },
                    Cmd::Poly(p, w, c, fill) => if p.len() > 1 { if let Ok(g) = self.factory.CreatePathGeometry() { if let Ok(s) = g.Open() {
                        let v: Vec<Vector2> = p.iter().map(|p| Vector2 { X: p.0, Y: p.1 }).collect();
                        s.BeginFigure(v[0], if fill.is_some() { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW }); s.AddLines(&v[1..]);
                        s.EndFigure(if fill.is_some() { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN }); if s.Close().is_ok() { if let Some(f) = fill { d.FillGeometry(&g, set(f), None) } else { d.DrawGeometry(&g, set(c), *w, &self.round) } }
                    } } },
                    Cmd::Clip(r) => { let r = clips.last().map(|c| c.and(r)).unwrap_or(*r); d.PushAxisAlignedClip(&r.d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE); clips.push(r); }
                    Cmd::Unclip => if clips.pop().is_some() { d.PopAxisAlignedClip(); },
                    Cmd::Push(m) => { stack.push(cur); cur = mul(&Matrix3x2 { M11: m[0], M12: m[1], M21: m[2], M22: m[3], M31: m[4], M32: m[5] }, &cur); d.SetTransform(&cur); }
                    Cmd::Pop => if let Some(m) = stack.pop() { cur = m; d.SetTransform(&cur); },
                    Cmd::Glass(_) => {}
                }
            }
            if open { for _ in &clips { self.d2d.PopAxisAlignedClip(); } result = result.and(self.d2d.EndDraw(None, None)); }
            self.d2d.SetTarget(None);
            self.frames.set(self.frames.get() + 1);
            result
        }
    }
    /// Draws off screen and returns the BGRA pixels; used by the self-test.
    pub fn offscreen(&self, w: u32, h: u32, cmds: &[Cmd]) -> Result<Vec<u8>> {
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, ..Default::default() };
            let (mut t, mut s) = (None, None); self.dev.CreateTexture2D(&d, None, Some(&mut t))?; d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32; self.dev.CreateTexture2D(&d, None, Some(&mut s))?; let (t, s): (ID3D11Texture2D, ID3D11Texture2D) = (t.unwrap(), s.unwrap());
            self.draw(&t, w, h, 1., cmds, None)?; self.ctx.CopyResource(&s, &t); let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(&s, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let mut v = vec![]; for y in 0..h as usize { v.extend(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w as usize * 4)); } self.ctx.Unmap(&s, 0); Ok(v)
        }
    }
    unsafe fn img(&self, b: &ID2D1Bitmap1, r: &R, rad: f32, a: f32, src: Option<R>) {
        let s = b.GetSize(); let src = src.unwrap_or(R::new(0., 0., s.width, s.height));
        let sx = r.w / src.w; let sy = r.h / src.h;
        let m = Matrix3x2 { M11: sx, M12: 0., M21: 0., M22: sy, M31: r.x - src.x * sx, M32: r.y - src.y * sy };
        let p = D2D1_BRUSH_PROPERTIES { opacity: a, transform: m };
        if let Ok(br) = self.d2d.CreateBitmapBrush(b, Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR }), Some(&p)) {
            self.d2d.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r.d(), radiusX: rad, radiusY: rad }, &br);
        }
    }
    unsafe fn glass(&self, rtv: &ID3D11RenderTargetView, w: u32, h: u32, s: f32, g: &Glass, clip: Option<&R>, behind: Option<&Behind>) {
        let m = &g.mat; let wall = self.wall.borrow();
        let (srv, map, ts) = match &g.bg {
            Bg::Window => match behind { Some(b) => (Some(&b.tex.srv), [b.scale / b.tex.w, b.scale / b.tex.h, b.ox * b.scale / b.tex.w, b.oy * b.scale / b.tex.h], b.scale), None => (None, [0.; 4], 1.) },
            Bg::Wallpaper(r) => match wall.as_ref() { Some((t, b)) => { let c = cover(b, r); let k = 1. / (r.w * s); (Some(&t.srv), [c.w * k / t.w, c.h / (r.h * s) / t.h, (c.x - r.x / r.w * c.w) / t.w, (c.y - r.y / r.h * c.h) / t.h], c.w / (r.w * s)) } None => (None, [0.; 4], 1.) },
            Bg::None => (None, [0.; 4], 1.),
        };
        let blur = m.g(P::Blur) * s; let taps = g.taps;
        let lod = (blur * ts * 3.2 / taps.sqrt()).max(1.).log2();
        let c3 = |c: Rgb, a: f32| { let f = c.f(); [f[0], f[1], f[2], a] };
        let c = Consts {
            rect: [g.rect.x * s, g.rect.y * s, g.rect.w * s, g.rect.h * s], shape: [m.g(P::Radius) * s, blur, lod, m.n(P::Opacity)], tint: c3(m.tint, m.n(P::TintIntensity)), body: c3(g.body, g.alpha),
            tone: [m.n(P::Saturation), m.n(P::Brightness), m.n(P::Contrast), m.n(P::Noise)], border: c3(m.border, m.n(P::BorderOpacity)), edge: [m.g(P::BorderWidth) * s, m.n(P::Highlight), m.n(P::InnerShade), m.n(P::Reflection)],
            lens: [m.n(P::Refraction) * m.g(P::EdgeDepth) * s * 1.9, m.g(P::EdgeDepth) * s, m.n(P::Dispersion) * 0.45, srv.is_some() as u32 as f32],
            shadow: [m.n(P::ShadowOpacity), m.g(P::ShadowSoftness) * s, m.g(P::ShadowSpread) * s, m.g(P::ShadowSoftness) * s * 0.28], map, target: [w as f32, h as f32, taps, s], blob: g.drops[0].map(|v| v * s), blob2: g.drops[1].map(|v| v * s),
        };
        let x = &self.ctx;
        x.UpdateSubresource(&self.cb, 0, None, &c as *const _ as _, 0, 0);
        x.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None); x.OMSetBlendState(&self.blend, None, !0);
        x.RSSetState(&self.raster); x.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0., TopLeftY: 0., Width: w as f32, Height: h as f32, MinDepth: 0., MaxDepth: 1. }]));
        let cl = clip.map(|c| RECT { left: (c.x * s) as i32, top: (c.y * s) as i32, right: (c.r() * s) as i32, bottom: (c.b() * s) as i32 }).unwrap_or(RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 });
        x.RSSetScissorRects(Some(&[cl]));
        x.IASetInputLayout(None); x.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        x.VSSetShader(&self.vs, None); x.PSSetShader(&self.ps, None);
        x.VSSetConstantBuffers(0, Some(&[Some(self.cb.clone())])); x.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
        x.PSSetShaderResources(0, Some(&[srv.cloned()])); x.PSSetSamplers(0, Some(&[Some(self.smp.clone())]));
        x.Draw(4, 0);
        x.OMSetRenderTargets(None, None);
        x.PSSetShaderResources(0, Some(&[None]));
    }
    fn icon(&self, n: &'static str) -> Option<ID2D1PathGeometry> {
        if let Some(g) = self.icons.borrow().get(n) { return Some(g.clone()); }
        let g = unsafe { icons::build(&self.factory, icons::path(n)).ok()? };
        self.icons.borrow_mut().insert(n, g.clone()); Some(g)
    }
}
/// `a` first, then `b`.
fn mul(a: &Matrix3x2, b: &Matrix3x2) -> Matrix3x2 { Matrix3x2 { M11: a.M11 * b.M11 + a.M12 * b.M21, M12: a.M11 * b.M12 + a.M12 * b.M22, M21: a.M21 * b.M11 + a.M22 * b.M21, M22: a.M21 * b.M12 + a.M22 * b.M22, M31: a.M31 * b.M11 + a.M32 * b.M21 + b.M31, M32: a.M31 * b.M12 + a.M32 * b.M22 + b.M32 } }
/// Rotation (radians) and stretch around a point.
pub fn about(x: f32, y: f32, turn: f32, sx: f32, sy: f32) -> Cmd { let (s, c) = turn.sin_cos(); let (a, b, d, e) = (c * sx, s * sx, -s * sy, c * sy); Cmd::Push([a, b, d, e, x - a * x - d * y, y - b * x - e * y]) }
/// Fades everything already recorded, for windows that are opening or closing.
pub fn fade_all(c: &mut [Cmd], k: f32) {
    for c in c { match c { Cmd::Glass(g) => g.alpha *= k, Cmd::Fill(_, _, c) | Cmd::Stroke(_, _, _, c) | Cmd::Line(.., c) | Cmd::Circle(.., c) | Cmd::Text(.., c) | Cmd::Icon(_, _, c, _) => c[3] *= k, Cmd::Grad(_, _, a, b, _) | Cmd::GradStroke(_, _, _, a, b) => { a[3] *= k; b[3] *= k; } Cmd::Img(.., a) | Cmd::Mirror(.., a) => *a *= k, Cmd::Poly(_, _, c, f) => { c[3] *= k; if let Some(f) = f { f[3] *= k; } } _ => {} } }
}
/// The part of an image that fills `r` without distortion.
fn cover(b: &ID2D1Bitmap1, r: &R) -> R {
    let s = unsafe { b.GetSize() }; let k = (r.w / s.width).max(r.h / s.height).max(1e-6);
    let (w, h) = (r.w / k, r.h / k); R::new((s.width - w) / 2., (s.height - h) / 2., w, h)
}

// ---- window surfaces ------------------------------------------------------------
enum Out {
    /// GPU composition: frames never leave video memory.
    Comp { swap: IDXGISwapChain1, _target: IDCompositionTarget, _visual: IDCompositionVisual },
    /// Read-back path for click-through panels, Remote Desktop and systems without composition.
    Layered { tex: ID3D11Texture2D, staging: ID3D11Texture2D },
}
pub struct Canvas { hwnd: HWND, pub w: u32, pub h: u32, out: Out, layered: bool }
impl Canvas {
    pub fn new(g: &Gpu, hwnd: HWND, w: u32, h: u32, layered: bool) -> Result<Canvas> {
        let (w, h) = (w.max(1), h.max(1));
        let layered = layered || g.dcomp.is_none();
        Ok(Canvas { hwnd, w, h, out: Self::make(g, hwnd, w, h, layered)?, layered })
    }
    fn make(g: &Gpu, hwnd: HWND, w: u32, h: u32, layered: bool) -> Result<Out> {
        unsafe {
            if layered {
                let mut d = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32, ..Default::default() };
                let (mut t, mut s) = (None, None); g.dev.CreateTexture2D(&d, None, Some(&mut t))?;
                d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32; g.dev.CreateTexture2D(&d, None, Some(&mut s))?;
                let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE); SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as isize);
                return Ok(Out::Layered { tex: t.unwrap(), staging: s.unwrap() });
            }
            let dc = g.dcomp.as_ref().unwrap();
            let f: IDXGIFactory2 = g.dev.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let swap = f.CreateSwapChainForComposition(&g.dev, &DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default() }, None)?;
            let target = dc.CreateTargetForHwnd(hwnd, true)?; let visual = dc.CreateVisual()?;
            visual.SetContent(&swap)?; target.SetRoot(&visual)?; dc.Commit()?;
            Ok(Out::Comp { swap, _target: target, _visual: visual })
        }
    }
    pub fn resize(&mut self, g: &Gpu, w: u32, h: u32) -> Result<()> {
        let (w, h) = (w.max(1), h.max(1)); if (w, h) == (self.w, self.h) { return Ok(()); }
        match &self.out {
            Out::Comp { swap, .. } => unsafe { swap.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, Default::default())? },
            Out::Layered { .. } => self.out = Self::make(g, self.hwnd, w, h, self.layered)?,
        }
        self.w = w; self.h = h; Ok(())
    }
    pub fn render(&self, g: &Gpu, scale: f32, cmds: &[Cmd], behind: Option<&Behind>) -> Result<()> {
        unsafe {
            match &self.out {
                Out::Comp { swap, .. } => { let t: ID3D11Texture2D = swap.GetBuffer(0)?; g.draw(&t, self.w, self.h, scale, cmds, behind)?; swap.Present(1, Default::default()).ok() }
                Out::Layered { tex, staging } => {
                    g.draw(tex, self.w, self.h, scale, cmds, behind)?;
                    g.ctx.CopyResource(staging, tex);
                    let mut m = D3D11_MAPPED_SUBRESOURCE::default(); g.ctx.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
                    if let Ok(d) = std::env::var("LS_DUMP") { dump(&d, self.hwnd, self.w, self.h, m.pData as *const u8, m.RowPitch as usize); }
                    let r = present_layered(self.hwnd, self.w, self.h, m.pData as *const u8, m.RowPitch as usize);
                    g.ctx.Unmap(staging, 0); r
                }
            }
        }
    }
}
unsafe fn present_layered(hwnd: HWND, w: u32, h: u32, src: *const u8, pitch: usize) -> Result<()> {
    let sdc = GetDC(None); let dc = CreateCompatibleDC(Some(sdc));
    let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    let r = (|| { let b = CreateDIBSection(Some(sdc), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
        for y in 0..h as usize { std::ptr::copy_nonoverlapping(src.add(y * pitch), (bits as *mut u8).add(y * w as usize * 4), w as usize * 4); }
        let old = SelectObject(dc, b.into());
        let bf = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let r = UpdateLayeredWindow(hwnd, Some(sdc), None, Some(&SIZE { cx: w as i32, cy: h as i32 }), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&bf), ULW_ALPHA);
        SelectObject(dc, old); let _ = DeleteObject(b.into()); r })();
    let _ = DeleteDC(dc); ReleaseDC(None, sdc); r
}
pub fn device_lost(e: &Error) -> bool { [DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET, DXGI_ERROR_DEVICE_HUNG, DXGI_ERROR_DRIVER_INTERNAL_ERROR, HRESULT(0x8899000Cu32 as i32)].contains(&e.code()) }

/// Test aid: writes the newest frame of each window as raw BGRA so it can be checked with its transparency.
unsafe fn dump(dir: &str, hwnd: HWND, w: u32, h: u32, p: *const u8, pitch: usize) { let r = window_rect(hwnd); let mut v = vec![]; for x in [w as i32, h as i32, r.left, r.top] { v.extend(x.to_le_bytes()); } for y in 0..h as usize { v.extend(std::slice::from_raw_parts(p.add(y * pitch), w as usize * 4)); } let mut t = [0u16; 64]; let n = GetWindowTextW(hwnd, &mut t); let _ = std::fs::write(format!("{dir}\\{}-{:x}.bgra", String::from_utf16_lossy(&t[..n as usize]).replace(' ', "_"), hwnd.0 as usize), v); }
