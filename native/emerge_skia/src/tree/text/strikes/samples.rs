//! Reader demand and immutable strikes for sampled layout contexts.
use super::*;
use crate::tree::{Elements, Key, Shape};
mod glyphs;
use glyphs::GlyphMask;
/// Fold counts, not font eligibility, through both ordinary and Nearby edges.
/// Keep the children's totals separate so replacing just this declaration
/// neither reopens the order nor double-counts a nested scale clock.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::tree) struct ReaderDemand {
    children: u32,
    sampled_children: u32,
    reader: bool,
    scales: bool,
}
impl ReaderDemand {
    pub(in crate::tree) fn owner(&mut self, reader: bool, scales: bool) {
        self.reader = reader;
        self.scales = scales;
    }
    pub(in crate::tree) fn any(self) -> bool {
        self.reader || self.children != 0
    }
    fn total(self) -> u32 {
        self.children + u32::from(self.reader)
    }
    pub(in crate::tree) fn sampled(self) -> u32 {
        if self.scales {
            self.total()
        } else {
            self.sampled_children
        }
    }
    pub(in crate::tree) fn child(&mut self, c: Self) {
        self.children += c.total();
        self.sampled_children += c.sampled();
    }
}
/// Counts are collected by the ordinary context pass, including its deferred
/// attachment ranks. Don't rediscover readers or traverse passive branches on
/// a pulse. One reader can change its size without evicting a peer's strike.
#[derive(Default)]
pub(in crate::tree) struct Samples {
    bank: Option<Arc<SampleBank>>,
    readers: HashMap<Key, Reader>,
    wanted: HashMap<StrikeKey, Group>,
    dirty: bool,
    funding: Option<(storage::Workspace, usize)>,
}
// Membership is local to a face/size. Moving between sizes preserves the
// text-to-glyph mapping; a content edit or a new face invalidates that mapping.
struct Reader {
    strike: StrikeKey,
    ids: Option<Box<[u16]>>,
    separator: bool,
    prev: Option<Key>,
    next: Option<Key>,
}
struct Group {
    canonical: Option<Arc<Strike>>,
    head: Key,
    dirty: bool,
}
type SampleBank = HashMap<StrikeKey, Arc<Strike>>;
#[derive(Clone)]
pub(in crate::tree) struct SceneFonts {
    pub(in crate::tree) base: Arc<Strikes>,
    bank: Option<Arc<SampleBank>>,
}
fn lookup<'a>(base: &'a Strikes, bank: Option<&'a SampleBank>, key: StrikeKey) -> &'a Arc<Strike> {
    bank.and_then(|b| b.get(&key))
        .unwrap_or_else(|| base.get(key))
}
impl SceneFonts {
    pub(in crate::tree) fn get(&self, key: StrikeKey) -> &Arc<Strike> {
        lookup(&self.base, self.bank.as_deref(), key)
    }
}
impl Samples {
    pub(super) fn per_reader(catalog: &Catalog) -> usize {
        1024 + catalog.max_glyphs() * 22
    }

    pub(in crate::tree) fn snapshot(&self, base: &Arc<Strikes>) -> Option<SceneFonts> {
        base.catalog.custom().then(|| SceneFonts {
            base: base.clone(),
            bank: self.bank.clone(),
        })
    }
    pub(in crate::tree::text) fn get<'a>(
        &'a self,
        base: &'a Strikes,
        key: StrikeKey,
        sampled: bool,
    ) -> &'a Arc<Strike> {
        if sampled {
            lookup(base, self.bank.as_deref(), key)
        } else {
            base.get(key)
        }
    }
    #[cfg(test)]
    pub(in crate::tree) fn resident(&self) -> usize {
        self.bank.as_ref().map_or(0, |b| b.len())
    }
    pub(in crate::tree) fn reserve(
        &mut self,
        n: usize,
        workspace: &storage::Workspace,
        catalog: &Catalog,
    ) -> Result<(), String> {
        if n != 0 {
            self.funding = Some((workspace.clone(), Self::per_reader(catalog)));
        }
        self.readers.try_reserve(n).map_err(pool::capacity_error)?;
        self.wanted.try_reserve(n).map_err(pool::capacity_error)
    }
    fn unlink(&mut self, k: Key) -> Option<Reader> {
        let r = self.readers.remove(&k)?;
        if let Some(next) = r.next {
            self.readers.get_mut(&next).unwrap().prev = r.prev;
        }
        if let Some(prev) = r.prev {
            self.readers.get_mut(&prev).unwrap().next = r.next;
        }
        let group = self.wanted.get_mut(&r.strike).unwrap();
        group.dirty = true;
        if group.head == k {
            if let Some(next) = r.next {
                group.head = next;
            } else {
                self.wanted.remove(&r.strike);
            }
        }
        self.dirty = true;
        Some(r)
    }
    pub(in crate::tree) fn remove(&mut self, k: Key) {
        self.unlink(k);
    }
    pub(in crate::tree) fn text_changed(&mut self, k: Key) {
        if let Some(r) = self.readers.get_mut(&k) {
            r.ids = None;
            self.wanted.get_mut(&r.strike).unwrap().dirty = true;
            self.dirty = true;
        }
    }
    pub(in crate::tree) fn set(&mut self, k: Key, next: Option<StrikeKey>, separator: bool) {
        if let Some(r) = self.readers.get_mut(&k)
            && r.separator != separator
        {
            self.text_changed(k);
            self.readers.get_mut(&k).unwrap().separator = separator;
        }
        if self.readers.get(&k).map(|r| r.strike) == next {
            return;
        }
        let old = self.unlink(k);
        if let Some(key) = next {
            let canonical = old.as_ref().and_then(|r| {
                (r.strike.0 == key.0
                    && Strike::canonical(f32::from_bits(key.1))
                    && Strike::canonical(f32::from_bits(r.strike.1)))
                .then(|| self.bank.as_ref()?.get(&r.strike).cloned())
                .flatten()
            });
            let ids = old.filter(|r| r.strike.0 == key.0).and_then(|r| r.ids);
            let head = match self.wanted.entry(key) {
                std::collections::hash_map::Entry::Vacant(slot) => {
                    slot.insert(Group {
                        canonical,
                        head: k,
                        dirty: true,
                    });
                    None
                }
                std::collections::hash_map::Entry::Occupied(slot) => {
                    let g = slot.into_mut();
                    g.dirty = true;
                    if g.canonical.is_none() {
                        g.canonical = canonical;
                    }
                    Some(std::mem::replace(&mut g.head, k))
                }
            };
            if let Some(h) = head {
                self.readers.get_mut(&h).unwrap().prev = Some(k);
            }
            self.readers.insert(
                k,
                Reader {
                    separator,
                    strike: key,
                    ids,
                    prev: None,
                    next: head,
                },
            );
            self.dirty = true;
        }
    }
    pub(in crate::tree::text) fn rebase(&mut self, old: &Arc<Strikes>, next: &Arc<Strikes>) {
        if Arc::ptr_eq(old, next) {
            return;
        }
        // A fitting publication can replace an unrelated base strike. Don't
        // revisit the scaled text demand unless this group's operand changed.
        if !old.catalog.same(&next.catalog) {
            self.bank = None;
            for r in self.readers.values_mut() {
                r.ids = None;
            }
            for g in self.wanted.values_mut() {
                g.dirty = true;
                g.canonical = None;
            }
            self.dirty |= !self.readers.is_empty();
            return;
        }
        for (k, g) in &mut self.wanted {
            let changed = match (old.entries.get(k), next.entries.get(k)) {
                (Some((a, _)), Some((b, _))) => !Arc::ptr_eq(a, b),
                (None, None) => false,
                _ => true,
            };
            g.dirty |= changed;
            self.dirty |= changed;
        }
    }
    pub(in crate::tree) fn prepare(&mut self, base: &Strikes, e: &Elements) -> Result<(), String> {
        if !self.dirty {
            return Ok(());
        }
        if let Some(bank) = &mut self.bank
            && bank.keys().any(|k| !self.wanted.contains_key(k))
        {
            Arc::make_mut(bank).retain(|k, _| self.wanted.contains_key(k));
        }
        for (&key, group) in self.wanted.iter_mut().filter(|(_, g)| g.dirty) {
            let canonical = group.canonical.take();
            let old = self.bank.as_ref().and_then(|b| b.get(&key));
            let admitted = base.entries.get(&key).map(|(s, _)| s.as_ref());
            let next = if base.dense(key) {
                None
            } else {
                let (grant, limit) = self.funding.as_ref().ok_or(storage::LIMIT)?;
                let source = base.catalog.resolve(key.0);
                let mut mask = GlyphMask::default();
                let mut cursor = Some(group.head);
                while let Some(k) = cursor {
                    // Editors also predict text not yet in the tree. Never hand
                    // their installed input snapshot a finite label's widths.
                    if e.slots[k].shape != Shape::Text {
                        break;
                    }
                    let r = self.readers.get_mut(&k).unwrap();
                    if r.ids.is_none() {
                        r.ids = Some(GlyphMask::for_text(&source, e.text(k), r.separator).ids()?);
                    }
                    mask.extend(r.ids.as_deref().unwrap());
                    cursor = r.next;
                }
                if cursor.is_some() {
                    if old.is_some_and(|s| s.sample_ids.is_none()) {
                        group.dirty = false;
                        continue;
                    }
                    Some(Strike::new(
                        key.0,
                        f32::from_bits(key.1),
                        &base.catalog,
                        None,
                        None,
                        Some(grant),
                        |_| Ok(*limit),
                    )?)
                } else if admitted
                    .is_some_and(|s| mask.iter().all(|id| s.known_metric(id).is_some()))
                {
                    None
                } else if old.is_some_and(|s| {
                    s.sample_ids
                        .as_deref()
                        .is_some_and(|ids| mask.iter().eq(ids.iter().copied()))
                }) {
                    group.dirty = false;
                    continue;
                } else {
                    Some(Strike::for_glyphs(
                        key,
                        source,
                        mask.ids()?,
                        grant,
                        [old.map(Arc::as_ref), admitted, canonical.as_deref()],
                    )?)
                }
            };
            if let Some(strike) = next {
                let bank = Arc::make_mut(self.bank.get_or_insert_with(Default::default));
                bank.try_reserve(1).map_err(pool::capacity_error)?;
                bank.insert(key, Arc::new(strike));
            } else if old.is_some() {
                Arc::make_mut(self.bank.as_mut().unwrap()).remove(&key);
            }
            group.dirty = false;
        }
        if self.bank.as_ref().is_some_and(|b| b.is_empty()) {
            self.bank = None;
        }
        self.dirty = false;
        Ok(())
    }
}
impl Strikes {
    pub(in crate::tree) fn check_sample_room(&self, readers: u32) -> Result<(), String> {
        if readers != 0 {
            let limit = if self.styled() {
                overrides::STYLED_TABLE_BYTES
            } else {
                TABLE_BYTES
            };
            if self.bytes as u128 + readers as u128 * self.catalog.max_glyphs() as u128 * 22
                > limit as u128
            {
                return Err(storage::LIMIT.into());
            }
        }
        Ok(())
    }
    pub(in crate::tree) fn sample_credit(n: usize, readers: usize, catalog: &Catalog) -> u128 {
        if n == 0 {
            return 0;
        }
        // Overlapping metric tables plus one retained finite ID set per reader.
        n as u128
            * ((Samples::per_reader(catalog) as u128) * (readers + 2) as u128
                + (catalog.max_glyphs() * size_of::<u16>()) as u128)
    }
}
