//! Exact metrics for finite readers. A bounded packed bank is cheaper than a
//! second dense generation on a small edit. Slots are write-once; no old
//! reader's glyph can change. Only Draft::publish links a staged extension.
use super::super::pool;
use super::{Strike, StrikeKey};
use arrayvec::ArrayVec;
use skia_safe::Rect;
use std::sync::{
    OnceLock,
    atomic::{AtomicU8, Ordering},
};

pub(in crate::tree) const SLOTS: usize = 255; // zero directory entry means absent
pub(in crate::tree) const MAX_GLYPHS: usize = 4096;
type Metric = (f32, Rect);
pub(super) struct Sparse {
    directory: Vec<AtomicU8>,
    slots: Vec<OnceLock<Metric>>,
    used: AtomicU8,
}
impl Sparse {
    pub fn new(count: usize) -> Result<Self, String> {
        let mut directory = Vec::new();
        let mut slots = Vec::new();
        pool::reserve(&mut directory, count)?;
        pool::reserve(&mut slots, SLOTS)?;
        directory.resize_with(count, Default::default);
        slots.resize_with(SLOTS, Default::default);
        Ok(Self {
            directory,
            slots,
            used: 0.into(),
        })
    }
    pub fn fits_face(count: usize) -> bool {
        // Keep the existing dense admission price. It must fund *all* the
        // backing, including a private replacement of the compact bank.
        count <= MAX_GLYPHS
            && 2 * (count + SLOTS * size_of::<OnceLock<Metric>>() + 256)
                <= count * size_of::<Metric>()
    }
    pub fn count(&self) -> usize {
        self.directory.len()
    }
    pub fn remaining(&self) -> usize {
        SLOTS - usize::from(self.used.load(Ordering::Relaxed))
    }
    pub fn contains(&self, id: u16) -> bool {
        self.directory[id as usize].load(Ordering::Relaxed) != 0
    }
    pub fn get(&self, id: u16) -> Metric {
        let slot = self.directory[id as usize].load(Ordering::Acquire);
        *self.slots[usize::from(slot.checked_sub(1).expect("unadmitted glyph"))]
            .get()
            .expect("published metric")
    }
    fn insert(&self, id: u16, m: Metric) {
        // The session has one committing writer. Readers never fill a slot.
        let i = self.used.load(Ordering::Relaxed);
        self.slots[usize::from(i)].set(m).expect("new metric slot");
        self.directory[usize::from(id)].store(i + 1, Ordering::Release);
        self.used.store(i + 1, Ordering::Relaxed);
    }
    // Large extensions get a private bank. Copy at most 255 immutable
    // values, never re-query them, and never walk a large journal at commit.
    pub fn inherit(&self, old: &Self) {
        for id in (0..old.count())
            .map(|i| i as u16)
            .filter(|&id| old.contains(id))
        {
            self.insert(id, old.get(id));
        }
    }
    pub fn seed(&self, font: &skia_safe::Font, ids: &[u16]) {
        query(font, ids, |id, m| self.insert(id, m));
    }
}
#[cfg(test)]
thread_local! { static QUERIES: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0,0)) }; }
#[cfg(test)]
pub(in crate::tree) fn take_queries() -> (usize, usize) {
    QUERIES.take()
}
#[cfg(test)]
pub(super) fn record_query(n: usize) {
    let (calls, glyphs) = QUERIES.get();
    QUERIES.set((calls + 1, glyphs + n));
}
pub(super) fn query(f: &skia_safe::Font, ids: &[u16], mut put: impl FnMut(u16, Metric)) {
    let mut widths = [0.; SLOTS];
    let mut ink = [Rect::default(); SLOTS];
    let n = ids.len();
    #[cfg(test)]
    {
        record_query(n);
    }
    f.get_widths_bounds(ids, Some(&mut widths[..n]), Some(&mut ink[..n]), None);
    for (i, &id) in ids.iter().enumerate() {
        put(id, (widths[i], ink[i]));
    }
}
struct Fill {
    key: StrikeKey,
    id: u16,
    metric: Metric,
}
#[derive(Default)]
pub(in crate::tree) struct Pending(ArrayVec<Fill, 16>);
impl Pending {
    pub(super) fn try_extend(&mut self, key: StrikeKey, strike: &Strike, ids: &[u16]) -> bool {
        if ids.len() > self.0.remaining_capacity() {
            return false;
        }
        let (font, _) = Strike::metric_font(&strike.source, strike.size);
        query(&font, ids, |id, metric| {
            self.0.push(Fill { key, id, metric })
        });
        true
    }
    pub(in crate::tree) fn publish(&self, strikes: &super::Strikes) {
        for f in &self.0 {
            strikes
                .get(f.key)
                .sparse
                .as_ref()
                .expect("admitted sparse bank")
                .insert(f.id, f.metric);
        }
    }
}
