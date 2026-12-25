use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip { pub id: u64, pub text: String, pub time: i64, #[serde(default)] pub pinned: bool, /// Image clips live only in memory; this is a key into that cache.
    #[serde(skip)] pub image: Option<u64> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct History { pub items: Vec<Clip>, pub next: u64 }
impl History {
    pub fn add(&mut self, text: String, image: Option<u64>, now: i64, max_kb: f32) -> bool {
        if image.is_none() && (text.trim().is_empty() || text.len() as f32 > max_kb * 1024.) { return false; }
        // A repeated copy moves to the top and keeps its pin.
        let old = self.items.iter().position(|c| c.image.is_none() && image.is_none() && c.text == text).map(|i| self.items.remove(i));
        self.next += 1;
        self.items.insert(0, Clip { id: self.next, text, time: now, pinned: old.is_some_and(|o| o.pinned), image });
        true
    }
    /// `days` 0 keeps items until they are pushed out by the limit.
    pub fn prune(&mut self, now: i64, days: f32, max: usize) {
        let mut n = 0;
        self.items.retain(|c| { if c.pinned { return true; } n += 1; n <= max && (days <= 0. || now - c.time <= (days * 86400.) as i64) });
    }
    pub fn search<'a>(&'a self, q: &'a str) -> impl Iterator<Item = &'a Clip> + 'a {
        let q = q.to_lowercase();
        let pick = move |pin: bool, q: String| self.items.iter().filter(move |c| c.pinned == pin && (q.is_empty() || c.text.to_lowercase().contains(&q)));
        pick(true, q.clone()).chain(pick(false, q))
    }
    pub fn clear(&mut self) { self.items.retain(|c| c.pinned); }
}
#[cfg(test)]
mod t {
    use super::*;
    #[test] fn flow() {
        let mut h = History::default();
        for i in 0..5 { assert!(h.add(format!("item {i}"), None, i, 1.)); }
        assert!(!h.add("  ".into(), None, 9, 1.)); assert!(!h.add("x".repeat(2000), None, 9, 1.));
        h.items[4].pinned = true; assert!(h.add("item 0".into(), None, 10, 1.)); assert!(h.items[0].pinned && h.items.len() == 5);
        h.prune(10, 0., 2); assert_eq!(h.items.len(), 3); h.prune(10 + 86400 * 8, 7., 10); assert_eq!(h.items.len(), 1);
        assert_eq!(h.search("ITEM").count(), 1); h.items[0].pinned = false; h.clear(); assert!(h.items.is_empty());
    }
}
