//! Input posts a bounded selection, not patches or callbacks. Only the layout
//! actor selects variants; the accepted document remains authored.
use crate::tree::{Attachment, MAX_DEPTH, Tree};
use arrayvec::ArrayVec;
use std::sync::Mutex;

pub(crate) const SOFT_CONTACTS: usize = 16;
pub(crate) const MAX_ACTIVE: usize = MAX_DEPTH + 3 + SOFT_CONTACTS;
pub(crate) type Path = ArrayVec<Attachment, { MAX_DEPTH + 1 }>;
#[derive(Default, Clone, PartialEq)]
pub(crate) struct Selection {
    pub over: Path,
    pub focus: Option<Attachment>,
    pub down: Option<Attachment>,
    pub soft_down: ArrayVec<Attachment, SOFT_CONTACTS>,
}
#[derive(Default)]
pub(crate) struct Inbox(Mutex<(Selection, bool)>);
impl Inbox {
    pub fn post(&self, next: &Selection) -> bool {
        let mut p = self.0.lock().unwrap();
        if p.0 == *next {
            return false;
        }
        p.0.clone_from(next);
        p.1 = true;
        true
    }
    pub fn collect(&self, t: &mut Tree, rebind: bool) -> bool {
        let selection = {
            let mut p = self.0.lock().unwrap();
            if !std::mem::take(&mut p.1) && !rebind {
                return false;
            }
            p.0.clone()
        };
        let e = &mut t.elements;
        let old: ArrayVec<_, MAX_ACTIVE> = e
            .attrs
            .active
            .keys()
            .map(|&k| Attachment(k, e.slots[k].attachment))
            .collect();
        let selected = |a: Attachment| {
            u8::from(selection.over.contains(&a))
                | (u8::from(selection.focus == Some(a)) << 1)
                | (u8::from(selection.down == Some(a) || selection.soft_down.contains(&a)) << 2)
        };
        let mut changed = false;
        let mut hover_changed = false;
        for a in old
            .into_iter()
            .chain(selection.over.iter().copied())
            .chain(selection.focus)
            .chain(selection.down)
            .chain(selection.soft_down.iter().copied())
        {
            let k = a.0;
            let Some(r) = e.attrs.version.as_ref().and_then(|v| v.get(k)) else {
                continue;
            };
            if !e.accepts_input(a) {
                continue;
            }
            let mask = selected(a) & r.block.attrs.states.present();
            let was = e.attrs.active.get(&k).copied().unwrap_or(0);
            if was == mask {
                continue;
            }
            let c = &mut e.slots[k].change;
            if !c.cold && c.before.is_none() {
                c.style_before = was;
                c.before = Some(r.clone());
            }
            t.layers
                .exits
                .changed_branch(k, e.attrs.version.as_ref().unwrap());
            let src = r.block.styled(mask).image_src;
            e.attrs.motion.select_style(k, mask, c);
            let rebind = r.block.attrs.states.art && src != r.block.styled(was).image_src;
            if rebind {
                e.withdraw_art(k);
                if src.len != 0 {
                    e.images.request(k);
                }
            }
            if mask != 0 {
                e.attrs.active.insert(k, mask);
            } else {
                e.attrs.active.remove(&k);
            }
            hover_changed |= (was ^ mask) & 1 != 0;
            e.touch(k);
            changed = true;
        }
        if hover_changed {
            t.hover_epoch = t.hover_epoch.wrapping_add(1)
        }
        changed
    }
}

// Disjoint selections clear before inserting; reserve extra slots for hash
// tombstones. Include the bounded handoff and simultaneously live path scratch.
pub(in crate::tree) fn credit(styled: usize) -> u128 {
    crate::tree::base_price::hash::<true, crate::tree::Key, u8>((2 * styled) as u128)
        + if styled == 0 {
            0
        } else {
            crate::tree::base_price::array::<true, Selection>(8)
        }
}
