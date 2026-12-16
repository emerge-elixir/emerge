//! Separate own ink from the order below it. Compiling a changed parent may
//! change an edge without copying a sibling's commands, positions or hits.
use super::*;
#[cfg(test)]
mod member_tests;
#[cfg(feature = "bench-diagnostics")]
pub(crate) mod port;
#[cfg(all(test, feature = "bench-diagnostics"))]
pub(in crate::tree) mod scroll_probe;
#[derive(Clone, Copy, PartialEq)]
struct SpanInput {
    paragraph: Attachment,
    revision: u64,
    size: [f32; 2],
}
// An inline continuation depends on its paragraph. An ordinary local can
// instead carry the conservative reach used by the scroll selector. Never
// borrow the writer's mutable Parts while replaying an installed frame.
#[derive(Clone, Copy)]
enum Input {
    Span(SpanInput),
    Ordinary {
        #[cfg(feature = "bench-diagnostics")]
        reach: Option<skia_safe::IRect>,
    },
}
impl Default for Input {
    fn default() -> Self {
        Self::Ordinary {
            #[cfg(feature = "bench-diagnostics")]
            reach: None,
        }
    }
}
impl Input {
    fn span(self) -> Option<SpanInput> {
        match self {
            Self::Span(s) => Some(s),
            Self::Ordinary { .. } => None,
        }
    }
    #[cfg(feature = "bench-diagnostics")]
    fn reach(self) -> Option<skia_safe::IRect> {
        match self {
            Self::Ordinary { reach } => reach,
            _ => None,
        }
    }
}
fn span_input(e: &Elements, l: &Layers, k: Key) -> Option<SpanInput> {
    let h = e.layout_parent(k)?;
    if e.slots[h].shape != Shape::Paragraph || !e.is_span(k) {
        return None;
    }
    let f = l.paint[h].frame;
    Some(SpanInput {
        paragraph: Attachment(h, e.slots[h].attachment),
        revision: l.paragraphs.revision(h),
        size: [f.width, f.height],
    })
}
// A Local is one side, never both. Use the same inline space as a drawing's
// extent for one ordinary hit, without a frozen header, leaf or Vec backing.
#[derive(Default, Clone)]
enum Body {
    #[default]
    Empty,
    Ink(Ref<Drawing>, opacity::Extent),
    Program(Ref<Hits<()>>),
    Listener(PlainListener),
}
#[derive(Clone, Copy, PartialEq)]
struct PlainListener {
    size: [f32; 2],
    id: u64,
    scale: f32,
    actions: Actions,
}
#[derive(Clone, Copy)]
pub(super) struct Member {
    key: Attachment,
    base: [f32; 2],
    site: PlainListener,
}
#[derive(Clone, Copy, Default)]
pub(super) struct MemberOrder {
    pub vertical: bool,
    #[cfg(target_pointer_width = "64")]
    pub keys: bool,
}
// Fit both search separators in the ordinal word on 64-bit hosts. On 32-bit
// keep the existing capture scan rather than growing the funded fork.
#[derive(Clone, Copy)]
pub(super) struct MemberSplit {
    pub top: f32,
    #[cfg(target_pointer_width = "64")]
    pub token: u32,
}
#[cfg(target_pointer_width = "64")]
impl MemberSplit {
    pub(super) fn token(key: Attachment) -> u32 {
        use slotmap::Key as _;
        // A search hint only. Collisions disable the order proof; Member::hit
        // still checks the entire installed attachment including generation.
        key.0.data().as_ffi() as u32
    }
}
impl MemberPages {
    pub(super) fn freeze_rows(
        &self,
        n: usize,
        rows: impl Iterator<Item = Member>,
        shift: f32,
    ) -> (pages::Frozen<Member, MemberSplit>, MemberOrder) {
        // A single page is cheap to scan. Check larger windows during the
        // existing write, not by walking the document or the frozen tree.
        let mut ordered = MemberOrder {
            vertical: n > MEMBER_LEAF,
            #[cfg(target_pointer_width = "64")]
            keys: n > MEMBER_LEAF,
        };
        let mut previous = None;
        let mut older = None;
        #[cfg(target_pointer_width = "64")]
        let mut last_key = None;
        let rows = rows.inspect(|row| {
            #[cfg(target_pointer_width = "64")]
            if ordered.keys {
                let token = MemberSplit::token(row.key);
                ordered.keys = last_key.replace(token).is_none_or(|last| token > last);
            }
            if !ordered.vertical {
                return;
            }
            let y = row.base[1] + shift;
            let h = row.site.size[1];
            // Use the very subtraction used in Member::hit. Even with distinct
            // starts, rounding can make three intervals share an endpoint.
            ordered.vertical = y.is_finite()
                && h.is_finite()
                && h > 0.
                && previous.is_none_or(|(top, height)| y > top && y - top >= height)
                && older.is_none_or(|(top, height)| y - top > height);
            older = previous.replace((y, h));
        });
        let members = self.save_by(n, rows, Member::split);
        (members, ordered)
    }
}
impl Member {
    pub(super) fn split(&self) -> MemberSplit {
        MemberSplit {
            top: self.base[1],
            #[cfg(target_pointer_width = "64")]
            token: MemberSplit::token(self.key),
        }
    }
    // Same local origin, open recording plane and attachment as a scalar Local,
    // without compiling (or caching) the row and its passive children.
    pub(super) fn from_row(e: &Elements, l: &Layers, k: Key) -> Option<Self> {
        let ctx = l.paint[k];
        let frame = Rect {
            x: 0.,
            y: 0.,
            ..ctx.frame
        };
        let site = PaintContext {
            frame,
            clip: Rect::UNBOUNDED,
            ..ctx
        }
        .hit(e, k)?;
        Some(Self {
            key: Attachment(k, site.generation),
            base: [ctx.frame.x, ctx.frame.y],
            site: PlainListener {
                size: [site.rect.width, site.rect.height],
                id: e.slots[k].id,
                scale: site.scale,
                actions: site.actions,
            },
        })
    }
    #[inline]
    pub(super) fn hit(
        self,
        x: f32,
        y: f32,
        mut view: Rect,
        query: HitQuery,
        shift: [f32; 2],
    ) -> Option<(Hit, f32, f32)> {
        let [dx, dy] = [self.base[0] + shift[0], self.base[1] + shift[1]];
        let s = self.site;
        let rect = Rect {
            x: 0.,
            y: 0.,
            width: s.size[0],
            height: s.size[1],
        };
        if let HitQuery::Capture(key) = query {
            view.x -= dx;
            view.y -= dy;
            if key != self.key || !sk(rect).intersects(sk(view)) {
                return None;
            }
        } else if matches!(query, HitQuery::Point(mask) if !s.actions.has(mask))
            || !rect.contains(x - dx, y - dy)
        {
            return None;
        }
        Some((
            Hit {
                key: self.key,
                id: s.id,
                rect,
                origin: [dx, dy],
                scale: s.scale,
                actions: s.actions,
                kind: HitKind::Listener,
                wheel: 0,
                scope: HitScope::default(),
            },
            x,
            y,
        ))
    }
}
impl Body {
    fn hits(pool: &Payloads, h: &Hits, key: Attachment) -> Self {
        match h.items.vec().as_slice() {
            [] => Self::Empty,
            [s] if s.kind == HitKind::Listener
                && s.key == key
                && s.scope == HitScope::default()
                && s.wheel == 0
                && s.origin == [0.; 2]
                && [s.rect.x, s.rect.y] == [0.; 2] =>
            {
                Self::Listener(PlainListener {
                    size: [s.rect.width, s.rect.height],
                    id: s.id,
                    scale: s.scale,
                    actions: s.actions,
                })
            }
            _ => Self::Program(pool.hits(h)),
        }
    }
    fn counts(&self, marker: bool) -> [usize; 3] {
        let m = usize::from(marker);
        match self {
            Self::Ink(d, _) => [d.commands.len() - m, d.ids.len(), 0],
            Self::Program(h) => [0, 0, h.items.len() - m],
            Self::Listener(_) => [0, 0, 1],
            Self::Empty => [0; 3],
        }
    }
    fn same(&self, b: &Self) -> bool {
        match (self, b) {
            (Self::Empty, Self::Empty) => true,
            (Self::Ink(a, _), Self::Ink(b, _)) => a.same(b),
            (Self::Program(a), Self::Program(b)) => a.same(b),
            (Self::Listener(a), Self::Listener(b)) => a == b,
            _ => false,
        }
    }
}
#[derive(Default, Clone)]
pub(in crate::tree) struct Local {
    pub(in crate::tree::paint) key: Option<Attachment>,
    pub(super) stamp: u64,
    // The publication of this complete program, not the port invalidation
    // revision. Zero for open shells that borrow a window or another binding.
    #[cfg(feature = "bench-diagnostics")]
    closed: u32,
    #[cfg(feature = "bench-diagnostics")]
    plain: bool,
    pub(super) origin: [f32; 2],
    body: Body,
    input: Input,
    floats: bool,
    pub(super) floating: bool,
    own: Option<(u64, bool)>,
    order: Root<Local>,
    n: usize,
    counts: [usize; 3],
    pub(super) own_counts: [usize; 3],
    child_bounds: skia_safe::Rect,
    pub(super) marker: bool,
}
impl Local {
    pub(super) fn member(&self) -> Option<Member> {
        match self.body {
            Body::Listener(site) => Some(Member {
                key: self.key?,
                base: self.origin,
                site,
            }),
            Body::Empty => None,
            _ => unreachable!("not an admitted scalar row"),
        }
    }
    #[cfg(any(test, feature = "bench-diagnostics"))]
    pub(in crate::tree::paint) fn hit_counter_bytes(&self) -> usize {
        size_of_val(&self.counts[2]) + size_of_val(&self.own_counts[2])
    }
    #[cfg(test)]
    pub(in crate::tree) fn own_hit_entries(&self) -> usize {
        self.body.counts(false)[2]
    }
    pub(super) fn same_program(&self, b: &Self) -> bool {
        fn same<T>(a: &Option<Ref<T>>, b: &Option<Ref<T>>) -> bool {
            match (a, b) {
                (Some(a), Some(b)) => a.same(b),
                (None, None) => true,
                _ => false,
            }
        }
        self.key == b.key
            && self.origin == b.origin
            && self.input.span() == b.input.span()
            && self.n == b.n
            && self.floats == b.floats
            && self.marker == b.marker
            && same(&self.order, &b.order)
            && self.body.same(&b.body)
    }
    pub(in crate::tree::paint) fn hit(
        &self,
        x: f32,
        y: f32,
        clip: Rect,
        query: HitQuery,
        shift: [f32; 2],
    ) -> Option<(Hit, f32, f32)> {
        self.hit_with(x, y, clip, query, shift, self.children())
    }
    pub(super) fn draw(
        &self,
        canvas: &skia_safe::Canvas,
        glyphs: &mut impl FnMut(&skia_safe::Canvas, GlyphPaintRun, &Paint) -> Result<(), String>,
        replay: Replay<'_>,
    ) -> Result<(), String> {
        self.draw_with(canvas, glyphs, replay.with_children(self.children()))
    }
    pub(in crate::tree::paint) fn valid(&self, e: &Elements, l: &Layers, k: Key, s: usize) -> bool {
        self.key == Some(Attachment(k, e.slots[k].attachment))
            && self.stamp == l.parts.at(k).side(s).port.revision
            && self.input.span() == span_input(e, l, k)
    }
    pub(in crate::tree::paint) fn placed_bounds(&self) -> skia_safe::Rect {
        let Body::Ink(draw, extent) = &self.body else {
            return Default::default();
        };
        let local = extent.resolved(draw, self.child_bounds);
        let placed = local.with_offset((self.origin[0], self.origin[1]));
        if !placed.is_finite() || (!local.is_empty() && placed.is_empty()) {
            sk(Rect::UNBOUNDED)
        } else {
            placed
        }
    }
    pub(in crate::tree::paint) fn counts(&self) -> [usize; 3] {
        self.counts
    }
    pub(in crate::tree::paint) fn retire(&mut self, epoch: u64, marker: bool) {
        self.key = None;
        self.order = None;
        if self
            .own
            .is_none_or(|(s, split)| s != epoch || !split || self.marker != marker)
        {
            self.own = None;
            self.body = Body::Empty;
        }
    }
    fn children(&self) -> Children<'_> {
        Children {
            root: self.order.as_deref(),
            bounds: self.child_bounds,
            n: self.n,
            selection: None,
            slice: None,
            floats: self.floats,
        }
    }
    pub(super) fn draw_with(
        &self,
        canvas: &skia_safe::Canvas,
        glyphs: &mut impl FnMut(&skia_safe::Canvas, GlyphPaintRun, &Paint) -> Result<(), String>,
        replay: Replay<'_>,
    ) -> Result<(), String> {
        if let Body::Ink(d, _) = &self.body {
            let _save = skia_safe::AutoCanvasRestore::guard(canvas, true);
            canvas.translate((self.origin[0], self.origin[1]));
            replay_inner(canvas, d, replay.translated(self.origin), glyphs)?;
        }
        Ok(())
    }
    pub(super) fn hit_with(
        &self,
        x: f32,
        y: f32,
        mut view: Rect,
        query: HitQuery,
        shift: [f32; 2],
        children: Children<'_>,
    ) -> Option<(Hit, f32, f32)> {
        let Body::Program(hits) = &self.body else {
            return self.member()?.hit(x, y, view, query, shift);
        };
        let (dx, dy) = (self.origin[0] + shift[0], self.origin[1] + shift[1]);
        view.x -= dx;
        view.y -= dy;
        let screen = (x, y);
        let (x, y) = (x - dx, y - dy);
        hits.items.iter().rev().find_map(|h| {
            if !query.accepts(h) {
                return None;
            }
            let (x, y) = if let HitQuery::Capture(key) = query {
                if h.kind != HitKind::Children && (h.key != key || !h.actions.any()) {
                    return None;
                }
                let plane = hits.planes.get(h.scope.plane);
                let rect = plane.map_or(sk(h.rect), |p| p.bounds(sk(h.rect)));
                if !rect.intersects(sk(view)) {
                    return None;
                }
                let p = plane.map_or(Some((x, y).into()), |p| {
                    Some(p.matrix.invert()?.map_point((x, y)))
                })?;
                (p.x, p.y)
            } else {
                let (x, y, stop) = hits.planes.point(
                    h.scope.plane,
                    &hits.clips,
                    h.scope.before,
                    x,
                    y,
                    &Tables::EMPTY,
                )?;
                if !(h.rect.contains(x, y) && hits.clips.contains(h.scope.mask, stop, x, y)) {
                    return None;
                }
                (x, y)
            };
            if h.kind == HitKind::Children {
                let r = hits.planes.get(h.scope.plane).map_or(Some(view), |p| {
                    let r = p.matrix.invert()?.map_rect(sk(view)).0;
                    Some(Rect {
                        x: r.left,
                        y: r.top,
                        width: r.width(),
                        height: r.height(),
                    })
                })?;
                let r = r.intersection(h.rect)?;
                if h.scope.plane == 0 {
                    children.hit(
                        screen.0,
                        screen.1,
                        Rect {
                            x: r.x + dx,
                            y: r.y + dy,
                            ..r
                        },
                        query,
                        [dx, dy],
                    )
                } else {
                    children.hit(x, y, r, query, [0.; 2])
                }
            } else if h.scope.plane == 0 {
                // Keep the original sample through translation-only edges. The
                // public local coordinate subtracts the f32 placed origin in f64.
                let mut h = *h;
                h.origin[0] += dx;
                h.origin[1] += dy;
                Some((h, screen.0, screen.1))
            } else {
                Some((*h, x, y))
            }
        })
    }
}
#[derive(Clone, Copy)]
pub(in crate::tree::paint) struct Children<'a> {
    pub(in crate::tree::paint) bounds: skia_safe::Rect,
    pub(super) root: Option<&'a Node<Local>>,
    pub(super) n: usize,
    pub(super) selection: Option<&'a Selection>,
    pub(super) floats: bool,
    pub(super) slice: Option<Segment>,
}
impl<'a> Children<'a> {
    fn find<R>(self, rev: bool, mut f: impl FnMut(&'a Local) -> Option<R>) -> Option<R> {
        let mut pass = |floats: bool| {
            let mut walk = |r: &Range<usize>| {
                let r = self.slice.map_or(r.clone(), |s| {
                    r.start.max(s.first as usize)..r.end.min(s.end as usize)
                });
                visit(self.root, 0, self.n, &r, rev, &mut |row| {
                    if self
                        .slice
                        .is_none_or(|s| s.floating.is_none_or(|v| v == row.floating))
                        && (!self.floats || row.floating == floats)
                    {
                        f(row)
                    } else {
                        None
                    }
                })
            };
            match self.selection {
                None => walk(&(0..self.n)),
                Some(s) if rev => s.within(self.slice).rev().find_map(walk),
                Some(s) => s.within(self.slice).find_map(walk),
            }
        };
        pass(!rev).or_else(|| if self.floats { pass(rev) } else { None })
    }
    pub(super) fn draw(
        self,
        canvas: &skia_safe::Canvas,
        glyphs: &mut impl FnMut(&skia_safe::Canvas, GlyphPaintRun, &Paint) -> Result<(), String>,
        replay: Replay<'_>,
    ) -> Result<(), String> {
        #[cfg(feature = "bench-diagnostics")]
        let observer = replay.observer().and_then(|trace| {
            layer_probe::visible::View::at(canvas, replay.limit).map(|view| (trace, view))
        });
        #[cfg(all(test, feature = "bench-diagnostics"))]
        if self.selection.is_some()
            && let Some(probe) = replay.scroll
        {
            return probe.draw(self, canvas, glyphs, replay);
        }
        self.find(false, |r| {
            #[cfg(feature = "bench-diagnostics")]
            let replay = if r.closed != 0
                && let Some((trace, view)) = &observer
                && let Body::Ink(d, extent) = &r.body
            {
                let selected = trace.borrow_mut().observe(
                    view,
                    replay.selected,
                    layer_probe::visible::Program {
                        attachment: r.key.expect("sealed local"),
                        offset: r.origin,
                        version: r.closed,
                        own: r.own.expect("recorded ink").0,
                        bounds: extent.resolved(d, r.child_bounds),
                        counts: r.counts,
                    },
                );
                replay.covered(selected)
            } else {
                replay
            };
            r.draw_with(canvas, glyphs, replay.with_children(r.children()))
                .err()
        })
        .map_or(Ok(()), Err)
    }
    pub(in crate::tree::paint) fn hit(
        self,
        x: f32,
        y: f32,
        view: Rect,
        query: HitQuery,
        shift: [f32; 2],
    ) -> Option<(Hit, f32, f32)> {
        self.find(true, |r| r.hit_with(x, y, view, query, shift, r.children()))
    }
}
// In a bounded draw window, the immutable order is the owner, not a second
// per-key mutable cache. Do not change projection geometry, hits or routes.
pub(super) fn recorded(l: &mut Layers, k: Key, side: usize, window_draw: bool) -> Local {
    if side == 0 && window_draw {
        std::mem::take(&mut l.projected[k].drawing)
    } else {
        l.saved(k, side).expect("recorded child").clone()
    }
}
fn order(
    kids: &[Key],
    l: &mut Layers,
    side: usize,
    window_draw: bool,
    origin: [f32; 2],
    stock: &Stock<Node<Local>>,
    #[cfg(feature = "bench-diagnostics")] plain: &mut bool,
) -> (Root<Local>, [usize; 3], skia_safe::Rect) {
    if kids.is_empty() {
        return (None, [0; 3], Default::default());
    }
    let mid = kids.len() / 2;
    let k = kids[mid];
    let mut row = recorded(l, k, side, window_draw);
    row.origin[0] -= origin[0];
    row.origin[1] -= origin[1];
    #[cfg(feature = "bench-diagnostics")]
    {
        *plain &= row.plain || row.counts[0] == 0;
    }
    let (a, left, mut bounds) = order(
        &kids[..mid],
        l,
        side,
        window_draw,
        origin,
        stock,
        #[cfg(feature = "bench-diagnostics")]
        plain,
    );
    let (b, right, other) = order(
        &kids[mid + 1..],
        l,
        side,
        window_draw,
        origin,
        stock,
        #[cfg(feature = "bench-diagnostics")]
        plain,
    );
    bounds.join(row.placed_bounds());
    bounds.join(other);
    let counts = std::array::from_fn(|i| left[i] + row.counts[i] + right[i]);
    let root = (counts != [0; 3]).then(|| {
        stock.issue(|v| {
            v.children = [a, b];
            v.value = Some(row);
        })
    });
    (root, counts, bounds)
}
impl Cache {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shell(
        &mut self,
        out: &mut Output,
        e: &Elements,
        l: &mut Layers,
        k: Key,
        s: usize,
        split: bool,
        row: &mut Local,
        geometry: &mut Option<Outputs>,
    ) {
        let p = l.parts.at(k);
        let key = Attachment(k, e.slots[k].attachment);
        let f = l.paint[k].frame;
        let own = Some((
            if split {
                p.side(s).own_epoch
            } else {
                p.side(s).port.revision
            },
            split,
        ));
        let span = span_input(e, l, k);
        let origin = span.map_or(f, |s| l.paint[s.paragraph.0].frame);
        if row.own != own
            || row.input.span() != span
            || (row.marker != p.calls_children(s) && split)
        {
            if let Some(outputs) = geometry.take() {
                out.inline_base = span.map(|input| {
                    let h = input.paragraph.0;
                    (
                        inline::Span::at(l, h, k),
                        l.inline_record_geometry(e, k, h, outputs),
                    )
                });
                if span.is_none() {
                    l.record_geometry(e, k, [f.x, f.y], None, !split, outputs);
                }
            }
            out.fits.recording = Some(k);
            out.partition = split.then_some(k);
            out.marker = false;
            if s == 0 {
                out.draw.build.clear();
                out.index.begin(true);
                out.pack(e, Some(k), l, s);
                // Complete local bounds, not the layer surface for this scroll sample.
                row.body = self
                    .payloads
                    .drawing(&out.draw.build)
                    .map_or(Body::Empty, |d| {
                        Body::Ink(d, out.draw.build.extent(0..out.draw.build.commands.len()).1)
                    });
            } else {
                out.hits.build.clear();
                out.pack(e, Some(k), l, s);
                row.body = Body::hits(&self.payloads, &out.hits.build, key);
            }
            row.marker = out.marker;
            row.own = own;
            row.own_counts = row.body.counts(row.marker);
            #[cfg(test)]
            {
                self.recorded[s] += 1;
            }
        }
        row.key = Some(key);
        row.stamp = p.side(s).port.revision;
        row.input = span.map(Input::Span).unwrap_or_default();
        row.origin = [origin.x, origin.y];
        row.floats = l.paragraphs.has_floats(k);
        row.floating = e.float_side(k).is_some();
    }
    pub(super) fn record(
        &mut self,
        out: &mut Output,
        e: &Elements,
        l: &mut Layers,
        root: Key,
        missing: [bool; 2],
        window_draw: bool,
    ) {
        self.work.push((root, missing, false));
        while let Some((k, requested, leave)) = self.work.pop() {
            let p = l.parts.at(k);
            let kids = e.children(k);
            // Only the immediate host can lend the bitmap its media mask.
            let grouped = span_input(e, l, k).is_some()
                || e.order(k).tags.contains(&Slot::Behind)
                || (p.media_subtree && kids.iter().any(|&c| e.slots[c].shape == Shape::Image));
            let split = !kids.is_empty() && !grouped;
            let needed = std::array::from_fn(|s| requested[s] && !l.valid_local(e, k, s));
            if needed == [false; 2] {
                continue;
            }
            if !leave && split {
                self.work.push((k, needed, true));
                self.work
                    .extend(kids.iter().rev().map(|&c| (c, needed, false)));
                continue;
            }
            let f = l.paint[k].frame;
            let origin = [f.x, f.y];
            let mut geometry = Outputs::changed(needed[0], needed[1]);
            for (s, need) in needed.into_iter().enumerate() {
                if !need {
                    continue;
                }
                let mut row = if s == 0 {
                    std::mem::take(&mut l.projected[k].drawing)
                } else {
                    l.hit_locals.remove(k).unwrap_or_default()
                };
                self.shell(out, e, l, k, s, split, &mut row, &mut geometry);
                row.n = if split { kids.len() } else { 0 };
                #[cfg(feature = "bench-diagnostics")]
                let mut children_plain = true;
                #[cfg(feature = "bench-diagnostics")]
                let plain = &mut children_plain;
                let (root, counts, bounds) = if split {
                    order(
                        kids,
                        l,
                        s,
                        window_draw,
                        origin,
                        &self.nodes,
                        #[cfg(feature = "bench-diagnostics")]
                        plain,
                    )
                } else {
                    (None, [0; 3], Default::default())
                };
                row.child_bounds = bounds;
                row.order = root;
                row.counts = row.own_counts;
                if row.marker {
                    for (n, c) in row.counts.iter_mut().zip(counts) {
                        *n += c;
                    }
                }
                if s == 0 {
                    #[cfg(feature = "bench-diagnostics")]
                    {
                        // Fresh ticket even when own ink survived but the child
                        // order was replaced. Copies in the frozen order keep it.
                        row.plain = children_plain && port::plain(&row.body);
                        if let Input::Ordinary { reach } = &mut row.input {
                            *reach = port::coverage(p.reach(), row.counts[0]);
                        }
                        row.closed = if p.separate_body
                            && !p.coupled
                            && !p.defer_clips
                            && !p.media_subtree
                        {
                            out.probe.issue()
                        } else {
                            0
                        };
                    }
                    l.projected[k].drawing = row;
                } else {
                    l.hit_locals.insert(k, row);
                }
            }
        }
        out.partition = None;
        out.inline_base = None;
    }
}
