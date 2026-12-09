//! Sparse, pre-funded copy-on-write receipts. Between membership changes,
//! catch up each free reader slot from its own bounded dirty list.
use super::*;

#[derive(Clone)]
pub(super) struct Table<V>(Option<Arc<Vec<(Key, V)>>>);
impl<V> Default for Table<V> {
    fn default() -> Self {
        Self(None)
    }
}
impl<V> Table<V> {
    pub(super) fn get(&self, k: Key) -> Option<&V> {
        let rows = self.0.as_ref()?;
        Some(&rows[rows.binary_search_by_key(&k, |r| r.0).ok()?].1)
    }
}
impl<V> Default for Receipts<V> {
    fn default() -> Self {
        Self {
            owners: Default::default(),
            slots: Vec::new(),
            latest: 0,
        }
    }
}
struct Slot<V> {
    rows: Arc<Vec<(Key, V)>>,
    changed: Vec<Key>,
    rebuild: bool,
}
pub(super) struct Receipts<V> {
    owners: HashMap<Key, u8>,
    slots: Vec<Slot<V>>,
    latest: usize,
}
impl<V: PartialEq> Receipts<V> {
    pub fn credit(n: usize) -> u128 {
        if n == 0 {
            return 0;
        }
        let s = SESSION_READERS as u128;
        base_price::hash::<true, Key, u8>(2 * n as u128)
            + base_price::array::<true, Slot<V>>(s)
            + s * (base_price::array::<true, (Key, V)>(n as u128)
                + base_price::array::<true, Key>(n as u128)
                + base_price::allocation::<true>(
                    (size_of::<Vec<(Key, V)>>() + 2 * size_of::<usize>()) as u128,
                ))
    }
    pub fn reserve(&mut self, n: usize) -> Result<(), String> {
        const {
            assert!(SESSION_READERS <= u8::BITS as usize);
        }
        if n != 0 {
            self.owners
                .try_reserve(2 * n)
                .map_err(pool::capacity_error)?;
            pool::reserve(&mut self.slots, SESSION_READERS)?;
            for _ in 0..SESSION_READERS {
                let mut rows = Vec::new();
                let mut changed = Vec::new();
                pool::reserve(&mut rows, n)?;
                pool::reserve(&mut changed, n)?;
                self.slots.push(Slot {
                    rows: Arc::new(rows),
                    changed,
                    rebuild: true,
                });
            }
        }
        Ok(())
    }
    pub fn invalidate(&mut self) {
        for s in &mut self.slots {
            s.rebuild = true;
        }
    }
    pub(super) fn tracks(&self, k: Key) -> bool {
        self.owners.contains_key(&k)
    }
    pub(super) fn clear(&mut self) {
        self.owners.clear();
        self.invalidate()
    }
    pub(super) fn register(&mut self, k: Key) {
        self.owners.insert(k, 0);
    }
    pub fn changed(&mut self, k: Key) {
        if let Some(mask) = self.owners.get_mut(&k) {
            for (i, slot) in self.slots.iter_mut().enumerate() {
                if !slot.rebuild && *mask & (1 << i) == 0 {
                    slot.changed.push(k);
                    *mask |= 1 << i;
                }
            }
        }
    }
    pub fn bind(&mut self, k: Key, enabled: bool) {
        if enabled {
            if let std::collections::hash_map::Entry::Vacant(entry) = self.owners.entry(k) {
                entry.insert(0);
                self.invalidate();
            } else {
                self.changed(k);
            }
        } else if self.owners.remove(&k).is_some() {
            self.invalidate();
        }
    }
    pub(super) fn frame(&mut self, value: impl Fn(Key) -> V) -> Option<Table<V>> {
        // A dropped reader may have been the last user of declarations from
        // a cut. Keep the table capacity, not its obsolete record Arcs.
        if std::mem::needs_drop::<V>() {
            for slot in &mut self.slots {
                if slot.rebuild
                    && let Some(rows) = Arc::get_mut(&mut slot.rows)
                {
                    rows.clear();
                }
            }
        }
        if self.owners.is_empty() {
            return Some(Table(None));
        }
        let last = &self.slots[self.latest];
        if !last.rebuild && last.changed.is_empty() {
            return Some(Table(Some(last.rows.clone())));
        }
        let Some(i) = self
            .slots
            .iter()
            .position(|v| Arc::strong_count(&v.rows) == 1)
        else {
            let same = if last.rebuild {
                self.owners.len() == last.rows.len()
                    && last
                        .rows
                        .iter()
                        .all(|(k, p)| self.owners.contains_key(k) && value(*k) == *p)
            } else {
                last.changed.iter().all(|&k| {
                    let j = last.rows.binary_search_by_key(&k, |r| r.0).unwrap();
                    last.rows[j].1 == value(k)
                })
            };
            return same.then(|| Table(Some(last.rows.clone())));
        };
        let s = &mut self.slots[i];
        let rows = Arc::get_mut(&mut s.rows).unwrap();
        if s.rebuild {
            rows.clear();
            rows.extend(self.owners.iter_mut().map(|(&k, mask)| {
                *mask &= !(1 << i);
                (k, value(k))
            }));
            rows.sort_unstable_by_key(|r| r.0);
            s.changed.clear();
            s.rebuild = false;
        } else {
            for k in s.changed.drain(..) {
                let j = rows.binary_search_by_key(&k, |r| r.0).unwrap();
                rows[j].1 = value(k);
                *self.owners.get_mut(&k).unwrap() &= !(1 << i);
            }
        }
        self.latest = i;
        Some(Table(Some(s.rows.clone())))
    }
}
