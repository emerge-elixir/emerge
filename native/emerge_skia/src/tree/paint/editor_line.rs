//! The same scaled pen positions drive paint, horizontal reveal and installed
//! mouse lookup. Hit coordinates are already inverse-transformed logical px.
use super::*;

pub(super) struct Line<'a> {
    glyphs: &'a [text::Glyph],
    end: f32,
    pub origin: f32,
    pub inner: Rect,
    pub caret_width: f32,
}
impl<'a> Line<'a> {
    pub fn new(e: &Elements, l: &'a Layers, k: Key, ctx: PaintContext) -> Option<Self> {
        let field = e.editors.get(&k);
        let run = l.runs.get(k)?;
        let m = run.metrics;
        let glyphs = l.text.glyphs.get(&run.span);
        let end = l.text.end_advance(run);
        let [top, right, bottom, left] = e.attrs[k]
            .sizing
            .padding
            .map(|p| scale::pixels(p, ctx.scale));
        let f = ctx.frame;
        let inner = Rect {
            x: f.x + left,
            y: f.y + top,
            width: (f.width - left - right).max(0.),
            height: (f.height - top - bottom).max(0.),
        };
        let aligned = match ctx.text_align {
            Alignment::Start => 0.,
            Alignment::Center => (inner.width - m.width) * 0.5,
            Alignment::End => inner.width - m.width,
        };
        let caret_width = (m.size * 0.08).max(1.).min(inner.width);
        let caret = field
            .and_then(|v| glyphs.get(v.selection.cursor))
            .map_or(end, |g| g.pos.x);
        let focused = e.editor_focus == Some(Attachment(k, e.slots[k].attachment));
        let origin = if focused && m.width + caret_width > inner.width {
            let pen = m.left + caret;
            let offset = field
                .map_or(0., |v| v.reveal.get())
                .min(pen)
                .max(pen + caret_width - inner.width)
                .clamp(
                    0.,
                    (m.width.max(m.left + end) + caret_width - inner.width).max(0.),
                );
            m.left - offset
        } else {
            let start = aligned + m.left;
            if focused {
                start.min(inner.width - caret_width - caret)
            } else {
                start
            }
        };
        Some(Self {
            glyphs,
            end,
            inner,
            origin: inner.x + origin,
            caret_width,
        })
    }
    pub fn edge(&self, i: usize) -> f32 {
        self.origin + self.glyphs.get(i).map_or(self.end, |g| g.pos.x)
    }
    pub fn settle(&self, field: &editor::Mounted, left: f32) {
        field
            .reveal
            .set((self.inner.x + left - self.origin).max(0.));
    }
}

// Each workspace funds one pen cache per possible field. At most one pen
// version per immutable line-table reader is pinned; one extra version can
// always be filled privately. Position-only changes share the pen array.
struct Cache {
    basis: Option<(Key, u64)>,
    current: usize,
    versions: Vec<Arc<Vec<f32>>>,
}
impl Cache {
    fn new(readers: usize) -> Result<Self, String> {
        let versions = (0..=readers)
            .map(|_| {
                let mut edges = Vec::new();
                pool::reserve(&mut edges, editor::LIMIT + 1)?;
                Ok(Arc::new(edges))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            basis: None,
            current: 0,
            versions,
        })
    }
    fn pens(&mut self, key: Key, revision: u64, line: &Line) -> Arc<Vec<f32>> {
        if self.basis != Some((key, revision)) {
            let (i, buf) = self
                .versions
                .iter_mut()
                .enumerate()
                .find_map(|(i, b)| Arc::get_mut(b).map(|v| (i, v)))
                .expect("one spare beyond every line reader");
            buf.clear();
            buf.extend(line.glyphs.iter().map(|g| g.pos.x).chain([line.end]));
            self.current = i;
            self.basis = Some((key, revision));
        }
        self.versions[self.current].clone()
    }
}
struct Entry {
    pens: Arc<Vec<f32>>,
    origin: f32,
    scale: f32,
}
#[derive(Default)]
pub(super) struct Lines(HashMap<Attachment, Entry>);
impl Lines {
    pub fn pick(&self, key: Attachment, x: f32, word: bool, extend: bool) -> Option<editor::Pick> {
        let entry = self.0.get(&key)?;
        let x = x * entry.scale - entry.origin;
        let edges = &entry.pens;
        let n = edges.len() - 1;
        let i = edges.partition_point(|&v| v <= x).saturating_sub(1).min(n);
        Some(if word {
            editor::Pick::Word(i.min(n.saturating_sub(1)))
        } else {
            editor::Pick::Caret(
                i + usize::from(i < n && x - edges[i] >= edges[i + 1] - x),
                extend,
            )
        })
    }
}
impl buffers::Packed<1> for Lines {
    fn capacities(&self) -> [usize; 1] {
        [self.0.capacity()]
    }
    fn reserve(&mut self, [fields]: [usize; 1]) -> Result<(), String> {
        self.0
            .try_reserve(fields.saturating_sub(self.0.len()))
            .map_err(pool::capacity_error)
    }
    fn clear(&mut self) {
        self.0.clear();
    }
}
pub(super) struct Bank {
    caches: Vec<Cache>,
    tables: Buffers<Lines, 1>,
}
impl Bank {
    pub fn new(readers: usize, n: usize) -> Result<Self, String> {
        let caches = (0..n)
            .map(|_| Cache::new(readers))
            .collect::<Result<_, _>>()?;
        let mut tables = Buffers::new(readers);
        tables.reserve([n], Budget(0))?;
        Ok(Self { caches, tables })
    }
    pub fn available(&self) -> bool {
        self.tables.available()
    }
    pub fn current(&self) -> &Arc<Lines> {
        self.tables.current()
    }
    pub fn publish(&mut self, e: &Elements, l: &Layers) {
        for (cache, &k) in self.caches.iter_mut().zip(e.editors.keys()) {
            let Some(&ctx) = l.paint.get(k) else { continue };
            let Some(line) = Line::new(e, l, k, ctx) else {
                continue;
            };
            let pens = cache.pens(k, l.runs[k].revision, &line);
            self.tables.build.0.insert(
                Attachment(k, e.slots[k].attachment),
                Entry {
                    pens,
                    origin: line.origin - ctx.frame.x,
                    scale: ctx.scale,
                },
            );
        }
        self.tables.publish();
    }
}

/// Exact reserve topology of the additional bank. Price cold size classes,
/// including Arc headers, map control bytes and arrays for all reader slots.
pub(in crate::tree) fn bank_credit(n: usize, readers: usize) -> u128 {
    use base_price::{allocation, array, hash};
    if n == 0 {
        return 0;
    }
    let (n, copies) = (n as u128, readers as u128 + 1);
    array::<true, Cache>(n)
        + n * (array::<true, Arc<Vec<f32>>>(copies)
            + copies
                * (array::<true, f32>((editor::LIMIT + 1) as u128)
                    + allocation::<true>((size_of::<Vec<f32>>() + 2 * size_of::<usize>()) as u128)))
        + copies * (hash::<true, Attachment, Entry>(n) + allocation::<true>(256))
        + allocation::<true>(copies * 128)
}
