//! The parts of `xamlom.h` this module needs (not yet in the `windows` crate).
use windows::core::*;
use std::ffi::c_void;
#[repr(C)] pub struct ParentChildRelation { pub Parent: u64, pub Child: u64, pub ChildIndex: u32 }
#[repr(C)] pub struct SourceInfo { pub FileName: *const u16, pub Line: u32, pub Column: u32, pub Char: u32, pub Hash: *const u16 }
#[repr(C)] pub struct VisualElement { pub Handle: u64, pub Src: SourceInfo, pub Type: *const u16, pub Name: *const u16, pub NumChildren: u32 }

#[interface("aa7a8931-80e4-4fec-8f3b-553f87b4966e")]
pub unsafe trait IVisualTreeServiceCallback: IUnknown { fn OnVisualTreeChange(&self, rel: ParentChildRelation, el: VisualElement, kind: i32) -> HRESULT; }
#[interface("bad9eb88-ae77-4397-b948-5fa2db0a19ea")]
pub unsafe trait IVisualTreeServiceCallback2: IVisualTreeServiceCallback { fn OnElementStateChanged(&self, el: u64, state: i32, ctx: PCWSTR) -> HRESULT; }
#[interface("a593b11a-d17f-48bb-8f66-83910731c8a5")]
pub unsafe trait IVisualTreeService: IUnknown {
    pub fn AdviseVisualTreeChange(&self, cb: *mut c_void) -> HRESULT;
    fn UnadviseVisualTreeChange(&self, cb: *mut c_void) -> HRESULT;
    fn GetEnums(&self, n: *mut u32, e: *mut *mut c_void) -> HRESULT;
    pub fn CreateInstance(&self, ty: *const u16, value: *const u16, out: *mut u64) -> HRESULT;
    fn GetPropertyValuesChain(&self, h: u64, sn: *mut u32, s: *mut *mut c_void, pn: *mut u32, p: *mut *mut c_void) -> HRESULT;
    pub fn SetProperty(&self, h: u64, value: u64, index: u32) -> HRESULT;
    pub fn ClearProperty(&self, h: u64, index: u32) -> HRESULT;
    fn GetCollectionCount(&self, h: u64, n: *mut u32) -> HRESULT;
    fn GetCollectionElements(&self, h: u64, start: u32, n: *mut u32, e: *mut *mut c_void) -> HRESULT;
    fn AddChild(&self, p: u64, c: u64, i: u32) -> HRESULT;
    fn RemoveChild(&self, p: u64, i: u32) -> HRESULT;
    fn ClearChildren(&self, p: u64) -> HRESULT;
}
#[interface("130f5136-ec43-4f61-89c7-9801a36d2e95")]
pub unsafe trait IVisualTreeService2: IVisualTreeService {
    pub fn GetPropertyIndex(&self, h: u64, name: PCWSTR, i: *mut u32) -> HRESULT;
    pub fn GetProperty(&self, h: u64, i: u32, value: *mut u64) -> HRESULT;
    fn ReplaceResource(&self, d: u64, k: u64, v: u64) -> HRESULT;
    fn RenderTargetBitmap(&self, h: u64, o: i32, w: u32, hh: u32, out: *mut *mut c_void) -> HRESULT;
}
#[interface("18c9e2b6-3f43-4116-9f2b-ff935d7770d2")]
pub unsafe trait IXamlDiagnostics: IUnknown {
    fn GetDispatcher(&self, o: *mut *mut c_void) -> HRESULT;
    fn GetUiLayer(&self, o: *mut *mut c_void) -> HRESULT;
    fn GetApplication(&self, o: *mut *mut c_void) -> HRESULT;
    pub fn GetIInspectableFromHandle(&self, h: u64, o: *mut *mut c_void) -> HRESULT;
    fn GetHandleFromIInspectable(&self, i: *mut c_void, h: *mut u64) -> HRESULT;
    fn HitTest(&self, r: windows::Win32::Foundation::RECT, n: *mut u32, h: *mut *mut u64) -> HRESULT;
    fn RegisterInstance(&self, i: *mut c_void, h: *mut u64) -> HRESULT;
    pub fn GetInitializationData(&self, d: *mut *mut u16) -> HRESULT;
}
