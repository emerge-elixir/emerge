//! Glyph and position calculation reads immutable Skia strike metrics. Preparing
//! a strike provisions font inputs, not the width, bounds or layout of any string.
use super::storage;
use super::{
    Rect,
    pool::{Budget, Pool, Span},
};
use skia_safe::{FontHinting, Point, font::Edging};
mod catalog;
mod face;
pub(crate) use catalog::{Catalog, MAX_FILE, MAX_VARIANTS};
pub(crate) use face::BUNDLED_FONTS;
pub use face::Family;
pub(super) use face::{Face, Weight};
use slotmap::{SlotMap, new_key_type};
use std::hash::{DefaultHasher, Hash, Hasher};
new_key_type! { struct SharedKey; }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Break {
    #[default]
    None,
    Hard,
    Space,
}
mod spacing;
pub(super) use spacing::{Pen, Spacing};
impl Break {
    pub fn of(ch: char) -> Self {
        if ch == '\n' {
            Self::Hard
        } else if ch.is_whitespace() {
            Self::Space
        } else {
            Self::None
        }
    }
}
// Keep the distinction between CR and ordinary whitespace for preformatted
// labels without changing the paragraph or editor break classifications.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Control {
    #[default]
    None,
    Anchor,
    CarriageReturn,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Glyph {
    pub id: u16,
    control: Control,
    pub line_break: Break,
    pub pos: Point,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Metrics {
    pub spacing: Spacing,
    pub face: Face,
    pub size: f32,
    pub width: f32,
    pub height: f32,
    pub ascent: f32,
    pub left: f32,
    pub ink: Rect,
    inline_overhang: f32,
}
pub(super) struct LabelLine<'a> {
    strike: &'a Strike,
    spacing: Spacing,
    glyphs: &'a [Glyph],
}
impl LabelLine<'_> {
    pub fn layout(self, emit: impl FnMut(Glyph)) -> Metrics {
        let glyphs = self.glyphs.iter().copied();
        if self.spacing.active() {
            self.strike.layout::<true>(glyphs, emit, self.spacing).0
        } else {
            self.strike.layout::<false>(glyphs, emit, self.spacing).0
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Run {
    pub metrics: Metrics,
    pub span: Span<Glyph>,
    pub revision: u64,
    pub invalid: bool,
    pub sampled: bool,
    shared: Option<SharedKey>,
}
struct SharedRun {
    text: Span<u8>,
    glyphs: Span<Glyph>,
    metrics: Metrics,
    refs: usize,
}
mod sparse;
#[cfg(test)]
pub(in crate::tree) use sparse::take_queries;
pub(in crate::tree) use sparse::{MAX_GLYPHS, Pending, SLOTS};
mod strikes;
pub(in crate::tree) use strikes::{FontDemand, StyleFonts};
pub(super) use strikes::{
    Read, ReadSource, ReaderDemand, SceneFonts, StrikeDelta, StrikeKey, Strikes,
};
pub(super) struct Strike {
    pub(super) pens: std::sync::Arc<Advances>,
    #[cfg_attr(
        not(all(target_os = "linux", any(feature = "vulkan", feature = "opengl"))),
        allow(dead_code)
    )]
    paths: std::sync::Mutex<Vec<Option<skia_safe::Path>>>,
    _table_credit: Option<storage::Grant>,
    bounds: Vec<skia_safe::Rect>,
    sparse: Option<sparse::Sparse>,
    // Sorted finite sample IDs; widths and bounds use the same packed order.
    sample_ids: Option<Box<[u16]>>,
    glyph_count: usize,
    dense_overhang: f32,
    raw_vertical: [f32; 2],
}
// Editor predictions pin only immutable advances and their font, not ink or GPU paths.
pub(super) struct Advances {
    source: catalog::Resolved,
    _credit: Option<storage::Grant>,
    // Input predictions can retain advances after the originating scene.
    _workspace: Option<storage::Workspace>,
    face: Face,
    size: f32,
    scale: f32,
    widths: Vec<f32>,
}
impl Advances {
    fn glyph(&self, cmap: &skrifa::charmap::Charmap<'_>, ch: char) -> u16 {
        cmap.map(ch)
            .map(|g| g.to_u32())
            .filter(|&id| (id as usize) < self.widths.len())
            .unwrap_or(0) as u16
    }
    // Single-line editors have complete, dense strikes. Match the shape
    // loop's left-to-right f32 operations even across replay batch boundaries.
    pub(super) fn positions<'a>(
        &'a self,
        text: &'a str,
        spacing: Spacing,
    ) -> impl Iterator<Item = (u16, f32)> + 'a {
        let cmap = self.source.cmap();
        let mut pen = Pen::default();
        text.chars().map(move |ch| {
            let id = self.glyph(&cmap, ch);
            let x = pen.step(
                (Break::of(ch), self.widths[id as usize] * self.scale),
                spacing,
            );
            (id, x)
        })
    }
    pub(super) fn advances<'a>(
        &'a self,
        text: &'a str,
    ) -> impl Iterator<Item = (Break, f32)> + Clone + 'a {
        let cmap = self.source.cmap();
        text.chars().map(move |ch| {
            (
                Break::of(ch),
                self.widths[self.glyph(&cmap, ch) as usize] * self.scale,
            )
        })
    }
}
impl std::ops::Deref for Strike {
    type Target = Advances;
    fn deref(&self) -> &Advances {
        &self.pens
    }
}
impl Strike {
    // Only this branch installs an identical device metric font across sizes;
    // widths and ink are stored unscaled and layout applies size / 64 later.
    fn canonical(size: f32) -> bool {
        size > 256.
    }
    fn metric_font(source: &catalog::Resolved, size: f32) -> (skia_safe::Font, f32) {
        // Same path canonicalization as SkStrikeSpec::MakeCanonicalized. Sum raw
        // advances before scaling bounds/width; positions scale each advance first.
        let path = Self::canonical(size);
        let mut font = source.font(if path { 64. } else { size });
        let scale = if path { size / 64. } else { 1. };
        if path {
            font.set_embedded_bitmaps(false);
            font.set_force_auto_hinting(false);
            font.set_hinting(FontHinting::None);
            font.set_edging(Edging::AntiAlias);
        }
        (font, scale)
    }
    fn new(
        face: Face,
        size: f32,
        catalog: &Catalog,
        wanted: Option<&[u16]>,
        previous: Option<&sparse::Sparse>,
        workspace: Option<&storage::Workspace>,
        reserve_bytes: impl FnOnce(usize) -> Result<usize, String>,
    ) -> Result<Self, String> {
        let source = catalog.resolve(face);
        let (font, scale) = Self::metric_font(&source, size);
        let count = font.typeface().count_glyphs();
        // Charge the temporary IDs as well as both resident metric tables.
        let tables = count * (size_of::<f32>() + size_of::<skia_safe::Rect>() + size_of::<u16>());
        let media_room = reserve_bytes(tables)?;
        let mut charged = tables + 512;
        if charged > media_room {
            return Err(storage::LIMIT.into());
        }
        // If a catalog is installed, a sealed scene can outlive the strike set
        // that made it. Charge even bundled variants in that pinned table.
        let mut table_credit = catalog
            .quota()
            .filter(|_| workspace.is_none())
            .map(|q| q.reserve(tables + 512))
            .transpose()?;
        let pen_credit = table_credit
            .as_mut()
            .map(|g| g.split(count * size_of::<f32>() + 128));
        let (mut ids, mut widths, mut bounds) = (Vec::new(), Vec::new(), Vec::new());
        let sparse = if let Some(ids) =
            wanted.filter(|_| !source.custom() && sparse::Sparse::fits_face(count))
        {
            let bank = sparse::Sparse::new(count)?;
            if let Some(old) = previous {
                bank.inherit(old);
            }
            bank.seed(&font, ids);
            Some(bank)
        } else {
            super::pool::reserve(&mut ids, count)?;
            super::pool::reserve(&mut widths, count)?;
            super::pool::reserve(&mut bounds, count)?;
            ids.extend((0..count).map(|i| i as u16));
            widths.resize(count, 0.);
            bounds.resize(count, skia_safe::Rect::default());
            #[cfg(test)]
            if workspace.is_some() {
                sparse::record_query(ids.len());
            }
            font.get_widths_bounds(&ids, Some(&mut widths), Some(&mut bounds), None);
            None
        };
        let (_, m) = font.metrics();
        let dense_overhang = bounds.iter().zip(&widths).fold(0f32, |pad, (r, w)| {
            pad.max(-r.left)
                .max(r.right - w)
                .max(m.ascent - r.top)
                .max(r.bottom - m.descent)
        }) * scale;
        let mut paths = Vec::new();
        if workspace.is_none() && catalog.outlines && source.custom() {
            let credit = table_credit.as_mut().expect("admitted font catalog");
            let mut grow = |n| {
                charged += n;
                if charged > media_room {
                    return Err(storage::LIMIT.into());
                }
                credit.grow(n)
            };
            grow(count * size_of::<Option<skia_safe::Path>>())?;
            super::pool::reserve(&mut paths, count)?;
            let display_font = source.font(size);
            for id in ids {
                let outline = display_font.get_path(id);
                if let Some(p) = &outline {
                    grow(p.approximate_bytes_used() + 64)?;
                }
                paths.push(outline);
            }
        }
        Ok(Self {
            pens: std::sync::Arc::new(Advances {
                source,
                _credit: pen_credit,
                _workspace: workspace.cloned(),
                face,
                size,
                scale,
                widths,
            }),
            paths: paths.into(),
            _table_credit: table_credit,
            bounds,
            sparse,
            sample_ids: None,
            glyph_count: count,
            dense_overhang,
            raw_vertical: [m.ascent, m.descent],
        })
    }
    fn vertical(&self) -> [f32; 2] {
        self.raw_vertical.map(|y| y * self.scale)
    }
    fn glyph_id(&self, cmap: &skrifa::charmap::Charmap<'_>, ch: char) -> u16 {
        cmap.map(ch)
            .map(|id| id.to_u32())
            .filter(|&id| (id as usize) < self.glyph_count)
            .unwrap_or(0) as u16
    }
    fn metric(&self, id: u16) -> (f32, skia_safe::Rect) {
        if let Some(ids) = &self.sample_ids {
            let i = ids.binary_search(&id).expect("retained glyph demand");
            return (self.widths[i], self.bounds[i]);
        }
        self.sparse.as_ref().map_or_else(
            || (self.widths[id as usize], self.bounds[id as usize]),
            |s| s.get(id),
        )
    }
    fn credit(&self) -> usize {
        self._table_credit.as_ref().map_or(0, storage::Grant::bytes)
            + self.pens._credit.as_ref().map_or(0, storage::Grant::bytes)
    }
    pub(super) fn font(&self) -> skia_safe::Font {
        self.source.font(self.size)
    }
    #[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
    pub(super) fn outlines(
        &self,
    ) -> Option<std::sync::MutexGuard<'_, Vec<Option<skia_safe::Path>>>> {
        // SkPath is Send, not Sync. Only geometry replay reads these prepared
        // paths. Neither input nor the layout writer needs their lock.
        (self.source.custom() && self._workspace.is_none())
            .then(|| self.paths.lock().expect("immutable prepared paths"))
    }
    #[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
    pub(super) fn sampled_custom_font(&self) -> Option<skia_safe::Font> {
        (self._workspace.is_some() && self.source.custom()).then(|| self.font())
    }
    fn shape<const SPACED: bool>(
        &self,
        text: &str,
        emit: impl FnMut(Glyph),
        spacing: Spacing,
    ) -> (Metrics, f32) {
        let cmap = self.source.cmap();
        let glyphs = text.chars().map(|ch| Glyph {
            id: self.glyph_id(&cmap, ch),
            control: match ch {
                '\u{200b}' => Control::Anchor,
                '\r' => Control::CarriageReturn,
                _ => Control::None,
            },
            line_break: Break::of(ch),
            pos: Point::default(),
        });
        self.layout::<SPACED>(glyphs, emit, spacing)
    }
    fn layout<const SPACED: bool>(
        &self,
        glyphs: impl Iterator<Item = Glyph>,
        mut emit: impl FnMut(Glyph),
        spacing: Spacing,
    ) -> (Metrics, f32) {
        let mut ink = skia_safe::Rect::default();
        let mut width = 0.;
        let mut overhang = self.dense_overhang;
        let [ascent, descent] = self.vertical();
        let mut pen = Pen::default();
        for (i, g) in glyphs.enumerate() {
            let (w, mut rect) = self.metric(g.id);
            // Bound any fragment, including a word that starts a wrapped line.
            if self.sparse.is_some() || self.sample_ids.is_some() {
                overhang = overhang
                    .max(-rect.left * self.scale)
                    .max((rect.right - w) * self.scale)
                    .max(ascent - rect.top * self.scale)
                    .max(rect.bottom * self.scale - descent);
            }
            let pos = if SPACED {
                pen.step((g.line_break, w * self.scale), spacing)
            } else {
                let x = pen.end;
                pen.end += w * self.scale;
                x
            };
            emit(Glyph {
                pos: Point::new(pos, 0.),
                ..g
            });
            rect.offset((if SPACED { pos / self.scale } else { width }, 0.));
            if i == 0 {
                ink = rect
            } else {
                ink.join(rect)
            }
            if !SPACED {
                width += w;
            }
        }
        width *= self.scale;
        let left = (-ink.left * self.scale).max(0.);
        let right = ink.right * self.scale;
        let x = ink.left * self.scale;
        let y = ink.top * self.scale;
        (
            Metrics {
                face: self.face,
                size: self.size,
                spacing,
                inline_overhang: overhang,
                width: if SPACED {
                    pen.end
                } else {
                    width + left + (right - width).max(0.)
                },
                height: descent - ascent,
                ascent: -ascent,
                left: if SPACED { 0. } else { left },
                ink: Rect {
                    x,
                    y,
                    width: right - x,
                    height: ink.bottom * self.scale - y,
                },
            },
            pen.end,
        )
    }
}
// Strike resources are admitted before mutation. Count distinct declarations,
// not mounts; changing a size over time must not retain unbounded font tables.
const SIZE_LIMIT: usize = 64;
#[derive(Clone, Copy)]
pub(super) struct Sizes {
    entries: [(f64, usize); SIZE_LIMIT],
}
impl Default for Sizes {
    fn default() -> Self {
        Self {
            entries: [(0., 0); SIZE_LIMIT],
        }
    }
}
impl Sizes {
    pub fn add(&mut self, size: f64) -> Result<(), String> {
        let i = self
            .entries
            .iter()
            .position(|&(s, n)| n != 0 && s == size)
            .or_else(|| self.entries.iter().position(|&(_, n)| n == 0))
            .ok_or("too many distinct declared font sizes")?;
        self.entries[i] = (size, self.entries[i].1 + 1);
        Ok(())
    }
    pub fn remove(&mut self, size: f64) {
        let entry = self
            .entries
            .iter_mut()
            .find(|(s, n)| *n != 0 && *s == size)
            .expect("declared font size");
        entry.1 -= 1;
    }
}
#[derive(Default)]
pub(super) struct TextStore {
    pub sizes: Sizes,
    pub samples: strikes::Samples,
    pub strikes: std::sync::Arc<strikes::Strikes>,
    pub glyphs: Pool<Glyph>,
    strings: Pool<u8>,
    values: SlotMap<SharedKey, SharedRun>,
    lookup: Vec<Option<SharedKey>>,
    #[cfg(test)]
    pub shapes: usize,
}
impl TextStore {
    pub(in crate::tree) fn install_strikes(&mut self, next: std::sync::Arc<Strikes>) {
        self.samples.rebase(&self.strikes, &next);
        self.strikes = next;
    }
    pub fn scene_fonts(&self) -> Option<SceneFonts> {
        self.samples.snapshot(&self.strikes)
    }
    pub fn end_advance(&self, run: &Run) -> f32 {
        self.glyphs.get(&run.span).last().map_or(0., |g| {
            let s = self.strike(*run);
            g.pos.x + s.metric(g.id).0 * s.scale
        })
    }
    pub fn ensure(&mut self, peak: usize, blocks: usize, b: Budget) -> Result<(), String> {
        let n = blocks + 1;
        if self.values.capacity() < n {
            self.values
                .try_reserve(b.capacity(n) - self.values.len())
                .map_err(super::pool::capacity_error)?;
        }
        if self.lookup.len() < 2 * n {
            let cap = b.capacity(2 * n);
            super::pool::reserve(&mut self.lookup, cap)?;
            self.lookup.resize(cap, None);
        }
        self.strings.ensure(4 * peak, n, b)?;
        self.glyphs.ensure(peak, n, b)
    }
    // Long live fields keep only the metrics and end of the run. The same
    // immutable dense strike supplies positions at replay and input time.
    pub fn measure_field(
        &mut self,
        text: &str,
        face: Face,
        size: f32,
        spacing: Spacing,
        run: &mut Run,
    ) -> f32 {
        let strike = self
            .samples
            .get(&self.strikes, StrikeKey::new(face, size), run.sampled);
        debug_assert!(strike.sparse.is_none() && strike.sample_ids.is_none());
        let (metrics, end) = if spacing.active() {
            strike.shape::<true>(text, |_| {}, spacing)
        } else {
            strike.shape::<false>(text, |_| {}, spacing)
        };
        self.release(*run);
        *run = Run {
            metrics,
            revision: run.revision + 1,
            sampled: run.sampled,
            ..Run::default()
        };
        #[cfg(test)]
        {
            self.shapes += 1;
        }
        end
    }
    pub fn measure(
        &mut self,
        text: &str,
        n: usize,
        face: Face,
        size: f32,
        spacing: Spacing,
        run: &mut Run,
    ) -> bool {
        let mut h = DefaultHasher::new();
        (text, face, size.to_bits()).hash(&mut h);
        if spacing.active() {
            spacing
                .0
                .map(|n| if n == 0. { 0 } else { n.to_bits() })
                .hash(&mut h);
        }
        let slot = h.finish() as usize % self.lookup.len();
        let key = if let Some(k) = self.lookup[slot].filter(|&k| {
            self.values.get(k).is_some_and(|s| {
                s.metrics.face == face
                    && s.metrics.size == size
                    && s.metrics.spacing == spacing
                    && self.strings.get(&s.text) == text.as_bytes()
            })
        }) {
            self.values[k].refs += 1;
            k
        } else {
            let key = StrikeKey::new(face, size);
            let strike = self.samples.get(&self.strikes, key, run.sampled);
            let glyphs = self.glyphs.alloc(n);
            let mut buffer = self.glyphs.write(glyphs).iter_mut();
            let put = |g| *buffer.next().unwrap() = g;
            let (metrics, _) = if spacing.active() {
                strike.shape::<true>(text, put, spacing)
            } else {
                strike.shape::<false>(text, put, spacing)
            };
            #[cfg(test)]
            {
                self.shapes += 1;
            }
            let k = self.values.insert(SharedRun {
                text: self.strings.insert(text.as_bytes()),
                glyphs,
                metrics,
                refs: 1,
            });
            self.lookup[slot] = Some(k);
            k
        };
        let s = &self.values[key];
        let changed = run.revision == 0
            || (run.shared != Some(key)
                && (s.metrics != run.metrics
                    || self.glyphs.get(&s.glyphs) != self.glyphs.get(&run.span)));
        let old = *run;
        *run = Run {
            shared: Some(key),
            metrics: s.metrics,
            span: s.glyphs,
            revision: old.revision + u64::from(changed),
            invalid: false,
            sampled: run.sampled,
        };
        self.release(old);
        changed
    }
    pub(super) fn strike(&self, run: Run) -> &std::sync::Arc<Strike> {
        self.samples.get(
            &self.strikes,
            StrikeKey::new(run.metrics.face, run.metrics.size),
            run.sampled,
        )
    }
    pub fn inline_overhang(&self, run: Run) -> f32 {
        run.metrics.inline_overhang
    }
    pub fn space_width(&self, run: Run) -> f32 {
        let s = self.strike(run);
        let id = s.glyph_id(&s.source.cmap(), ' ');
        s.metric(id).0 * s.scale
    }
    // A standalone label shares its mapped glyphs with other sites, but not
    // its line layout. Restart both the pen and visual overhang at each break.
    // Like white-space: pre, a final terminator ends the current line only.
    pub fn label_lines(&self, run: Run) -> impl Iterator<Item = LabelLine<'_>> + Clone {
        let mut rest = self.glyphs.get(&run.span);
        let strike = self.strike(run);
        let spacing = run.metrics.spacing;
        std::iter::from_fn(move || {
            if rest.is_empty() {
                return None;
            }
            let end = rest
                .iter()
                .position(|g| g.line_break == Break::Hard || g.control == Control::CarriageReturn);
            let Some(i) = end else {
                return Some(std::mem::take(&mut rest));
            };
            let crlf = rest[i].control == Control::CarriageReturn
                && rest.get(i + 1).is_some_and(|g| g.line_break == Break::Hard);
            let line = &rest[..i];
            rest = &rest[i + 1 + usize::from(crlf)..];
            Some(line)
        })
        .map(move |glyphs| LabelLine {
            strike,
            spacing,
            glyphs,
        })
    }
    pub fn lines(&self, run: Run) -> super::multiline::Source<'_> {
        let strike = self.strike(run);
        super::multiline::Source {
            glyphs: self.glyphs.get(&run.span),
            widths: &strike.widths,
            spacing: run.metrics.spacing,
            scale: strike.scale,
            height: run.metrics.height.max(run.metrics.size).max(1.),
        }
    }
    // Paragraphs on the reference measure and paint isolated words (and a
    // plain separator), not slices of a standalone tracked glyph run.
    pub fn word_width(&self, run: Run, range: std::ops::Range<usize>) -> f32 {
        let s = self.strike(run);
        let mut ink = skia_safe::Rect::default();
        let mut pen = 0.;
        for g in self.glyphs.get(&run.span)[range]
            .iter()
            .filter(|g| g.control != Control::Anchor)
        {
            let (w, mut rect) = s.metric(g.id);
            rect.offset((pen, 0.));
            ink.join(rect);
            pen += w;
        }
        (pen.max(ink.right) - ink.left.min(0.)) * s.scale
    }
    pub fn word_glyphs(
        &self,
        run: Run,
        range: std::ops::Range<usize>,
    ) -> impl Iterator<Item = (u16, Point)> + '_ {
        let s = self.strike(run);
        self.glyphs.get(&run.span)[range]
            .iter()
            .filter(|g| g.control != Control::Anchor)
            .scan(0., move |x, g| {
                let pos = Point::new(*x, 0.);
                *x += s.metric(g.id).0 * s.scale;
                Some((g.id, pos))
            })
    }
    pub fn release(&mut self, run: Run) {
        if let Some(k) = run.shared {
            self.values[k].refs -= 1;
            if self.values[k].refs == 0 {
                let s = self.values.remove(k).unwrap();
                self.glyphs.release(s.glyphs);
                self.strings.release(s.text);
            }
        }
    }
}
pub struct TextMeasurer;
impl TextMeasurer {
    pub fn dimensions(text: &str, size: f32) -> (f32, f32, f32, f32) {
        let f = Face::default().font(size);
        let (advance, _) = f.measure_str(text, None);
        let (_, m) = f.metrics();
        (advance, m.descent - m.ascent, -m.ascent, m.descent)
    }
}
impl TextStore {
    pub(super) fn base_bytes<const FUNDED: bool>(peak: u128, owners: u128) -> u128 {
        use super::base_price::{array, pool, primary};
        let blocks = owners + 1;
        primary::<FUNDED, SharedRun>(blocks)
            + array::<FUNDED, Option<SharedKey>>(2 * blocks)
            + pool::<FUNDED, u8>(4 * peak, blocks)
            + pool::<FUNDED, Glyph>(peak, blocks)
    }
}

#[cfg(test)]
mod metric_batches;
