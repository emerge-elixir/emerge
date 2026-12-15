//! Paragraph-local fragments, in declaration order. Reflow writes relative
//! coordinates once; Place, drawing and hit testing read the same result.
use super::{
    text::{Run, TextStore},
    *,
};

mod floats;
mod turn;
use floats::Floats;
pub(super) use floats::{Band, FloatSize};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Fragment {
    pub source: Key,
    // The declaration ordinal and a line boundary fit in the old owner key.
    // A negative line gap can put distinct continuations at exactly the same Y.
    pub owner_index: u32,
    pub line: u32,
    pub first: u16,
    pub end: u16,
    /// Origin of the glyph baseline; no left-overhang correction in prose.
    pub baseline: [f32; 2],
    pub width: f32,
    pub bounds: Rect,
}
impl Fragment {
    // A wrapped continuation uses only its own height on this line. For a
    // layout turn, align the occupied footprint rather than the unturned ink.
    fn offset_y(item: &[Self], elements: &Elements, owner: Key, line_height: f32) -> f32 {
        let first = &item[0];
        let align = elements.attrs[owner].align[1].unwrap_or_default();
        if align == Alignment::Start {
            return 0.;
        }
        let height = if turn::mixes_axes(elements, owner, first.source) {
            let ink = union(first.bounds, item.last().unwrap().bounds);
            turn::slot(elements, owner, first.source, ink).height
        } else {
            first.bounds.height
        };
        align.offset(line_height, height).max(0.)
    }
    fn shift(&mut self, dx: f32, dy: f32) {
        self.baseline[0] += dx;
        self.baseline[1] += dy;
        self.bounds.x += dx;
        self.bounds.y += dy;
    }
}
// One word can occupy a whole continuation. The flat and local emitters
// share this bound, regardless of wrap width or current visibility.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct Demand {
    pub words: usize,
    pub hits: usize,
    pub decorations: usize,
}
impl Demand {
    pub fn span(&mut self, text: &Attrs, wrapper: Option<&Attrs>) {
        let n = usize::from(text.words.max(1));
        self.words += n;
        self.hits += n * usize::from(text.actions.any());
        if let Some(a) = wrapper {
            self.hits += n * usize::from(a.actions.any());
            // Under + border for a material; a solid fill only paints under.
            self.decorations += n * if a.priced_material()
                || a.states.any()
                || a.animation.sampled()
                || a.animation.has_exit()
            {
                2
            } else {
                usize::from(a.background.is_some())
            };
        }
    }
    pub fn commands(self, rules: usize) -> usize {
        // Rules can be inherited from outside a sparse patch. Opacity wraps
        // the entire span once, already paid by the ordinary group count.
        self.words * if rules == 0 { 1 } else { 3 } + self.decorations
    }
}
#[derive(Default)]
pub(super) struct Paragraphs {
    pub hosts: usize,
    pub demand: Demand,
    solutions: SecondaryMap<Key, Solution>,
    data: Pool<Fragment>,
    sites: SecondaryMap<Key, Site>,
    scratch: Vec<Fragment>,
    pub floats: Floats,
    #[cfg(test)]
    pub solves: usize,
    #[cfg(test)]
    pub frame: u64,
}
// An inline declaration owns a consecutive slice of the paragraph's words.
// Keep the slice with its settled site; selecting late spans must not walk
// earlier declarations or their words. Atomic boxes and floats have no words.
#[derive(Default)]
struct Site {
    frame: Rect,
    words: std::ops::Range<u32>,
}
#[derive(Clone, Copy, Default)]
struct Solution {
    revision: u64,
    has_floats: bool,
    span: Span<Fragment>,
    // A clean unexcluded paragraph can move vertically without breaking lines.
    clear_height: Option<f32>,
    #[cfg(test)]
    solved_frame: Option<(u64, f32)>,
}
impl Paragraphs {
    pub fn reserve(
        &mut self,
        keys: usize,
        owners: usize,
        words: usize,
        b: Budget,
    ) -> Result<(), String> {
        self.solutions
            .try_set_capacity(keys)
            .map_err(pool::capacity_error)?;
        self.sites
            .try_set_capacity(keys)
            .map_err(pool::capacity_error)?;
        if words > self.scratch.capacity() {
            pool::reserve(&mut self.scratch, b.capacity(words))?;
        }
        self.floats.reserve(owners, b)?;
        // Old fragments can belong to a detached or not-yet-reflowed paragraph.
        // Provision both initial and replacement line sets on first admission.
        let old = if self.data.capacity() == 0 {
            words
        } else {
            self.data.len()
        };
        self.data.ensure(old + words, owners, b)
    }
    pub fn evict(&mut self, k: Key) {
        if let Some(solution) = self.solutions.remove(k) {
            self.data.release(solution.span);
        }
        self.sites.remove(k);
    }
    pub fn set_site(&mut self, c: Key, site: Rect) {
        self.sites.insert(
            c,
            Site {
                frame: site,
                ..Site::default()
            },
        );
    }
    pub fn site(&self, c: Key) -> Rect {
        self.sites.get(c).map_or(Rect::default(), |s| s.frame)
    }
    pub fn revision(&self, k: Key) -> u64 {
        self.solutions.get(k).map_or(0, |s| s.revision)
    }
    pub fn has_floats(&self, k: Key) -> bool {
        self.solutions.get(k).is_some_and(|s| s.has_floats)
    }
    pub fn words_at(&self, owner: Key) -> std::ops::Range<u32> {
        self.sites[owner].words.clone()
    }
    pub fn fragments(&self, k: Key) -> &[Fragment] {
        self.solutions
            .get(k)
            .map_or(&[], |s| self.data.get(&s.span))
    }
    #[cfg(test)]
    pub fn assert_final_width(&self, k: Key, inner: f32) {
        if let Some((frame, w)) = self.solutions.get(k).and_then(|s| s.solved_frame)
            && frame == self.frame
        {
            assert_eq!(w, inner, "paragraph was not solved at its final width");
        }
    }
    pub fn invalidate_lines(&mut self, k: Key) {
        if let Some(s) = self.solutions.get_mut(k) {
            s.clear_height = None;
        }
    }
    /// Returns the content height and whether line inputs were rebuilt. Only
    /// reuse clear solutions that need not export floats to later siblings:
    /// the document or a following paragraph can step back into their band.
    #[allow(clippy::too_many_arguments)]
    pub fn layout(
        &mut self,
        e: &Elements,
        k: Key,
        inner: f32,
        document_origin: Option<[f32; 2]>,
        align: Alignment,
        runs: &SecondaryMap<Key, Run>,
        text: &TextStore,
        box_size: impl Fn(Key) -> FloatSize,
    ) -> (f32, bool) {
        let size = e.attrs[k].sizing;
        let scale = e.layout_scale(k);
        let [top, _, _, left] = size.padding.map(|v| scale::pixels(v, scale));
        let [gap, line_gap] = size.spacing.map(|v| scale::pixels(v, scale));
        let origin = document_origin.unwrap_or([0.; 2]);
        if document_origin.is_none() {
            self.floats.clear();
        }
        // A later line may move back into an earlier float's exclusion.
        let clear = document_origin.is_some()
            && self
                .floats
                .bottom()
                .is_none_or(|b| line_gap >= 0. && b <= origin[1] + top);
        if clear && let Some(h) = self.solutions.get(k).and_then(|s| s.clear_height) {
            return (h, false);
        }
        #[cfg(test)]
        {
            assert_ne!(
                self.solutions
                    .get(k)
                    .and_then(|s| s.solved_frame.map(|(n, _)| n)),
                Some(self.frame),
                "paragraph {} solved twice in one layout",
                e.slots[k].id
            );
            self.solves += 1;
        }
        let band = Band::new(origin, left, inner, gap);
        self.scratch.clear();
        let mut flow = Lines::new(
            e,
            &mut self.scratch,
            &mut self.sites,
            e.children(k),
            &mut self.floats,
            band,
            top,
            line_gap,
            align,
        );
        let mut has_floats = false;
        for (i, &owner) in e.children(k).iter().enumerate() {
            flow.sites.insert(owner, Site::default());
            if let Some(side) = e.float_side(owner) {
                has_floats = true;
                flow.sites[owner].frame = flow.add_float(side, box_size(owner));
                continue;
            }
            let Some(source) = e.span_source(owner) else {
                flow.inline_box(i, box_size(owner).outer);
                continue;
            };
            flow.sites.insert(source, Site::default());
            let phrase = Phrase {
                s: e.text(source),
                source,
                owner_index: i as u32,
                run: runs[source],
                pad: insets(e, owner, source),
            };
            if turn::mixes_axes(e, owner, source) {
                flow.turned_span(phrase, text);
            } else {
                flow.span(phrase, text);
            }
        }
        flow.finish_line(flow.words.len());
        let height = flow.bottom - top;
        // Store unturned frames for the same pivots used in drawing and hits.
        // Alignment has already shifted each fragment into its final line.
        let mut first = 0;
        for span in self.scratch.chunk_by(|a, b| a.owner_index == b.owner_index) {
            let owner = e.children(k)[span[0].owner_index as usize];
            let source = span[0].source;
            let ink = span.iter().map(|f| f.bounds).reduce(union).unwrap();
            self.sites[source].frame = ink;
            if source != owner {
                self.sites[owner].frame = turn::owner_box(e, owner, source, ink);
            }
            let end = first + span.len() as u32;
            self.sites[owner].words = first..end;
            first = end;
        }
        let changed = self.fragments(k) != self.scratch;
        let solution = self
            .solutions
            .entry(k)
            .expect("live paragraph")
            .or_default();
        solution.has_floats = has_floats;
        if changed {
            solution.revision += 1;
            self.data.release(solution.span);
            solution.span = self.data.insert(&self.scratch);
        }
        #[cfg(test)]
        {
            solution.solved_frame = Some((self.frame, inner));
        }
        solution.clear_height = (clear && !has_floats).then_some(height);
        (height, true)
    }
}
pub(super) fn union(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}
fn insets(e: &Elements, owner: Key, source: Key) -> [f32; 4] {
    if owner == source {
        [0.; 4]
    } else {
        e.attrs[owner]
            .sizing
            .padding
            .map(|v| scale::pixels(v, e.layout_scale(owner)))
    }
}
#[derive(Clone, Copy)]
struct Phrase<'a> {
    s: &'a str,
    source: Key,
    owner_index: u32,
    run: Run,
    pad: [f32; 4],
}
const EPS: f32 = 0.001;
struct Lines<'a> {
    elements: &'a Elements,
    words: &'a mut Vec<Fragment>,
    sites: &'a mut SecondaryMap<Key, Site>,
    owners: &'a [Key],
    // Disjoint declaration ranges, not artificial words. Align each box
    // once after the line's final height and remaining width are known.
    boxes: std::ops::Range<usize>,
    floats: &'a mut Floats,
    band: Band,
    x: f32,
    y: f32,
    h: f32,
    bottom: f32,
    line_gap: f32,
    line: u32,
    align: Alignment,
    align_items_y: bool,
    start: usize,
    text_right: f32,
    band_right: f32,
    // Keep the pen in the first item's coordinates. A taller item can
    // reach a wider left float lower down; shift the entire line once.
    line_left: Option<f32>,
    shift: f32,
}
impl<'a> Lines<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        elements: &'a Elements,
        words: &'a mut Vec<Fragment>,
        sites: &'a mut SecondaryMap<Key, Site>,
        owners: &'a [Key],
        floats: &'a mut Floats,
        band: Band,
        y: f32,
        line_gap: f32,
        align: Alignment,
    ) -> Self {
        let x = band.limits(floats, y, 1.).0;
        Self {
            start: words.len(),
            line: 0,
            elements,
            words,
            sites,
            owners,
            boxes: 0..0,
            floats,
            band,
            y,
            x,
            h: 0.,
            bottom: y,
            line_gap,
            align,
            align_items_y: false,
            text_right: x,
            band_right: band.right,
            line_left: None,
            shift: 0.,
        }
    }
    fn band(&self, y: f32, height: f32) -> (f32, f32) {
        self.band.limits(self.floats, y, height)
    }
    fn next_bottom(&self, y: f32) -> Option<f32> {
        self.band.next_bottom(self.floats, y)
    }
    fn finish_line(&mut self, end: usize) {
        let dx = self.shift
            + self
                .align
                .offset((self.band_right - self.text_right).max(0.), 0.);
        let line = &mut self.words[self.start..end];
        if self.align_items_y {
            for item in line.chunk_by_mut(|a, b| a.owner_index == b.owner_index) {
                let owner = self.owners[item[0].owner_index as usize];
                let dy = Fragment::offset_y(item, self.elements, owner, self.h);
                for word in item {
                    word.shift(dx, dy);
                }
            }
        } else if dx != 0. {
            for word in line {
                word.shift(dx, 0.);
            }
        }
        for &c in &self.owners[std::mem::take(&mut self.boxes)] {
            if self.elements.float_side(c).is_none() && self.elements.span_source(c).is_none() {
                let f = &mut self.sites[c].frame;
                f.x += dx;
                f.y += self
                    .elements
                    .alignment(c, 1)
                    .offset(self.h, f.height)
                    .max(0.);
            }
        }
        self.start = end;
        self.line_left = None;
        self.shift = 0.;
        self.align_items_y = false;
    }
    fn occupy(&mut self, align_y: Alignment, height: f32, text_right: f32, band_right: f32) {
        self.align_items_y |= align_y != Alignment::Start;
        self.h = self.h.max(height);
        self.bottom = self.bottom.max(coordinate(self.y + height));
        self.text_right = text_right;
        self.band_right = band_right;
    }
    fn newline(&mut self, y: f32, end: usize) {
        self.finish_line(end);
        self.line += 1;
        self.y = coordinate(y);
        self.h = 0.;
        self.x = self.band(self.y, 1.).0;
    }
    fn advance_line(&mut self) {
        self.newline(self.y + self.h + self.line_gap, self.words.len());
    }
    fn inline_box(&mut self, i: usize, [width, height]: [f32; 2]) {
        let right = self.room(self.words.len(), height, true, |_| width);
        let owner = self.owners[i];
        self.sites[owner].frame = Rect {
            x: self.x,
            y: self.y,
            width,
            height,
        };
        if self.boxes.is_empty() {
            self.boxes.start = i;
        }
        self.boxes.end = i + 1;
        self.x = coordinate(self.x + width);
        self.occupy(Alignment::Start, height, self.x, right);
    }
    fn add_float(&mut self, side: Alignment, size: FloatSize) -> Rect {
        if self.h > 0. && self.x > self.band(self.y, 1.).0 + EPS {
            self.advance_line();
        }
        let rect = self.band.place(self.floats, side, self.y, size);
        self.bottom = self.bottom.max(rect.y + rect.height);
        self.x = self.x.max(self.band(self.y, 1.).0);
        rect
    }
    fn available(&self, height: f32) -> (f32, f32, f32) {
        let (left, right) = self.band(self.y, self.h.max(height));
        let origin = self.line_left.unwrap_or(left);
        let shift = left - origin;
        (origin, right - shift, shift)
    }
    fn space(&mut self, w: f32, closing: f32, carry: bool, height: f32) {
        let (l, r, _) = self.available(height);
        self.x = self.x.max(l);
        if self.x > l + EPS && self.x + w + closing > r {
            self.advance_line();
            if !carry {
                return;
            }
        }
        self.x += w;
    }
    // `end` excludes the pending item, whose words may already be shaped in
    // the reserved scratch. Only committed words participate in line alignment.
    fn room(&mut self, end: usize, height: f32, atomic: bool, need: impl Fn(bool) -> f32) -> f32 {
        loop {
            let (left, right, shift) = self.available(height);
            self.x = self.x.max(left);
            let empty = self.line_left.is_none();
            let width = need(empty);
            let empty_band = right - left <= EPS;
            if empty
                && (empty_band || (atomic && !self.band.fits(width, left, right)))
                && let Some(y) = self.next_bottom(self.y)
            {
                self.newline(y, end);
            } else if (self.x > left + EPS || ((atomic || empty_band) && !empty))
                && self.x + width > right
            {
                self.newline(self.y + self.h + self.line_gap, end);
            } else {
                self.line_left = Some(left);
                self.shift = shift;
                return right;
            }
        }
    }
    fn span(
        &mut self,
        Phrase {
            s,
            source,
            owner_index,
            pad: [t, r, b, l],
            run,
        }: Phrase<'_>,
        text: &TextStore,
    ) {
        let owner = self.owners[owner_index as usize];
        let mut chars = s.chars().enumerate().peekable();
        let mut words = std::iter::from_fn(|| {
            let (first, _) = chars.find(|(_, c)| !c.is_whitespace())?;
            while chars.next_if(|(_, c)| !c.is_whitespace()).is_some() {}
            Some(
                first
                    ..chars
                        .peek()
                        .map_or_else(|| text.glyphs.get(&run.span).len(), |(i, _)| *i),
            )
        })
        .peekable();
        let has_words = words.peek().is_some();
        if !has_words && source == owner {
            return;
        }
        let align_y = self.elements.attrs[owner].align[1].unwrap_or_default();
        let leading = has_words && s.starts_with(char::is_whitespace);
        let space = text.space_width(run);
        let height = if has_words { run.metrics.height } else { 0. } + t + b;
        if leading {
            self.space(space, r, true, height);
        }
        let leading_origin = (self.x - space, self.line);
        let mut first = true;
        loop {
            let range = words.next().unwrap_or(0..0);
            let w = text.word_width(run, range.clone());
            let opening = |empty| if first || empty { l } else { 0. };
            let right = self.room(self.words.len(), height, false, |empty| {
                opening(empty) + w + r
            });
            let opening = opening(self.words.len() == self.start && self.boxes.is_empty());
            let x = if first && leading && self.line == leading_origin.1 {
                leading_origin.0
            } else {
                self.x
            };
            self.x += opening;
            self.words.push(Fragment {
                owner_index,
                line: self.line,
                source,
                first: range.start as u16,
                end: range.end as u16,
                baseline: [self.x, self.y + t + run.metrics.ascent],
                width: w,
                bounds: Rect {
                    x,
                    y: self.y,
                    width: self.x + w + r - x,
                    height,
                },
            });
            self.x += w;
            self.occupy(align_y, height, self.x + r, right);
            first = false;
            if words.peek().is_none() {
                break;
            }
            self.space(space, r, false, 0.);
        }
        self.x += r;
        if has_words && s.ends_with(char::is_whitespace) {
            self.space(space, 0., true, 0.);
            if owner != source && self.words.len() > self.start {
                let f = self.words.last_mut().unwrap();
                f.bounds.width = self.x - f.bounds.x;
                self.text_right = self.x;
            }
        }
    }
}
impl Paragraphs {
    pub(super) fn base_bytes<const FUNDED: bool>(keys: u128, owners: u128, words: u128) -> u128 {
        use base_price::{array, pool, secondary};
        secondary::<FUNDED, Solution>(keys)
            + secondary::<FUNDED, Site>(keys)
            + 2 * array::<FUNDED, Rect>(owners)
            + array::<FUNDED, Fragment>(words)
            + pool::<FUNDED, Fragment>(2 * words, owners)
    }
}
