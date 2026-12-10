//! Finite text readers keep IDs across device sizes. Only the metrics depend
//! on the sample; an old scene's packed arrays are never extended in place.
use super::*;

// A glyph ID is u16. Iterate occupied words, not the size of the typeface.
pub(super) struct GlyphMask {
    bits: [u64; 1024],
    words: [u64; 16],
}
impl Default for GlyphMask {
    fn default() -> Self {
        Self {
            bits: [0; 1024],
            words: [0; 16],
        }
    }
}
fn ones(mut bits: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if bits == 0 {
            return None;
        }
        let bit = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        Some(bit)
    })
}
impl GlyphMask {
    fn add(&mut self, id: u16) {
        let i = usize::from(id) / 64;
        self.words[i / 64] |= 1 << (i % 64);
        self.bits[i] |= 1 << (id % 64);
    }
    pub(super) fn extend(&mut self, ids: &[u16]) {
        for &id in ids {
            self.add(id);
        }
    }
    pub(super) fn for_text(source: &catalog::Resolved, text: &str, separator: bool) -> Self {
        let mut result = Self::default();
        let cmap = source.cmap();
        let count = source.font(12.).typeface().count_glyphs();
        // A missing character maps to glyph zero below. Only paragraph flow
        // consumes a synthetic separator not necessarily present in the text.
        for ch in separator.then_some(' ').into_iter().chain(text.chars()) {
            result.add(
                cmap.map(ch)
                    .map(|id| id.to_u32())
                    .filter(|&id| (id as usize) < count)
                    .unwrap_or(0) as u16,
            );
        }
        result
    }
    pub(super) fn iter(&self) -> impl Iterator<Item = u16> + '_ {
        self.words.iter().enumerate().flat_map(move |(i, &word)| {
            ones(word).flat_map(move |j| {
                let n = 64 * i + j;
                ones(self.bits[n]).map(move |bit| (64 * n + bit) as u16)
            })
        })
    }
    pub(super) fn ids(&self) -> Result<Box<[u16]>, String> {
        let mut ids = Vec::new();
        pool::reserve(&mut ids, self.iter().count())?;
        ids.extend(self.iter());
        Ok(ids.into_boxed_slice())
    }
}
impl Strike {
    pub(super) fn known_metric(&self, id: u16) -> Option<(f32, skia_safe::Rect)> {
        if let Some(ids) = &self.sample_ids {
            let i = ids.binary_search(&id).ok()?;
            Some((self.widths[i], self.bounds[i]))
        } else if let Some(s) = &self.sparse {
            s.contains(id).then(|| s.get(id))
        } else {
            Some(self.metric(id))
        }
    }
    pub(super) fn for_glyphs(
        key: StrikeKey,
        source: catalog::Resolved,
        ids: Box<[u16]>,
        workspace: &storage::Workspace,
        prior: [Option<&Strike>; 3],
    ) -> Result<Self, String> {
        let size = f32::from_bits(key.1);
        let (font, scale) = Self::metric_font(&source, size);
        let mut widths = Vec::new();
        let mut bounds = Vec::new();
        pool::reserve(&mut widths, ids.len())?;
        pool::reserve(&mut bounds, ids.len())?;
        for chunk in ids.chunks(SLOTS) {
            let mut missing = arrayvec::ArrayVec::<u16, SLOTS>::new();
            let mut slots = arrayvec::ArrayVec::<usize, SLOTS>::new();
            for &id in chunk {
                let (w, b) = prior
                    .iter()
                    .flatten()
                    .find_map(|s| s.known_metric(id))
                    .unwrap_or_else(|| {
                        missing.push(id);
                        slots.push(widths.len());
                        Default::default()
                    });
                widths.push(w);
                bounds.push(b);
            }
            #[cfg(test)]
            if crate::tree::tests::WORK_TRACE.get() {
                eprintln!(
                    "sample {:?} {size}px advances+ink unique={} reused={} missing={}",
                    key.0,
                    chunk.len(),
                    chunk.len() - missing.len(),
                    missing.len()
                );
            }
            if !missing.is_empty() {
                let mut slots = slots.into_iter();
                sparse::query(&font, &missing, |_, m| {
                    let i = slots.next().unwrap();
                    (widths[i], bounds[i]) = m;
                });
            }
        }
        #[cfg(test)]
        if crate::tree::tests::WORK_TRACE.get() {
            eprintln!(
                "vertical {:?} {size}px reused={}",
                key.0,
                prior.iter().any(Option::is_some)
            );
        }
        let raw_vertical = prior.iter().flatten().next().map_or_else(
            || {
                let (_, m) = font.metrics();
                [m.ascent, m.descent]
            },
            |s| s.raw_vertical,
        );
        Ok(Self {
            pens: Arc::new(Advances {
                source,
                _credit: None,
                _workspace: Some(workspace.clone()),
                face: key.0,
                size,
                scale,
                widths,
            }),
            paths: Vec::new().into(),
            _table_credit: None,
            bounds,
            sparse: None,
            sample_ids: Some(ids),
            glyph_count: font.typeface().count_glyphs(),
            dense_overhang: 0.,
            raw_vertical,
        })
    }
}

// Run in a separate release test process: do not purge shared caches during
// another benchmark. Identical faces, sizes and IDs in each measurement.
#[test]
#[ignore = "isolated exact Skia metric microbenchmark"]
fn fractional_metric_components() {
    use std::time::Instant;
    let src = Catalog::default().resolve(Face::default());
    let ids = GlyphMask::for_text(&src, "scale + rotate", false)
        .ids()
        .unwrap();
    for (label, width, ink, reuse) in [
        ("advances", true, false, false),
        ("ink", false, true, false),
        ("both", true, true, false),
        ("both, prepared font", true, true, true),
    ] {
        skia_safe::graphics::purge_font_cache();
        let mut times = Vec::new();
        let mut widths = vec![0.; ids.len()];
        let mut bounds = vec![Default::default(); ids.len()];
        let (mut font, _) = Strike::metric_font(&src, 11.);
        for i in 1..=128 {
            let size = 11. + (i as f32) * 0.021;
            let start = Instant::now();
            if reuse {
                font.set_size(size);
            } else {
                font = Strike::metric_font(&src, size).0;
            }
            font.get_widths_bounds(
                &ids,
                width.then_some(&mut widths),
                ink.then_some(&mut bounds),
                None,
            );
            times.push(start.elapsed());
        }
        times.sort();
        eprintln!(
            "{label}: {} glyphs, p50 {:?} p95 {:?}",
            ids.len(),
            times[64],
            times[121]
        );
    }
}
