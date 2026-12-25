//! Data sources behind the widgets. Each runs only while something is showing it.
pub mod audio;
pub mod battery;
pub mod clip;
pub mod google;
pub mod home;
pub mod index;
pub mod media;
pub mod spectrum;
pub mod sysmon;
pub mod toasts;
pub mod weather;
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
/// Posted to the hub when a background source has something new. wParam says which.
pub const WM_DATA: u32 = WM_APP + 41;
#[derive(Clone, Copy)]
pub struct Notify(pub isize);
impl Notify { pub fn send(self, what: usize) { unsafe { let _ = PostMessageW(Some(HWND(self.0 as _)), WM_DATA, WPARAM(what), LPARAM(0)); } } }
pub const D_MEDIA: usize = 1; pub const D_AUDIO: usize = 2; pub const D_SYS: usize = 3; pub const D_GOOGLE: usize = 4;
pub const D_BATTERY: usize = 5; pub const D_HOME: usize = 6; pub const D_TOAST: usize = 7; pub const D_INDEX: usize = 8; pub const D_UPDATE: usize = 9; pub const D_WEATHER: usize = 10; pub const D_DESK: usize = 11; pub const D_SOUND: usize = 12; pub const D_WALL: usize = 13; pub const D_OCR: usize = 14; pub const D_LIGHT: usize = 15; pub const D_LIGHT_TELL: usize = 16;
