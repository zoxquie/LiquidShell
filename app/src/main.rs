#![windows_subsystem = "windows"]
#![allow(clippy::too_many_arguments, clippy::type_complexity)]
mod app; mod board; mod desk; mod dock; mod finder; mod gfx; mod input; mod island; mod keys; mod places; mod net; mod pages; mod scene; mod tools; mod secret; mod selftest; mod shell; mod strip; mod ui; mod wintools; mod util; mod widgets;
use app::*;
use ls_core::{brand, protocol::{Style, HUB_CLASS}};
use util::*;
use windows::{core::*, Win32::{Foundation::*, System::{Com::*, Threading::*}, UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}}};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect(); let has = |s: &str| args.iter().any(|a| a == s);
    std::panic::set_hook(Box::new(|i| log(&format!("internal error: {i}"))));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let _ = windows::Win32::System::Ole::OleInitialize(None);
        if has("--uninstall") { cleanup(); return; }
        let cmd = if has("--exit") { CMD_EXIT } else if has("--restore") { CMD_RESTORE } else if has("--pause") { CMD_PAUSE } else if has("--widgets") { CMD_WIDGETS } else if has("--search") { CMD_SEARCH } else if has("--tray") { CMD_NONE } else { CMD_SETTINGS };
        // One instance per session: a second launch passes its request on and leaves.
        let name = wide(&format!("Local\\{}.Instance", brand::ID)); let _lock = CreateMutexW(None, true, PCWSTR(name.as_ptr()));
        if GetLastError() == ERROR_ALREADY_EXISTS { tell(cmd); return; }
        if cmd == CMD_EXIT { return; } if cmd == CMD_RESTORE { restore_only(); return; }
        // An update downloaded last time goes in now; its installer opens the new version.
        if !has("--selftest") && net::install_waiting() { return; }
        let mut r = shell::recovery(); if r.running { r.bad_starts += 1; } r.running = true; shell::save_recovery(&r); let shift = GetAsyncKeyState(VK_SHIFT.0 as i32) < 0; let safe = has("--safe") || shift || r.bad_starts >= 2;
        log(&format!("{} {} starting on build {}{}", brand::NAME, brand::VERSION, shell::build_number().0, if safe { " in safe mode" } else { "" })); let path = local_dir().join("config.json");
        // Only an explicit launch opens the window; after setup a plain start goes straight to the tray.
        let first = if cmd == CMD_SETTINGS && !has("--settings") { CMD_NONE } else { cmd }; run(path, first, safe, has("--selftest"));
    }
}
fn hub() -> Option<HWND> { let c = wide(HUB_CLASS); unsafe { FindWindowW(PCWSTR(c.as_ptr()), None).ok() } }
unsafe fn tell(cmd: usize) { for _ in 0..40 { if let Some(h) = hub() { let _ = AllowSetForegroundWindow(shell::pid_of(h)); let mut r = 0; if SendMessageTimeoutW(h, WM_CMD, WPARAM(cmd), LPARAM(0), SMTO_ABORTIFHUNG, 4000, Some(&mut r)).0 != 0 || cmd == CMD_NONE { return; } } Sleep(100); } log("another copy is running but did not answer"); }
/// Puts Windows back without starting the app; used when the app itself won't run.
fn restore_only() { let s = Style::default(); let mut sh = shell::Shell::new(HWND::default()); sh.style = s; sh.restore(); shell::undo_align(); shell::undo_autohide(); shell::undo_tweaks(); shell::undo_wall(); let mut r = shell::recovery(); r.running = false; r.bad_starts = 0; shell::save_recovery(&r); log("Windows appearance restored from the command line"); }
/// Called by the uninstaller.
unsafe fn cleanup() { if hub().is_some() { tell(CMD_EXIT); for _ in 0..50 { if hub().is_none() { break; } Sleep(100); } } restore_only(); shell::set_autostart(false); shell::terminal(false, &Default::default()); for d in ls_core::store::load(&local_dir().join("config.json")).config.devices { secret::delete(&widgets::home::key_name(&d)); } secret::delete("google-refresh"); secret::delete("google-client-secret"); }
