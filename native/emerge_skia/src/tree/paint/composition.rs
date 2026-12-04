//! General composition keeps both sides inline. The proven root-row order
//! stores only drawing facts per key and a single hit half for its port.
use super::*;

#[derive(Clone, Copy, Default)]
pub(super) struct Side {
    pub port: Port,
    pub reach: scroll::Extent,
    pub own_epoch: u64,
    // A previous chrome or hit-mask scope must invalidate even on removal.
    pub scoped: bool,
    pub posed: bool,
}
#[derive(Clone, Copy, Default)]
pub(in crate::tree) struct DrawPart {
    pub(super) side: Side,
    pub(super) shadow: scroll::Extent,
    pub(super) paint: OwnPaint,
    pub(super) art: bool,
    pub(super) opacity: Option<u8>,
    pub(super) coupled: bool,
    pub(super) independent_children: bool,
    pub(in crate::tree) separate_body: bool,
    pub(super) media_subtree: bool,
    pub(super) port_subtree: bool,
    pub(in crate::tree) binding_child: Option<Key>,
    pub(in crate::tree) binding_sibling: Option<Key>,
    pub(super) defer_clips: bool,
}
#[derive(Clone, Copy, Default)]
pub(super) struct HitPart {
    pub side: Side,
    pub site: Option<HitSite>,
}
#[derive(Clone, Copy, Default)]
pub(in crate::tree) struct Composition {
    pub(super) drawing: DrawPart,
    pub(super) pointer: HitPart,
}
impl std::ops::Deref for Composition {
    type Target = DrawPart;
    fn deref(&self) -> &DrawPart {
        &self.drawing
    }
}
impl std::ops::DerefMut for Composition {
    fn deref_mut(&mut self) -> &mut DrawPart {
        &mut self.drawing
    }
}
impl Composition {
    pub(super) fn side(&self, s: usize) -> &Side {
        if s == 0 {
            &self.drawing.side
        } else {
            &self.pointer.side
        }
    }
    pub(super) fn side_mut(&mut self, s: usize) -> &mut Side {
        if s == 0 {
            &mut self.drawing.side
        } else {
            &mut self.pointer.side
        }
    }
    pub(super) fn reach(&self) -> scroll::Reach {
        scroll::Reach {
            ink: self.drawing.side.reach,
            hit: self.pointer.side.reach,
            shadow: self.shadow,
        }
    }
}
enum Slots {
    General(SecondaryMap<Key, Composition>),
    Rows {
        slots: SecondaryMap<Key, DrawPart>,
        shell: Option<(Key, HitPart)>,
    },
}
pub(in crate::tree) struct Parts(Slots);
impl Default for Parts {
    fn default() -> Self {
        Self(Slots::General(Default::default()))
    }
}
impl Parts {
    pub(in crate::tree) fn new(compact: bool) -> Self {
        if compact {
            Self(Slots::Rows {
                slots: Default::default(),
                shell: None,
            })
        } else {
            Self::default()
        }
    }
    pub(in crate::tree) fn compact(&self) -> bool {
        matches!(self.0, Slots::Rows { .. })
    }
    pub(in crate::tree) fn len(&self) -> usize {
        match &self.0 {
            Slots::General(m) => m.len(),
            Slots::Rows { slots, .. } => slots.len(),
        }
    }
    pub(in crate::tree) fn reserve(&mut self, keys: usize) -> Result<(), String> {
        match &mut self.0 {
            Slots::General(m) => m.try_set_capacity(keys),
            Slots::Rows { slots, .. } => slots.try_set_capacity(keys),
        }
        .map_err(pool::capacity_error)
    }
    // Detached admission provisions a private destination first. Preserve the
    // drawing revisions across expansion; commit cannot allocate or fail.
    pub(in crate::tree) fn replace(&mut self, mut funded: Self) {
        match (&mut self.0, &mut funded.0) {
            (Slots::Rows { slots, shell }, Slots::General(m)) => {
                for (k, drawing) in slots.drain() {
                    m.insert(
                        k,
                        Composition {
                            drawing,
                            pointer: shell.filter(|v| v.0 == k).map(|v| v.1).unwrap_or_default(),
                        },
                    );
                }
            }
            _ => debug_assert_eq!(self.len(), 0),
        }
        *self = funded;
    }
    #[inline]
    pub(in crate::tree) fn get(&self, k: Key) -> Option<Composition> {
        match &self.0 {
            Slots::Rows { slots, shell } => slots.get(k).map(|&drawing| Composition {
                drawing,
                pointer: shell.filter(|v| v.0 == k).map(|v| v.1).unwrap_or_default(),
            }),
            Slots::General(m) => m.get(k).copied(),
        }
    }
    #[inline]
    pub(in crate::tree) fn at(&self, k: Key) -> Composition {
        self.get(k).expect("composed child")
    }
    pub(super) fn insert(&mut self, k: Key, p: Composition, root: bool) {
        match &mut self.0 {
            Slots::Rows { slots, shell } => {
                slots.insert(k, p.drawing);
                if root {
                    *shell = Some((k, p.pointer));
                }
            }
            Slots::General(m) => {
                m.insert(k, p);
            }
        }
    }
    pub(super) fn drawing_mut(&mut self, k: Key) -> &mut DrawPart {
        match &mut self.0 {
            Slots::Rows { slots, .. } => &mut slots[k],
            Slots::General(m) => &mut m[k].drawing,
        }
    }
    pub(super) fn side_mut(&mut self, k: Key, s: usize) -> Option<&mut Side> {
        match &mut self.0 {
            Slots::General(m) => m.get_mut(k).map(|p| p.side_mut(s)),
            Slots::Rows { slots, .. } if s == 0 => slots.get_mut(k).map(|p| &mut p.side),
            Slots::Rows { shell, .. } => shell.as_mut().filter(|v| v.0 == k).map(|v| &mut v.1.side),
        }
    }
    pub(in crate::tree) fn reattach(&mut self, k: Key) {
        for s in 0..2 {
            if let Some(part) = self.side_mut(k, s) {
                part.port.seen_at_parent = None;
            }
        }
    }
    pub(in crate::tree) fn invalidate(&mut self, k: Key, outputs: Outputs) {
        for s in 0..2 {
            if outputs.includes(s)
                && let Some(part) = self.side_mut(k, s)
            {
                part.own_epoch += 1;
            }
        }
    }
    pub(in crate::tree) fn remove(&mut self, k: Key) {
        match &mut self.0 {
            Slots::Rows { slots, shell } => {
                slots.remove(k);
                if shell.is_some_and(|p| p.0 == k) {
                    *shell = None;
                }
            }
            Slots::General(m) => {
                m.remove(k);
            }
        }
    }
    #[cfg(any(test, feature = "bench-diagnostics"))]
    pub(super) fn hit_room(&self) -> (usize, usize) {
        (
            match &self.0 {
                Slots::General(m) => m.capacity(),
                Slots::Rows { .. } => 1,
            },
            size_of::<HitPart>(),
        )
    }
}
