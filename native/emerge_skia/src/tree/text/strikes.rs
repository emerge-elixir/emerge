//! Only actually used family/size pairs need device metrics. Keep a small
//! warm set for zooming back, never the history of every scale of a viewport.
use super::*;
use crate::tree::{pool, scale::Inputs};
use std::{collections::HashMap, sync::Arc};

mod overrides;
pub(in crate::tree) use overrides::{FontDemand, StyleFonts};
pub(in crate::tree) use readers::{Read, ReadSource};
mod readers;
const TABLE_BYTES: usize = 64 * 1024 * 1024;
const WARM: usize = 8;
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::tree) struct StrikeKey(Face, u32);
impl StrikeKey {
    pub(in crate::tree) fn new(face: Face, size: f32) -> Self {
        Self(face, size.to_bits())
    }
}
impl From<Inputs> for StrikeKey {
    fn from(i: Inputs) -> Self {
        Self::new(i.face, i.font_size())
    }
}
pub(in crate::tree) type StrikeDelta = (Option<StrikeKey>, Option<StrikeKey>);
#[derive(Default, Clone)]
pub(in crate::tree) struct Strikes {
    pub(in crate::tree) catalog: Catalog,
    entries: HashMap<StrikeKey, (std::sync::Arc<Strike>, usize)>,
    warm: Vec<StrikeKey>,
    bytes: usize,
    partials: usize,
    table_credit: usize,
    image_credit: usize,
    fonts: FontDemand,
    alternate: std::collections::HashSet<StrikeKey>,
    line_heights: [f32; 2],
}
mod samples;
pub(in crate::tree) use samples::{ReaderDemand, Samples, SceneFonts};
impl Strikes {
    pub(in crate::tree) fn for_catalog(catalog: Catalog) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            catalog,
            ..Default::default()
        })
    }
    pub(in crate::tree) fn with_images(this: &mut std::sync::Arc<Self>, extent: usize) {
        if this.catalog.custom() && this.image_credit != extent {
            std::sync::Arc::make_mut(this).image_credit = extent;
        }
    }
    pub(in crate::tree) fn media_credit(&self) -> usize {
        self.catalog.credit + self.table_credit
    }
    pub(in crate::tree) fn line_heights(&self) -> [f32; 2] {
        self.line_heights
    }
    fn bytes(s: &Strike) -> usize {
        // Price every bundled sparse bank at its dense extent, including the
        // unused capacity for future content edits. Retain the old table limit.
        s.sparse.as_ref().map_or_else(
            || {
                s.widths.capacity() * size_of::<f32>()
                    + s.bounds.capacity() * size_of::<skia_safe::Rect>()
            },
            |s| s.count() * (size_of::<f32>() + size_of::<skia_safe::Rect>()),
        )
    }
    fn forget(&mut self, key: StrikeKey) {
        let (strike, refs) = self.entries.remove(&key).expect("resident strike");
        debug_assert_eq!(refs, 0);
        self.bytes -= Self::bytes(&strike);
        self.partials -= usize::from(strike.sparse.is_some());
        self.table_credit -= strike.credit();
    }
    pub(in crate::tree) fn prepare(
        &mut self,
        deltas: &[StrikeDelta],
        added: &mut Vec<StrikeKey>,
    ) -> Result<(), String> {
        self.prepare_within(deltas, added, TABLE_BYTES)
    }
    fn prepare_within(
        &mut self,
        deltas: &[StrikeDelta],
        added: &mut Vec<StrikeKey>,
        limit: usize,
    ) -> Result<(), String> {
        if deltas.is_empty() {
            return Ok(());
        }
        pool::reserve(&mut self.warm, WARM)?;
        added.clear();
        let result = deltas
            .iter()
            .filter_map(|&(_, new)| new)
            .try_for_each(|key| {
                if !self.dense(key) {
                    self.build(key, None, deltas, limit, added)?;
                }
                Ok::<_, String>(())
            });
        if result.is_err() {
            for key in added.drain(..) {
                self.forget(key);
            }
        }
        result
    }
    /// Full readers include display rebases and open-ended row programs. A
    /// transition can retain unchanged occurrences, so complete their active
    /// keys as well. Leave an ordinary warmed dense edit on the in-place path.
    pub(in crate::tree) fn prepare_full(
        this: &mut std::sync::Arc<Self>,
        styles: Option<FontDemand>,
        deltas: &[StrikeDelta],
        added: &mut Vec<StrikeKey>,
    ) -> Result<bool, String> {
        let partial = this.partials != 0
            && this
                .entries
                .values()
                .any(|(s, n)| *n != 0 && s.sparse.is_some());
        if styles.is_none() && !partial {
            if !deltas.is_empty() {
                std::sync::Arc::make_mut(this).prepare(deltas, added)?;
            }
            return Ok(false);
        }
        let mut next = if let Some(fonts) = styles {
            this.with_fonts(fonts, deltas)?
        } else {
            let mut s = (**this).clone();
            s.prepare(deltas, added)?;
            s.commit(deltas);
            s
        };
        if partial {
            let mut keys = smallvec::SmallVec::<[StrikeKey; 8]>::new();
            keys.try_reserve_exact(next.partials)
                .map_err(|_| "font strike workspace capacity exceeded")?;
            keys.extend(
                next.entries
                    .iter()
                    .filter_map(|(&k, (s, n))| (*n != 0 && s.sparse.is_some()).then_some(k)),
            );
            let limit = if next.styled() {
                overrides::STYLED_TABLE_BYTES
            } else {
                TABLE_BYTES
            };
            for k in keys {
                next.build(k, None, &[], limit, added)?;
            }
        }
        *this = std::sync::Arc::new(next);
        Ok(true)
    }
    pub(in crate::tree) fn reserve_history(&mut self) -> Result<(), String> {
        pool::reserve(&mut self.warm, WARM)
    }
    pub(in crate::tree) fn dense(&self, key: StrikeKey) -> bool {
        self.entries
            .get(&key)
            .is_some_and(|(s, _)| s.sparse.is_none())
    }
    fn build(
        &mut self,
        key: StrikeKey,
        ids: Option<&[u16]>,
        promised: &[StrikeDelta],
        limit: usize,
        added: &mut Vec<StrikeKey>,
    ) -> Result<(), String> {
        pool::reserve(&mut self.warm, WARM)?;
        self.entries.try_reserve(1).map_err(pool::capacity_error)?;
        let catalog = self.catalog.clone();
        let replaced = self.entries.get(&key).map_or(0, |(s, _)| Self::bytes(s));
        let prior = self.entries.get(&key).map(|(s, _)| s.clone());
        let strike = Strike::new(
            key.0,
            f32::from_bits(key.1),
            &catalog,
            ids,
            prior.as_ref().and_then(|s| s.sparse.as_ref()),
            None,
            |required| {
                // Single-generation extent; any old media grants remain owned by
                // their pinned readers. A promised warm key isn't an eviction victim.
                while self.bytes - replaced + required > limit {
                    let i = self
                        .warm
                        .iter()
                        .position(|k| {
                            *k != key && !promised.iter().any(|&(_, new)| new == Some(*k))
                        })
                        .ok_or("font strike workspace capacity exceeded")?;
                    let victim = self.warm.remove(i);
                    self.forget(victim);
                }
                let prior_credit = self.entries.get(&key).map_or(0, |(s, _)| s.credit());
                Ok(catalog.quota().map_or(usize::MAX, |q| {
                    q.single_limit()
                        .saturating_sub(self.image_credit + self.media_credit() - prior_credit)
                }))
            },
        )?;
        self.table_credit += strike.credit();
        self.partials += usize::from(strike.sparse.is_some());
        self.bytes = self.bytes - replaced + Self::bytes(&strike);
        if let Some((old, _)) = self.entries.get_mut(&key) {
            self.table_credit -= old.credit();
            self.partials -= usize::from(old.sparse.is_some());
            *old = std::sync::Arc::new(strike);
        } else {
            self.entries.insert(key, (std::sync::Arc::new(strike), 0));
            added.push(key);
        }
        Ok(())
    }
    pub(in crate::tree) fn commit(&mut self, deltas: &[StrikeDelta]) {
        if deltas.is_empty() {
            return;
        }
        // Claim before releasing: moving the last reader or swapping two
        // families cannot evict a strike another text is about to acquire.
        for key in deltas.iter().filter_map(|&(_, new)| new) {
            let entry = self.entries.get_mut(&key).expect("prepared strike");
            if entry.1 == 0
                && let Some(i) = self.warm.iter().position(|v| *v == key)
            {
                self.warm.swap_remove(i);
            }
            entry.1 += 1;
        }
        for key in deltas.iter().filter_map(|&(old, _)| old) {
            let entry = self
                .entries
                .get_mut(&key)
                .expect("previously accepted strike");
            entry.1 -= 1;
            if entry.1 == 0 {
                if self.warm.len() == WARM {
                    let victim = self.warm.remove(0);
                    self.forget(victim);
                }
                self.warm.push(key);
            }
        }
        // Rebase once per changed strike set, never per row, scroll, or
        // fitting content edit with unchanged inherited font inputs.
        self.line_heights = self
            .entries
            .values()
            .filter(|(_, refs)| *refs != 0)
            .map(|(strike, _)| {
                let [a, d] = strike.vertical();
                d - a
            })
            .fold([f32::INFINITY, 0.], |[lo, hi], h| [lo.min(h), hi.max(h)]);
    }
    pub(in crate::tree) fn get(&self, key: StrikeKey) -> &Arc<Strike> {
        &self.entries[&key].0
    }
    #[cfg(test)]
    pub(in crate::tree) fn resident(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_partial_cold_reserve_cannot_leak_or_evict_live_or_promised_tables() {
        let mut s = Strikes::default();
        let [a, b, c, d] = [12., 14., 16., 18.].map(|n| StrikeKey::new(Face::default(), n));
        let mut added = Vec::new();
        s.prepare(&[(None, Some(a))], &mut added).unwrap();
        s.commit(&[(None, Some(a))]);
        let table = s.bytes;
        let limit = 2 * table + table / 10; // two tables plus temporary glyph IDs
        s.prepare_within(&[(Some(a), Some(b))], &mut added, limit)
            .unwrap();
        s.commit(&[(Some(a), Some(b))]);
        let pending = [(Some(b), Some(c)), (None, Some(a))];
        assert!(s.prepare_within(&pending, &mut added, limit).is_err()); // cannot evict a
        assert_eq!(s.resident(), 2);
        assert!(
            s.prepare_within(&[(None, Some(c)), (None, Some(d))], &mut added, limit)
                .is_err()
        ); // evict a, prepare c, then reject d
        assert_eq!(s.resident(), 1);
        assert_eq!(s.bytes, table);
        assert_eq!(s.entries[&b].1, 1);
        s.prepare_within(&[(Some(b), Some(d))], &mut added, limit)
            .unwrap();
        s.commit(&[(Some(b), Some(d))]);
        assert_eq!(s.entries[&d].1, 1);
    }
}
