//! Windows' own switches, most of them hidden. Every one is a per-user registry value;
//! the value found first is recorded, so each can be put back exactly.
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Val { Num(u32), Text(&'static str) }
pub struct Tweak { pub id: &'static str, pub label: &'static str, pub help: &'static str, pub group: &'static str, pub key: &'static str, pub name: &'static str, pub on: Val, pub off: Val, /// 0 now, 1 after Explorer restarts, 2 after signing in again
    pub when: u8 }
const A: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced"; const D: &str = "Control Panel\\Desktop"; const W: &str = "Software\\Microsoft\\Windows\\CurrentVersion";
macro_rules! t { ($($id:literal, $l:literal, $h:literal, $g:literal, $k:expr, $n:literal, $on:expr, $off:expr, $w:literal;)*) => { [$(Tweak { id: $id, label: $l, help: $h, group: $g, key: $k, name: $n, on: $on, off: $off, when: $w }),*] } }
use Val::*;
pub const TWEAKS: [Tweak; 35] = t![
    "labels", "Show names on taskbar buttons", "Buttons stay separate instead of combining into one icon.", "Taskbar", A, "TaskbarGlomLevel", Num(2), Num(0), 0;
    "endtask", "End task in the right-click menu", "Close a frozen app straight from the taskbar.", "Taskbar", "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced\\TaskbarDeveloperSettings", "TaskbarEndTask", Num(1), Num(0), 0;
    "seconds", "Seconds in Windows' own clock", "", "Taskbar", A, "ShowSecondsInSystemClock", Num(1), Num(0), 0;
    "nosearch", "Hide the search box", "", "Taskbar", "Software\\Microsoft\\Windows\\CurrentVersion\\Search", "SearchboxTaskbarMode", Num(0), Num(1), 0;
    "notaskview", "Hide the Task View button", "", "Taskbar", A, "ShowTaskViewButton", Num(0), Num(1), 0;
    "nobell", "Hide the notification bell", "", "Taskbar", A, "ShowNotificationIcon", Num(0), Num(1), 0;
    "ownmon", "Each monitor shows only its own windows", "", "Taskbar", A, "MMTaskbarMode", Num(2), Num(0), 0;
    "nobadges", "Hide number badges", "", "Taskbar", A, "TaskbarBadges", Num(0), Num(1), 0;
    "noflash", "Stop buttons from flashing", "", "Taskbar", A, "TaskbarFlashing", Num(0), Num(1), 1;
    "fastpeek", "Window previews without a delay", "", "Taskbar", A, "ExtendedUIHoverTime", Num(1), Num(400), 1;
    "oldmenu", "Full right-click menu", "Skips “Show more options”.", "Files and menus", "Software\\Classes\\CLSID\\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\\InprocServer32", "", Text(""), Text("\u{0}"), 1;
    "ext", "Show file name extensions", "", "Files and menus", A, "HideFileExt", Num(0), Num(1), 0;
    "hidden", "Show hidden files", "", "Files and menus", A, "Hidden", Num(1), Num(2), 0;
    "compact", "Compact file lists", "", "Files and menus", A, "UseCompactMode", Num(1), Num(0), 0;
    "thispc", "Open File Explorer at This PC", "Instead of Home.", "Files and menus", A, "LaunchTo", Num(1), Num(2), 0;
    "noads", "No tips from OneDrive and others", "", "Files and menus", A, "ShowSyncProviderNotifications", Num(0), Num(1), 0;
    "expand", "Folder tree follows the open folder", "", "Files and menus", A, "NavPaneExpandToCurrentFolder", Num(1), Num(0), 0;
    "nochecks", "No check boxes on files", "", "Files and menus", A, "AutoCheckSelect", Num(0), Num(1), 0;
    "separate", "Folder windows in their own process", "One stuck folder no longer takes the taskbar with it. Uses more memory.", "Files and menus", A, "SeparateProcess", Num(1), Num(0), 1;
    "fullpath", "Full path in the title bar", "", "Files and menus", "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\CabinetState", "FullPath", Num(1), Num(0), 1;
    "noweb", "No web results in Windows Search", "Some Windows versions ignore this.", "Start and search", "Software\\Microsoft\\Windows\\CurrentVersion\\Search", "BingSearchEnabled", Num(0), Num(1), 1;
    "norecs", "No tips and suggestions in Start", "", "Start and search", A, "Start_IrisRecommendations", Num(0), Num(1), 0;
    "nodocs", "No recent files in Start and Explorer", "Also empties jump lists.", "Start and search", A, "Start_TrackDocs", Num(0), Num(1), 0;
    "morepins", "More pins in Start", "Less room for recommendations.", "Start and search", A, "Start_Layout", Num(1), Num(0), 0;
    "shake", "Shake a window to minimize the others", "", "Windows", A, "DisallowShaking", Num(0), Num(1), 0;
    "nosnapmenu", "No layouts when pointing at Maximize", "", "Windows", A, "EnableSnapAssistFlyout", Num(0), Num(1), 0;
    "nosnaphelp", "No suggestions after snapping a window", "", "Windows", A, "SnapAssist", Num(0), Num(1), 0;
    "notabs", "No browser tabs in Alt + Tab", "", "Windows", A, "MultiTaskingAltTabFilter", Num(3), Num(2), 0;
    "titles", "Accent color on title bars", "", "Windows", "Software\\Microsoft\\Windows\\DWM", "ColorPrevalence", Num(1), Num(0), 0;
    "clear", "Transparency effects in Windows", "Needed for real blur in Start and Quick Settings.", "Windows", "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "EnableTransparency", Num(1), Num(0), 0;
    "fastmenu", "Menus open at once", "", "Speed and input", D, "MenuShowDelay", Text("0"), Text("400"), 2;
    "quality", "Wallpaper without extra compression", "Applies the next time you change the wallpaper.", "Speed and input", D, "JPEGImportQuality", Num(100), Num(85), 0;
    "nosticky", "No Sticky Keys prompt after five Shifts", "Handy for games.", "Speed and input", "Control Panel\\Accessibility\\StickyKeys", "Flags", Text("506"), Text("510"), 2;
    "nodelay", "Startup apps without the delay", "", "Speed and input", "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Serialize", "StartupDelayInMSec", Num(0), Num(10000), 2;
    "notips", "No “finish setting up” screen", "", "Speed and input", "Software\\Microsoft\\Windows\\CurrentVersion\\UserProfileEngagement", "ScoobeSystemSettingEnabled", Num(0), Num(1), 0;
];
pub fn get(id: &str) -> Option<&'static Tweak> { TWEAKS.iter().find(|t| t.id == id) }
#[cfg(test)] mod t { use super::*; #[test] fn sound() { let _ = W; let mut v: Vec<_> = TWEAKS.iter().map(|t| t.id).collect(); v.sort(); v.dedup(); assert_eq!(v.len(), TWEAKS.len()); for t in &TWEAKS { assert_ne!(t.on, t.off, "{}", t.id); assert!(!t.key.starts_with("HK") && !t.key.contains("Policies")); } } }
