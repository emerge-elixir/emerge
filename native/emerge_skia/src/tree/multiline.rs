//! Visual rows of one editor. Offsets are Unicode scalars, including LF;
//! soft breaks consume no scalar. Measure, paint and installed picks use the
//! same strike advances restarted at each line (not differences of large pens).
use super::*;

// One shared (origin, width/height, selection edges) triple per decorated
// nonempty visual row. The same row can carry both rules and a highlight.
pub(super) const BAND_POINTS: usize = 3;
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Row {
    pub start: u16,
    pub end: u16,
    pub width: f32,
}
impl Row {
    pub fn range(self) -> std::ops::Range<usize> {
        usize::from(self.start)..usize::from(self.end)
    }
}
#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    pub glyphs: &'a [text::Glyph],
    pub widths: &'a [f32],
    pub scale: f32,
    pub height: f32,
}
impl Source<'_> {
    fn advance(self, i: usize) -> f32 {
        self.widths[self.glyphs[i].id as usize] * self.scale
    }
    pub fn positions(self, row: Row) -> impl Iterator<Item = (u16, f32)> {
        row.range().scan(0., move |x, i| {
            let pen = *x;
            *x += self.advance(i);
            Some((self.glyphs[i].id, pen))
        })
    }
    pub fn edge(self, row: Row, i: usize) -> f32 {
        if i >= row.end as usize {
            row.width
        } else {
            (row.start as usize..i).map(|i| self.advance(i)).sum()
        }
    }
    pub fn rows(self, width: f32) -> impl Iterator<Item = Row> {
        wrap(
            (0..self.glyphs.len()).map(move |i| (self.glyphs[i].line_break, self.advance(i))),
            width,
        )
        .map(|(r, _)| r)
    }
}
/// Keep a cheap iterator at each row start. A newer display-side prediction
/// can replay row advances using the installed font and width, without
/// allocating during dispatch or waiting for the layout actor.
fn wrap<I: Iterator<Item = (text::Break, f32)> + Clone>(
    mut steps: I,
    width: f32,
) -> impl Iterator<Item = (Row, I)> {
    let mut start = Some(0usize);
    std::iter::from_fn(move || {
        let first = start?;
        let row_start = steps.clone();
        let mut space = None;
        let mut pen = 0.;
        let mut i = first;
        let (end, w, next) = loop {
            let before = steps.clone();
            match steps.next() {
                None => break (i, pen, None),
                Some((text::Break::Hard, _)) => break (i, pen, Some(i + 1)),
                Some((br, advance)) => {
                    if width > 0. && pen + advance > width + 0.001 && i > first {
                        let (end, w, rest) = space.unwrap_or((i, pen, before));
                        steps = rest;
                        break (end, w, Some(end));
                    }
                    i += 1;
                    pen += advance;
                    if br == text::Break::Space {
                        space = Some((i, pen, steps.clone()));
                    }
                }
            }
        };
        start = next;
        Some((
            Row {
                start: first as u16,
                end: end as u16,
                width: w,
            },
            row_start,
        ))
    })
}

pub(super) fn row_index(rows: &[Row], cursor: usize) -> usize {
    rows.partition_point(|r| r.start as usize <= cursor)
        .saturating_sub(1)
}

/// Visual stops in scalar order. Used for immutable installed lines and, only
/// when input outruns presentation, the editor's private prediction.
#[derive(Default)]
pub(super) struct Stops {
    pub rows: Vec<Row>,
    pub x: Vec<f32>,
}
impl Stops {
    pub fn new(multi: bool) -> Result<Self, String> {
        let mut s = Self::default();
        pool::reserve(&mut s.x, editor::LIMIT + 1)?;
        if multi {
            pool::reserve(&mut s.rows, editor::LIMIT + 1)?;
        }
        Ok(s)
    }
    pub fn clear(&mut self) {
        self.rows.clear();
        self.x.clear();
    }
    pub fn row(&mut self, r: Row, pens: impl Iterator<Item = f32>) {
        self.rows.push(r);
        self.x.resize(r.start as usize, 0.);
        self.x.extend(pens);
    }
    pub fn target(&self, m: editor::Motion, cursor: usize) -> Option<usize> {
        let index = row_index(&self.rows, cursor);
        let row = self.rows[index];
        let other = match m {
            editor::Motion::Home => return Some(row.start as usize),
            editor::Motion::End => return Some(row.end as usize),
            editor::Motion::Up => index.checked_sub(1),
            editor::Motion::Down => Some(index + 1),
        }
        .and_then(|i| self.rows.get(i))?;
        let x = if cursor >= row.end as usize {
            row.width
        } else {
            self.x[cursor]
        };
        let edges = &self.x[other.range()];
        let right = edges.partition_point(|&v| v < x);
        let nearest = right
            - usize::from(
                right != 0
                    && x - edges[right - 1] <= edges.get(right).copied().unwrap_or(other.width) - x,
            );
        let target = other.start as usize + nearest;
        (target != cursor).then_some(target)
    }
}

pub(super) struct Predicted {
    basis: Option<(u64, f32)>,
    strike: std::sync::Weak<text::Advances>,
    stops: Stops,
}
impl Predicted {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            basis: None,
            strike: Default::default(),
            stops: Stops::new(true)?,
        })
    }
    pub fn stops(
        &mut self,
        text: &str,
        rev: u64,
        strike: &std::sync::Arc<text::Advances>,
        width: f32,
    ) -> &Stops {
        let basis = Some((rev, width));
        if self.basis != basis || self.strike.as_ptr() != std::sync::Arc::as_ptr(strike) {
            self.strike = std::sync::Arc::downgrade(strike);
            self.stops.clear();
            let steps = strike.advances(text);
            for (row, start) in wrap(steps, width) {
                self.stops.row(
                    row,
                    start.take(row.range().len()).scan(0., |x, (_, a)| {
                        let pen = *x;
                        *x += a;
                        Some(pen)
                    }),
                );
            }
            self.basis = basis;
        }
        &self.stops
    }
}
// Only the layout actor owns this cache. A speculative reflow can count
// breaks at a different width; never publish that width for pointer picking.
pub(super) struct Cache {
    pub basis: Option<(u64, f32)>,
    rows: Vec<Row>,
}
// Mutable layout rows plus private prediction rows/pens. No arrays on passive
// mounts or single-line editors. Include slack for the three buffers.
pub(super) const CACHE_BYTES: usize =
    (editor::LIMIT + 1) * (2 * size_of::<Row>() + size_of::<f32>()) + 3 * 4096;
impl Cache {
    fn rows(&mut self, src: Source<'_>, revision: u64, width: f32) -> &[Row] {
        if self.basis != Some((revision, width)) {
            self.rows.clear();
            self.rows.extend(src.rows(width));
            self.basis = Some((revision, width));
        }
        &self.rows
    }
    pub fn reveal(
        &mut self,
        src: Source<'_>,
        revision: u64,
        inner: Rect,
        cursor: usize,
        old: f32,
    ) -> f32 {
        let rows = self.rows(src, revision, inner.width);
        let y = row_index(rows, cursor) as f32 * src.height;
        // Minimal movement. If even one line doesn't fit, expose its top.
        old.clamp((y - (inner.height - src.height).max(0.)).max(0.), y)
            .min((rows.len() as f32 * src.height - inner.height).max(0.))
    }
    pub fn new() -> Result<Self, String> {
        let mut rows = Vec::new();
        pool::reserve(&mut rows, editor::LIMIT + 1)?;
        Ok(Self { basis: None, rows })
    }
}
impl Source<'_> {
    pub fn each(
        self,
        field: Option<&editor::Mounted>,
        revision: u64,
        width: f32,
        mut visit: impl FnMut(usize, Row),
    ) {
        if let Some(cache) = field.and_then(|v| v.wrap.as_ref()) {
            let mut cache = cache.borrow_mut();
            cache
                .rows(self, revision, width)
                .iter()
                .copied()
                .enumerate()
                .for_each(|(i, r)| visit(i, r));
        } else {
            self.rows(width).enumerate().for_each(|(i, r)| visit(i, r));
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Basis {
    pub revision: u64,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub scale: f32,
    pub align: Alignment,
}
