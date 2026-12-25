use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
/// Higher is better. Matches whole names, word starts, initials ("vsc"), then letters in order.
pub fn score(q: &str, name: &str) -> Option<f32> {
    let (q, n) = (q.trim().to_lowercase(), name.to_lowercase()); if q.is_empty() { return None; } let len = 1. - (n.chars().count() as f32 / 120.).min(0.5);
    if n == q { return Some(100.); } if n.starts_with(&q) { return Some(80. + len * 10.); }
    let words: Vec<&str> = n.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect(); if words.iter().any(|w| w.starts_with(&q)) { return Some(65. + len * 10.); }
    let parts: Vec<&str> = q.split_whitespace().collect(); if parts.len() > 1 && parts.iter().all(|p| words.iter().any(|w| w.starts_with(p))) { return Some(60. + len * 10.); }
    let ini: String = words.iter().filter_map(|w| w.chars().next()).collect(); if q.chars().count() > 1 && ini.starts_with(&q) { return Some(55. + len * 10.); } if n.contains(&q) { return Some(42. + len * 10.); }
    if q.chars().count() < 3 { return None; } let mut it = n.char_indices(); let (mut first, mut last) = (None, 0); for c in q.chars() { let (i, _) = it.find(|x| x.1 == c)?; first.get_or_insert(i); last = i; } let span = (last - first?) as f32 / q.len() as f32; (span < 1.9).then_some(28. - span * 4.)
}
/// What was opened before, kept on this PC, so favourites rise to the top.
#[derive(Clone, Debug, Default, Serialize, Deserialize)] #[serde(default)]
pub struct Usage { pub uses: BTreeMap<String, (u32, i64)> }
impl Usage {
    pub fn hit(&mut self, key: &str, now: i64) { let e = self.uses.entry(key.into()).or_default(); e.0 += 1; e.1 = now; if self.uses.len() > 400 { let old = self.uses.iter().min_by_key(|x| x.1 .1).map(|x| x.0.clone()).unwrap(); self.uses.remove(&old); } }
    pub fn boost(&self, key: &str, now: i64) -> f32 { self.uses.get(key).map(|(n, t)| (1. + *n as f32).ln() * 7. * if now - t > 30 * 86400 { 0.4 } else { 1. }).unwrap_or(0.).min(24.) }
}
/// Looks like something a browser can open directly.
pub fn url(q: &str) -> Option<String> {
    let q = q.trim(); if q.contains(char::is_whitespace) { return None; } if q.starts_with("http://") || q.starts_with("https://") { return Some(q.into()); }
    let host = q.split(['/', '?', ':']).next()?; let tld = host.rsplit('.').next()?; let known = ["com", "org", "net", "io", "gg", "dev", "app", "co", "uk", "de", "fr", "es", "it", "br", "jp", "kr", "cn", "ru", "tv", "me", "wtf", "ai", "edu", "gov", "xyz", "eu", "ca", "au", "us", "info"];
    (host.contains('.') && !host.starts_with('.') && known.contains(&tld)).then(|| format!("https://{q}"))
}
#[cfg(test)] mod t { use super::*;
    #[test] fn ranks() { let s = |q, n| score(q, n).unwrap_or(0.); assert!(s("steam", "Steam") > s("steam", "Steam Support")); assert!(s("vsc", "Visual Studio Code") > 50.); assert!(s("code", "Visual Studio Code") > s("code", "Decoder")); assert!(score("zzz", "Steam").is_none()); assert!(s("note", "Notepad") > 80.); assert!(score("chrme", "Chrome").is_some()); assert!(score("the", "Total heaps of long words elsewhere").is_none()); }
    #[test] fn learns() { let mut u = Usage::default(); for _ in 0..5 { u.hit("a", 10); } assert!(u.boost("a", 11) > 10. && u.boost("b", 11) == 0.); for i in 0..500 { u.hit(&i.to_string(), 100 + i); } assert!(u.uses.len() <= 400); }
    #[test] fn urls() { assert_eq!(url("fjord.wtf").as_deref(), Some("https://fjord.wtf")); assert!(url("report.docx").is_none() && url("two words.com").is_none()); }
}
