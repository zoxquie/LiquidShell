//! Interface text in ten languages. English text is the key; anything missing stays English.
use std::{collections::HashMap, sync::OnceLock};
pub const LANGS: [&str; 10] = ["English", "Português (Brasil)", "Español", "Deutsch", "Français", "Italiano", "Русский", "日本語", "한국어", "简体中文"];
const TABLE: &str = include_str!("lang.txt");
fn table() -> &'static HashMap<&'static str, Vec<&'static str>> { static T: OnceLock<HashMap<&'static str, Vec<&'static str>>> = OnceLock::new(); T.get_or_init(|| TABLE.lines().filter_map(|l| { let mut v: Vec<_> = l.split('|').collect(); if v.len() != 10 { return None; } let k = v.remove(0); Some((k, v)) }).collect()) }
pub fn tr(l: usize, s: &str) -> &str { if l == 0 || l >= LANGS.len() { return s; } table().get(s).map(|v| v[l - 1]).unwrap_or(s) }
const MONTHS: [[&str; 12]; 6] = [
    ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"],
    ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
    ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
    ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"],
    ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"]];
const RU: [&str; 12] = ["январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"];
const EN: [&str; 12] = crate::calendar::MONTHS;
/// `m` is 1 to 12, `wd` starts at Sunday = 0.
pub fn date(l: usize, wd: usize, m: u32, d: u32) -> String { let w = tr(l, crate::calendar::LONGDAYS[wd]); let i = m as usize - 1; match l { 1 | 2 => format!("{w}, {d} de {}", MONTHS[l - 1][i]), 3 => format!("{w}, {d}. {}", MONTHS[2][i]), 4 | 5 => format!("{w} {d} {}", MONTHS[l - 1][i]), 6 => format!("{w}, {d} {}", MONTHS[5][i]), 7 => format!("{m}月{d}日 {w}"), 8 => format!("{m}월 {d}일 {w}"), 9 => format!("{m}月{d}日 {w}"), _ => format!("{w}, {} {d}", EN[i]) } }
/// Short form for the calendar pill.
pub fn day(l: usize, m: u32, d: u32) -> String { let i = m as usize - 1; let short = |s: &str| s.chars().take(3).collect::<String>(); match l { 1..=5 => format!("{d} {}", short(MONTHS[l - 1][i])), 6 => format!("{d} {}", short(MONTHS[5][i])), 7 | 9 => format!("{m}月{d}日"), 8 => format!("{m}월 {d}일"), _ => format!("{} {d}", short(EN[i])) } }
pub fn month(l: usize, m: u32, y: i32) -> String { let i = m as usize - 1; match l { 1 | 2 => format!("{} de {y}", MONTHS[l - 1][i]), 3..=5 => format!("{} {y}", MONTHS[l - 1][i]), 6 => format!("{} {y}", RU[i]), 7 | 9 => format!("{y}年{m}月"), 8 => format!("{y}년 {m}월"), _ => format!("{} {y}", EN[i]) } }
#[cfg(test)] mod t { use super::*;
    #[test] fn every_row_is_complete() { for (i, l) in TABLE.lines().enumerate() { let v: Vec<_> = l.split('|').collect(); assert!(v.len() == 10 && v.iter().all(|x| !x.trim().is_empty()), "line {}: {l}", i + 1); } assert_eq!(table().len(), TABLE.lines().count(), "duplicate key"); }
    #[test] fn falls_back() { assert_eq!(tr(3, "Taskbar"), "Taskleiste"); assert_eq!(tr(3, "zzz"), "zzz"); assert_eq!(tr(0, "Taskbar"), "Taskbar"); assert_eq!(tr(99, "Taskbar"), "Taskbar"); }
    #[test] fn dates() { assert_eq!(date(0, 4, 12, 24), "Thursday, December 24"); assert_eq!(date(3, 4, 12, 24), "Donnerstag, 24. Dezember"); assert_eq!(date(7, 4, 12, 24), "12月24日 木曜日"); assert_eq!(month(6, 12, 2026), "декабрь 2026"); assert_eq!(day(0, 12, 24), "Dec 24"); } }
