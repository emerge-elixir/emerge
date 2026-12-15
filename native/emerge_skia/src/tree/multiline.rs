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
    pub fn offset(self, align: Alignment, width: f32, scroll_x: bool) -> f32 {
        let x = align.offset(width, self.width);
        if scroll_x { x.max(0.) } else { x }
    }
    pub fn range(self) -> std::ops::Range<usize> {
        usize::from(self.start)..usize::from(self.end)
    }
}
#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    pub glyphs: &'a [text::Glyph],
    pub widths: &'a [f32],
    pub scale: f32,
    pub spacing: text::Spacing,
    pub height: f32,
}
use text::Pen;
fn edges<I: Iterator<Item = (text::Break, f32)>>(
    steps: I,
    spacing: text::Spacing,
) -> impl Iterator<Item = f32> {
    steps.scan(Pen::default(), move |p, s| {
        let x = p.end;
        p.step(s, spacing);
        Some(x)
    })
}
impl Source<'_> {
    fn advance(self, i: usize) -> f32 {
        self.widths[self.glyphs[i].id as usize] * self.scale
    }
    pub fn positions(self, row: Row) -> impl Iterator<Item = (u16, f32)> {
        row.range().scan(Pen::default(), move |p, i| {
            Some((
                self.glyphs[i].id,
                p.step((self.glyphs[i].line_break, self.advance(i)), self.spacing),
            ))
        })
    }
    pub fn stops(self, row: Row) -> impl Iterator<Item = f32> {
        edges(
            row.range()
                .map(move |i| (self.glyphs[i].line_break, self.advance(i))),
            self.spacing,
        )
    }
    pub fn edge(self, row: Row, i: usize) -> f32 {
        if i >= row.end as usize {
            row.width
        } else {
            self.stops(row).nth(i - row.start as usize).unwrap()
        }
    }
    pub fn rows(self, width: f32) -> impl Iterator<Item = Row> {
        wrap(
            (0..self.glyphs.len()).map(move |i| (self.glyphs[i].line_break, self.advance(i))),
            width,
            self.spacing,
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
    spacing: text::Spacing,
) -> impl Iterator<Item = (Row, I)> {
    let mut start = Some(0usize);
    std::iter::from_fn(move || {
        let first = start?;
        let row_start = steps.clone();
        let mut space = None;
        let mut pen = Pen::default();
        let mut i = first;
        let (end, w, next) = loop {
            let before = steps.clone();
            match steps.next() {
                None => break (i, pen.end, None),
                Some((text::Break::Hard, _)) => break (i, pen.end, Some(i + 1)),
                Some((br, advance)) => {
                    let previous = pen.end;
                    pen.step((br, advance), spacing);
                    if width > 0. && pen.end > width + 0.001 && i > first {
                        let (end, w, rest) = space.unwrap_or((i, previous, before));
                        steps = rest;
                        break (end, w, Some(end));
                    }
                    i += 1;
                    if br == text::Break::Space {
                        space = Some((i, pen.end, steps.clone()));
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
    pub spacing: text::Spacing,
    pub rows: Vec<Row>,
    pub x: Vec<f32>,
}
impl Stops {
    pub fn new(multi: bool) -> Result<Self, String> {
        let mut s = Self::default();
        pool::reserve(
            &mut s.x,
            if multi { editor::LIMIT } else { editor::INLINE } + 1,
        )?;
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
        if self.spacing.active() {
            let target = other.start as usize + self.spacing.pick(edges, other.width, x);
            return (target != cursor).then_some(target);
        }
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
        spacing: text::Spacing,
    ) -> &Stops {
        let basis = Some((rev, width));
        if self.basis != basis
            || self.stops.spacing != spacing
            || self.strike.as_ptr() != std::sync::Arc::as_ptr(strike)
        {
            self.strike = std::sync::Arc::downgrade(strike);
            self.stops.clear();
            let steps = strike.advances(text);
            self.stops.spacing = spacing;
            for (row, start) in wrap(steps, width, spacing) {
                self.stops
                    .row(row, edges(start.take(row.range().len()), spacing));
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
    widest: f32,
    pub reveal_pending: bool,
}
// Mutable layout rows plus private prediction rows/pens. No arrays on passive
// mounts or single-line editors. Include slack for the three buffers.
pub(super) const CACHE_BYTES: usize =
    (editor::LIMIT + 1) * (2 * size_of::<Row>() + size_of::<f32>()) + 3 * 4096;
impl Cache {
    fn rows(&mut self, src: Source<'_>, revision: u64, width: f32) -> &[Row] {
        if self.basis != Some((revision, width)) {
            self.rows.clear();
            self.widest = 0.;
            self.rows.extend(
                src.rows(width)
                    .inspect(|r| self.widest = self.widest.max(r.width)),
            );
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
        let [min, max] = src.vertical_limits(row_index(rows, cursor), inner.height);
        old.clamp(min, max)
            .min((rows.len() as f32 * src.height - inner.height).max(0.))
    }
    pub fn new() -> Result<Self, String> {
        let mut rows = Vec::new();
        pool::reserve(&mut rows, editor::LIMIT + 1)?;
        Ok(Self {
            basis: None,
            rows,
            widest: 0.,
            reveal_pending: false,
        })
    }
}
// Use actual wrapped rows, not the intrinsic unwrapped advance. A normal
// word wraps; a single glyph wider than the field can still overflow on X.
pub(super) struct Viewport {
    pub range: [f32; 2],
    pub reveal: Option<[[f32; 2]; 2]>,
}
impl Source<'_> {
    fn vertical_limits(self, index: usize, height: f32) -> [f32; 2] {
        // Minimal movement. If even one line doesn't fit, expose its top.
        let y = index as f32 * self.height;
        [(y - (height - self.height).max(0.)).max(0.), y]
    }
    pub fn viewport(
        self,
        field: Option<&editor::Mounted>,
        revision: u64,
        inner: Rect,
        focused: bool,
        resized: bool,
        align: Alignment,
    ) -> Viewport {
        let mut caret = None;
        let (width, count) = if let Some(field) = field
            && let Some(cache) = &field.wrap
        {
            let mut cache = cache.borrow_mut();
            let pending = std::mem::take(&mut cache.reveal_pending);
            cache.rows(self, revision, inner.width);
            if focused && !field.defer_reveal && (pending || resized) {
                let cursor = field.selection.cursor;
                let i = row_index(&cache.rows, cursor);
                let row = cache.rows[i];
                let x = if cache.widest > inner.width {
                    row.offset(align, inner.width, true) + self.edge(row, cursor)
                } else {
                    0.
                };
                caret = Some([
                    [(x - inner.width).max(0.), x.max(0.)],
                    self.vertical_limits(i, inner.height),
                ]);
            }
            (cache.widest, cache.rows.len())
        } else {
            self.rows(inner.width)
                .fold((0f32, 0usize), |(w, n), r| (w.max(r.width), n + 1))
        };
        Viewport {
            range: [
                (width - inner.width).max(0.),
                (count as f32 * self.height - inner.height).max(0.),
            ],
            reveal: caret,
        }
    }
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
    pub scroll_x: bool,
}

#[cfg(test)]
mod spacing_tests {
    use super::*;
    #[test]
    fn row_prefix_stops_and_signed_midpoints_match_the_reference() {
        let spacing = text::Spacing([2., 3.]);
        let steps = |s: &'static str| s.chars().map(|c| (text::Break::of(c), 1.));
        let lines = |s, width, gaps| {
            wrap(steps(s), width, gaps)
                .map(|(r, it)| {
                    edges(it.take(r.range().len()), gaps)
                        .chain([r.width])
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            lines("a b\nc", 40., spacing),
            [vec![0., 1., 4., 10.], vec![0., 1.]]
        );
        assert_eq!(
            lines("a b\nc", 6., spacing),
            [vec![0., 1., 4.], vec![0., 1.], vec![0., 1.]]
        );
        let reversed = text::Spacing([-3., 0.]);
        assert_eq!(lines("abb", 40., reversed), [vec![0., 1., -1., -3.]]);
        assert_eq!(reversed.pick(&[0., 1., -1.], -3., 0.5), 0);
        assert_eq!(reversed.pick(&[0., 1., -1.], -3., 0.6), 3);
    }
}
