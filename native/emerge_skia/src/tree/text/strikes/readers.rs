//! Group changed occurrences by final key. One fixed bitmap is reused across
//! the groups: no face-sized mask per node, strike, or pending declaration.
use super::*;
use crate::tree::Key;
use std::sync::Arc;
#[derive(Clone, Copy)]
pub(in crate::tree) enum ReadSource {
    Full,
    Retained(Key),
    Wire(usize),
}
#[derive(Clone, Copy)]
pub(in crate::tree) struct Read(
    pub(in crate::tree) StrikeKey,
    pub(in crate::tree) ReadSource,
);
impl Strikes {
    pub(in crate::tree) fn admit_readers<'a>(
        this: &mut Arc<Self>,
        reads: &mut [Read],
        text: impl Fn(ReadSource) -> Option<&'a str>,
        deltas: &[StrikeDelta],
        styled: bool,
        added: &mut Vec<StrikeKey>,
        pending: &mut Pending,
    ) -> Result<(), String> {
        reads.sort_unstable_by_key(|Read(StrikeKey(face, size), _)| {
            (face.family.index(), face.weight as u8, face.italic, *size)
        });
        for group in reads.chunk_by(|a, b| a.0 == b.0) {
            let key = group[0].0;
            if this.dense(key) {
                continue;
            }
            let old = this.entries.get(&key).map(|(s, _)| s.as_ref());
            let needed = this.missing(key, group, &text);
            if let Some(ids) = &needed {
                if ids.is_empty() {
                    continue;
                }
                if let Some(s) = old
                    && pending.try_extend(key, s, ids)
                {
                    continue;
                }
            }
            let limit = if styled {
                overrides::STYLED_TABLE_BYTES
            } else {
                TABLE_BYTES
            };
            Arc::make_mut(this).build(key, needed.as_deref(), deltas, limit, added)?;
        }
        Ok(())
    }
    fn missing<'a>(
        &self,
        key: StrikeKey,
        group: &[Read],
        text: impl Fn(ReadSource) -> Option<&'a str>,
    ) -> Option<arrayvec::ArrayVec<u16, SLOTS>> {
        let source = self.catalog.resolve(key.0);
        if source.custom()
            || Face::max_bundled_glyphs() > MAX_GLYPHS
            || group.iter().any(|r| matches!(r.1, ReadSource::Full))
        {
            return None;
        }
        let bank = self.entries.get(&key).and_then(|(s, _)| s.sparse.as_ref());
        let room = bank.map_or(SLOTS, sparse::Sparse::remaining);
        let cmap = source.cmap();
        let glyphs = std::iter::once(' ')
            .chain(
                group
                    .iter()
                    .flat_map(|r| text(r.1).expect("finite reader").chars()),
            )
            .map(|ch| cmap.map(ch).map_or(0, |g| g.to_u32() as u16));
        let mut seen = [0u64; MAX_GLYPHS / 64];
        let mut ids = arrayvec::ArrayVec::new();
        for id in std::iter::once(0).chain(glyphs) {
            let bits = &mut seen[usize::from(id) / 64];
            let mask = 1u64 << (id % 64);
            if *bits & mask == 0 {
                *bits |= mask;
                if bank.is_none_or(|b| !b.contains(id)) {
                    if ids.len() == room {
                        return None;
                    }
                    ids.push(id);
                }
            }
        }
        Some(ids)
    }
}

#[cfg(test)]
mod tests;
