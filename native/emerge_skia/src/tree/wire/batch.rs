//! A replacement proof, scoped to the old target. Only named, displaced or
//! summary-changing nodes enter this scratch. Closed interiors are not decoded.
use super::*;
mod domains;
mod layout_sites;
mod removals;
use domains::Domains;
use removals::Cuts;
use std::hash::{BuildHasher, RandomState};

// Dropping one box policy keeps the other axis's installed run. Adding it
// back requires the same literal source proof as a new pixel policy.
fn continues_size(before: &Attrs, next: &Attrs) -> bool {
    use MotionEffect::{
        ChangeGroup, ChangeHeight, ChangeWidth, ContentWidth, ReflowParent, ShareHeight, ShareWidth,
    };
    match (before.motion_effect, next.motion_effect) {
        (ChangeGroup(3, None), ChangeWidth | ChangeHeight | ShareWidth | ShareHeight) => true,
        (ChangeWidth | ShareWidth | ChangeHeight | ShareHeight, ChangeGroup(3, None)) => {
            let added = usize::from(matches!(before.motion_effect, ChangeWidth | ShareWidth));
            before.declared_axes[added] == DeclaredAxis::Pixel
                && before.sizing.axis(added) == next.sizing.axis(added)
        }
        (ReflowParent(0), ContentWidth) | (ContentWidth, ReflowParent(0)) => true,
        (ChangeGroup(..), _) | (_, ChangeGroup(..)) => false,
        _ => matches!(
            (before.allocation_effect(), next.allocation_effect()),
            (ChangeWidth | ShareWidth, ChangeWidth | ShareWidth)
                | (ChangeHeight | ShareHeight, ChangeHeight | ShareHeight)
        ),
    }
}

// A change of regular table or withdrawal of individual fields does not
// replace the runs of the retained fields. This is only a literal-axis proof:
// never transfer a group's scalar receipts across an allocation policy.
fn continues_paired_group(before: &Attrs, next: &Attrs, capture: u8) -> bool {
    // A captured group can gain or drop members. It cannot replace one
    // unrelated axis with another or introduce an uncaptured field.
    let handoff_transfer = matches!((before.deferred_fields(), next.deferred_fields()),
        (Some(a), Some(b)) if (a | b) & !capture == 0 && (a & b == a || a & b == b));
    if !handoff_transfer
        && ![before, next]
            .iter()
            .any(|a| matches!(a.motion_effect, MotionEffect::ChangeGroup(_, Some(_))))
    {
        return false;
    }
    let axes = |a: &Attrs| match a.allocation_effect() {
        MotionEffect::ChangeGroup(mask, _) => Some(mask & 3),
        MotionEffect::ChangeWidth => Some(1),
        MotionEffect::ChangeHeight => Some(2),
        _ => None,
    };
    let (Some(old), Some(new)) = (axes(before), axes(next)) else {
        return false;
    };
    (0..2).all(|axis| {
        new & !old & (1 << axis) == 0
            || before.declared_axes[axis] == DeclaredAxis::Pixel
                && before.sizing.axis(axis) == next.sizing.axis(axis)
    })
}

pub(super) struct Definition {
    pub shape: Shape,
    pub attrs: Attrs,
    pub keys: key_bindings::Offsets,
    pub range: Range<usize>,
    pub owners: usize,
    referenced: bool,
    pub local: Option<declaration::LocalKey>,
}

pub(super) struct Edit {
    pub id: u64,
    pub shape: Shape,
    pub parent: Option<u64>,
    pub slot: Option<Slot>,
    pub(super) old_ordinal: u16,
    pub stats: Subtree,
    // A departing member whose public name must not reattach to this slot.
    pub ghost: bool,
    pub attached: bool,
    pub inserted: bool,
    pub artwork: images::Requests,
    pub membership: bool,
    pub attrs: Option<usize>,
    pub order: Option<OrderSpan<u64>>,
    next_in_bucket: usize,
    visited: bool,
    closed: bool,
    pub(super) inputs: Option<scale::Inputs>,
}
#[derive(Default)]
pub(super) struct Batch {
    pub(super) catalog: text::Catalog,
    pub(super) live: bool,
    // Removing from an open-addressed HashMap leaves tombstones: reserving the
    // same high-water mark could reallocate on a fitting detach. These chains
    // live in the entries themselves. Zero is empty, other links are index+1.
    hash: RandomState,
    heads: Vec<usize>,
    pub entries: Vec<Edit>,
    pub definitions: Vec<Definition>,
    expanded: usize,
    pub orders: Orders<u64>,
    stack: Vec<(u64, Option<u64>, Option<Slot>, usize)>,
    post: Vec<usize>,
    cuts: Cuts,
    pub victims: Vec<Key>,
    pub undo: Vec<(usize, capacity::Bound)>,
    pub root: Option<u64>,
    domains: Domains,
}
impl Batch {
    pub(super) const LIVE_ENTRY_BYTES: usize = size_of::<Edit>() + 512 + size_of::<text::Read>();
    pub fn reserve(&mut self, n: usize) -> Result<()> {
        // Entries plus stacks, domains and allocator indexes. Detached trees
        // have their own synchronous capacity proof.
        if self.live && n > (256usize << 20) / Self::LIVE_ENTRY_BYTES {
            return Err("live edit proof exceeds storage limit".into());
        }
        if n > self.heads.len() {
            let cap = n.next_power_of_two();
            pool::reserve(&mut self.heads, cap)?;
            self.heads.clear();
            self.heads.resize(cap, 0);
            for (i, s) in self.entries.iter_mut().enumerate() {
                let bucket = self.hash.hash_one(s.id) as usize & (cap - 1);
                s.next_in_bucket = std::mem::replace(&mut self.heads[bucket], i + 1);
            }
        }
        pool::reserve(&mut self.entries, n)?;
        pool::reserve(&mut self.stack, n)?;
        pool::reserve(&mut self.post, n)?;
        pool::reserve(&mut self.victims, n)?;
        pool::reserve(&mut self.undo, n)?;
        self.domains.reserve(n)?;
        if self.live {
            self.domains.reserve_readers(n)?;
        }
        self.orders.keys.ensure(n, n, Budget(0))
    }
    pub(super) fn reset(&mut self) {
        for s in self.entries.drain(..) {
            let bucket = self.hash.hash_one(s.id) as usize & (self.heads.len() - 1);
            self.heads[bucket] = 0;
            if let Some(span) = s.order {
                self.orders.release(span);
            }
        }
        self.expanded = 0;
        if self.live {
            self.definitions = Vec::new();
        } else {
            self.definitions.clear();
        }
        self.stack.clear();
        self.post.clear();
        self.cuts = Cuts::default();
        self.victims.clear();
        self.undo.clear();
        self.domains.clear();
    }
    fn position(&self, id: u64) -> Option<usize> {
        if self.heads.is_empty() {
            return None;
        }
        let bucket = self.hash.hash_one(id) as usize & (self.heads.len() - 1);
        let mut link = self.heads[bucket];
        while link != 0 {
            let i = link - 1;
            let e = &self.entries[i];
            if e.id == id {
                return Some(i);
            }
            link = e.next_in_bucket;
        }
        None
    }
    pub fn get(&self, id: u64) -> Option<&Edit> {
        self.position(id).map(|i| &self.entries[i])
    }
    fn add(&mut self, id: u64, shape: Shape, b: Budget) -> Result<usize> {
        if id == 0 || self.position(id).is_some() {
            return Err("zero or duplicate element ID".into());
        }
        let i = self.entries.len();
        if i == self.entries.capacity() || i >= self.heads.len() {
            self.reserve(b.capacity(i + 1))?;
        }
        let bucket = self.hash.hash_one(id) as usize & (self.heads.len() - 1);
        self.entries.push(Edit {
            next_in_bucket: std::mem::replace(&mut self.heads[bucket], i + 1),
            id,
            shape,
            parent: None,
            slot: None,
            old_ordinal: 0,
            stats: Subtree::default(),
            ghost: false,
            attached: false,
            inserted: false,
            artwork: images::Requests::default(),
            membership: false,
            attrs: None,
            order: None,
            visited: false,
            closed: false,
            inputs: None,
        });
        Ok(i)
    }
    pub(super) fn old(&mut self, e: &Elements, k: Key, b: Budget) -> Result<usize> {
        let m = &e.slots[k];
        if let Some(i) = self.position(m.id) {
            return Ok(i);
        }
        let i = self.add(m.id, m.shape, b)?;
        let s = &mut self.entries[i];
        s.stats = m.stats;
        s.parent = m.parent.map(|p| e.slots[p].id);
        s.slot = m.slot;
        s.attached = true;
        Ok(i)
    }
    fn order(
        &mut self,
        i: usize,
        len: usize,
        ids: impl Iterator<Item = u64>,
        mounted: usize,
        tags: impl Iterator<Item = Slot>,
        b: Budget,
    ) -> Result<()> {
        self.entries[i].shape.check_children(len - mounted)?;
        self.orders.ensure(
            self.orders.keys.len() + len,
            self.orders.tags.len() + mounted,
            self.entries.len(),
            b,
        )?;
        self.entries[i].order = Some(self.orders.insert(len, ids, mounted, tags));
        Ok(())
    }
    pub(super) fn wire_order(
        &mut self,
        i: usize,
        count: usize,
        ordinary: impl Iterator<Item = u64>,
        mounts: &[[u8; 9]],
        b: Budget,
    ) -> Result<()> {
        for m in mounts {
            Slot::decode(m[0])?;
        }
        self.order(
            i,
            count + mounts.len(),
            ordinary.chain(
                mounts
                    .iter()
                    .map(|m| u64::from_be_bytes(m[1..].try_into().unwrap())),
            ),
            mounts.len(),
            mounts
                .iter()
                .map(|m| Slot::decode(m[0]).expect("validated slot")),
            b,
        )
    }
    pub(super) fn framed_children(&self, e: &Elements) -> [Subtree; 2] {
        let id = self.root.expect("frame root");
        let ids = if let Some(span) = self.get(id).and_then(|s| s.order) {
            self.orders
                .get(span)
                .children()
                .try_into()
                .expect("two children")
        } else {
            let kids: &[Key; 2] = e.children(e.ids[&id]).try_into().expect("two children");
            kids.map(|k| e.slots[k].id)
        };
        ids.map(|id| {
            self.get(id)
                .map_or_else(|| e.slots[e.ids[&id]].stats, |s| s.stats)
        })
    }
    pub(super) fn root_stats(&self, e: &Elements) -> Subtree {
        self.root.map_or_else(Subtree::default, |id| {
            self.get(id)
                .map_or_else(|| e.slots[e.ids[&id]].stats, |s| s.stats)
        })
    }
    pub(super) fn entry(
        &mut self,
        e: &Elements,
        id: u64,
        shape: Shape,
        flags: u8,
        b: Budget,
    ) -> Result<usize> {
        let old = e.live(id);
        if flags > 3 || (flags != 3 && old.is_none()) {
            return Err("invalid keep field or missing fresh declaration".into());
        }
        if old.is_some_and(|k| e.slots[k].shape != shape) {
            return Err("live occurrence changed kind".into());
        }
        self.add(id, shape, b)
    }
    pub(super) fn define(
        &mut self,
        shape: Shape,
        (attrs, keys): (Attrs, key_bindings::Offsets),
        range: Range<usize>,
    ) -> usize {
        let i = self.definitions.len();
        self.definitions.push(Definition {
            shape,
            attrs,
            keys,
            range,
            owners: 0,
            referenced: false,
            local: None,
        });
        i
    }
    pub(super) fn reference(&mut self, i: usize, index: usize, len: usize) -> Result<()> {
        let d = self
            .definitions
            .get_mut(index)
            .filter(|d| d.shape == self.entries[i].shape)
            .ok_or("invalid attribute table reference")?;
        self.expanded += len;
        if self.expanded > MAX_BYTES {
            return Err("expanded attributes exceed storage limit".into());
        }
        self.entries[i].attrs = Some(index);
        d.referenced = true;
        Ok(())
    }
    fn definition(&mut self, e: &Elements, r: &mut Reader, b: Budget) -> Result<()> {
        let id = r.id()?;
        let shape = Shape::from_tag(r.byte()?)?;
        let flags = r.byte()?;
        let i = self.entry(e, id, shape, flags, b)?;
        if flags & 1 != 0 {
            let index = r.long()?;
            let len = self
                .definitions
                .get(index)
                .ok_or("invalid attribute table reference")?
                .range
                .len();
            self.reference(i, index, len)?;
        }
        if flags & 2 != 0 {
            let children = r.children()?;
            let n = r.count()?;
            let mounted = r.take(n * 9)?.as_chunks::<9>().0;
            self.wire_order(i, children.len() / 8, ids(children), mounted, b)?;
        }
        Ok(())
    }
    fn visit(&mut self, e: &Elements, b: Budget) -> Result<()> {
        while let Some((id, parent, slot, depth)) = self.stack.pop() {
            let old = e.live(id);
            let i = match self.position(id) {
                Some(i) => i,
                None => self.old(e, old.ok_or("unknown kept occurrence")?, b)?,
            };
            let s = &mut self.entries[i];
            if s.visited {
                return Err("cycle or duplicate child".into());
            }
            // A newly attached policy cannot assume an old symbolic or unobserved
            // width as its source. Qualify introduction at the existing plain value.
            if let Some(i) = s.attrs
                && self.definitions[i].attrs.changes_size()
                && let Some(k) = old
            {
                let before = e.attrs.authored(k);
                let next = &self.definitions[i].attrs;
                if next.motion_effect == MotionEffect::ContentHeight
                    && before.motion_effect != next.motion_effect
                {
                    return Err("content height policy must be present from mount".into());
                }
                if before.changes_size()
                    && before.motion_effect != next.motion_effect
                    && !continues_size(before, next)
                    && !continues_paired_group(before, next, e.slots[k].stats.enter_fields())
                {
                    return Err("switching size-change axes or target kinds is unsupported".into());
                }
                let axes = if let MotionEffect::ChangeGroup(m, _) = next.motion_effect {
                    m & 3
                } else {
                    1 << usize::from(matches!(
                        next.allocation_effect(),
                        MotionEffect::ChangeHeight | MotionEffect::ShareHeight
                    ))
                };
                if !before.changes_size()
                    && !e.slots[k]
                        .stats
                        .captured_mixed_fill()
                        .is_some_and(|i| next.size_alpha_change(i))
                    && !((e.slots[k].stats.unchanged_enter_width()
                        || e.slots[k].stats.fill_enter())
                        && next.allows_deferred_width())
                    && (before.animation.sampled()
                        && !(next.motion_effect.paired_paint()
                            && regular::Spec::had_compatible_clock(before, e.raw(k)))
                        || (0..2).any(|axis| {
                            axes & (1 << axis) != 0
                                && (before.sizing.axis(axis) != next.sizing.axis(axis)
                                    || before.declared_axes[axis] != DeclaredAxis::Pixel)
                        }))
                {
                    return Err(
                        "attach pixel-width change at the unchanged plain width before retargeting"
                            .into(),
                    );
                }
            }
            s.visited = true;
            s.attached = true;
            s.inserted = old.is_none();
            s.parent = parent;
            s.slot = slot;
            self.post.push(i);
            if let Some(span) = s.order {
                let edges = self.orders.get(span);
                let end = self.stack.len() + edges.keys.len();
                pool::reserve(&mut self.stack, end)?;
                self.stack.extend(
                    edges
                        .owned()
                        .map(|(slot, c)| (c, Some(id), slot, depth + 1)),
                );
                s.membership = edges
                    .children()
                    .iter()
                    .any(|&c| old.is_none() || e.live(c).is_none_or(|k| e.layout_parent(k) != old));
            } else {
                s.closed = true;
                s.stats = e.slots[old.ok_or("keep requires live occurrence")?].stats;
            }
            if self.live {
                (s.stats.mounted_enter, s.stats.enter_geometry) = old.map_or_else(
                    || {
                        let Some(i) = s.attrs else { return (false, 0) };
                        let a = &self.definitions[i].attrs;
                        if a.has_fill_enter() {
                            return (true, Subtree::FILL_ENTER);
                        }
                        let fields = a.enter_geometry;
                        if fields == 0 {
                            return (false, 0);
                        }
                        let plain = a.motion_effect == MotionEffect::Enter && fields & 3 == 1;
                        (true, fields | (u32::from(plain) * Subtree::UNCHANGED_WIDTH))
                    },
                    |k| {
                        let m = e.slots[k].stats;
                        let changed = m.unchanged_enter_width()
                            && s.attrs.is_some_and(|i| {
                                let a = &self.definitions[i].attrs;
                                a.motion_effect != MotionEffect::Enter
                                    || a.sizing.width != e.attrs.authored(k).sizing.width
                            });
                        (
                            m.mounted_enter,
                            if changed {
                                m.enter_geometry & !Subtree::UNCHANGED_WIDTH
                            } else {
                                m.enter_geometry
                            },
                        )
                    },
                );
            }
            if depth + s.stats.height > MAX_DEPTH {
                return Err(format!("tree depth exceeds {MAX_DEPTH}"));
            }
        }
        if self.entries.len() != self.post.len() {
            return Err("unreachable patch record".into());
        }
        Ok(())
    }
    fn within_target(&self, e: &Elements, target: Option<Key>) -> Result<()> {
        for s in &self.entries {
            let Some(mut k) = e.live(s.id) else { continue };
            while Some(k) != target {
                k = e.slots[k].parent.ok_or("occurrence outside patch target")?;
                if self.get(e.slots[k].id).is_some_and(|a| a.closed) {
                    return Err("overlapping retained branch".into());
                }
            }
        }
        Ok(())
    }
    fn fold(&mut self, e: &Elements) -> Result<bool> {
        let mut reordered = false;
        for &i in self.post.iter().rev() {
            let s = &mut self.entries[i];
            let Some(order) = s.order else {
                if let Some(index) = s.attrs {
                    s.stats = s
                        .stats
                        .with_layout(s.shape, &self.definitions[index].attrs)?;
                }
                continue;
            };
            let edges = self.orders.get(order);
            let stats = Subtree::over(
                edges
                    .owned()
                    .map(|(slot, id)| (slot, self.get(id).expect("visited owner").stats)),
            );
            let s = &mut self.entries[i];
            let a = s
                .attrs
                .map_or_else(|| &e.attrs[e.ids[&s.id]], |i| &self.definitions[i].attrs);
            s.stats = Subtree {
                mounted_enter: s.stats.mounted_enter,
                enter_geometry: s.stats.enter_geometry,
                ..stats
            }
            .with_layout(s.shape, a)?;
            if let Some(k) = e.live(self.entries[i].id) {
                if edges.tags == e.order(k).tags
                    && edges
                        .keys
                        .iter()
                        .copied()
                        .eq(e.owned(k).iter().map(|&c| e.slots[c].id))
                {
                    self.entries[i].order = None;
                    self.orders.release(order);
                } else {
                    reordered = true;
                }
            }
        }
        Ok(reordered)
    }
    fn replace_edge(
        &mut self,
        e: &Elements,
        parent: Key,
        target: Key,
        root: Option<u64>,
        b: Budget,
    ) -> Result<usize> {
        let i = self.old(e, parent, b)?;
        let edges = e.order(parent);
        let children = edges.keys;
        let at = children
            .iter()
            .position(|&k| k == target)
            .expect("owned target");
        let len = children.len() - usize::from(root.is_none());
        self.order(
            i,
            len,
            children[..at]
                .iter()
                .map(|&k| e.slots[k].id)
                .chain(root)
                .chain(children[at + 1..].iter().map(|&k| e.slots[k].id)),
            edges.tags.len() - usize::from(root.is_none() && e.slots[target].slot.is_some()),
            edges
                .nearby()
                .filter_map(|(s, k)| (k != target || root.is_some()).then_some(s)),
            b,
        )?;
        self.entries[i].membership = true;
        Ok(if e.slots[target].slot.is_some() {
            at - edges.children().len()
        } else {
            at
        })
    }
    fn ancestors(&mut self, e: &Elements, mut parent: Option<Key>, b: Budget) -> Result<()> {
        while let Some(k) = parent {
            let m = &e.slots[k];
            let stats = if let Some(span) = self.get(m.id).and_then(|s| s.order) {
                Subtree::over(self.orders.get(span).owned().map(|(slot, id)| {
                    (
                        slot,
                        self.get(id)
                            .map_or_else(|| e.slots[e.ids[&id]].stats, |s| s.stats),
                    )
                }))
            } else {
                Subtree::over(e.order(k).owned().map(|(slot, c)| {
                    (
                        slot,
                        self.get(e.slots[c].id)
                            .map_or(e.slots[c].stats, |s| s.stats),
                    )
                }))
            };
            let stats = Subtree {
                mounted_enter: m.stats.mounted_enter,
                enter_geometry: m.stats.enter_geometry,
                ..stats
            }
            .with_layout(m.shape, &e.attrs[k])?;
            if stats == m.stats {
                break;
            }
            let i = self.old(e, k, b)?;
            self.entries[i].stats = stats;
            parent = m.parent;
        }
        Ok(())
    }
    pub fn validate(
        &mut self,
        e: &Elements,
        previous: Option<Key>,
        bytes: &[u8],
        b: Budget,
    ) -> Result<()> {
        let mut r = Reader(bytes);
        r.magic()?;
        let target_id = r.id()?;
        let id = r.id()?;
        let root = (id != 0).then_some(id);
        let n = r.long()?;
        if n > r.0.len() / 10 || n > 1_000_000 {
            return Err("invalid record count".into());
        }
        let count = r.table_count(n)?;
        let target = self.begin(e, previous, target_id, n, b)?;
        if count > self.definitions.capacity() {
            pool::reserve(&mut self.definitions, b.capacity(count))?;
        }
        for _ in 0..count {
            let shape = Shape::from_tag(r.byte()?)?;
            let raw = r.block()?;
            self.define(
                shape,
                decode_funded(raw, shape, None, &self.catalog, self.live)?,
                range(bytes, raw),
            );
        }
        for _ in 0..n {
            self.definition(e, &mut r, b)?;
        }
        if !r.0.is_empty() {
            return Err("trailing patch bytes".into());
        }
        self.prove(e, previous, target, root, b)
    }
    pub(super) fn begin(
        &mut self,
        e: &Elements,
        previous: Option<Key>,
        target_id: u64,
        n: usize,
        b: Budget,
    ) -> Result<Option<Key>> {
        self.reset();
        let target = match (target_id, previous) {
            (0, None) => None,
            (0, Some(_)) => {
                return Err(
                    "renderer is not vacant; use patch_tree/3 with the accepted state".into(),
                );
            }
            (id, _) => Some(e.live(id).ok_or("unknown patch target")?),
        };
        if n > self.entries.capacity() {
            self.reserve(b.capacity(n))?;
        }
        Ok(target)
    }
    pub(super) fn prove(
        &mut self,
        e: &Elements,
        previous: Option<Key>,
        target: Option<Key>,
        root: Option<u64>,
        b: Budget,
    ) -> Result<()> {
        for d in &self.definitions {
            if !d.referenced {
                return Err("unused attribute definition".into());
            }
        }
        let target_id = target.map_or(0, |k| e.slots[k].id);
        let parent = target.and_then(|k| e.slots[k].parent);
        if let Some(id) = root {
            if self.stack.capacity() == 0 {
                self.reserve(1)?;
            }
            self.stack.push((
                id,
                parent.map(|k| e.slots[k].id),
                target.and_then(|k| e.slots[k].slot),
                target.map_or(0, |k| e.depth(k)),
            ));
        }
        self.visit(e, b)?;
        if parent.is_none()
            && let Some(id) = root
            && self.declaration(e, id).1.animation.has_exit()
        {
            return Err("animate_exit is not allowed on the viewport root".into());
        }
        self.within_target(e, target)?;
        let reordered = self.fold(e)?;
        self.root = if parent.is_none() {
            root
        } else {
            previous.map(|k| e.slots[k].id)
        };
        let mut splice = None;
        if let Some(k) = target {
            if root != Some(target_id) {
                // The rest of a sparse target's siblings are implicit survivors.
                let ordinal = match parent {
                    Some(p) => self.replace_edge(e, p, k, root, b)?,
                    None => 0,
                };
                splice = Some((k, ordinal));
            }
            if root
                .and_then(|id| self.get(id))
                .is_none_or(|s| s.stats != e.slots[k].stats)
            {
                self.ancestors(e, parent, b)?;
            }
        }
        self.check_layout_sites(e, parent)?;
        self.retire_missing(e, splice, reordered, b)
    }
}
