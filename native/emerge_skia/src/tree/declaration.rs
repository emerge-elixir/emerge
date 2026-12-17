//! Live authoring owns the ID allocator. Layout pins an immutable version and
//! has only derived, key-addressed cache slots. Detached trees retain their
//! pooled encoding and synchronous reserve-before-commit path.
use super::*;
use slotmap::Key as _;
use std::{
    ops::{Index, IndexMut},
    sync::Arc,
};

// Short native definitions (notably string labels) travel inline from the
// streaming decoder into their immutable block. Larger payloads move once.
pub(super) type Raw = smallvec::SmallVec<[u8; 16]>;

#[derive(Debug)]
pub(super) struct Block {
    // Number of occurrences in the writer's accepted root, not Arc strong_count.
    pub owners: std::sync::atomic::AtomicUsize,
    pub _grant: storage::Grant,
    pub attrs: Attrs,
    pub bindings: Option<Arc<key_bindings::Index>>,
    pub raw: wire::regular::Code,
    pub media: Option<Arc<crate::raster_assets::Media>>,
}
impl Block {
    pub fn styled(&self, mask: u8) -> &Attrs {
        if mask == 0 {
            &self.attrs
        } else {
            self.attrs.states.get(mask).unwrap_or(&self.attrs)
        }
    }
}
#[derive(Debug)]
pub(super) struct Order {
    pub keys: Box<[Key]>,
    pub tags: Box<[Slot]>,
    pub _grant: storage::Grant,
}
impl Order {
    pub fn edges(&self) -> Edges<'_, Key> {
        Edges {
            keys: &self.keys,
            tags: &self.tags,
        }
    }
}
#[derive(Debug)]
pub(super) struct Record {
    // Displayed decorative variant on a private record, never an input selection.
    pub frozen_style: u8,
    pub frozen: Option<Arc<motion::exit::Frozen>>,
    pub _grant: storage::Grant,
    pub id: u64,
    pub autofocus_mount: u64,
    pub shape: Shape,
    pub parent: Option<Key>,
    pub slot: Option<Slot>,
    pub stats: Subtree,
    pub inputs: scale::Inputs,
    pub index: usize,
    pub block: Arc<Block>,
    pub children: Arc<Order>,
}
impl Record {
    // The writer accounts for shared blocks once per root.
    // A shared inline source is counted by digest in the separate media account.
    fn extent(&self) -> usize {
        self._grant.bytes()
            + self.children._grant.bytes()
            + self.frozen.as_ref().map_or(0, |f| f.grant.bytes())
    }
}
// Fixed fanout bounds the amount copied at every directory level. A shallow
// version clone does not clone a hash table or a wide owner's children.
#[derive(Clone)]
enum Page {
    Branch(u32, [Option<Arc<Resident>>; 16]),
    Leaf([Option<Arc<Record>>; 16]),
}
struct Resident {
    // One representative path. Only the bits above this page's branching
    // digit are significant, so removal never needs to find a new witness.
    path: u64,
    value: Page,
    _grant: storage::Grant,
}
impl Resident {
    fn shift(&self) -> u32 {
        match self.value {
            Page::Branch(shift, _) => shift,
            Page::Leaf(_) => 0,
        }
    }
}
// Highest differing hexadecimal digit, with the low digit always in a leaf.
fn split_at(a: u64, b: u64) -> u32 {
    ((a ^ b) | 1).ilog2() & !3
}
fn digit(path: u64, shift: u32) -> usize {
    ((path >> shift) & 15) as usize
}
#[derive(Default, Clone)]
pub(super) struct Records {
    pub projected: Option<Arc<Projected>>,
    root: Option<Arc<Resident>>,
    pub extent: usize,
}
pub(super) struct DepartingBranch {
    pub policy: Arc<Block>,
    // If an already-private child was displayed inside this cut, its first
    // branch still owns those allocator slots. Pin it, never retire them twice.
    pub _loans: Box<[Arc<DepartingBranch>]>,
    pub owned: Option<Box<[Key]>>,
    pub ordinal: usize,
    pub cut: (u64, u16),
    pub from: motion::exit::Pose,
    pub done: Arc<std::sync::OnceLock<std::time::Instant>>,
    pub members: Box<[(Key, Arc<Record>)]>,
    pub _grant: storage::Grant,
}
impl std::fmt::Debug for DepartingBranch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DepartingBranch")
            .field("root", &self.root())
            .finish_non_exhaustive()
    }
}
impl DepartingBranch {
    pub fn keys(&self) -> impl Iterator<Item = Key> + '_ {
        self.owned
            .iter()
            .flat_map(|keys| keys.iter().copied())
            .chain(
                self.members
                    .iter()
                    .filter(|_| self.owned.is_none())
                    .map(|(k, _)| *k),
            )
    }
    pub fn root(&self) -> Key {
        self.members[0].0
    }
    pub fn host(&self) -> Key {
        self.members[0].1.parent.expect("vacated site")
    }
}
pub(super) struct Projected {
    pub _handles: storage::Grant,
    pub branches: Vec<Arc<DepartingBranch>>,
    pub records: HashMap<Key, Arc<Record>>,
    pub _grant: storage::Grant,
}
impl Projected {
    pub fn branch(&self, k: Key) -> Option<&Arc<DepartingBranch>> {
        self.branches
            .binary_search_by_key(&k, |b| b.root())
            .ok()
            .map(|i| &self.branches[i])
    }
    // Conservative single-version limit. The record grants themselves stay
    // with their original Arcs; a shared block may be counted twice here.
    pub fn resident_extent(&self) -> usize {
        let count = |n: usize, r: &Arc<Record>| {
            n.saturating_add(r.extent())
                .saturating_add(r.block._grant.bytes())
                .saturating_add(r.block.attrs.states.metadata_credit())
                .saturating_add(r.block.attrs.states.credit())
                .saturating_add(
                    r.block
                        .bindings
                        .as_ref()
                        .map_or(0, |keys| keys.grant.bytes()),
                )
        };
        let held =
            self.branches
                .iter()
                .fold(self._grant.bytes() + self._handles.bytes(), |n, b| {
                    b.members
                        .iter()
                        .fold(n.saturating_add(b._grant.bytes()), |n, (_, r)| count(n, r))
                });
        self.records
            .values()
            .fold(held, |n, r| n.saturating_add(r.extent()))
    }
}
impl Records {
    pub fn get(&self, k: Key) -> Option<&Arc<Record>> {
        self.projected
            .as_ref()
            .and_then(|p| p.records.get(&k))
            .or_else(|| self.public(k))
    }
    pub fn public(&self, k: Key) -> Option<&Arc<Record>> {
        let bits = k.data().as_ffi();
        let mut p = self.root.as_deref()?;
        // Only visit digits that actually distinguish keys. Check *all*
        // skipped bits (including generation) once, at the candidate leaf.
        loop {
            match &p.value {
                Page::Branch(shift, nodes) => p = nodes[digit(bits, *shift)].as_deref()?,
                Page::Leaf(nodes) => {
                    if bits >> 4 != p.path >> 4 {
                        return None;
                    }
                    return nodes[digit(bits, 0)].as_ref();
                }
            }
        }
    }
    pub fn set(&mut self, k: Key, value: Option<Arc<Record>>, pages: &mut Pages) {
        fn update(
            slot: &mut Option<Arc<Resident>>,
            bits: u64,
            value: Option<Arc<Record>>,
            pages: &mut Pages,
            extent: &mut usize,
        ) {
            let removing = value.is_none();
            if let Some(old) = slot {
                let shift = split_at(old.path, bits);
                if shift > old.shift() {
                    // The new path diverges in a skipped digit. Link the
                    // untouched subtree below one new fork, even at the root.
                    if removing {
                        return;
                    }
                    let mut children = std::array::from_fn(|_| None);
                    let i = digit(old.path, shift);
                    children[i] = slot.take();
                    let fresh = pages.take(bits, Page::Branch(shift, children));
                    *extent += fresh._grant.bytes();
                    *slot = Some(fresh);
                } else if Arc::get_mut(old).is_none() {
                    let fresh = pages.take(old.path, old.value.clone());
                    pages.retired.push_back(std::mem::replace(old, fresh));
                }
            } else {
                if removing {
                    return;
                }
                let leaf = pages.take(bits, Page::Leaf(Default::default()));
                *extent += leaf._grant.bytes();
                *slot = Some(leaf);
            }
            let page = slot
                .as_mut()
                .and_then(Arc::get_mut)
                .expect("private edit path");
            let replacement = match &mut page.value {
                Page::Leaf(v) => {
                    let entry = &mut v[digit(bits, 0)];
                    *extent -= entry.as_ref().map_or(0, |r| r.extent());
                    *extent += value.as_ref().map_or(0, |r| r.extent());
                    *entry = value;
                    if !removing || v.iter().any(Option::is_some) {
                        return;
                    }
                    None
                }
                Page::Branch(shift, v) => {
                    update(&mut v[digit(bits, *shift)], bits, value, pages, extent);
                    if !removing {
                        return;
                    }
                    // A fork always has at least two children before removal.
                    let mut rest = v.iter_mut().filter(|c| c.is_some());
                    let first = rest.next().expect("surviving fork child");
                    if rest.next().is_some() {
                        return;
                    }
                    first.take()
                }
            };
            *extent -= page._grant.bytes();
            pages
                .spare
                .push(std::mem::replace(slot, replacement).unwrap());
        }
        update(
            &mut self.root,
            k.data().as_ffi(),
            value,
            pages,
            &mut self.extent,
        );
    }
    pub fn each(&self, mut visit: impl FnMut(Key, &Arc<Record>)) {
        fn walk(p: &Resident, f: &mut impl FnMut(Key, &Arc<Record>)) {
            match &p.value {
                Page::Leaf(v) => {
                    for (i, a) in v.iter().enumerate() {
                        if let Some(a) = a {
                            let bits = (p.path & !15) | i as u64;
                            f(slotmap::KeyData::from_ffi(bits).into(), a)
                        }
                    }
                }
                Page::Branch(_, v) => {
                    for p in v.iter().flatten() {
                        walk(p, f)
                    }
                }
            }
        }
        if let Some(v) = &self.projected {
            if let Some(p) = &self.root {
                walk(p, &mut |k, r| {
                    if !v.records.contains_key(&k) {
                        visit(k, r);
                    }
                });
            }
            for (&k, r) in &v.records {
                visit(k, r);
            }
        } else if let Some(p) = &self.root {
            walk(p, &mut visit);
        }
    }
}
/// Space for every distinct prefix written by a draft, even if not all become
/// forks. Splitting links an untouched subtree; collapsing immediately returns
/// the private page to the spare list. Replaced shared paths return
/// parent first. Recycle a page only when neither a root nor a reader owns it.
/// The reclaimer runs on the provisioner, never in a NIF or the tree actor.
#[derive(Default)]
pub(super) struct Pages {
    spare: Vec<Arc<Resident>>,
    retired: std::collections::VecDeque<Arc<Resident>>,
    paths: Vec<u64>,
}
impl Pages {
    fn take(&mut self, path: u64, value: Page) -> Arc<Resident> {
        let mut fresh = self.spare.pop().expect("reserved edit path");
        let p = Arc::get_mut(&mut fresh).unwrap();
        p.path = path;
        p.value = value;
        fresh
    }
    /// The actor has folded a prefix. Keep a small pool of clean, unique
    /// directory pages, not a second strong root retaining removed media.
    pub fn reclaim(&mut self) {
        for mut page in self.retired.drain(..) {
            if self.spare.len() < 64
                && let Some(p) = Arc::get_mut(&mut page)
            {
                p.value = Page::Leaf(Default::default());
                self.spare.push(page);
            }
        }
        self.spare.truncate(64);
    }
    pub fn trim(&mut self) {
        self.retired.clear();
        self.spare.clear();
    }
    pub fn reserve(
        &mut self,
        version: &Records,
        keys: impl Iterator<Item = Key>,
        quota: &mut storage::Allowance,
    ) -> Result<(), String> {
        self.paths.clear();
        self.paths.extend(keys.map(|k| k.data().as_ffi()));
        self.paths.sort_unstable();
        // Bound by the uncompressed prefixes below the highest digit in
        // the union of the accepted version and all edits, in any edit order.
        let n = self.paths.first().map_or(0, |&first| {
            let mut top = split_at(first, *self.paths.last().unwrap());
            if let Some(root) = &version.root {
                top = top.max(root.shift()).max(split_at(first, root.path));
            }
            1 + top as usize / 4
                + self
                    .paths
                    .windows(2)
                    .map(|w| split_at(w[0], w[1]) as usize / 4)
                    .sum::<usize>()
        });
        for _ in 0..self.retired.len().min(4 * n + 32) {
            let mut page = self.retired.pop_front().unwrap();
            if let Some(p) = Arc::get_mut(&mut page) {
                p.value = Page::Leaf(Default::default());
                if self.spare.len() < n + 32 {
                    self.spare.push(page);
                }
            } else {
                self.retired.push_back(page);
            }
        }
        self.retired.try_reserve(n).map_err(pool::capacity_error)?;
        pool::reserve(&mut self.spare, n)?;
        let charge = size_of::<Resident>() + 64;
        let mut grant = quota.reserve(charge * n.saturating_sub(self.spare.len()))?;
        self.spare.resize_with(self.spare.len().max(n), || {
            Arc::new(Resident {
                path: 0,
                value: Page::Leaf(Default::default()),
                _grant: grant.split(charge),
            })
        });
        Ok(())
    }
}
slotmap::new_key_type! { pub(super) struct LocalKey; }
pub(super) struct LocalBlock {
    pub attrs: Attrs,
    pub raw: Span<u8>,
    pub refs: usize,
}
#[derive(Default)]
pub(super) struct Attributes {
    local: SecondaryMap<Key, LocalKey>,
    pub blocks: slotmap::SlotMap<LocalKey, LocalBlock>,
    pub active: HashMap<Key, u8>,
    pub motion: motion::Motion,
    pub version: Option<Records>,
}
impl Attributes {
    pub fn versioned() -> Self {
        Self {
            version: Some(Records::default()),
            ..Self::default()
        }
    }
    pub fn authored(&self, k: Key) -> &Attrs {
        match &self.version {
            Some(v) => &v.get(k).expect("declared").block.attrs,
            None => &self.blocks[self.local[k]].attrs,
        }
    }
    pub fn get(&self, k: Key) -> Option<&Attrs> {
        self.motion.get(k).or_else(|| self.selected(k))
    }
    // Interaction selects a declaration. A motion sample can temporarily
    // replace its paint, but does not change the selected asset subscription.
    pub fn selected(&self, k: Key) -> Option<&Attrs> {
        match &self.version {
            Some(v) => {
                let r = v.get(k)?;
                let b = &r.block;
                Some(if b.attrs.states.any() {
                    b.styled(r.frozen_style | self.active.get(&k).copied().unwrap_or(0))
                } else {
                    &b.attrs
                })
            }
            None => Some(&self.blocks[*self.local.get(k)?].attrs),
        }
    }
    pub fn local_key(&self, k: Key) -> Option<LocalKey> {
        self.local.get(k).copied()
    }
    pub fn insert(&mut self, k: Key, a: LocalKey) {
        self.local.insert(k, a);
    }
    pub fn remove(&mut self, k: Key) {
        self.local.remove(k);
        self.active.remove(&k);
        self.motion.remove(k);
    }
    pub fn try_set_capacity(&mut self, n: usize) -> Result<(), std::collections::TryReserveError> {
        if self.version.is_some() {
            Ok(())
        } else {
            self.local.try_set_capacity(n)
        }
    }
}
impl Index<Key> for Attributes {
    type Output = Attrs;
    fn index(&self, k: Key) -> &Attrs {
        self.get(k).expect("resident attributes")
    }
}
#[derive(Default)]
pub(super) struct Mounts {
    assigned: SlotMap<Key, Mount>,
    pub(super) issued: usize,
    fixed: Option<SecondaryMap<Key, Mount>>,
}
impl Mounts {
    pub fn layout() -> Self {
        Self {
            fixed: Some(Default::default()),
            ..Default::default()
        }
    }
    pub fn len(&self) -> usize {
        self.fixed
            .as_ref()
            .map_or_else(|| self.assigned.len(), SecondaryMap::len)
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn capacity(&self) -> usize {
        self.fixed
            .as_ref()
            .map_or_else(|| self.assigned.capacity(), SecondaryMap::capacity)
    }
    pub fn try_reserve(
        &mut self,
        additional: usize,
    ) -> Result<(), std::collections::TryReserveError> {
        match &mut self.fixed {
            Some(m) => m.try_set_capacity(m.len() + additional),
            None => self.assigned.try_reserve(additional),
        }
    }
    pub fn insert(&mut self, v: Mount) -> Key {
        let k = self.assigned.insert(v);
        self.issued = self.issued.max(self.assigned.len());
        k
    }
    pub fn cache(&mut self, k: Key, v: Mount) {
        self.fixed.as_mut().expect("layout slots").insert(k, v);
    }
    pub fn remove(&mut self, k: Key) -> Option<Mount> {
        match &mut self.fixed {
            Some(m) => m.remove(k),
            None => self.assigned.remove(k),
        }
    }
    pub fn get(&self, k: Key) -> Option<&Mount> {
        match &self.fixed {
            Some(m) => m.get(k),
            None => self.assigned.get(k),
        }
    }
    pub fn contains_key(&self, k: Key) -> bool {
        self.get(k).is_some()
    }
    pub fn iter(&self) -> impl Iterator<Item = (Key, &Mount)> {
        self.assigned
            .iter()
            .chain(self.fixed.iter().flat_map(|m| m.iter()))
    }
}
impl Index<Key> for Mounts {
    type Output = Mount;
    fn index(&self, k: Key) -> &Mount {
        self.get(k).expect("resident occurrence")
    }
}
impl IndexMut<Key> for Mounts {
    fn index_mut(&mut self, k: Key) -> &mut Mount {
        match &mut self.fixed {
            Some(m) => &mut m[k],
            None => &mut self.assigned[k],
        }
    }
}
