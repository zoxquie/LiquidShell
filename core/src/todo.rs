//! Things to do, with an optional day read from what was typed.
use crate::calendar::{civil, days, weekday};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)] #[serde(default)] pub struct Todo { pub id: u64, pub text: String, pub done: Option<i64>, pub due: Option<i64>, pub star: bool }
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)] #[serde(default)] pub struct Todos { pub items: Vec<Todo>, pub next: u64 }
const DAYS: [&str; 7] = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"]; const MONTHS: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
/// Reads "call mom tomorrow", "rent fri", "trip 24 dec", "!pay bill in 3 days". Only the end of the line can be a day.
pub fn parse(s: &str, today: i64) -> (String, Option<i64>, bool) {
    let s = s.trim(); let star = s.starts_with('!') || s.ends_with('!') && s.len() > 1; let s = s.trim_matches('!').trim(); let w: Vec<&str> = s.split_whitespace().collect(); let n = w.len(); let low: Vec<String> = w.iter().map(|x| x.to_lowercase()).collect(); let keep = |k: usize| { let mut k = k; if k > 1 && ["on", "by", "for", "due"].contains(&low[k - 1].as_str()) { k -= 1; } w[..k].join(" ") };
    let name = |l: &[&str], x: &str| (x.len() >= 3).then(|| l.iter().position(|d| *d == x || d[..3] == *x || *d == "tuesday" && x == "tues" || *d == "thursday" && ["thu", "thur", "thurs"].contains(&x) || *d == "september" && x == "sept")).flatten(); let day = |x: &str| x.trim_end_matches(['s', 't', 'n', 'd', 'r', 'h']).parse::<u32>().ok().filter(|d| (1..=31).contains(d));
    if n >= 2 { let l = low[n - 1].as_str(); let one = match l { "today" => Some(today), "tonight" => Some(today), "tomorrow" => Some(today + 1), _ => name(&DAYS, l).map(|d| { let k = (d as i64 - weekday(today) as i64).rem_euclid(7); today + if k == 0 { 7 } else { k } }) }; if let Some(d) = one { return (keep(n - 1), Some(d), star); } }
    if n >= 4 && low[n - 3] == "in" { if let Ok(k) = low[n - 2].parse::<i64>() { let by = match low[n - 1].as_str() { "day" | "days" => 1, "week" | "weeks" => 7, _ => 0 }; if by > 0 && (0..=520).contains(&k) { return (keep(n - 3), Some(today + k * by), star); } } }
    if n >= 3 { let (a, b) = (low[n - 2].as_str(), low[n - 1].as_str()); if let Some((m, d)) = name(&MONTHS, a).zip(day(b)).or(name(&MONTHS, b).zip(day(a))) { let y = civil(today).0; let at = |y: i32| { let z = days(y, m as u32 + 1, d); (civil(z).2 == d).then_some(z) }; if let Some(z) = at(y).filter(|z| *z >= today - 31).or(at(y + 1)) { return (keep(n - 2), Some(z), star); } } } (s.to_string(), None, star)
}
pub fn when(due: i64, today: i64) -> String { match due - today { 0 => "Today".into(), 1 => "Tomorrow".into(), -1 => "Yesterday".into(), d if d < 0 => format!("{} days late", -d), d if d < 7 => { let n = DAYS[weekday(due) as usize]; format!("{}{}", n[..1].to_uppercase(), &n[1..]) } d if d < 60 => format!("In {d} days"), _ => { let (y, m, d) = civil(due); let n = MONTHS[m as usize - 1]; let l = format!("{}{} {d}", n[..1].to_uppercase(), &n[1..3]); if y == civil(today).0 { l } else { format!("{l}, {y}") } } } }
impl Todos {
    pub fn add(&mut self, s: &str, today: i64) -> bool { let (t, due, star) = parse(s, today); let t: String = t.chars().filter(|c| !c.is_control()).take(300).collect(); if t.is_empty() || self.items.len() >= 500 { return false; } self.next += 1; self.items.push(Todo { id: self.next, text: t, due, star, done: None }); true }
    /// Open ones first: late and due, then starred, then as added. Done ones last, newest first.
    pub fn list(&self) -> Vec<&Todo> { let mut v: Vec<&Todo> = self.items.iter().collect(); v.sort_by_key(|t| match t.done { None => (0, t.due.unwrap_or(i64::MAX), !t.star as i64, t.id as i64), Some(d) => (1, -d, 0, -(t.id as i64)) }); v }
    pub fn left(&self) -> usize { self.items.iter().filter(|t| t.done.is_none()).count() }
    pub fn due(&self, today: i64) -> usize { self.items.iter().filter(|t| t.done.is_none() && t.due.is_some_and(|d| d <= today)).count() }
    pub fn toggle(&mut self, id: u64, now: i64) { if let Some(t) = self.items.iter_mut().find(|t| t.id == id) { t.done = if t.done.is_some() { None } else { Some(now) }; } }
    /// Drops things finished more than `days` ago.
    pub fn tidy(&mut self, now: i64, days: i64) -> bool { let n = self.items.len(); self.items.retain(|t| t.done.is_none_or(|d| now - d < days * 86400)); n != self.items.len() }
}
#[cfg(test)] mod t { use super::*;
    const FRI: i64 = 20812; // 25 December 2026
    #[test] fn reads_days() { assert_eq!(civil(FRI), (2026, 12, 25)); assert_eq!(weekday(FRI), 5); let p = |s: &str| { let (t, d, s) = parse(s, FRI); (t, d.map(|d| d - FRI), s) }; assert_eq!(p("call mom tomorrow"), ("call mom".into(), Some(1), false)); assert_eq!(p("rent on fri"), ("rent".into(), Some(7), false)); assert_eq!(p("gym Monday!"), ("gym".into(), Some(3), true)); assert_eq!(p("trip 2 jan"), ("trip".into(), Some(8), false)); assert_eq!(p("trip jan 2nd"), ("trip".into(), Some(8), false)); assert_eq!(p("fix bug in 2 weeks"), ("fix bug".into(), Some(14), false)); assert_eq!(p("!buy milk"), ("buy milk".into(), None, true)); assert_eq!(p("today"), ("today".into(), None, false)); assert_eq!(p("party 31 feb").1, None); assert_eq!(p("watch may").1, None); assert_eq!(p("read 1984").1, None); assert_eq!(p("").0, ""); }
    #[test] fn says_when() { assert_eq!(when(FRI, FRI), "Today"); assert_eq!(when(FRI + 3, FRI), "Monday"); assert_eq!(when(FRI - 4, FRI), "4 days late"); assert_eq!(when(FRI + 20, FRI), "In 20 days"); assert_eq!(when(FRI + 200, FRI), "Jul 13, 2027"); }
    #[test] fn order_and_tidy() { let mut l = Todos::default(); for s in ["a", "b tomorrow", "!c", "d"] { assert!(l.add(s, FRI)); } assert!(!l.add("  ", FRI)); let n = |l: &Todos| l.list().iter().map(|t| t.text.clone()).collect::<Vec<_>>().join(""); assert_eq!(n(&l), "bcad"); l.toggle(2, 1000); assert_eq!(n(&l), "cadb"); assert_eq!((l.left(), l.due(FRI)), (3, 0)); assert!(l.tidy(1000 + 86400 * 9, 7)); assert_eq!(l.items.len(), 3); }
}
