//! Local drawing/hit programs, and their immutable child order. Recording
//! uses exactly the same shape and inline emitters as the surrounding frame.
//! A sealed program owns its resources; no layout slot is a rendering input.
use super::*;
use pages::{GlyphBank, GlyphWidth, Pages, Ref, Stock};
mod admission;
mod materials;
mod selection;
pub(in crate::tree) use admission::{DrawRoom, Sites, charge, checked_charge};
pub(super) use materials::{Swatch, Swatches};
use selection::Selection;

#[derive(Default)]
struct Payloads {
    op: Pages<(Scope, Command), 4>,
    id: GlyphBank<u16>,
    point: GlyphBank<Point>,
    hit: Pages<Hit, 4>,
    clip: Pages<(Rounded, Mask), 4>,
    plane: Pages<Plane, 2>,
    styles: Pages<Ref<Swatch>, 4>,
    drawings: Stock<Drawing>,
    targets: Stock<Hits<()>>,
}
impl Payloads {
    fn reserve(
        &mut self,
        n: usize,
        d: [usize; 8],
        h: [usize; 4],
        v: usize,
        b: Budget,
    ) -> Result<(), String> {
        self.hit.reserve(n, h[0], v, b)?;
        self.clip.reserve(2 * n, d[3] + h[1], v, b)?;
        self.plane.reserve(2 * n, d[6] + h[2], v, b)?;
        if d[4] != 0 {
            self.styles.reserve(n, n + d[4], v, b)?;
        }
        self.targets.reserve(b.capacity(n.min(h[0]) * v))
    }
    fn drawing(&self, d: &Drawing) -> Option<Ref<Drawing>> {
        (!d.commands.is_empty()).then(|| {
            self.drawings.issue(|p| {
                debug_assert!(d.shadow_guards.is_empty());
                p.commands = self.op.freeze(&d.commands);
                p.ids = self.id.freeze(&d.ids);
                p.positions = self.point.freeze(&d.positions);
                p.clips.0 = self.clip.freeze(&d.clips.0);
                p.planes.0 = self.plane.freeze(&d.planes.0);
                p.materials.shared = self.styles.freeze(&d.materials.shared);
            })
        })
    }
    fn hits(&self, h: &Hits) -> Ref<Hits<()>> {
        self.targets.issue(|p| {
            debug_assert!(h.extra.scrolls.is_empty() && h.extra.covered.is_empty());
            p.items = self.hit.freeze(&h.items);
            p.clips.0 = self.clip.freeze(&h.clips.0);
            p.planes.0 = self.plane.freeze(&h.planes.0);
        })
    }
}

// An immutable midpoint tree of recorded ordinals. No array of this frame's
// visible handles. First exposure or an edit replaces just the search path.
#[derive(Clone, Default)]
struct Node<T: Clone> {
    children: [Option<Ref<Node<T>>>; 2],
    value: Option<T>,
}
type Root<T> = Option<Ref<Node<T>>>;
fn get<T: Clone>(mut node: Option<&Node<T>>, mut n: usize, mut i: usize) -> Option<&T> {
    while let Some(a) = node {
        let m = n / 2;
        if m == i {
            return a.value.as_ref();
        };
        let right = i > m;
        node = a.children[usize::from(right)].as_deref();
        if right {
            i -= m + 1;
            n -= m + 1;
        } else {
            n = m;
        }
    }
    None
}
fn set<T: Clone + Default>(
    stock: &Stock<Node<T>>,
    node: &mut Root<T>,
    n: usize,
    i: usize,
    value: T,
) {
    debug_assert!(i < n);
    let mut a = node.as_deref().cloned().unwrap_or_default();
    let m = n / 2;
    if i == m {
        a.value = Some(value);
    } else if i < m {
        set(stock, &mut a.children[0], m, i, value);
    } else {
        set(stock, &mut a.children[1], n - m - 1, i - m - 1, value);
    }
    *node = Some(stock.put(a));
}
// Path-copy only the boundaries of a departing ordinal run. Whole hidden
// branches lose their mutable-root reference in one step; old scenes still
// own their immutable versions. Do not leave a tree of empty Local values.
fn prune<T: Clone>(
    stock: &Stock<Node<T>>,
    node: &mut Root<T>,
    lo: usize,
    hi: usize,
    gone: &Range<usize>,
) {
    if node.is_none() || gone.start >= hi || gone.end <= lo {
        return;
    }
    if gone.start <= lo && hi <= gone.end {
        *node = None;
        return;
    }
    let mut a = node.as_deref().unwrap().clone();
    let mid = lo + (hi - lo) / 2;
    if gone.contains(&mid) {
        a.value = None;
    }
    prune(stock, &mut a.children[0], lo, mid, gone);
    prune(stock, &mut a.children[1], mid + 1, hi, gone);
    *node = (a.value.is_some() || a.children.iter().any(Option::is_some)).then(|| stock.put(a));
}
fn visit<'a, T: Clone, R>(
    node: Option<&'a Node<T>>,
    lo: usize,
    hi: usize,
    range: &Range<usize>,
    rev: bool,
    f: &mut impl FnMut(&'a T) -> Option<R>,
) -> Option<R> {
    if lo >= hi || range.start >= hi || range.end <= lo {
        return None;
    };
    let a = node?;
    let mid = lo + (hi - lo) / 2;
    let branch = |right: bool, f: &mut _| {
        let (l, h) = if right { (mid + 1, hi) } else { (lo, mid) };
        visit(
            a.children[usize::from(right)].as_deref(),
            l,
            h,
            range,
            rev,
            f,
        )
    };
    branch(rev, f)
        .or_else(|| {
            if range.contains(&mid) {
                a.value.as_ref().and_then(&mut *f)
            } else {
                None
            }
        })
        .or_else(|| branch(!rev, f))
}
mod local;
#[cfg(feature = "bench-diagnostics")]
pub(crate) use local::port;
#[cfg(all(test, feature = "bench-diagnostics"))]
pub(in crate::tree) use local::scroll_probe;
mod replay;
use local::{Member, MemberOrder, MemberSplit, recorded};
const MEMBER_LEAF: usize = 32;
#[cfg(test)]
thread_local! {
    pub(in crate::tree) static MEMBER_WRITES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
type MemberPages = Pages<Member, MEMBER_LEAF, MemberSplit>;
pub(in crate::tree) fn member_credits(members: usize, readers: usize, b: Budget) -> u128 {
    MemberPages::charge(1, members as u128, readers as u128 + 4, b)
}
pub(super) use local::Children;
pub(in crate::tree) use local::Local;
pub(super) use replay::Replay;
#[derive(Default, Clone)]
pub(in crate::tree) struct Window {
    pub key: Option<Key>,
    pub(in crate::tree) banded: bool,
    window_draw: bool,
    counted: bool, // in a sealed side: its ordinary order is reachable
    host: Option<Key>,
    floats: bool,
    shell: [Local; 2],
    pub view: scroll::View,
    root: [Root<Local>; 2],
    members: Option<pages::Frozen<Member, MemberSplit>>,
    ordered_members: MemberOrder,
    member_interval: Range<usize>,
    draw_interval: Range<usize>,
    n: usize,
    ranges: [Selection; 2],
    clip: Rect,
    shift: [f32; 2],
    counts: [usize; 3],
    rows: [usize; 3],
    revision: [u64; 2],
    stamp: Option<([u64; 2], u64, bool)>,
    stationary: Option<([u64; 2], Rect)>,
}
impl Window {
    #[cfg(test)]
    pub(in crate::tree) fn seeks_rows(&self) -> bool {
        self.members.is_some() && self.ordered_members.vertical
    }
    pub(in crate::tree) fn hosts(&self, k: Key) -> bool {
        self.host == Some(k)
    }
    pub(in crate::tree) fn same_selection(&self, host: Key, sequence: u64) -> bool {
        self.host == Some(host) && self.stamp.is_some_and(|s| s.1 == sequence)
    }
    pub(in crate::tree) fn selects(&self, i: usize) -> bool {
        self.ranges.iter().any(|r| r.contains(i))
    }
    pub(in crate::tree) fn stationary(&mut self, revision: [u64; 2], frame: Rect) -> bool {
        let next = Some((revision, frame));
        let same = self.stationary == next;
        self.stationary = next;
        same
    }
    pub(in crate::tree::paint) fn segment(&self, side: usize, slice: Segment) -> Children<'_> {
        Children {
            slice: Some(slice),
            floats: false,
            ..self.children(side)
        }
    }
    #[cfg(test)]
    pub(in crate::tree) fn shares_order(&self, b: &Self, side: usize) -> bool {
        self.root[side]
            .as_ref()
            .zip(b.root[side].as_ref())
            .is_some_and(|(x, y)| x.same(y))
    }
    fn same_version(&self, b: &Self, s: usize) -> bool {
        self.same(b, s)
            && match (&self.root[s], &b.root[s]) {
                (None, None) => true,
                (Some(l), Some(r)) => l.same(r),
                _ => false,
            }
    }
    fn same(&self, b: &Self, side: usize) -> bool {
        self.key == b.key
            && self.banded == b.banded
            && self.revision[side] == b.revision[side]
            && self.clip == b.clip
            && self.shift == b.shift
            && (if side == 1 {
                self.view == b.view
            } else {
                self.view.offset() == b.view.offset()
                    && self.view.policy == b.view.policy
                    && self.view.activity == b.view.activity
                    && self.view.scale == b.view.scale
                    && self.view.axes.map(|p| p.pos) == b.view.axes.map(|p| p.pos)
                    && self.view.hover == b.view.hover
                    && self.view.range == b.view.range
            })
    }
    pub(super) fn draw(
        &self,
        canvas: &skia_safe::Canvas,
        glyphs: &mut impl FnMut(&skia_safe::Canvas, GlyphPaintRun, &Paint) -> Result<(), String>,
        replay: Replay<'_>,
    ) -> Result<(), String> {
        let _restore = skia_safe::AutoCanvasRestore::guard(canvas, true);
        canvas.translate((self.shift[0], self.shift[1]));
        let replay = replay.translated(self.shift);
        if self.host == self.key {
            self.children(0).draw(canvas, glyphs, replay)
        } else {
            self.shell[0].draw_with(canvas, glyphs, replay.with_children(self.children(0)))
        }
    }
    pub(super) fn hit(
        &self,
        x: f32,
        y: f32,
        query: HitQuery,
        outer: [f32; 2],
    ) -> Option<(Hit, f32, f32)> {
        let clip = Rect {
            x: self.clip.x + outer[0],
            y: self.clip.y + outer[1],
            ..self.clip
        };
        let shift = [outer[0] + self.shift[0], outer[1] + self.shift[1]];
        if matches!(query, HitQuery::Point(_)) && !clip.contains(x, y) {
            return None;
        }
        if let Some(rows) = &self.members {
            let test = |row: &Member| row.hit(x, y, clip, query, shift);
            return match query {
                HitQuery::Point(_) if self.ordered_members.vertical && outer[1] == 0. => {
                    rows.seek_pair(Member::split, |s| s.top + shift[1] <= y, test)
                }
                #[cfg(target_pointer_width = "64")]
                HitQuery::Capture(key) if self.ordered_members.keys => {
                    let token = MemberSplit::token(key);
                    rows.seek_pair(Member::split, |s| s.token <= token, test)
                }
                _ => rows.rfind(test),
            };
        }
        if self.host == self.key {
            self.children(1).hit(x, y, clip, query, shift)
        } else {
            self.shell[1].hit_with(x, y, clip, query, shift, self.children(1))
        }
    }
    fn children(&self, s: usize) -> Children<'_> {
        Children {
            root: self.root[s].as_deref(),
            bounds: sk(Rect::UNBOUNDED),
            n: self.n,
            selection: Some(&self.ranges[s]),
            slice: None,
            floats: self.floats,
        }
    }
}
mod bindings;
pub(super) use bindings::{Bindings, Tables};
#[derive(Default)]
pub(super) struct Cache {
    payloads: Payloads,
    nodes: Stock<Node<Local>>,
    pub maps: Bindings,
    #[cfg(test)]
    pub recorded: [usize; 2],
    #[cfg(test)]
    keep_whole: bool,
    #[cfg(test)]
    pub ordinals: usize,
    scratch: Drawing,
    targets: Hits,
    members: MemberPages,
    pub(super) member_capacity: usize,
    pub(super) funded_members: usize,
    pub(super) fixed_charge: usize,
    pub(super) drawing: DrawDemand,
    pub(super) funded_draw: DrawDemand,
    // Once an exhaustive workspace has warm per-key programs, keep paying
    // for them. Live admission replaces the workspace on a policy transition.
    pub(super) exhaustive_draw: bool,
    generation: u64,
    intervals: Pages<Range<usize>, 8>,
    runs: Vec<Range<usize>>,
    changes: [Vec<Range<usize>>; 2],
    work: Vec<(Key, [bool; 2], bool)>,
}
#[cfg(any(test, feature = "bench-diagnostics"))]
impl Output {
    pub(in crate::tree) fn listener_banks(&self) -> [usize; 4] {
        let bytes = |h: &Hits| {
            let [items, clips, planes, views] = h.capacities();
            // HashMap::capacity is a lower bound on allocated buckets. The
            // HitFrame's Arc is just another reference to this same reader.
            size_of::<Hits>()
                + items * size_of::<Hit>()
                + clips * size_of::<(Rounded, Mask)>()
                + planes * size_of::<Plane>()
                + views * size_of::<(Attachment, ScrollHit)>()
        };
        let c = &self.local;
        [
            self.hits.backing_floor(bytes),
            bytes(&c.targets),
            c.members.payload_floor(),
            c.work.capacity() * size_of::<bool>()
                + c.changes[1].capacity() * size_of::<Range<usize>>(),
        ]
    }
}
// Separate from the listener gate. Sample only in the opt-in installed-wire
// diagnostic: counting unused payload is not part of frame construction.
#[cfg(test)]
impl Output {
    pub(in crate::tree) fn retain_all_drawings(&mut self) {
        self.local.exhaustive_draw = true;
        self.local.keep_whole = true;
    }
    pub(in crate::tree) fn draw_headers(&self) -> (usize, usize) {
        self.local.payloads.drawings.usage()
    }
    pub(in crate::tree) fn draw_demand(&self) -> DrawDemand {
        self.local.drawing
    }
    pub(in crate::tree) fn profile_recording_banks(&self) {
        eprintln!(
            "funded draw banks: {:?}; flat draw capacities: {:?}; compiler {:?}",
            self.local.drawing,
            self.draw.build.capacities(),
            self.local.scratch.capacities()
        );
        let c = &self.local;
        let p = &c.payloads;
        for (name, pages, peak) in [
            ("draw commands", p.op.usage(), p.op.high_water()),
            ("glyph IDs", p.id.usage(), p.id.high_water()),
            ("glyph points", p.point.usage(), p.point.high_water()),
            ("clip masks", p.clip.usage(), p.clip.high_water()),
            ("planes", p.plane.usage(), p.plane.high_water()),
            ("styles", p.styles.usage(), p.styles.high_water()),
            (
                "selected intervals",
                c.intervals.usage(),
                c.intervals.high_water(),
            ),
        ] {
            eprintln!("{name}: {pages:?} (issued, reserved) leaves/forks; {peak:?} peak issued");
        }
        eprintln!(
            "idle leaf payload bytes commands/IDs/points: {:?}",
            [
                p.op.free_leaf_payload_bytes(),
                p.id.free_leaf_payload_bytes(),
                p.point.free_leaf_payload_bytes()
            ]
        );
        for (name, (used, cap), peak, stride) in [
            (
                "drawing headers",
                p.drawings.usage(),
                p.drawings.high_water(),
                size_of::<Drawing>(),
            ),
            (
                "ordinal nodes",
                c.nodes.usage(),
                c.nodes.high_water(),
                size_of::<Node<Local>>(),
            ),
        ] {
            eprintln!(
                "{name}: {used}/{cap} issued ({peak} peak), {} object bytes (excludes Arc and allocator overhead)",
                cap * stride
            );
        }
    }
}
#[cfg(test)]
impl Cache {
    pub(in crate::tree) fn ledger(&self, flat: Vec<[usize; 4]>) -> HitLedger {
        HitLedger {
            flat,
            compiler: self.targets.capacities(),
            headers: self.payloads.targets.usage(),
            hits: self.payloads.hit.usage(),
            members: self.members.usage(),
            free_member_bytes: self.members.free_leaf_payload_bytes(),
            shared_order: self.nodes.usage(),
        }
    }
}
impl Cache {
    pub(super) fn set_workspace_banks(&mut self, room: DrawRoom) {
        debug_assert_eq!(self.funded_draw, DrawDemand::default());
        self.payloads.id = GlyphBank::new(room.ids);
        self.payloads.point = GlyphBank::new(room.positions);
    }
    pub(super) fn room(&self, demand: DrawDemand) -> DrawRoom {
        DrawRoom {
            demand,
            ids: self.payloads.id.width(),
            positions: self.payloads.point.width(),
        }
    }
    pub fn reserve(
        &mut self,
        sites: Sites,
        (demand, drawing): (HitDemand, DrawDemand),
        d: [usize; 8],
        h: [usize; 4],
        readers: usize,
        b: Budget,
    ) -> Result<(), String> {
        let n = sites.owners;
        self.maps.reserve(sites, readers, b)?;
        self.members.reserve(1, demand.members, readers + 4, b)?;
        self.member_capacity = self.member_capacity.max(demand.members);
        self.funded_members = self.funded_members.max(self.member_capacity);
        for v in [&mut self.runs, &mut self.changes[0]] {
            pool::reserve(v, b.capacity(n.div_ceil(2) + 1))?;
        }
        if demand.ordinals != 0 {
            pool::reserve(&mut self.changes[1], b.capacity(n.div_ceil(2) + 1))?;
        }
        let mut scratch = d;
        scratch[..3].fill(0);
        scratch[4] = 0;
        scratch[5] = 0;
        self.scratch.reserve(scratch)?;
        pool::reserve(self.scratch.materials.shared.edit(), d[4])?;
        let mut h = h;
        h[0] = b.capacity(demand.scratch);
        self.targets.reserve(h)?;
        h[0] = demand.frozen;
        self.payloads.reserve(n, d, h, readers + 2, b)?;
        pool::reserve(&mut self.work, b.capacity(n + 1))?;
        self.grow_draw(drawing, readers, b)
    }
    pub(super) fn grow_draw(
        &mut self,
        drawing: DrawDemand,
        readers: usize,
        b: Budget,
    ) -> Result<(), String> {
        let v = readers + 2;
        let n = drawing.records;
        let p = &mut self.payloads;
        let [programs, runs] = drawing.intervals;
        self.intervals.reserve(programs, runs, v, b)?;
        let s = drawing.compiler;
        self.scratch
            .reserve([s.commands, s.ids, s.positions, 0, 0, 0, 0, 0])?;
        p.op.reserve(n, drawing.saved.commands, v, b)?;
        p.id.reserve(n, drawing.saved.ids, v, b)?;
        p.point.reserve(n, drawing.saved.positions, v, b)?;
        p.drawings.reserve(b.capacity(n * v))?;
        self.nodes.reserve(b.capacity((v + 1) * drawing.nodes))?;
        self.drawing = drawing;
        Ok(())
    }
    pub(super) fn grow_members(
        &mut self,
        n: usize,
        readers: usize,
        b: Budget,
    ) -> Result<(), String> {
        self.members.reserve(1, n, readers + 4, b)?;
        self.member_capacity = n;
        Ok(())
    }
    // Compile into reserved local scratch using the ordinary emitters. The
    // shell builders (possibly waiting for a fit) keep their exact contents.
    fn swap_builders(&mut self, out: &mut Output, enter: bool) {
        out.packing_local = enter;
        out.fits.recording = None;
        std::mem::swap(&mut out.draw.build, &mut self.scratch);
        std::mem::swap(&mut out.hits.build, &mut self.targets);
    }
    pub fn standalone(&mut self, out: &mut Output, e: &Elements, l: &mut Layers, k: Key) {
        let missing = [0, 1].map(|s| !l.valid_local(e, k, s));
        if missing != [false; 2] {
            let projected = l.projected[k].projection;
            self.swap_builders(out, true);
            self.record(out, e, l, k, missing, false);
            self.swap_builders(out, false);
            l.projected[k].projection = projected;
        }
    }
    // An invalid hidden version can be the longest line in the document.
    // Retire it from the mutable order on the existing Compose job: the
    // replacement may spend the same admitted glyphs in a different row.
    pub fn retire(&self, w: &mut Window, i: usize, k: Key, outputs: Outputs) {
        for side in 0..2 {
            if (side == 0 && outputs == Outputs::Hit)
                || (side == 1 && outputs == Outputs::Draw)
                || i >= w.n
                || w.ranges[side].contains(i)
            {
                continue;
            }
            if get(w.root[side].as_deref(), w.n, i).is_some_and(|p| p.key.is_some_and(|a| a.0 == k))
            {
                set(&self.nodes, &mut w.root[side], w.n, i, Local::default());
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        out: &mut Output,
        e: &Elements,
        l: &mut Layers,
        port: Key,
        host: Key,
        (sequence, overlap): (u64, bool),
        content_only: bool,
        w: &mut Window,
    ) -> bool {
        let kids = e.children(host);
        let ctx = l.painted(port);
        let stable = l.paint[port];
        let banded = !l.parts.at(host).independent_children()
            || (host != port && l.parts.at(host).facts().coupled);
        let stats = l.frame_port.unwrap_or(e.slots[port].stats);
        let packed =
            (l.frame_port.is_some() || e.slots[port].parent.is_none()) && stats.packed_hit_window();
        if packed && !l.hit_locals.is_empty() {
            l.hit_locals.clear();
        }
        // Keep cheap whole orders for return-scroll reuse. This threshold
        // only selects an eviction policy; it is NOT a frame capacity bound.
        const WHOLE_ORDER_BYTES: usize = 4 << 20;

        let costly = stats.count.saturating_mul(size_of::<Local>()) > WHOLE_ORDER_BYTES;
        let window_draw = (costly || stats.prices_draw_window())
            && packed
            && !banded
            && host == port
            && stats.bounded_hit_column();
        #[cfg(test)]
        let window_draw = window_draw && !self.keep_whole;
        let reset = w.window_draw != window_draw
            || (w.members.is_some() != packed)
            || w.banded != banded
            || w.n != kids.len()
            || w.host != Some(host);
        if reset {
            *w = Window::default();
        }
        w.window_draw = window_draw;
        w.banded = banded;
        w.host = Some(host);
        w.floats = l.paragraphs.has_floats(host);
        w.key = Some(port);
        w.n = kids.len();
        w.view = l.scroll.view(port);
        let exposure = l.exposure(e, port);
        let old_aperture = (w.clip, w.shift);
        w.clip = Rect {
            x: exposure.child_clip.x + (ctx.offset[0] - exposure.offset[0]),
            y: exposure.child_clip.y + (ctx.offset[1] - exposure.offset[1]),
            ..exposure.child_clip
        };
        let [dx, dy] = if banded { [0.; 2] } else { w.view.offset() };
        w.shift = [
            (ctx.offset[0] - stable.offset[0]) - dx,
            (ctx.offset[1] - stable.offset[1]) - dy,
        ];
        // A rebind may reuse the same pages at a different translation. The
        // previous proof was for rounded device starts at the old shift.
        w.ordered_members.vertical &= old_aperture.1[1] == w.shift[1];
        let cover = !banded && overlap && selection::allows_coverage(e, l, port, w.shift);
        let stamp = (l.parts.at(host).sides(), sequence, cover);
        let interval = if packed {
            stats.member_interval(l, kids, w.clip, w.shift[1], stable.scale)
        } else {
            0..0
        };
        let interval_changed = w.member_interval != interval
            || (l.parts.compact() && old_aperture != (w.clip, w.shift));
        let draw_interval = if stats.prices_draw_window() && window_draw {
            stats.aperture_interval(
                l,
                kids,
                w.clip,
                w.shift[1],
                stable.scale,
                stats.draw_outset(stable.scale),
            )
        } else {
            0..kids.len()
        };
        let draw_changed = draw_interval != w.draw_interval;
        if w.stamp == Some(stamp) && !interval_changed && !draw_changed {
            self.maps.update(w);
            return false;
        }
        let mut structure = reset || (banded && w.stamp.is_none_or(|s| s.0 != stamp.0));
        // In a stable window, recording and projection consume the same
        // changed child edges. The immutable ordinal tree preserves order, so
        // these replacements need neither a sorted scratch list nor a walk of
        // every visible (but unchanged) row. Packed hit membership, coverage
        // and a different aperture still use the ordinary selection diff.
        let sparse = content_only
            && !reset
            && !cover
            && w.stamp.is_some_and(|s| !s.2)
            && !draw_changed
            && !interval_changed
            && old_aperture == (w.clip, w.shift);
        let mut edges = if sparse {
            l.changed_edges(e, host)
        } else {
            0..0
        };
        let mut next = w.ranges.clone();
        let mut changed = [false; 2];
        for side in 0..2 {
            self.changes[side].clear();
            if packed && side == 1 {
                changed[side] = interval_changed
                    || w.stamp
                        .is_none_or(|s| s.0[1] != stamp.0[1] || s.1 != sequence);
                continue; // No per-hit selection pages or compiler changes list.
            }
            if sparse {
                continue;
            }
            let clean = w.stamp.is_some_and(|s| s.0[side] == stamp.0[side]);
            if (side == 0 && draw_changed)
                || w.stamp.is_none_or(|s| {
                    s.1 != sequence || (side == 0 && (s.2 != cover || (cover && !clean)))
                })
            {
                self.runs.clear();
                let ranges = l.scroll.ranges_rev(e, host, port).filter_map(|r| {
                    let r = if side == 0 {
                        r.start.max(draw_interval.start)..r.end.min(draw_interval.end)
                    } else {
                        r
                    };
                    (!r.is_empty()).then_some(r)
                });
                if side == 0 && cover {
                    let mut cover = coverage::Coverage::default();
                    for i in ranges.flat_map(Iterator::rev) {
                        #[cfg(test)]
                        {
                            self.ordinals += 1;
                        }
                        if !cover.hides_in(e, l, kids[i], None) {
                            if let Some(r) = self.runs.last_mut()
                                && r.start == i + 1
                            {
                                r.start = i;
                            } else {
                                self.runs.push(i..i + 1);
                            }
                        }
                    }
                } else {
                    self.runs.extend(ranges);
                }
                self.runs.reverse();
                next[side] = w.ranges[side].save(&self.runs, &self.intervals);
            }
            let prev = &w.ranges[side];
            prev.difference(&next[side], |removed| {
                for i in removed.clone() {
                    structure |= banded && l.parts.at(kids[i]).facts().coupled;
                    #[cfg(test)]
                    {
                        self.ordinals += 1;
                    }
                    if let Some(r) = get(w.root[side].as_deref(), w.n, i) {
                        let c = r.counts();
                        changed[side] |= c != [0; 3];
                        for (n, c) in w.rows.iter_mut().zip(c) {
                            *n -= c;
                        }
                    }
                }
                if side == 0 && window_draw {
                    prune(&self.nodes, &mut w.root[side], 0, w.n, &removed);
                }
            });
            if clean {
                next[side].difference(prev, |r| self.changes[side].push(r));
            } else {
                self.changes[side].extend(next[side].iter().cloned());
            }
        }
        self.swap_builders(out, true);
        let mut origin = [0.; 2];
        if host != port && !banded {
            let mut geometry = Some(Outputs::Both);
            for (s, shell) in w.shell.iter_mut().enumerate() {
                let old = shell.stamp;
                self.shell(out, e, l, host, s, true, shell, &mut geometry);
                origin = shell.origin;
                changed[s] |= old != shell.stamp && shell.own_counts != [0; 3];
            }
            out.partition = None;
            out.inline_base = None;
        }
        let changes = std::mem::take(&mut self.changes);
        let mut todo = changes
            .each_ref()
            .map(|rs| rs.iter().cloned().flatten().peekable());
        loop {
            let (i, requested) = if sparse {
                let Some(j) = edges.next() else {
                    break;
                };
                let c = l.changed_child(j);
                if e.slots[c].slot.is_some() {
                    continue;
                }
                let i = l.scroll.ordinal(c).expect("settled band ordinal");
                let requested = std::array::from_fn(|s| {
                    !(packed && s == 1)
                        && w.stamp.is_some_and(|p| p.0[s] != stamp.0[s])
                        && next[s].contains(i)
                });
                if requested == [false; 2] {
                    continue;
                }
                (i, requested)
            } else {
                let Some(i) = todo.iter_mut().filter_map(|it| it.peek().copied()).min() else {
                    break;
                };
                (i, todo.each_mut().map(|it| it.next_if_eq(&i).is_some()))
            };
            #[cfg(test)]
            {
                self.ordinals += 1;
            }
            let k = kids[i];
            let missing = std::array::from_fn(|side| {
                requested[side]
                    && get(w.root[side].as_deref(), w.n, i).is_none_or(|r| !r.valid(e, l, k, side))
            });
            let coupled = banded && l.parts.at(k).facts().coupled;
            if !coupled && missing != [false; 2] {
                self.record(out, e, l, k, missing, window_draw);
            }
            for (side, needed) in requested.into_iter().enumerate() {
                if !needed {
                    continue;
                }
                let mut row = get(w.root[side].as_deref(), w.n, i)
                    .cloned()
                    .unwrap_or_default();
                let before = row.counts();
                let visible = w.ranges[side].contains(i);
                if visible {
                    for (n, c) in w.rows.iter_mut().zip(before) {
                        *n -= c;
                    }
                }
                if coupled {
                    structure |= !visible;
                    if row.key.is_some() {
                        set(&self.nodes, &mut w.root[side], w.n, i, Local::default());
                        changed[side] |= before != [0; 3];
                    }
                    continue;
                }
                if missing[side] {
                    row = recorded(l, k, side, window_draw);
                    row.origin[0] -= origin[0];
                    row.origin[1] -= origin[1];
                    changed[side] |= before != [0; 3] || row.counts() != [0; 3];
                    set(&self.nodes, &mut w.root[side], w.n, i, row.clone());
                }
                changed[side] |= !visible && row.counts() != [0; 3];
                for (n, c) in w.rows.iter_mut().zip(row.counts()) {
                    *n += c;
                }
            }
        }
        self.swap_builders(out, false);
        if packed && (changed[1] || w.members.is_none()) {
            self.runs.clear();
            if l.parts.compact() {
                // No hit reach in the ink index. A blank clickable row still
                // participates in reverse priority and captured dispatch.
                self.runs.push(interval.clone());
            } else {
                self.runs.extend(l.scroll.ranges_rev(e, host, port));
            }
            let selected = || {
                self.runs
                    .iter()
                    .rev()
                    .flat_map(|r| r.start.max(interval.start)..r.end.min(interval.end))
                    .filter(|&i| {
                        if !l.parts.compact() {
                            return true;
                        }
                        #[cfg(test)]
                        hit_demand::ROW_HIT_READS.set(hit_demand::ROW_HIT_READS.get() + 1);
                        let r = l.paint[kids[i]].frame;
                        let frame = Rect {
                            x: r.x + w.shift[0],
                            y: r.y + w.shift[1],
                            ..r
                        };
                        frame.intersection(w.clip).is_some()
                    })
                    .filter_map(|i| Member::from_row(e, l, kids[i]))
            };
            let n = selected().count();
            let (members, ordered) = self.members.freeze_rows(n, selected(), w.shift[1]);
            w.members = Some(members);
            w.ordered_members = ordered;
            #[cfg(test)]
            MEMBER_WRITES.set(MEMBER_WRITES.get() + n);
            w.member_interval = interval;
            w.rows[2] = n;
        }
        for (side, changed) in changed.into_iter().enumerate() {
            if changed {
                self.generation += 1;
                w.revision[side] = self.generation;
            }
        }
        self.changes = changes;
        w.counts = std::array::from_fn(|i| {
            let shell = &w.shell[usize::from(i == 2)];
            shell.own_counts[i]
                + if host == port || banded || shell.marker {
                    w.rows[i]
                } else {
                    0
                }
        });
        w.draw_interval = draw_interval;
        w.ranges = next;
        w.stamp = Some(stamp);
        self.maps.update(w);
        structure
    }
}
