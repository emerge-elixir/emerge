//! One packed, immutable UTF-8 image per single-line reader. Occurrences,
//! including private departures, are independent even for shared declarations.
//! Every field can grow to LIMIT simultaneously, before or after a publication.
use super::*;

struct Value {
    range: Range<usize>,
    stream: Option<(Arc<text::Advances>, text::Spacing)>,
}
#[derive(Default)]
pub(in crate::tree) struct Values {
    bytes: String,
    ranges: HashMap<Key, Value>,
    pub(super) streamed: bool,
}
impl Values {
    pub(in crate::tree) fn get(&self, k: Key) -> Option<&str> {
        Some(&self.bytes[self.ranges.get(&k)?.range.clone()])
    }
    // Expand only a bounded stack batch. The pen is continuous across
    // batches and clipping, ink policy and opacity surround the entire run.
    #[inline(never)]
    pub(super) fn replay(
        &self,
        k: Key,
        mut draw: impl FnMut(&[u16], &[Point]) -> Result<(), String>,
    ) -> Result<(), String> {
        let v = &self.ranges[&k];
        let (pens, spacing) = v.stream.as_ref().unwrap();
        let mut ids = [0; editor::INLINE];
        let mut points = [Point::default(); editor::INLINE];
        let mut n = 0;
        for (id, x) in pens.positions(&self.bytes[v.range.clone()], *spacing) {
            ids[n] = id;
            points[n].x = x;
            n += 1;
            if n == ids.len() {
                draw(&ids, &points)?;
                n = 0;
            }
        }
        if n > 0 {
            draw(&ids[..n], &points[..n])?;
        }
        Ok(())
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
        self.streamed = false;
    }
}

pub(in crate::tree) struct Bank {
    fields: HashMap<Key, Option<(usize, f32)>>,
    images: Buffers<Values, 2>,
    dirty: bool,
}
impl Bank {
    pub(in crate::tree) fn credit(single: usize, bytes: usize) -> u128 {
        use base_price::{allocation, array, hash};
        if single == 0 {
            return 0;
        }
        let n = single as u128;
        hash::<true, Key, Option<(usize, f32)>>(n)
            + allocation::<true>(1024)
            + (SESSION_READERS + 1) as u128
                * (hash::<true, Key, Value>(n)
                    + array::<true, u8>(bytes as u128)
                    + allocation::<true>(256))
    }
    pub(in crate::tree) fn new(single: usize, bytes: usize) -> Result<Option<Box<Self>>, String> {
        if single == 0 {
            return Ok(None);
        }
        let mut fields = HashMap::new();
        fields.try_reserve(single).map_err(pool::capacity_error)?;
        let mut images = Buffers::new(SESSION_READERS);
        images.reserve([single, bytes], Budget(0))?;
        Ok(Some(Box::new(Self {
            fields,
            images,
            dirty: false,
        })))
    }
    pub(in crate::tree) fn changed(&mut self, k: Key, stream: Option<(usize, f32)>) {
        self.fields.insert(k, stream);
        self.dirty = true;
    }
    pub(in crate::tree) fn evict(&mut self, k: Key) {
        self.dirty |= self.fields.remove(&k).is_some();
    }
    pub(super) fn available(&self) -> bool {
        !self.dirty || self.images.available()
    }
    pub(super) fn stream(&self, k: Key) -> Option<(usize, f32)> {
        self.fields.get(&k).copied().flatten()
    }
    pub(super) fn drawing(&self) -> &Values {
        if self.dirty {
            &self.images.build
        } else {
            self.images.current()
        }
    }
    pub(super) fn prepare(
        &mut self,
        e: &Elements,
        text: &text::TextStore,
        runs: &SecondaryMap<Key, Run>,
    ) {
        if self.dirty {
            let out = &mut self.images.build;
            out.clear();
            for (&k, stream) in &self.fields {
                let value = e.editor_value(k);
                let start = out.bytes.len();
                debug_assert!(
                    value.len() <= editor::LIMIT && start + value.len() <= out.bytes.capacity()
                );
                out.bytes.push_str(value);
                let stream =
                    stream.map(|_| (text.strike(runs[k]).pens.clone(), runs[k].metrics.spacing));
                out.streamed |= stream.is_some();
                out.ranges.insert(
                    k,
                    Value {
                        range: start..out.bytes.len(),
                        stream,
                    },
                );
            }
        }
    }
    pub(super) fn snapshot(&mut self) -> Option<Arc<Values>> {
        if self.dirty {
            if !self.images.available() {
                return None;
            }
            self.images.publish();
            self.dirty = false;
        }
        Some(self.images.current().clone())
    }
}
