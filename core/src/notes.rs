use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note { pub id: u64, pub body: String, pub tag: String, pub pinned: bool, pub updated: i64 }
impl Note { pub fn title(&self) -> &str { self.body.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("New note") } }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Notes { pub items: Vec<Note>, pub next: u64 }
impl Notes {
    pub fn create(&mut self, now: i64) -> u64 { self.next += 1; self.items.push(Note { id: self.next, updated: now, ..Default::default() }); self.next }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Note> { self.items.iter_mut().find(|n| n.id == id) }
    pub fn delete(&mut self, id: u64) -> Option<Note> { self.items.iter().position(|n| n.id == id).map(|i| self.items.remove(i)) }
    pub fn tags(&self) -> Vec<String> { let mut t: Vec<String> = self.items.iter().filter(|n| !n.tag.is_empty()).map(|n| n.tag.clone()).collect(); t.sort(); t.dedup(); t }
    /// Pinned first, then most recently edited.
    pub fn list(&self, q: &str) -> Vec<&Note> {
        let q = q.to_lowercase();
        let mut v: Vec<&Note> = self.items.iter().filter(|n| q.is_empty() || n.body.to_lowercase().contains(&q) || n.tag.to_lowercase().contains(&q)).collect();
        v.sort_by_key(|n| (!n.pinned, -n.updated, std::cmp::Reverse(n.id)));
        v
    }
}
#[cfg(test)]
mod t {
    use super::*;
    #[test] fn flow() {
        let mut n = Notes::default(); let a = n.create(1); let b = n.create(2);
        n.get_mut(a).unwrap().body = "\n Shopping\nmilk".into(); n.get_mut(a).unwrap().tag = "Home".into(); n.get_mut(b).unwrap().body = "Work".into();
        assert_eq!(n.list("")[0].id, b); n.get_mut(a).unwrap().pinned = true; assert_eq!(n.list("")[0].title(), "Shopping");
        assert_eq!(n.list("home").len(), 1); assert_eq!(n.tags(), ["Home"]); assert!(n.delete(b).is_some()); assert_eq!(n.items.len(), 1);
    }
}
