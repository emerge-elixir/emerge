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
        let mut start = Some(0usize);
        std::iter::from_fn(move || {
            let first = start?;
            let mut last_space = None;
            let mut pen = 0.;
            let (end, width, next) = 'line: {
                for i in first..self.glyphs.len() {
                    let br = self.glyphs[i].line_break;
                    if br == text::Break::Hard {
                        break 'line (i, pen, Some(i + 1));
                    }
                    let next = pen + self.advance(i);
                    if width > 0. && next > width + 0.001 && i > first {
                        let (end, w) = last_space.unwrap_or((i, pen));
                        break 'line (end, w, Some(end));
                    }
                    pen = next;
                    if br == text::Break::Space {
                        last_space = Some((i + 1, pen));
                    }
                }
                (self.glyphs.len(), pen, None)
            };
            start = next;
            Some(Row {
                start: first as u16,
                end: end as u16,
                width,
            })
        })
    }
}
// Only the layout actor owns this cache. A speculative reflow can count
// breaks at a different width; never publish that width for pointer picking.
pub(super) struct Cache {
    pub basis: Option<(u64, f32)>,
    rows: Vec<Row>,
}
pub(super) const CACHE_BYTES: usize = (editor::LIMIT + 1) * size_of::<Row>() + 4096;
impl Cache {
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
            if cache.basis != Some((revision, width)) {
                cache.rows.clear();
                cache.rows.extend(self.rows(width));
                cache.basis = Some((revision, width));
            }
            cache
                .rows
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
