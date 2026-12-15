//! The same scaled pen positions drive paint, horizontal reveal and installed
//! mouse lookup. Hit coordinates are already inverse-transformed logical px.
use super::*;

pub(in crate::tree) fn editor_viewport(
    e: &Elements,
    l: &Layers,
    k: Key,
    scale: f32,
    align: Alignment,
) -> Option<multiline::Viewport> {
    if e.slots[k].shape != Shape::Multiline || !e.attrs[k].scroll.port() || e.slots[k].private() {
        return None;
    }
    let frame = l.local_frames[k];
    let inner = padded(&e.attrs[k], frame, scale);
    let field = e.editors.get(&k);
    let run = l.runs[k];
    let focused = e.editor_focus == Some(Attachment(k, e.slots[k].attachment));
    // Enabling the first port can replace the workspace. Its scroll state,
    // not the old paint cache, tells us which axes already had a controller.
    let resized = l.scroll.enabled(k) != e.attrs[k].scroll.enabled
        || field.and_then(|v| v.geometry.get()).is_none_or(|b| {
            b.revision != run.revision || b.width != inner.width || b.align != align
        })
        || l.paint
            .get(k)
            .is_some_and(|p| p.frame.height != frame.height);
    Some(
        l.text
            .lines(run)
            .viewport(field, run.revision, inner, focused, resized, align),
    )
}

pub(super) fn inner(e: &Elements, k: Key, ctx: PaintContext) -> Rect {
    padded(&e.attrs[k], ctx.frame, ctx.scale)
}
fn padded(a: &Attrs, f: Rect, scale: f32) -> Rect {
    let [top, right, bottom, left] = a.sizing.padding.map(|p| scale::pixels(p, scale));
    Rect {
        x: f.x + left,
        y: f.y + top,
        width: (f.width - left - right).max(0.),
        height: (f.height - top - bottom).max(0.),
    }
}
pub(super) struct Line<'a> {
    glyphs: &'a [text::Glyph],
    stream: Option<Stream<'a>>,
    end: f32,
    pub origin: f32,
    scroll_x: bool,
    pub inner: Rect,
    pub caret_width: f32,
}
#[derive(Clone, Copy)]
struct Stream<'a> {
    text: &'a str,
    pens: &'a text::Advances,
    spacing: text::Spacing,
    scalars: usize,
}
impl Stream<'_> {
    fn edge(self, i: usize) -> Option<f32> {
        (i < self.scalars).then(|| {
            self.pens
                .positions(self.text, self.spacing)
                .nth(i)
                .unwrap()
                .1
        })
    }
}
impl<'a> Line<'a> {
    pub fn streamed(&self) -> bool {
        self.stream.is_some()
    }
    pub fn new(e: &'a Elements, l: &'a Layers, k: Key, ctx: PaintContext) -> Option<Self> {
        let field = e.field_look(k);
        let run = l.runs.get(k)?;
        let m = run.metrics;
        let glyphs = l.text.glyphs.get(&run.span);
        let (stream, end) =
            if let Some((scalars, end)) = l.values.as_ref().and_then(|b| b.stream(k)) {
                (
                    Some(Stream {
                        text: e.editor_value(k),
                        pens: &l.text.strike(*run).pens,
                        spacing: m.spacing,
                        scalars,
                    }),
                    end,
                )
            } else {
                (None, l.text.end_advance(run))
            };

        let inner = inner(e, k, ctx);
        let aligned = match ctx.text_align {
            Alignment::Start => 0.,
            Alignment::Center => (inner.width - m.width) * 0.5,
            Alignment::End => inner.width - m.width,
        };
        let caret_width = (m.size * 0.08).max(1.).min(inner.width);
        let caret = field
            .and_then(|v| {
                stream
                    .and_then(|s| s.edge(v.selection.cursor))
                    .or_else(|| glyphs.get(v.selection.cursor).map(|g| g.pos.x))
            })
            .unwrap_or(end);
        let focused = field.is_some_and(|v| v.focused);
        let origin = if e.slots[k].shape == Shape::Multiline {
            -ctx.content_scroll[0] // Alignment is per visual row.
        } else if focused && m.spacing.may_reverse() && (caret < 0. || caret > end) {
            // A signed interior stop can lie outside both endpoints. Reveal
            // the actual caret rather than clamping it to the final advance.
            (aligned + m.left).clamp(-caret, inner.width - caret_width - caret)
        } else if focused && m.width + caret_width > inner.width {
            let pen = m.left + caret;
            let offset = field
                .map_or(0., |v| v.reveal)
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
            stream,
            glyphs,
            end,
            inner,
            origin: inner.x + origin,
            scroll_x: e.attrs[k].scroll.enabled[0],
            caret_width,
        })
    }
    pub fn basis(
        &self,
        ctx: PaintContext,
        revision: u64,
        field: &editor::Mounted,
    ) -> multiline::Basis {
        multiline::Basis {
            revision,
            left: self.origin - ctx.frame.x,
            top: (self.inner.y - ctx.frame.y) - field.vertical_offset(),
            width: self.inner.width,
            scale: ctx.scale,
            align: ctx.text_align,
            scroll_x: self.scroll_x,
        }
    }
    pub fn edge(&self, i: usize) -> f32 {
        self.origin
            + self
                .stream
                .and_then(|s| s.edge(i))
                .or_else(|| self.glyphs.get(i).map(|g| g.pos.x))
                .unwrap_or(self.end)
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
#[derive(Default)]
struct Pens {
    strike: Option<Arc<text::Advances>>,
    stops: multiline::Stops,
}
struct Cache {
    basis: Option<(Attachment, u64, f32)>,
    current: usize,
    versions: Vec<Arc<Pens>>,
}
impl Cache {
    fn new(readers: usize, multi: bool) -> Result<Self, String> {
        let versions = (0..=readers)
            .map(|_| {
                let stops = multiline::Stops::new(multi)?;

                Ok(Arc::new(Pens {
                    stops,
                    strike: None,
                }))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            basis: None,
            current: 0,
            versions,
        })
    }
    fn pens(&mut self, key: Attachment, e: &Elements, l: &Layers, line: &Line) -> Arc<Pens> {
        let k = key.0;
        let run = l.runs[k];
        let multi = e.slots[k].shape == Shape::Multiline;
        let basis = Some((key, run.revision, if multi { line.inner.width } else { 0. }));
        if self.basis != basis {
            let (i, buf) = self
                .versions
                .iter_mut()
                .enumerate()
                .find_map(|(i, b)| Arc::get_mut(b).map(|p| (i, p)))
                .expect("one spare beyond every line reader");
            buf.stops.clear();
            buf.stops.spacing = run.metrics.spacing;
            if multi {
                let src = l.text.lines(run);
                buf.strike = Some(l.text.strike(run).pens.clone());
                src.each(
                    e.editors.get(&k),
                    run.revision,
                    line.inner.width,
                    |_, row| {
                        buf.stops.row(row, src.stops(row));
                    },
                );
            } else if line.streamed() {
                buf.strike = Some(l.text.strike(run).pens.clone());
                buf.stops.x.push(line.end);
            } else {
                buf.strike = None;
                buf.stops
                    .x
                    .extend(line.glyphs.iter().map(|g| g.pos.x).chain([line.end]));
            }
            self.current = i;
            self.basis = basis;
        }
        self.versions[self.current].clone()
    }
}
struct Entry {
    marked: Option<editor::Marked>,
    value_revision: u64,
    pens: Arc<Pens>,
    basis: multiline::Basis,
    height: f32,
}
#[derive(Default)]
pub(super) struct Lines(HashMap<Attachment, Entry>);
impl Lines {
    pub(super) fn target(
        &self,
        key: Attachment,
        m: editor::Motion,
        text: &str,
        rev: u64,
        cursor: usize,
        predicted: &mut multiline::Predicted,
    ) -> Option<usize> {
        let e = self.0.get(&key)?;
        let p = &e.pens;
        let stops = if e.value_revision == rev && e.marked.is_none() {
            &p.stops
        } else {
            predicted.stops(
                text,
                rev,
                p.strike.as_ref()?,
                e.basis.width,
                p.stops.spacing,
            )
        };
        stops.target(m, cursor)
    }
    pub fn pick(
        &self,
        key: Attachment,
        xy: [f64; 2],
        word: bool,
        extend: bool,
        values: Option<&values::Values>,
    ) -> Option<editor::Pick> {
        let entry = self.0.get(&key)?;
        let b = entry.basis;
        let mut x = xy[0] as f32 * b.scale - b.left;
        let (base, edges, end) = if entry.pens.stops.rows.is_empty() {
            let (end, edges) = entry.pens.stops.x.split_last()?;
            if let Some(strike) = &entry.pens.strike {
                let spacing = entry.pens.stops.spacing;
                let origins = strike
                    .positions(values?.get(key.0)?, spacing)
                    .map(|(_, x)| x);
                let i = streamed_pick(origins, *end, spacing, x, word);
                let n = entry.marked.map_or(i, |m| m.committed(i));
                return Some(if word {
                    editor::Pick::Word(n)
                } else {
                    editor::Pick::Caret(n, extend)
                });
            }
            (0, edges, *end)
        } else {
            let y = xy[1] as f32 * b.scale - b.top;
            let i = ((y / entry.height).floor() as usize).min(entry.pens.stops.rows.len() - 1);
            let row = entry.pens.stops.rows[i];
            x -= row.offset(b.align, b.width, b.scroll_x);
            (
                row.start as usize,
                &entry.pens.stops.x[row.range()],
                row.width,
            )
        };
        let n = edges.len();
        let committed = |i| entry.marked.map_or(i, |m| m.committed(i));
        if entry.pens.stops.spacing.active() {
            let caret = entry.pens.stops.spacing.pick(edges, end, x);
            return Some(if word {
                let i = if caret > 0 && x < edges.get(caret).copied().unwrap_or(end) {
                    caret - 1
                } else {
                    caret
                };
                editor::Pick::Word(committed(base + i.min(n.saturating_sub(1))))
            } else {
                editor::Pick::Caret(committed(base + caret), extend)
            });
        }
        let i = if x >= end {
            n
        } else {
            edges.partition_point(|&v| v <= x).saturating_sub(1)
        };
        Some(if word {
            editor::Pick::Word(committed(base + i.min(n.saturating_sub(1))))
        } else {
            editor::Pick::Caret(
                committed(
                    base + i
                        + usize::from(
                            i < n && x - edges[i] >= edges.get(i + 1).copied().unwrap_or(end) - x,
                        ),
                ),
                extend,
            )
        })
    }
}
// A long single-line field stores its UTF-8 once in the installed value
// image. Walk exactly the same origins as paint, including negative gaps,
// combining marks, coincident stops and the asymmetric midpoint ties.
fn streamed_pick(
    mut edges: impl Iterator<Item = f32>,
    end: f32,
    spacing: text::Spacing,
    x: f32,
    word: bool,
) -> usize {
    let Some(mut left) = edges.next() else {
        return 0;
    };
    let mut n = 0;
    for (i, right) in edges.chain([end]).enumerate() {
        n = i + 1;
        if spacing.active() {
            if x <= left + (right - left) * 0.5 {
                return i - usize::from(word && i > 0 && x < left);
            }
        } else if x < right {
            return i + usize::from(!word && x - left >= right - x);
        }
        left = right;
    }
    n - usize::from(word)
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
    wrapped: Vec<Cache>,
    tables: Buffers<Lines, 1>,
}
impl Bank {
    pub fn new(readers: usize, single: usize, multi: usize) -> Result<Self, String> {
        let caches = |n, m| {
            (0..n)
                .map(|_| Cache::new(readers, m))
                .collect::<Result<Vec<_>, String>>()
        };
        let n = single + multi;
        let mut tables = Buffers::new(readers);
        tables.reserve([n], Budget(0))?;
        Ok(Self {
            caches: caches(single, false)?,
            wrapped: caches(multi, true)?,
            tables,
        })
    }
    pub fn available(&self) -> bool {
        self.tables.available()
    }
    pub fn current(&self) -> &Arc<Lines> {
        self.tables.current()
    }
    pub fn publish(&mut self, e: &Elements, l: &Layers) {
        let mut single = self.caches.iter_mut();
        let mut multi = self.wrapped.iter_mut();
        for &k in e.editors.keys() {
            let Some(&ctx) = l.paint.get(k) else { continue };
            let Some(line) = Line::new(e, l, k, ctx) else {
                continue;
            };
            let cache = (if e.slots[k].shape == Shape::Multiline {
                multi.next()
            } else {
                single.next()
            })
            .expect("reserved editor cache");
            let key = Attachment(k, e.slots[k].attachment);
            let pens = cache.pens(key, e, l, &line);
            self.tables.build.0.insert(
                Attachment(k, e.slots[k].attachment),
                Entry {
                    pens,
                    marked: e.editors[&k].marked,
                    value_revision: e.editors[&k].revision,
                    basis: line.basis(ctx, l.runs[k].revision, &e.editors[&k]),
                    height: l.runs[k].metrics.height.max(l.runs[k].metrics.size).max(1.),
                },
            );
        }
        self.tables.publish();
    }
}

/// Exact reserve topology of the additional bank. Price cold size classes,
/// including Arc headers, map control bytes and arrays for all reader slots.
pub(in crate::tree) fn bank_credit(single: usize, multi: usize, readers: usize) -> u128 {
    use base_price::{allocation, array, hash};
    let n = single + multi;
    if n == 0 {
        return 0;
    }
    let (n, copies) = (n as u128, readers as u128 + 1);
    array::<true, Cache>(single as u128)
        + array::<true, Cache>(multi as u128)
        + multi as u128
            * copies
            * (array::<true, multiline::Row>((editor::LIMIT + 1) as u128)
                + array::<true, f32>(text::Face::max_bundled_glyphs() as u128)
                + 256)
        + n * (array::<true, Arc<Pens>>(copies)
            + copies * allocation::<true>((size_of::<Pens>() + 2 * size_of::<usize>()) as u128))
        + copies
            * (single as u128 * array::<true, f32>((editor::INLINE + 1) as u128)
                + multi as u128 * array::<true, f32>((editor::LIMIT + 1) as u128))
        + copies * (hash::<true, Attachment, Entry>(n) + allocation::<true>(256))
        + allocation::<true>(copies * 128)
}

// Seal only the active field. Start in unscrolled layout coordinates and
// project out through exactly its own ancestry (including Nearby slot edges).
#[cfg(all(feature = "wayland", target_os = "linux"))]
pub(super) fn candidate(
    e: &Elements,
    l: &Layers,
    nav: Option<&Navigation>,
) -> Option<(Attachment, Rect)> {
    let key = e.editor_focus?;
    let mut k = key.0;
    let field = e.editors.get(&k)?;
    if key != Attachment(k, e.slots[k].attachment) {
        return None;
    }
    let ctx = *l.paint.get(k)?;
    let line = Line::new(e, l, k, ctx)?;
    let run = *l.runs.get(k)?;
    let n = field.selection.cursor;
    let (x, y, h) = if field.wrap.is_some() {
        let entry = nav?.lines.as_ref()?.0.get(&key)?;
        let stops = &entry.pens.stops;
        let i = multiline::row_index(&stops.rows, n);
        let row = *stops.rows.get(i)?;
        let pen = if n >= row.end as usize {
            row.width
        } else {
            stops.x[n]
        };
        (
            line.origin + row.offset(ctx.text_align, line.inner.width, line.scroll_x) + pen,
            line.inner.y + (i as f32 * entry.height - field.reveal.get()),
            entry.height,
        )
    } else {
        (line.edge(n), line.inner.y, run.metrics.height)
    };
    if line.scroll_x && (x < line.inner.x || x > line.inner.x + line.inner.width) {
        return None;
    }
    let mut r = Rect {
        x: x.clamp(
            line.inner.x,
            (line.inner.x + line.inner.width - line.caret_width).max(line.inner.x),
        ),
        y,
        width: line.caret_width,
        height: h,
    }
    .intersection(line.inner)?;
    let mut m = skia_safe::Matrix::new_identity();
    let mapped = |m: skia_safe::Matrix, r: Rect| {
        let b = m.map_rect(sk(r)).0;
        Rect {
            x: b.left,
            y: b.top,
            width: b.width(),
            height: b.height(),
        }
    };
    loop {
        let a = &e.attrs[k];
        if a.posed() {
            m = a.pose.matrix(l.paint[k].frame) * m;
        }
        let Some(p) = e.slots[k].parent else { break };
        if e.slots[k].slot.is_none() && e.attrs[p].scroll.port() {
            let [x, y] = l.scroll.view(p).offset();
            r = mapped(m, r);
            m = skia_safe::Matrix::new_identity();
            r.x -= x;
            r.y -= y;
            r = r.intersection(e.attrs[p].decor.inner_rect(l.paint[p].frame, ctx.scale))?;
        }
        k = p;
    }
    Some((key, mapped(m, r).intersection(l.viewport)?))
}

#[cfg(test)]
mod prefixes;
