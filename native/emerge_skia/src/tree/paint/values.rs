//! One packed, immutable UTF-8 image per single-line reader. Occurrences,
//! including private departures, are independent even for shared declarations.
//! Every field can grow to LIMIT simultaneously, before or after a publication.
use super::*;

#[derive(Default)]
pub(in crate::tree) struct Values {
    bytes: String,
    ranges: HashMap<Key, Range<usize>>,
}
impl Values {
    pub(in crate::tree) fn get(&self, k: Key) -> Option<&str> {
        Some(&self.bytes[self.ranges.get(&k)?.clone()])
    }
}
impl Packed<2> for Values {
    fn capacities(&self) -> [usize; 2] {
        [self.ranges.capacity(), self.bytes.capacity()]
    }
    fn reserve(&mut self, [n, bytes]: [usize; 2]) -> Result<(), String> {
        self.ranges
            .try_reserve(n.saturating_sub(self.ranges.len()))
            .map_err(pool::capacity_error)?;
        self.bytes
            .try_reserve_exact(bytes.saturating_sub(self.bytes.len()))
            .map_err(pool::capacity_error)
    }
    fn clear(&mut self) {
        self.bytes.clear();
        self.ranges.clear();
    }
}

pub(in crate::tree) struct Bank {
    fields: std::collections::HashSet<Key>,
    images: Buffers<Values, 2>,
    dirty: bool,
}
impl Bank {
    pub(in crate::tree) fn credit(single: usize) -> u128 {
        use base_price::{allocation, array, hash};
        if single == 0 {
            return 0;
        }
        let n = single as u128;
        hash::<true, Key, ()>(n)
            + allocation::<true>(1024)
            + (SESSION_READERS + 1) as u128
                * (hash::<true, Key, Range<usize>>(n)
                    + array::<true, u8>(n * editor::LIMIT as u128)
                    + allocation::<true>(256))
    }
    pub(in crate::tree) fn new(single: usize) -> Result<Option<Box<Self>>, String> {
        if single == 0 {
            return Ok(None);
        }
        let mut fields = std::collections::HashSet::new();
        fields.try_reserve(single).map_err(pool::capacity_error)?;
        let mut images = Buffers::new(SESSION_READERS);
        images.reserve(
            [
                single,
                single.checked_mul(editor::LIMIT).ok_or(storage::LIMIT)?,
            ],
            Budget(0),
        )?;
        Ok(Some(Box::new(Self {
            fields,
            images,
            dirty: false,
        })))
    }
    pub(in crate::tree) fn changed(&mut self, k: Key) {
        self.fields.insert(k);
        self.dirty = true;
    }
    pub(in crate::tree) fn evict(&mut self, k: Key) {
        self.dirty |= self.fields.remove(&k);
    }
    pub(super) fn available(&self) -> bool {
        !self.dirty || self.images.available()
    }
    pub(super) fn snapshot(&mut self, e: &Elements) -> Option<Arc<Values>> {
        if self.dirty {
            if !self.images.available() {
                return None;
            }
            let out = &mut self.images.build;
            for &k in &self.fields {
                let value = e.editor_value(k);
                let start = out.bytes.len();
                debug_assert!(
                    value.len() <= editor::LIMIT && start + value.len() <= out.bytes.capacity()
                );
                out.bytes.push_str(value);
                out.ranges.insert(k, start..out.bytes.len());
            }
            self.images.publish();
            self.dirty = false;
        }
        Some(self.images.current().clone())
    }
}
