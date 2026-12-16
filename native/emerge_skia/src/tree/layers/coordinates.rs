//! A site stores the incoming offset, before rotation moves either center.
//! World origins are consumed shallow-first, after every layout rank settles.
use super::*;

#[derive(Clone, Copy)]
pub(in crate::tree) struct Coordinates<'a> {
    pub(super) sites: &'a SecondaryMap<Key, Rect>,
    pub(super) frames: &'a SecondaryMap<Key, Cell<Rect>>,
    pub(super) placement: &'a SecondaryMap<Key, Placement>,
}

fn at(mut r: Rect, base: Rect) -> Rect {
    r.x = coordinate(base.x + r.x);
    r.y = coordinate(base.y + r.y);
    r
}

fn centered(r: Rect, within: Rect) -> Rect {
    Rect {
        x: coordinate(within.x + (within.width - r.width) * 0.5),
        y: coordinate(within.y + (within.height - r.height) * 0.5),
        ..r
    }
}

impl Coordinates<'_> {
    // Inline sites are authored by the paragraph, including the text inside
    // a span wrapper. They center the occupied box, not the authored box.
    fn inline_host(self, k: Key) -> Option<Key> {
        match self.placement.get(k) {
            Some(Placement::Inline(h)) => Some(*h),
            _ => None,
        }
    }
    pub(in crate::tree) fn authored(self, k: Key) -> Rect {
        let slot = self.frames[k].get();
        let site = self.sites[k];
        if slot.width == site.width && slot.height == site.height {
            slot
        } else if let Some(host) = self.inline_host(k) {
            at(site, self.authored(host))
        } else {
            centered(site, slot)
        }
    }
    fn host(self, e: &Elements, k: Key) -> Option<Key> {
        match self.placement.get(k) {
            Some(Placement::Inline(host) | Placement::Occupied(host)) => Some(*host),
            _ => e.slots[k].parent,
        }
    }
    fn resolve(self, k: Key, base: Rect) -> (Rect, Rect) {
        let site = self.sites[k];
        let slot = self.frames[k].get();
        let local = at(site, base);
        if slot.width == site.width && slot.height == site.height {
            (local, local)
        } else if self.inline_host(k).is_some() {
            (centered(slot, local), local)
        } else {
            let occupied = Rect {
                x: local.x,
                y: local.y,
                ..slot
            };
            (occupied, centered(site, occupied))
        }
    }
    // A scroll range reads direct occupied edges. A target proposal may reach
    // through several owners whose paint jobs haven't run yet. Start at the
    // port and reproduce the same sequence of rounded additions in both cases.
    pub(in crate::tree) fn descendant(
        self,
        e: &Elements,
        port: Key,
        local: Rect,
        k: Key,
    ) -> (Rect, Rect) {
        let p = self.host(e, k).expect("ordinary scroll target");
        let base = if p == port {
            local
        } else if e.slots[k].parent == Some(port) {
            // A span's text can name a paragraph above the port. That host
            // is already current; don't walk past the port looking for it.
            self.authored(p)
        } else {
            self.descendant(e, port, local, p).1
        };
        self.resolve(k, base)
    }
}

impl Layers {
    pub(in crate::tree) fn coordinates(&self) -> Coordinates<'_> {
        Coordinates {
            sites: &self.sites,
            frames: &self.frames,
            placement: &self.placement,
        }
    }
    pub(in crate::tree) fn authored(&self, k: Key) -> Rect {
        self.coordinates().authored(k)
    }
    pub(super) fn occupied_site(&self, k: Key) -> Rect {
        let s = self.sites[k];
        Rect {
            x: s.x,
            y: s.y,
            ..self.frames[k].get()
        }
    }
    pub(super) fn resolve_world(&self, e: &Elements, k: Key) -> (Rect, bool) {
        let geometry = self.coordinates();
        let base = geometry
            .host(e, k)
            .map_or(self.viewport, |p| geometry.authored(p));
        let (slot, local) = geometry.resolve(k, base);
        let previous = self.frames[k].replace(slot);
        (local, previous.x != slot.x || previous.y != slot.y)
    }
}

impl Tree {
    // Slot order is public but not topological. Fill the existing origin cells
    // parent first, once per dirty export, before iterating in slot order. No
    // collection or ancestor chain per result; ownership depth is bounded.
    pub(in crate::tree) fn resolve_frames(&self) {
        if self.layers.pending_origins.replace(false)
            && let Some(root) = self.root
        {
            self.resolve_branch(root);
        }
    }
    fn resolve_branch(&self, k: Key) {
        if !self.layers.frames.contains_key(k) {
            return;
        }
        self.layers.resolve_world(&self.elements, k);
        for &c in self.elements.owned(k) {
            self.resolve_branch(c);
        }
    }
}
