use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "snake_case")]
pub enum When { Locked, Unlocked, GameStart, GameEnd, MusicStart, MusicStop, Time, Hotter, Colder, BatterySaver, AppStart, Hourly, Plugged, Unplugged, AppOpen, AppClose }
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "snake_case")]
pub enum Do { Profile, Mode, Glass, Volume, Mute, Media, DeviceOn, DeviceOff, Dim, Open, Message, Lock, Action, Speak }
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "snake_case")]
pub enum Days { #[default] Every, Weekdays, Weekends, Mon, Tue, Wed, Thu, Fri, Sat, Sun }
impl Days { pub const ALL: [Days; 10] = [Days::Every, Days::Weekdays, Days::Weekends, Days::Mon, Days::Tue, Days::Wed, Days::Thu, Days::Fri, Days::Sat, Days::Sun]; pub fn label(self) -> &'static str { ["Every day", "Weekdays", "Weekends", "Mondays", "Tuesdays", "Wednesdays", "Thursdays", "Fridays", "Saturdays", "Sundays"][self as usize] }
    /// `wd`: 0 is Sunday.
    pub fn has(self, wd: u32) -> bool { match self { Days::Every => true, Days::Weekdays => (1..6).contains(&wd), Days::Weekends => wd == 0 || wd == 6, d => (d as u32 - 3 + 1) % 7 == wd } } }
impl When { pub const ALL: [When; 16] = [When::Locked, When::Unlocked, When::GameStart, When::GameEnd, When::MusicStart, When::MusicStop, When::Time, When::Hotter, When::Colder, When::BatterySaver, When::AppStart, When::Hourly, When::Plugged, When::Unplugged, When::AppOpen, When::AppClose];
    pub fn label(self) -> &'static str { match self { When::Locked => "PC is locked", When::Unlocked => "PC is unlocked", When::GameStart => "A game opens fullscreen", When::GameEnd => "The game closes", When::MusicStart => "Music starts", When::MusicStop => "Music stops", When::Time => "At a time", When::Hotter => "Room is warmer than", When::Colder => "Room is colder than", When::BatterySaver => "Battery saver turns on", When::AppStart => "This app starts", When::Hourly => "Every full hour", When::Plugged => "The charger is plugged in", When::Unplugged => "The charger is unplugged", When::AppOpen => "A program opens", When::AppClose => "A program closes" } }
    pub fn needs(self) -> bool { matches!(self, When::Time | When::Hotter | When::Colder) } }
impl Do { pub const ALL: [Do; 14] = [Do::Profile, Do::Mode, Do::Glass, Do::Volume, Do::Mute, Do::Media, Do::DeviceOn, Do::DeviceOff, Do::Dim, Do::Open, Do::Message, Do::Lock, Do::Action, Do::Speak];
    pub fn label(self) -> &'static str { match self { Do::Profile => "Switch profile", Do::Mode => "Set performance mode", Do::Glass => "Turn glass on or off", Do::Volume => "Set volume", Do::Mute => "Mute or unmute", Do::Media => "Play or pause", Do::DeviceOn => "Turn device on", Do::DeviceOff => "Turn device off", Do::Dim => "Set brightness", Do::Open => "Open an app or link", Do::Message => "Show a message", Do::Lock => "Lock the PC", Do::Action => "Run an action", Do::Speak => "Say something" } } }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] #[serde(default)]
pub struct Rule { pub on: bool, pub when: When, pub minute: u32, pub temp: f32, pub act: Do, pub text: String, pub num: f32, pub device: String, pub days: Days, /// Program file name for the opens and closes triggers
    pub app: String }
impl Default for Rule { fn default() -> Self { Rule { on: true, when: When::Locked, minute: 22 * 60, temp: 26., act: Do::Media, text: String::new(), num: 30., device: String::new(), days: Days::Every, app: String::new() } } }
impl Rule { pub fn is_app(&self, exe: &str) -> bool { let a = self.app.trim().to_lowercase(); !a.is_empty() && { let e = exe.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase(); e == a || e.trim_end_matches(".exe") == a } } }
#[derive(Default, Clone, Debug)] pub struct Engine { minute: Option<u32>, hot: Vec<bool> }
impl Engine {
    pub fn fire(rules: &[Rule], w: When) -> Vec<Rule> { rules.iter().filter(|r| r.on && r.when == w).cloned().collect() }
    /// Call about once a minute; a daily rule fires once, even if the PC slept through a few minutes.
    pub fn tick(&mut self, rules: &[Rule], minute: u32, weekday: u32) -> Vec<Rule> { let last = self.minute.replace(minute); let Some(l) = last else { return vec![] }; if l == minute { return vec![]; } rules.iter().filter(|r| r.on && (r.when == When::Time && r.days.has(weekday) || r.when == When::Hourly) && { let at = if r.when == When::Hourly { minute / 60 * 60 } else { r.minute }; let gap = (minute + 1440 - l) % 1440; let d = (at + 1440 - l) % 1440; gap <= 30 && d > 0 && d <= gap }).cloned().collect() }
    /// Fires when a limit is crossed and re-arms half a degree back, so it doesn't chatter.
    pub fn temperature(&mut self, rules: &[Rule], t: f32) -> Vec<Rule> { self.hot.resize(rules.len(), false); let mut v = vec![]; for (r, on) in rules.iter().zip(&mut self.hot) { let d = match r.when { When::Hotter => t - r.temp, When::Colder => r.temp - t, _ => continue }; if d > 0. && !*on { *on = true; if r.on { v.push(r.clone()); } } else if d < -0.5 { *on = false; } } v }
}
#[cfg(test)] mod t { use super::*;
    #[test] fn daily() { let r = [Rule { when: When::Time, minute: 0, ..Default::default() }]; let mut e = Engine::default(); assert!(e.tick(&r, 1438, 3).is_empty()); assert!(e.tick(&r, 1439, 3).is_empty()); assert_eq!(e.tick(&r, 2, 3).len(), 1); assert!(e.tick(&r, 3, 3).is_empty()); assert!(e.tick(&r, 700, 3).is_empty()); }
    #[test] fn days_and_hours() { assert!(Days::Sun.has(0) && Days::Mon.has(1) && Days::Sat.has(6) && !Days::Weekdays.has(0)); let r = [Rule { when: When::Time, minute: 600, days: Days::Weekends, ..Default::default() }, Rule { when: When::Hourly, ..Default::default() }]; let mut e = Engine::default(); e.tick(&r, 599, 3); assert_eq!(e.tick(&r, 600, 3).len(), 1); let mut e = Engine::default(); e.tick(&r, 599, 6); assert_eq!(e.tick(&r, 600, 6).len(), 2); assert!(e.tick(&r, 601, 6).is_empty()); }
    #[test] fn programs() { let r = Rule { app: "chrome".into(), ..Default::default() }; assert!(r.is_app("C:\\x\\Chrome.exe") && !r.is_app("C:\\x\\chromedriver.exe") && !Rule::default().is_app("a.exe")); }
    #[test] fn heat() { let r = [Rule { when: When::Hotter, temp: 26., ..Default::default() }]; let mut e = Engine::default(); assert!(e.temperature(&r, 25.).is_empty()); assert_eq!(e.temperature(&r, 26.2).len(), 1); assert!(e.temperature(&r, 25.9).is_empty()); assert!(e.temperature(&r, 26.4).is_empty()); e.temperature(&r, 25.); assert_eq!(e.temperature(&r, 27.).len(), 1); }
}
