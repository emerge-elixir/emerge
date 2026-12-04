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
enum Shell {
    Port(Option<(Key, HitPart)>),
    Frame(std::collections::HashMap<Key, HitPart>),
}
impl Shell {
    fn get(&self, k: Key) -> HitPart {
        match self {
            Self::Port(p) => p.filter(|p| p.0 == k).map(|p| p.1),
            Self::Frame(m) => m.get(&k).copied(),
        }
        .unwrap_or_default()
    }
    fn get_mut(&mut self, k: Key) -> Option<&mut HitPart> {
        match self {
            Self::Port(p) => p.as_mut().filter(|p| p.0 == k).map(|p| &mut p.1),
            Self::Frame(m) => m.get_mut(&k),
        }
    }
}
enum Slots {
    General(SecondaryMap<Key, Composition>),
    Rows {
        slots: SecondaryMap<Key, DrawPart>,
        shell: Shell,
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
                shell: Shell::Port(None),
            })
        } else {
            Self::default()
        }
    }
    pub(in crate::tree) fn is_framed(&self) -> bool {
        matches!(
            &self.0,
            Slots::Rows {
                shell: Shell::Frame(_),
                ..
            }
        )
    }
    pub(in crate::tree) fn framed() -> Result<Self, String> {
        let mut m = std::collections::HashMap::new();
        m.try_reserve(2 * (HEADER_NODES + 1))
            .map_err(pool::capacity_error)?;
        Ok(Self(Slots::Rows {
            slots: Default::default(),
            shell: Shell::Frame(m),
        }))
    }
    pub(in crate::tree) fn frame_bytes<const FUNDED: bool>() -> u128 {
        base_price::hash::<FUNDED, Key, HitPart>(2 * (HEADER_NODES + 1) as u128)
    }
    // Eviction handles removes. A kept key can also move from the stationary
    // header into a content row. Drop that stale shell before the next pack.
    pub(in crate::tree) fn rebind_frame(&mut self, e: &Elements, port: Key) {
        if let Slots::Rows {
            shell: Shell::Frame(m),
            ..
        } = &mut self.0
        {
            m.retain(|&k, _| {
                let mut parent = e.slots[k].parent;
                while let Some(p) = parent {
                    if p == port {
                        return false;
                    }
                    parent = e.slots[p].parent;
                }
                true
            });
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
                            pointer: shell.get(k),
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
                pointer: shell.get(k),
            }),
            Slots::General(m) => m.get(k).copied(),
        }
    }
    #[inline]
    pub(in crate::tree) fn at(&self, k: Key) -> Composition {
        self.get(k).expect("composed child")
    }
    pub(super) fn insert(&mut self, k: Key, p: Composition, stationary: bool) {
        match &mut self.0 {
            Slots::Rows { slots, shell } => {
                slots.insert(k, p.drawing);
                if stationary {
                    match shell {
                        Shell::Port(p0) => *p0 = Some((k, p.pointer)),
                        Shell::Frame(m) => {
                            m.insert(k, p.pointer);
                        }
                    }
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
            Slots::Rows { shell, .. } => shell.get_mut(k).map(|p| &mut p.side),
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
                match shell {
                    Shell::Port(p) if p.is_some_and(|v| v.0 == k) => *p = None,
                    Shell::Frame(m) => {
                        m.remove(&k);
                    }
                    _ => (),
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
                Slots::Rows {
                    shell: Shell::Frame(m),
                    ..
                } => m.capacity(),
                Slots::Rows { .. } => 1,
            },
            size_of::<HitPart>(),
        )
    }
}
