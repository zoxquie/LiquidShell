//! Exposes every control to screen readers and other UI Automation clients.
use crate::gfx::R;
use accesskit::{Action, ActionHandler, ActionRequest, ActivationHandler, Node as AkNode, NodeId, Rect, Role as Ak, Toggled, Tree, TreeId, TreeUpdate};
use std::sync::{Arc, Mutex};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Role { #[default] Button, Switch, Slider, Radio, Combo, Text, Option, Tab, Link }
#[derive(Clone, Default)]
pub struct Node { pub id: u64, pub r: R, pub name: String, pub role: Role, pub value: String, pub on: Option<bool>, pub num: Option<(f64, f64, f64, f64)>, pub off: bool }
const ROOT: NodeId = NodeId(1);

pub fn tree(title: &str, nodes: &[Node], focus: u64, scale: f32) -> TreeUpdate {
    let mut root = AkNode::new(Ak::Window); root.set_label(title); let mut out = vec![]; let mut kids: Vec<NodeId> = vec![]; let s = scale as f64;
    for n in nodes {
        let id = NodeId(n.id | 2); if kids.contains(&id) { continue; } kids.push(id);
        let mut a = AkNode::new(match n.role { Role::Button => Ak::Button, Role::Switch => Ak::Switch, Role::Slider => Ak::Slider, Role::Radio => Ak::RadioButton, Role::Combo => Ak::ComboBox, Role::Text => Ak::TextInput, Role::Option => Ak::ListBoxOption, Role::Tab => Ak::Tab, Role::Link => Ak::Link });
        a.set_label(n.name.as_str()); a.set_bounds(Rect { x0: n.r.x as f64 * s, y0: n.r.y as f64 * s, x1: n.r.r() as f64 * s, y1: n.r.b() as f64 * s });
        if !n.value.is_empty() || n.role == Role::Text { a.set_value(n.value.as_str()); }
        if let Some(on) = n.on { if matches!(n.role, Role::Switch | Role::Radio) { a.set_toggled(if on { Toggled::True } else { Toggled::False }); } else { a.set_selected(on); } }
        if let Some((v, lo, hi, st)) = n.num { a.set_numeric_value(v); a.set_min_numeric_value(lo); a.set_max_numeric_value(hi); a.set_numeric_value_step(st); a.add_action(Action::SetValue); a.add_action(Action::Increment); a.add_action(Action::Decrement); }
        if n.off { a.set_disabled(); } else { a.add_action(Action::Click); a.add_action(Action::Focus); }
        out.push((id, a));
    }
    root.set_children(kids.clone()); out.push((ROOT, root)); let f = NodeId(focus | 2);
    TreeUpdate { nodes: out, tree: Some(Tree::new(ROOT)), tree_id: TreeId::ROOT, focus: if focus != 0 && kids.contains(&f) { f } else { ROOT } }
}
/// Requests from assistive tools arrive on other threads; the window picks them up here.
pub type Inbox = Arc<Mutex<Vec<(u64, Req)>>>;
#[derive(Clone, Copy)] pub enum Req { Click, Focus, Set(f64), Step(f64) }
pub struct Handler(pub isize, pub Inbox);
pub const WM_ACCESS: u32 = WM_APP + 40;
impl ActionHandler for Handler {
    fn do_action(&mut self, r: ActionRequest) {
        let q = match (r.action, r.data) { (Action::Click, _) => Req::Click, (Action::Focus, _) => Req::Focus, (Action::SetValue, Some(accesskit::ActionData::NumericValue(v))) => Req::Set(v), (Action::Increment, _) => Req::Step(1.), (Action::Decrement, _) => Req::Step(-1.), _ => return };
        if let Ok(mut i) = self.1.lock() { i.push((r.target_node.0, q)); } unsafe { let _ = PostMessageW(Some(HWND(self.0 as _)), WM_ACCESS, WPARAM(0), LPARAM(0)); }
    }
}
/// The tree is built from the most recent frame.
pub struct Snapshot(pub Arc<Mutex<Option<TreeUpdate>>>);
impl ActivationHandler for Snapshot { fn request_initial_tree(&mut self) -> Option<TreeUpdate> { self.0.lock().ok().and_then(|s| s.clone()) } }
