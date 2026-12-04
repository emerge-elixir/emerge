//! Layout-owner only. A crowded optional value bucket falls back to the
//! occurrence's already-admitted dense payload index (the same index used for
//! glyph bounds). Never search for a victim, allocate, or evict another owner.
use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Pair {
    pub local: Demand,
    pub occupied: Demand,
}
impl Pair {
    fn bits(self) -> [u32; 6] {
        let Self {
            local: l,
            occupied: o,
        } = self;
        [l.w, l.h, l.min_w, o.w, o.h, o.min_w].map(f32::to_bits)
    }
}

const BUCKETS: usize = 256;
const SHARED: u32 = 1 << 31;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Binding(u32);
impl Binding {
    fn shared(bucket: usize, generation: u32) -> Self {
        Self(SHARED | (generation * BUCKETS as u32) | bucket as u32)
    }
    fn bucket(self) -> Option<usize> {
        (self.0 & SHARED != 0).then_some(self.0 as usize % BUCKETS)
    }
}
#[derive(Default)]
struct Bucket {
    pair: Pair,
    generation: u32,
    owners: u32,
}
#[derive(Default)]
struct Shared {
    bindings: SecondaryMap<Key, Binding>,
    private: Vec<Pair>,
    buckets: Vec<Bucket>,
}
impl Shared {
    fn acquire(&mut self, bucket: usize, pair: Pair) -> Option<Binding> {
        let b = &mut self.buckets[bucket];
        if b.owners == 0 {
            // Never wrap a stale ID back into validity. An exhausted bucket
            // remains a miss; the dense fallback is funded even for all misses.
            if b.generation == (SHARED - 1) / BUCKETS as u32 {
                return None;
            }
            b.generation += 1;
            b.pair = pair;
        } else if b.pair.bits() != pair.bits() {
            return None;
        }
        b.owners += 1;
        Some(Binding::shared(bucket, b.generation))
    }
    fn resolve(&self, id: Binding) -> Option<&Pair> {
        match id.bucket() {
            Some(i) => {
                let b = &self.buckets[i];
                (b.owners != 0 && id == Binding::shared(i, b.generation)).then_some(&b.pair)
            }
            None => self.private.get(id.0 as usize),
        }
    }
    fn release(&mut self, id: Option<Binding>) {
        if let Some(i) = id.and_then(Binding::bucket) {
            self.buckets[i].owners -= 1;
        }
    }
    fn bind(&mut self, k: Key, index: usize, pair: Pair) {
        let bits = pair.bits();
        let old = self.bindings.get(k).copied();
        if old
            .and_then(|id| self.resolve(id))
            .is_some_and(|p| p.bits() == bits)
        {
            return;
        }
        // Preserve signed zero bit-for-bit. Nonfinite values are private.
        let id = bits
            .iter()
            .all(|&b| f32::from_bits(b).is_finite())
            .then(|| {
                let mut h = DefaultHasher::new();
                bits.hash(&mut h);
                self.acquire(h.finish() as usize % BUCKETS, pair)
            })
            .flatten()
            .unwrap_or_else(|| {
                self.private[index] = pair;
                Binding(index as u32) // validated wire node count <= 1M
            });
        let replaced = self.bindings.insert(k, id);
        self.release(replaced);
    }
}

#[derive(Default)]
enum Store {
    #[default]
    Empty,
    Inline(SecondaryMap<Key, Pair>),
    Shared(Shared),
}
#[derive(Default)]
pub(super) struct Measurements(Store);
impl Measurements {
    fn use_shared(keys: u128, owners: u128) -> bool {
        keys * (size_of::<Pair>() - size_of::<Binding>()) as u128
            > owners * size_of::<Pair>() as u128 + (BUCKETS * size_of::<Bucket>()) as u128
    }
    pub(super) fn base_bytes<const FUNDED: bool>(keys: u128, owners: u128) -> u128 {
        use base_price::{array, secondary};
        if owners == 0 {
            0
        } else if Self::use_shared(keys, owners) {
            secondary::<FUNDED, Binding>(keys)
                + array::<FUNDED, Pair>(owners)
                + array::<FUNDED, Bucket>(BUCKETS as u128)
        } else {
            secondary::<FUNDED, Pair>(keys)
        }
    }
    pub fn reserve(&mut self, keys: usize, owners: usize) -> Result<(), String> {
        if matches!(self.0, Store::Empty) && owners != 0 {
            // SecondaryMap adds a 4-byte version per slot in either case.
            // Decide once, before publishing any bindings, and price the entire
            // dense fallback -- never rely on a predicted hit rate for capacity.
            self.0 = if Self::use_shared(keys as u128, owners as u128) {
                Store::Shared(Default::default())
            } else {
                Store::Inline(Default::default())
            };
        }
        match &mut self.0 {
            Store::Empty => Ok(()),
            Store::Inline(m) => m.try_set_capacity(keys).map_err(pool::capacity_error),
            Store::Shared(s) => {
                s.bindings
                    .try_set_capacity(keys)
                    .map_err(pool::capacity_error)?;
                pool::reserve(&mut s.private, owners)?;
                s.private.resize(owners, Pair::default());
                pool::reserve(&mut s.buckets, BUCKETS)?;
                s.buckets.resize_with(BUCKETS, Default::default);
                Ok(())
            }
        }
    }
    pub fn get(&self, k: Key) -> Option<&Pair> {
        match &self.0 {
            Store::Empty => None,
            Store::Inline(m) => m.get(k),
            Store::Shared(s) => s.resolve(*s.bindings.get(k)?),
        }
    }
    pub fn bind(&mut self, k: Key, index: usize, pair: Pair) {
        match &mut self.0 {
            Store::Empty => unreachable!("reserve before measure"),
            Store::Inline(m) => {
                m.insert(k, pair);
            }
            Store::Shared(s) => s.bind(k, index, pair),
        }
    }
    pub fn remove(&mut self, k: Key) {
        match &mut self.0 {
            Store::Empty => (),
            Store::Inline(m) => {
                m.remove(k);
            }
            Store::Shared(s) => {
                let old = s.bindings.remove(k);
                s.release(old);
            }
        }
    }
    #[cfg(test)]
    pub fn profile(&self) {
        let mut distinct = std::collections::HashSet::new();
        match &self.0 {
            Store::Empty => (),
            Store::Inline(m) => {
                distinct.extend(m.values().map(|p| p.bits()));
                eprintln!(
                    "inline pairs: {} bindings / {} key capacity",
                    m.len(),
                    m.capacity()
                );
            }
            Store::Shared(s) => {
                distinct.extend(s.bindings.values().map(|id| s.resolve(*id).unwrap().bits()));
                let shared: u32 = s.buckets.iter().map(|b| b.owners).sum();
                eprintln!(
                    "measure pairs: {} bindings / {} key capacity; {shared} bindings in {} occupied / {} reserved buckets; {} dense fallback slots",
                    s.bindings.len(),
                    s.bindings.capacity(),
                    s.buckets.iter().filter(|b| b.owners > 0).count(),
                    s.buckets.capacity(),
                    s.private.capacity()
                );
            }
        }
        eprintln!("{} exact distinct pairs", distinct.len());
    }
}
impl std::ops::Index<Key> for Measurements {
    type Output = Pair;
    fn index(&self, k: Key) -> &Pair {
        self.get(k).expect("settled measure")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(w: f32) -> Pair {
        Pair {
            occupied: Demand {
                w,
                ..Demand::default()
            },
            ..Pair::default()
        }
    }

    #[test]
    fn rebind_one_owner_retire_last_and_reject_stale_generation() {
        let mut m = Measurements::default();
        m.reserve(2048, 2).unwrap();
        let mut keys = slotmap::SlotMap::<Key, ()>::with_key();
        let (a, b) = (keys.insert(()), keys.insert(()));
        for (k, index) in [(a, 0), (b, 1), (b, 1)] {
            m.bind(k, index, pair(12.));
        }
        let Store::Shared(s) = &m.0 else {
            panic!("expected pooled workspace")
        };
        let old = s.bindings[a];
        let i = old.bucket().unwrap();
        assert_eq!((s.bindings[b], s.buckets[i].owners), (old, 2));
        m.bind(a, 0, pair(-0.));
        assert_eq!(m[b].bits(), pair(12.).bits());
        m.bind(a, 0, pair(0.));
        assert_eq!(m[a].bits(), pair(0.).bits());
        m.remove(b);
        assert!(m.get(b).is_none());
        let Store::Shared(s) = &mut m.0 else {
            unreachable!()
        };
        assert!(s.resolve(old).is_none());
        let reused = s.acquire(i, pair(5.)).unwrap();
        assert_ne!(old, reused);
        assert!(s.resolve(old).is_none());
        assert!(s.acquire(i, pair(7.)).is_none()); // forced value-index collision
        s.release(Some(reused));
        s.buckets[i].generation = (SHARED - 1) / BUCKETS as u32;
        assert!(s.acquire(i, pair(5.)).is_none());
        m.bind(b, 1, pair(f32::INFINITY));
        assert_eq!(m[b].occupied.w, f32::INFINITY);
    }

    #[test]
    fn saturated_shared_bank_matches_inline_for_all_unique_values() {
        let mut pooled = Measurements::default();
        let mut inline = Measurements::default();
        const N: usize = 1024;
        pooled.reserve(2 * N, N).unwrap();
        inline.reserve(N, N).unwrap();
        let mut keys = slotmap::SlotMap::<Key, usize>::with_key();
        for i in 0..N {
            keys.insert(i);
        }
        for turn in 0..3 {
            for (k, &i) in &keys {
                let value = pair((i + turn) as f32);
                inline.bind(k, i, value);
                pooled.bind(k, i, value);
            }
            for (k, _) in &keys {
                assert_eq!(inline[k].bits(), pooled[k].bits());
            }
        }
        let Store::Shared(s) = &pooled.0 else {
            panic!("expected pooled workspace")
        };
        assert!(
            s.bindings
                .values()
                .filter(|id| id.bucket().is_none())
                .count()
                >= N - BUCKETS
        );
    }
}
