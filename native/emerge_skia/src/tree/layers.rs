use super::{
    paint::{self, Composition, Outputs, PaintContext},
    text::Run,
    *,
};
use super::{
    queue::{Direction, WorkSet},
    text::TextStore,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pass {
    Context,
    Measure,
    Flow,
    Reflow,
    Place,
    PaintContext,
    Compose,
    Project,
}
use Pass::*;
mod anchors;
mod constrained;
mod coordinates;
mod document;
mod measurements;
mod projection;
use constrained::{Basis, HeightOffers};
pub(super) use coordinates::Coordinates;
use measurements::{Measurements, Pair};
use projection::ProjectionWake;
use scale::{Inputs, pixels};
impl Pass {
    fn direction(self) -> Direction {
        match self {
            Measure | Reflow | Compose => Direction::DeepFirst,
            Context | Flow | Place | PaintContext | Project => Direction::ShallowFirst,
        }
    }
}
const PASSES: [Pass; 7] = [Context, Measure, Flow, Reflow, Place, PaintContext, Compose];
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub(super) struct Size {
    pub w: f32,
    pub h: f32,
    pub min_h: f32,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Heights {
    pub fit: f32,
    pub min: f32,
}
impl From<f32> for Heights {
    fn from(h: f32) -> Self {
        Self { fit: h, min: h }
    }
}
impl Heights {
    pub fn max(self, rhs: Self) -> Self {
        Self {
            fit: self.fit.max(rhs.fit),
            min: self.min.max(rhs.min),
        }
    }
    pub fn map(self, f: impl Fn(f32) -> f32) -> Self {
        Self {
            fit: f(self.fit),
            min: f(self.min),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    size: Size,  // unallotted occupied extents for the parent
    local: Size, // resolved on the authored axes before rotation
    // Natural cross offer for a WrappedRow, before fitting its full stack.
    row_offer: f32,
}
impl Fit {
    fn local_width_at(
        fits: &SecondaryMap<Key, Self>,
        e: &Elements,
        k: Key,
        edge: Constraint,
        a: &Attrs,
    ) -> f32 {
        let fit = fits[k].local;
        let style = a.sizing;
        if e.slots[k].shape == Shape::Image && style.width_from_height() {
            return shapes::image_width_at_height(e, k, edge.resolve_height(e, k, fit.h))
                .unwrap_or(fit.w);
        }
        if !e.slots[k].shape.packs_width(style.width) {
            return fit.w;
        }
        let height = edge.resolve_height(e, k, fit.h);
        shapes::column_width(
            e,
            k,
            height,
            |c| (fits[c].local, fits[c].size),
            |c, edge| Self::width_at(fits, e, c, edge),
        )
    }
    fn local_at(
        fits: &SecondaryMap<Key, Self>,
        e: &Elements,
        k: Key,
        edge: Constraint,
        a: &Attrs,
    ) -> Size {
        let local = fits[k].local;
        let edge = edge.for_height(a.sizing.height);
        // A definite width rules out both late column packing and deriving
        // image width from the height offer.
        if edge == Constraint::Natural && a.sizing.width.definite() {
            return local;
        }
        Size {
            w: Self::local_width_at(fits, e, k, edge, a),
            h: edge.resolve(e, k, a.sizing.height, local.h),
            ..local
        }
    }
    fn width_at(fits: &SecondaryMap<Key, Self>, e: &Elements, k: Key, edge: Constraint) -> f32 {
        let a = &e.attrs[k];
        if a.rotation.projects_box() {
            Self::local_at(fits, e, k, edge, a).turned(a.rotation).w
        } else {
            Self::local_width_at(fits, e, k, edge, a)
        }
    }
}
impl Size {
    fn turned(self, r: Rotation) -> Self {
        let (w, h) = r.extent(self.w, self.h);
        Self {
            w,
            h,
            min_h: r.extent(self.w, self.min_h).1,
        }
    }
    pub fn heights(self) -> Heights {
        Heights {
            fit: self.h,
            min: self.min_h,
        }
    }
}
/// Intrinsic outer sizes in device pixels. A wrapping descendant may fit
/// at a smaller width than its preferred (single-line) measurement.
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub(super) struct Demand {
    pub w: f32,
    pub h: f32,
    pub min_w: f32,
}
impl Demand {
    fn outer(self, b: BoxStyle, scale: f32) -> Self {
        let [t, r, d, l] = b.padding.map(|v| pixels(v, scale));
        Self {
            min_w: b.width.resolve(self.min_w + (l + r), || scale),
            w: b.width.resolve(self.w + (l + r), || scale),
            h: b.height.resolve(self.h + (t + d), || scale),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct WidthOffer {
    axis: Constraint,
    break_before: bool,
    // A projected width can be offered through more than one filling wrapper.
    projected_height: Option<f32>,
}
#[derive(Clone, Copy, PartialEq)]
struct Width {
    outer: f32,
    inner: f32,
    new_edge: bool,
    child_height: Option<f32>,
}

/// Input on an axis, in device pixels. An available extent is not a cap;
/// an assigned extent already includes the child's main-axis policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Constraint {
    Natural,
    Available(f32),
    Assigned(f32),
    Imposed(f32), // slider rail: overrides an automatic/content width without changing intrinsic demand
}
impl Constraint {
    fn for_height(self, policy: Length) -> Self {
        match self {
            Self::Available(_) if policy.weight().is_none() => Self::Natural,
            other => other,
        }
    }
    fn same_height(self, next: Self, e: &Elements, k: Key) -> bool {
        if self == next {
            return true;
        }
        let policy = e.attrs[k].sizing.height;
        self.for_height(policy) == next.for_height(policy)
    }
    pub(super) fn resolve_height(self, e: &Elements, k: Key, fit: f32) -> f32 {
        let policy = e.attrs[k].sizing.height;
        self.for_height(policy).resolve(e, k, policy, fit)
    }
    pub(super) fn resolve(self, e: &Elements, k: Key, policy: Length, fit: f32) -> f32 {
        match self {
            Self::Natural => fit,
            Self::Available(n) => policy.at_offer(e, k, fit, n),
            Self::Assigned(n) | Self::Imposed(n) => n,
        }
    }
}

/// The offset is relative to the incoming coordinate system. A zero
/// constraint is an actual size, distinct from using natural fit.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Placement {
    Box {
        offset: [f32; 2],
        height: Constraint,
    },
    // Reflow already resolved this rectangle relative to its document or
    // paragraph. Switching coordinate systems matters even at (0,0).
    Occupied(Key), // inline block, float or document block: parent-facing slot
    Inline(Key),   // span or its Text: site is the unturned local frame
}
// Place and Compose share the funded queue shape, not the meaning of a job.
// A separately invalidated placement always wins over a changed offset.
#[derive(Clone, Copy, Default, PartialEq)]
enum Job {
    #[default]
    Full,
    Move,
    Resize,
    Rebase,
    Draw,
    Hit,
}
impl From<Outputs> for Job {
    fn from(outputs: Outputs) -> Self {
        match outputs {
            Outputs::Draw => Self::Draw,
            Outputs::Hit => Self::Hit,
            Outputs::Both => Self::Full,
        }
    }
}
impl std::ops::BitOrAssign for Job {
    fn bitor_assign(&mut self, rhs: Self) {
        if *self != rhs {
            *self = Self::Full;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LayoutContext {
    inputs: Inputs,
    spacing: text::Spacing,
    // Inline text is measured but placed by its paragraph, not in a block slot.
    inline_host: Option<Key>,
    // Only definite inherited offers on branches with an early width projection.
    inner_offer: Option<f32>,
    // Unlike strike resources, alignment is resolved only after the mutation interval.
    text_align: Alignment,
}
impl LayoutContext {
    fn text_takes_offer(self, width: Length) -> bool {
        width == Length::Auto && self.text_align != Alignment::Start
    }
}

#[cfg(test)]
#[derive(Default)]
pub(super) struct WidthWork {
    pub line_reads: Cell<usize>,
    pub width_reads: Cell<usize>,
    pub assignments: usize,
    pub splits: usize,
}

#[cfg(test)]
#[derive(Default, Debug)]
pub(super) struct PlacementWork {
    pub solves: usize,
    pub moves: usize,
    pub resizes: usize,
    pub edges: usize,
}

#[derive(Default)]
pub(super) struct Layers {
    #[cfg(feature = "layout-timing")]
    pub(super) layout_time: std::time::Duration,
    pub(super) exits: motion::exit::Bank,
    pub(super) frame_port: Option<Subtree>,
    jobs: [WorkSet<Job>; Project as usize],
    projection_jobs: WorkSet<ProjectionWake>,
    changed_children: Vec<Key>, // borrows the drained touch buffer only during Compose → Project
    children_incomplete: bool,
    // Later layout ranks share a single membership/link table. Each dirty
    // occurrence has one entry, irrespective of the number of dirty phases.
    deferred: Option<WorkSet<u8>>,
    rank: u16,
    constrained: constrained::Constrained,
    context: SecondaryMap<Key, LayoutContext>,
    measures: Measurements,
    // Incoming offsets (before centering) and the resolved authored extents.
    sites: SecondaryMap<Key, Rect>,
    pub(super) scroll: scroll::Ports,
    pub(super) has_hover_styles: bool,
    pub(super) navigation_changed: bool,
    pub(super) editor_lines_changed: bool,
    pub(super) focus_ports_changed: bool,
    pub(super) intrinsic: intrinsic::Intrinsic,
    // Glyph changes and intrinsic size changes have different readers.
    pub(super) runs: SecondaryMap<Key, Run>,
    pub(super) text: TextStore,
    pub(super) values: Option<Box<paint::values::Bank>>,
    pub(super) paragraphs: paragraph::Paragraphs,
    pub(super) bounds: capacity::PayloadBounds,
    pub(super) owners: usize,
    pub(super) text_count: usize,
    pub(super) prepared_scale: f32,
    width: SecondaryMap<Key, Width>,
    offers: SecondaryMap<Key, WidthOffer>,
    // Only independent, declared Column groups needed by an early packed width.
    height_shares: SecondaryMap<Key, shapes::FillShares>,
    // Unallotted single-row cross basis, never the height of a wrapped stack.
    natural_cross: SecondaryMap<Key, f32>,
    // Width measurement only. Placement allocates from the final child fits.
    measured_shares: SecondaryMap<Key, shapes::FillShares>,
    slot_heights: SecondaryMap<Key, f32>,
    fit: SecondaryMap<Key, Fit>,
    placement: SecondaryMap<Key, Placement>,
    // Occupied extents from Place; absolute origins belong to the world reader.
    pub frames: SecondaryMap<Key, Cell<Rect>>,
    pub(super) pending_origins: Cell<bool>,
    pub(super) has_deferred_paint: bool,
    pub(super) paint: SecondaryMap<Key, PaintContext>,
    pub(super) projected: SecondaryMap<Key, paint::ProjectionSlot>,
    pub(super) hit_locals: SecondaryMap<Key, paint::Local>,
    pub(super) edge_epoch: u64,
    pub(super) parts: paint::Parts,
    pub(super) viewport: Rect,
    pub(super) scale_declarations: usize,
    #[cfg(test)]
    draining: Option<Pass>,
    #[cfg(test)]
    pub trace: Vec<(Pass, u64, Outputs)>,
    #[cfg(test)]
    pub invalidation_passes: usize,
    #[cfg(test)]
    pub content_operand_edges: usize,
    #[cfg(test)]
    pub width_work: WidthWork,
    #[cfg(test)]
    pub force_general_wrap: bool,
    #[cfg(test)]
    pub placement_work: PlacementWork,
    #[cfg(test)]
    pub eager_placement: bool,
    #[cfg(test)]
    pub incremental_mount: bool,
    #[cfg(test)]
    pub layout_wakes: [usize; 5],
}
// Pass views expose only settled inputs and keyed writers. A shape cannot run
// a child early or install geometry, paint or hits on its own.
pub(super) struct Measuring<'a> {
    layers: &'a mut Layers,
    e: &'a Elements,
    k: Key,
    pub gap: [f32; 2],
    heights: HeightOffers,
}
impl Measuring<'_> {
    pub fn child(&self, c: Key) -> Demand {
        self.layers.child_demand(self.e, self.k, c, self.heights)
    }
    pub fn glyph_run(&mut self, text: &str) -> Demand {
        let k = self.k;
        let l = &mut self.layers;
        let ctx = l.context[k].inputs;
        let len = if self.e.slots[k].shape.editor() {
            text.chars().count()
        } else {
            usize::from(self.e.attrs[k].glyph_count)
        };
        let run = l.runs.entry(k).unwrap().or_default();
        let font_size = ctx.font_size();
        let spacing = l.context[k].spacing;
        run.sampled = ctx.upper_scale != 0. && self.e.attrs.version.is_some();
        let needs_measure = run.invalid
            || run.revision == 0
            || run.metrics.face != ctx.face
            || run.metrics.size != font_size
            || run.metrics.spacing != spacing;
        let single = self.e.slots[k].shape == Shape::TextInput && l.values.is_some();
        let stream = single && text.len() > editor::INLINE;
        let changed = if !needs_measure {
            false
        } else if stream {
            let end = l
                .text
                .measure_field(text, ctx.face, font_size, spacing, run);
            l.values.as_mut().unwrap().changed(k, Some((len, end)));
            true
        } else {
            if single {
                l.values.as_mut().unwrap().changed(k, None);
            }
            l.text.measure(text, len, ctx.face, font_size, spacing, run)
        };

        let size = Demand {
            min_w: run.metrics.width,
            w: run.metrics.width,
            h: run.metrics.height,
        };
        if changed {
            if self.e.slots[k].shape == Shape::Multiline {
                if self.e.attrs[k].scroll.port() {
                    l.enqueue(PaintContext, k, self.e);
                }
                l.enqueue(Reflow, k, self.e);
            }
            l.invalidate_composition(k, self.e.depth(k), Outputs::Draw);
            if let Some(p) = l.context[k].inline_host {
                l.enqueue(Reflow, p, self.e);
            }
        }
        let expanded = if stream { 0 } else { len };
        l.bounds
            .set(self.e.slots[k].index, expanded, expanded, false);
        if self.e.slots[k].shape == Shape::Multiline {
            let lines = l.text.lines(l.runs[k]);
            let (w, h) = lines
                .rows(f32::INFINITY)
                .fold((1f32, 0usize), |(w, h), r| (w.max(r.width), h + 1));
            Demand {
                min_w: 1.,
                w,
                h: h as f32 * lines.height,
            }
        } else if self.e.slots[k].shape == Shape::Text
            && self.e.attrs[k].multiline
            && l.context[k].inline_host.is_none()
        {
            let run = l.runs[k];
            let (width, lines) = l
                .text
                .label_lines(run)
                .fold((0f32, 0usize), |(width, count), line| {
                    (width.max(line.layout(|_| {}).width), count + 1)
                });
            Demand {
                min_w: width,
                w: width,
                h: lines as f32 * run.metrics.height,
            }
        } else {
            size
        }
    }
}
pub(super) struct FlowCx<'a> {
    layers: &'a mut Layers,
    e: &'a Elements,
    pub scale: f32,
    pub inner: f32,
    offer_children: bool,
    host: Key,
    heights: HeightOffers,
    basis: Basis,
}
impl FlowCx<'_> {
    // Independent measurement can recursively fit a child while offering it
    // width. Only stream the ordinary pass, which publishes settled edges.
    pub fn can_stream_wrap(&self) -> bool {
        #[cfg(test)]
        if self.layers.force_general_wrap {
            return false;
        }
        self.basis == Basis::Offered
    }
    #[cfg(test)]
    pub fn count_split(&mut self) {
        self.layers.width_work.splits += 1;
    }
    pub fn measured_width(&self, c: Key, policy: Length) -> f32 {
        #[cfg(test)]
        {
            let reads = &self.layers.width_work.width_reads;
            reads.set(reads.get() + 1);
        }
        if policy.weight().is_some() {
            // The fill's content operand is local, not the occupied extent.
            self.heights.for_child(self.layers, self.e, c).map_or_else(
                || self.layers.measures[c].local.w,
                |h| self.layers.projected_local_width(self.e, c, h),
            )
        } else {
            self.layers
                .child_demand(self.e, self.host, c, self.heights)
                .w
        }
    }
    pub fn line_measure(&self, c: Key, policy: Length) -> f32 {
        #[cfg(test)]
        {
            let reads = &self.layers.width_work.line_reads;
            reads.set(reads.get() + 1);
        }
        if policy.weight().is_some() {
            self.layers.measures[c].local.min_w
        } else if policy == Length::Auto && self.e.slots[c].shape.requests_fill_width(self.e, c) {
            // An auto Column can claim the line. Non-left Text takes its assigned
            // box; it does not ask to break the line or redistribute its peers.
            self.inner
        } else {
            self.measured_width(c, policy)
        }
    }
    pub fn offer_inner_width(&mut self, parent: Key) {
        if self.offer_children {
            for &c in self.e.children(parent) {
                self.offer(c, Constraint::Available(self.inner), false);
            }
        }
    }
    pub fn impose_width(&mut self, c: Key, w: f32) {
        self.offer(c, Constraint::Imposed(w), false);
    }
    pub fn offer_intrinsic_width(&mut self, c: Key) {
        let width = self.layers.measures[c].local.w.min(self.inner);
        self.offer_available_width(c, width);
    }
    pub fn offer_available_width(&mut self, c: Key, width: f32) {
        self.offer(c, Constraint::Available(width), false);
    }
    pub fn assign_width(&mut self, c: Key, width: f32, break_before: bool) {
        #[cfg(test)]
        {
            self.layers.width_work.assignments += 1;
        }
        self.offer(c, Constraint::Assigned(width), break_before);
    }
}
pub(super) struct ReflowCx<'a> {
    layers: &'a mut Layers,
    basis: Basis,
    pub gap: [f32; 2],
    padding: [f32; 4],
    height: Length,
    scale: f32,
    pub measured_height: f32,
    pub row_offer: f32,
}
impl ReflowCx<'_> {
    pub fn child(&self, c: Key) -> Size {
        self.basis.fits(self.layers)[c].size
    }
    pub fn break_before(&self, c: Key) -> bool {
        self.basis.break_before(self.layers, c)
    }
    pub fn inner_width(&self, k: Key) -> f32 {
        self.basis.width(self.layers, k).inner
    }
    pub fn inner_height(&self, outer: f32) -> f32 {
        (outer - (self.padding[0] + self.padding[2])).max(0.)
    }
    pub fn measured_height(&self, c: Key) -> f32 {
        self.layers.measures[c].occupied.h
    }
    pub fn multiline_height(&self, k: Key) -> f32 {
        let src = self.layers.text.lines(self.layers.runs[k]);
        self.box_height(src.height * src.rows(self.inner_width(k)).count() as f32)
    }
    pub fn box_height(&self, demand: f32) -> f32 {
        // Width-dependent content may differ from its pre-wrap measurement.
        self.height
            .resolve(demand.max(0.) + self.padding[0] + self.padding[2], || {
                self.scale
            })
    }
}
pub(super) struct PlaceCx<'a> {
    layers: &'a mut Layers,
    e: &'a Elements,
    height: f32,
    width: f32,
    pub scale: f32,
    pub row_offer: f32,
}
impl PlaceCx<'_> {
    pub fn place_site(&mut self, host: Key, c: Key) {
        let edge = if self.layers.context[c].inline_host == Some(host) {
            let inline = Placement::Inline(host);
            // The Text and El can have different pivots. Supply both sites
            // even when the wrapper's bounds alone compare equal.
            if let Some(source) = self.e.span_source(c).filter(|&source| source != c) {
                self.layers.offer_edge(self.e, source, inline);
            }
            inline
        } else {
            Placement::Occupied(host)
        };
        self.layers.offer_edge(self.e, c, edge);
    }
    pub fn child(&self, c: Key) -> Size {
        self.layers.fit[c].size
    }
    pub fn break_before(&self, c: Key) -> bool {
        self.layers.offers[c].break_before
    }
    /// Local area for child placement, not a paint or hit clip.
    pub fn padded_area(&self, style: BoxStyle) -> Rect {
        let [top, right, bottom, left] = style.padding.map(|v| pixels(v, self.scale));
        Rect {
            x: left,
            y: top,
            width: (self.width - (left + right)).max(0.),
            height: (self.height - (top + bottom)).max(0.),
        }
    }
    pub fn local_child(&self, k: Key) -> Size {
        self.layers.fit[k].local
    }
    // A definite width rules out both late image sizing and column packing.
    // Without a turn or a height share a WrappedRow uses the natural fit as-is.
    pub fn settled_wrap_slot(&self, a: &Attrs) -> bool {
        #[cfg(test)]
        if self.layers.force_general_wrap {
            return false;
        }
        a.sizing.width.definite()
            && !a.rotation.projects_box()
            && a.sizing.height.weight().is_none()
    }
    pub fn intrinsic_turn_height(&self, k: Key, a: &Attrs) -> Option<f32> {
        // The peer inside this card fits at the width left by its projected
        // art. Its later lines cannot increase the height that chose that
        // width. Use the same evaluated cap for the occupied slot and advance.
        if self.e.slots[k].stats.own.fit_after_share
            && a.rotation.mixes_axes()
            && a.sizing.width.weight().is_none()
            && a.sizing.height.reads_fill_content()
        {
            self.layers.offers[k].projected_height
        } else {
            None
        }
    }
    pub fn local_height(&self, k: Key) -> f32 {
        self.layers.measures[k].local.h
    }
    pub fn occupied_at(&self, c: Key, edge: Constraint) -> Size {
        let a = &self.e.attrs[c];
        Fit::local_at(&self.layers.fit, self.e, c, edge, a).turned(a.rotation)
    }
    pub fn declared_shares(&self, k: Key) -> Option<shapes::FillShares> {
        self.layers.height_shares.get(k).copied()
    }
    pub fn width_at(&self, c: Key, edge: Constraint) -> f32 {
        Fit::width_at(&self.layers.fit, self.e, c, edge)
    }
    pub fn place(&mut self, c: Key, offset: [f32; 2], height: Constraint) {
        self.layers
            .offer_edge(self.e, c, Placement::Box { offset, height });
    }
}
macro_rules! layer_maps {
    ($op:ident) => {
        $op!(
            context,
            sites,
            runs,
            width,
            offers,
            height_shares,
            natural_cross,
            measured_shares,
            slot_heights,
            fit,
            placement,
            frames,
            paint
        )
    };
}
impl Layers {
    pub fn reserve(&mut self, keys: usize, capacity: usize) -> Result<(), String> {
        for q in &mut self.jobs {
            q.reserve(keys, capacity)?
        }
        macro_rules! room {($($map:ident),+) => {$(self.$map.try_set_capacity(keys).map_err(pool::capacity_error)?;)+}}
        layer_maps!(room);
        #[cfg(test)]
        pool::reserve(&mut self.trace, (Project as usize + 1) * capacity)?;
        self.bounds.reserve(capacity)?;
        self.constrained.reserve(keys)?;
        self.measures.reserve(keys, capacity)?;
        self.intrinsic.reserve(capacity)?;
        self.owners = capacity;
        Ok(())
    }
    pub fn reserve_ranks(&mut self, keys: usize, mounts: usize) -> Result<(), String> {
        if mounts != 0 {
            self.deferred
                .get_or_insert_default()
                .reserve(keys, mounts.min(MAX_DEPTH) + 1)?;
        }
        Ok(())
    }
    // Queue an already classified phase in the active rank (or a paint phase).
    #[cfg_attr(test, track_caller)]
    pub(super) fn invalidate(&mut self, p: Pass, k: Key, depth: usize) {
        #[cfg(test)]
        assert!(
            self.draining
                .is_none_or(|current| p as usize >= current as usize),
            "{p:?} enqueued while draining {:?} in rank {}",
            self.draining,
            self.rank
        );
        if p == Project {
            self.projection_jobs
                .schedule(depth, k, ProjectionWake::Exposure);
        } else {
            self.jobs[p as usize].push(depth, k, Job::Full);
        }
    }
    pub fn invalidate_composition(&mut self, k: Key, depth: usize, outputs: Outputs) {
        self.parts.invalidate(k, outputs);
        self.jobs[Compose as usize].push(depth, k, outputs.into());
    }
    #[cfg(test)]
    pub fn worksets_empty(&self) -> bool {
        self.deferred.as_ref().is_none_or(WorkSet::is_empty)
            && self.jobs.iter().all(WorkSet::is_empty)
            && self.projection_jobs.is_empty()
    }
    pub(super) fn begin_measure_inputs(&mut self, e: &Elements, root: Option<Key>) {
        self.constrained.begin(root.is_some_and(|k| {
            let s = e.slots[k].stats;
            s.own.constrained_measure() || s.mounted_constraints
        }));
    }
    pub fn mount(&mut self, k: Key, e: &Elements) {
        for p in PASSES {
            self.enqueue(p, k, e);
        }
    }
    /// Compare the saved input with the final order. A saved edge can name
    /// an evicted generation; never resolve it as a current attachment.
    pub fn invalidate_order(
        &mut self,
        e: &Elements,
        k: Key,
        old: Edges<'_, Key>,
        membership: bool,
    ) {
        let new = e.order(k);
        let mounts_changed = !old.nearby().eq(new.nearby());
        if mounts_changed {
            self.projection_order_changed(k, e);
        }
        if mounts_changed
            && let Some(sides) = Composition::mount_order_change(&self.parts, k, old, new)
        {
            self.invalidate_composition(k, e.depth(k), sides);
        }
        let old_order = old.children();
        let node = &e.slots[k];
        let per_line = node.shape == Shape::WrappedRow;
        let reads_offers = !per_line
            && node
                .shape
                .reads_flow(e.attrs[k].sizing.width, FlowInput::Order);
        let next = e.children(k);
        let different_len = old_order.len() != next.len();
        let (mut moved, mut measure, mut flow) = (different_len, different_len, different_len);
        for (&a, &b) in old_order.iter().zip(next).filter(|(a, b)| a != b) {
            moved = true;
            let (old, new) = (
                self.measures.get(a).map(|p| p.occupied),
                self.measures.get(b).map(|p| p.occupied),
            );
            measure |= old != new;
            flow |= node.shape == Shape::Slider
                || reads_offers
                    && (old.map(|m| m.w) != new.map(|m| m.w)
                        || e.attrs.get(a).is_none_or(|v| {
                            !v.sizing
                                .width
                                .same_split(e.raw(a), e.attrs[b].sizing.width, e.raw(b))
                        }));
        }
        if measure || (moved && node.shape == Shape::WrappedColumn) {
            self.enqueue(Measure, k, e)
        }
        if moved
            && node.shape == Shape::Column
            && (self.has_height_group(k) || (membership && Self::has_group_reader(e, k)))
        {
            self.enqueue(Context, k, e);
        }
        // A kept El can switch between continuations and an atomic box
        // without changing its measured dimensions or its paragraph edge.
        if moved
            && node.shape == Shape::El
            && e.parent_shape(k) == Some(Shape::Paragraph)
            && self
                .context
                .get(k)
                .is_some_and(|ctx| ctx.inline_host != e.inline_host(k))
        {
            self.enqueue(Context, k, e);
            self.parent(Reflow, k, e);
        }
        if moved {
            self.invalidate_linear_operand(e, k);
            self.projection_order_changed(k, e);
            self.scroll.forget_order(e, k);
        }
        if moved && e.attrs[k].scroll.port() {
            self.scroll.resize(k);
            self.enqueue(PaintContext, k, e);
        }
        if moved && membership {
            // An incoming edge needs an offer even if our inner width is unchanged.
            if let Some(width) = self.width.get_mut(k) {
                width.new_edge = true;
            }
            flow = true;
            self.auto_width_reader(e, k);
        }
        // Even equal-width siblings can exchange a first-on-line edge.
        if flow || (moved && per_line) {
            self.enqueue(Flow, k, e)
        }
        if moved {
            if node.shape.offers_inner_height() {
                // Place supplies the new edge. A permutation of the same
                // children doesn't change the tallest basis.
                self.enqueue(Place, k, e);
                if (different_len || membership) && e.attrs[k].sizing.height.fits_content_height() {
                    self.enqueue(Reflow, k, e);
                }
            } else {
                self.enqueue(Reflow, k, e);
            }
            self.enqueue(Compose, k, e)
        }
    }
    pub fn reattached_container(&mut self, k: Key, e: &Elements) {
        self.projection_order_changed(k, e);
        self.scroll.forget_order(e, k);
        if let Some(width) = self.width.get_mut(k) {
            width.new_edge = true;
        }
        self.enqueue(Measure, k, e);
        self.enqueue(Compose, k, e);
    }
    pub fn evict(&mut self, k: Key) {
        self.scroll.evict(k);
        self.projected.remove(k);
        self.hit_locals.remove(k);
        self.constrained.evict(k);
        self.paragraphs.evict(k);
        if let Some(run) = self.runs.remove(k) {
            self.text.release(run);
        }
        self.text.samples.remove(k);
        if let Some(v) = &mut self.values {
            v.evict(k);
        }
        self.context.remove(k);
        self.measures.remove(k);
        self.sites.remove(k);
        self.width.remove(k);
        self.offers.remove(k);
        self.height_shares.remove(k);
        self.natural_cross.remove(k);
        self.measured_shares.remove(k);
        self.slot_heights.remove(k);
        self.fit.remove(k);
        self.placement.remove(k);
        self.frames.remove(k);
        self.paint.remove(k);
        self.parts.remove(k);
    }
    pub(super) fn invalidate_scroll_policies(&mut self, e: &Elements) {
        for k in self.scroll.changed_policies(e) {
            self.jobs[PaintContext as usize].push(e.depth(k), k, Job::Full);
        }
    }
    #[cfg_attr(test, track_caller)]
    pub(super) fn enqueue(&mut self, p: Pass, k: Key, e: &Elements) {
        #[cfg(test)]
        if let Some(pass @ (Context | Measure | Flow | Reflow | Place)) = self.draining {
            self.layout_wakes[pass as usize] += 1;
        }
        let [depth, rank] = e.depths(k);
        if (p as usize) < PaintContext as usize && rank != self.rank {
            #[cfg(any(test, debug_assertions))]
            assert!(rank > self.rank, "layout sent to a settled host");
            self.deferred.as_mut().expect("reserved mount ranks").push(
                usize::from(rank),
                k,
                1 << p as usize,
            );
        } else {
            if matches!(p, Measure | Flow | Reflow) {
                self.invalidate_constraints(e, k);
            }
            self.invalidate(p, k, usize::from(depth));
        }
    }
    pub(super) fn parent(&mut self, p: Pass, k: Key, e: &Elements) {
        if let Some(parent) = e.layout_parent(k) {
            self.enqueue(p, parent, e);
        }
    }
    pub(super) fn packed_width_reader(&mut self, e: &Elements, k: Key) {
        if let Some(p) = e.layout_parent(k) {
            if e.slots[p].shape.reads_prose_box(e, k) {
                self.enqueue(Reflow, p, e);
            } else if e.slots[p].shape.reads_placed_width(e, k) {
                self.enqueue(Place, p, e);
            }
        }
    }
    // A wrapping parent plans the width of an auto Column before flowing
    // that Column. Its direct children's fill presence affects that width.
    pub(super) fn auto_width_reader(&mut self, e: &Elements, k: Key) {
        if matches!(e.slots[k].shape, Shape::Column | Shape::TextColumn)
            && e.attrs[k].sizing.width == Length::Auto
        {
            match e.parent_shape(k) {
                Some(Shape::WrappedRow) => self.parent(Flow, k, e),
                Some(Shape::WrappedColumn) => self.parent(Measure, k, e),
                _ => (),
            }
        }
    }
    pub(super) fn reads_width_offer(&self, e: &Elements, k: Key) -> bool {
        let shape = e.slots[k].shape;
        shape.requests_fill_width(e, k)
            || (shape.wrap_width() && !e.attrs[k].sizing.width.definite())
            || (shape == Shape::Text
                && self
                    .context
                    .get(k)
                    .is_some_and(|c| c.text_takes_offer(e.attrs[k].sizing.width)))
    }
    fn resolved_width(&self, e: &Elements, k: Key, edge: Constraint, measured: f32) -> f32 {
        // A Row's non-fill charge is an occupied width, not a constraint on
        // the paragraph, aligned text or container in the local frame.
        if matches!(edge, Constraint::Assigned(_))
            && e.attrs[k].rotation.mixes_axes()
            && e.attrs[k].sizing.width.weight().is_none()
        {
            return measured;
        }
        if e.slots[k].shape.wrap_width() && !e.attrs[k].sizing.width.definite() {
            match edge {
                Constraint::Natural => measured,
                Constraint::Available(w) | Constraint::Assigned(w) | Constraint::Imposed(w) => e
                    .attrs[k]
                    .sizing
                    .width
                    .resolve(measured.min(w), || e.layout_scale(k)),
            }
        } else if self.reads_width_offer(e, k) {
            edge.resolve(e, k, e.attrs[k].sizing.width, measured)
        } else {
            measured
        }
    }
    fn offer_width(&mut self, e: &Elements, k: Key, next: WidthOffer) {
        let WidthOffer {
            axis, break_before, ..
        } = next;
        let old_break = if let Some(slot) = self.offers.get_mut(k) {
            if *slot == next {
                return;
            }
            let prev = std::mem::replace(slot, next);
            if let (Constraint::Assigned(old), Constraint::Assigned(outer)) = (prev.axis, axis)
                && old != outer
                && self.resize_assigned_leaf(e, k, outer)
            {
                // The wrapped host is already awake, even for a new break.
                return;
            }
            if prev.projected_height != next.projected_height
                || (prev.axis != axis
                    && (matches!(axis, Constraint::Imposed(_))
                        || matches!(prev.axis, Constraint::Imposed(_))
                        || self.reads_width_offer(e, k)))
            {
                self.enqueue(Flow, k, e);
            }
            prev.break_before
        } else {
            // The first offer is consumed by the pending mount job. The
            // parent can still be warm and need the new break.
            self.offers.insert(k, next);
            false
        };
        if old_break != break_before
            && let Some(parent) = e.layout_parent(k)
            && e.slots[parent].shape == Shape::WrappedRow
            && !self.jobs[Reflow as usize].contains(parent)
        {
            self.enqueue(Reflow, parent, e);
        }
    }
    // A row's assigned share is already the final local width. A clean,
    // fixed-height leaf has no child offers or new height to compute.
    fn resize_assigned_leaf(&mut self, e: &Elements, k: Key, outer: f32) -> bool {
        #[cfg(test)]
        if self.force_general_wrap {
            return false;
        }
        let m = &e.slots[k];
        let a = &e.attrs[k];
        if m.stats.direct != 0
            || m.shape.has_prose_sites()
            || a.sizing.width.weight().is_none()
            || !matches!(a.sizing.height, Length::Px(_))
            || a.rotation.projects_box()
            || a.motion_effect != MotionEffect::None
            || self.jobs[Flow as usize].contains(k)
            || self.jobs[Reflow as usize].contains(k)
        {
            return false;
        }
        let Some(parent) = e.layout_parent(k) else {
            return false;
        };
        let reader = match e.slots[parent].shape {
            Shape::Row => Place,
            Shape::WrappedRow => Reflow,
            _ => return false,
        };
        let [_, right, _, left] = a.sizing.padding;
        let inner = if left == 0. && right == 0. {
            outer
        } else {
            self.single_inner(e, k, outer)
        };
        let width = Width {
            outer,
            inner,
            new_edge: false,
            child_height: None,
        };
        self.store_width(k, width);
        let fit = &mut self.fit[k];
        fit.local.w = outer;
        fit.size.w = outer;
        // Nearby must read the new host size through ordinary placement.
        let job = if m.stats.mounts == 0 {
            Job::Resize
        } else {
            Job::Full
        };
        debug_assert_eq!(e.depths(k)[1], self.rank);
        self.jobs[Place as usize].push(e.depth(k), k, job);
        if !self.jobs[reader as usize].contains(parent) {
            self.enqueue(reader, parent, e);
        }
        true
    }
    fn offer_edge(&mut self, e: &Elements, k: Key, edge: Placement) {
        #[cfg(test)]
        if e.slots[k].parent.is_some() {
            self.placement_work.edges += 1;
        }
        let old = match self.placement.get_mut(k) {
            Some(slot) if *slot != edge => std::mem::replace(slot, edge),
            Some(_) => {
                let site = match edge {
                    Placement::Box { .. } => return,
                    Placement::Inline(_) => self.sites[k],
                    Placement::Occupied(_) => self.occupied_site(k),
                };
                if site != self.paragraphs.site(k) {
                    self.enqueue(Place, k, e);
                }
                return;
            }
            None => {
                self.placement.insert(k, edge);
                // The first edge is consumed by the full mount job. A former
                // Nearby root can also be entering ordinary placement.
                if !self.jobs[Place as usize].contains(k) {
                    self.enqueue(Place, k, e);
                }
                return;
            }
        };
        if let (
            Placement::Box {
                offset: prior,
                height: before,
            },
            Placement::Box { offset, height },
        ) = (old, edge)
        {
            if before.same_height(height, e, k) {
                // A queued resize or full solve already reads this final offset.
                if offset != prior && !self.jobs[Place as usize].contains(k) {
                    // Box offers only cross ordinary edges in the active rank. All
                    // deferred full invalidations were promoted before this drain.
                    debug_assert_eq!(e.depths(k)[1], self.rank);
                    self.jobs[Place as usize].push(e.depth(k), k, Job::Move);
                }
                return;
            }
        } else {
            // A span can enter or leave a paragraph's coordinates without
            // changing its immediate parent or the numeric site rectangle.
            self.enqueue(PaintContext, k, e);
        }
        self.enqueue(Place, k, e);
    }
    pub fn recompute(
        &mut self,
        e: &mut Elements,
        root: Option<Key>,
        w: f32,
        h: f32,
        out: &mut paint::Output,
        mut work: Option<&mut LayoutWork>,
    ) -> Result<(), String> {
        #[cfg(test)]
        {
            self.trace.clear();
            self.layout_wakes = [0; 5];
            self.width_work = WidthWork::default();
            self.placement_work = PlacementWork::default();
            self.paragraphs.frame += 1;
            out.reset_work();
        }
        let vp = Rect {
            x: 0.,
            y: 0.,
            width: w,
            height: h,
        };
        let Some(root) = root else {
            self.viewport = vp;
            return self.text.samples.prepare(&self.text.strikes, e);
        };
        #[cfg(feature = "layout-timing")]
        let started = std::time::Instant::now();
        // Only a previously bound result that survives every rank is a hit.
        if let Some(w) = &mut work {
            w.reused_measure = self.measures.get(root).is_some();
            w.reused_placement = self.sites.contains_key(root);
        }
        if self.context.get(root).map(|c| c.inputs) != Some(self.effective_inputs(e, root)) {
            self.enqueue(Context, root, e);
        }
        // Supply the incoming edge, even on promotion at unchanged viewport
        // size. The viewport offers space, not alignment: the root offset is
        // always zero. Its own child placement still reads its declaration.
        let swap = e.attrs[root].rotation.swaps_axes();
        let [local_w, local_h] = if swap { [h, w] } else { [w, h] };
        self.offer_width(
            e,
            root,
            WidthOffer {
                axis: Constraint::Available(local_w),
                break_before: false,
                projected_height: None,
            },
        );
        self.offer_edge(
            e,
            root,
            Placement::Box {
                offset: [0.; 2],
                height: Constraint::Available(local_h),
            },
        );
        #[cfg(test)]
        if self.eager_placement {
            for (k, _) in e.slots.iter().filter(|(_, m)| m.detached.is_none()) {
                self.enqueue(Place, k, e);
                self.invalidate(PaintContext, k, e.depth(k));
            }
        }
        if vp != self.viewport {
            if local_h != self.root_height(e, root) {
                if Self::reads_early_height(e, root) {
                    self.enqueue(Measure, root, e);
                }
                if e.slots[root].stats.own.height_reader
                    && e.attrs[root].sizing.height.weight().is_some()
                {
                    self.enqueue(Context, root, e);
                    if e.attrs[root].sizing.height.reads_fill_content() {
                        self.enqueue(Measure, root, e);
                    }
                }
            }
            self.viewport = vp;
            self.outer_window_changed(e, root);
            self.enqueue(PaintContext, root, e);
        }
        // With no retained context anywhere, mount() has already queued every
        // pass for every occurrence, including later Nearby ranks. A new root
        // alone is not enough. Existing tracks can reopen work during Measure.
        let initial = self.context.is_empty() && !e.attrs.motion.has_tracks();
        #[cfg(test)]
        let initial = initial && !self.incremental_mount;
        // Only layout depends on the host having finished Place. Painting
        // and composition still run once in ordinary ownership-depth order.
        loop {
            for &pass in &PASSES[..PaintContext as usize] {
                // A retained turn often needs only the last few passes. Skip
                // empty queues, but always settle the inputs between passes.
                if !self.jobs[pass as usize].is_empty() {
                    self.drain(e, pass, out, work.as_deref_mut(), initial);
                }
                match pass {
                    Context => self.text.samples.prepare(&self.text.strikes, e)?,
                    Measure => self.constrained.finish_measure(),
                    _ => (),
                }
            }
            let Some(rank) = self.deferred.as_ref().and_then(WorkSet::first_depth) else {
                break;
            };
            self.rank = rank as u16;
            self.begin_measure_inputs(e, Some(root));
            while let Some((k, mask)) = self.deferred.as_mut().and_then(|set| set.pop_at(rank)) {
                for &p in &PASSES[..PaintContext as usize] {
                    if mask & (1 << p as usize) != 0 {
                        self.enqueue(p, k, e);
                    }
                }
            }
        }
        #[cfg(feature = "layout-timing")]
        {
            self.layout_time = started.elapsed();
        }
        self.drain(e, PaintContext, out, None, false);
        self.compose_and_project(e, out);
        self.rank = 0;
        Ok(())
    }
    // Compose is deep-first and coalesces each changed occurrence once. Group
    // those keys by final parent so both recording and projection can find just
    // their direct changes. No side index on passive mounts or sweep on reset.
    pub(super) fn compose_and_project(&mut self, e: &mut Elements, out: &mut paint::Output) {
        let loan = e.touched.is_empty();
        if loan {
            std::mem::swap(&mut self.changed_children, &mut e.touched);
        } else {
            self.children_incomplete = true;
        }
        self.drain(e, Compose, out, None, false);
        if !self.children_incomplete {
            self.changed_children
                .sort_unstable_by_key(|&c| e.slots[c].parent);
        }
        self.drain(e, Project, out, None, false);
        self.changed_children.clear();
        if loan {
            debug_assert!(e.touched.is_empty());
            std::mem::swap(&mut self.changed_children, &mut e.touched);
        }
        self.children_incomplete = false;
    }
    fn drain(
        &mut self,
        e: &mut Elements,
        pass: Pass,
        out: &mut paint::Output,
        mut work: Option<&mut LayoutWork>,
        initial: bool,
    ) {
        #[cfg(test)]
        assert!(
            self.jobs[..pass as usize].iter().all(WorkSet::is_empty),
            "work sent back before {pass:?}"
        );
        #[cfg(test)]
        {
            self.draining = Some(pass);
        }
        while let Some((k, job, full)) = if pass == Project {
            self.projection_jobs
                .pop(pass.direction())
                .map(|(k, f)| (k, Job::Full, f == ProjectionWake::Exposure))
        } else {
            self.jobs[pass as usize]
                .pop(pass.direction())
                .map(|(k, s)| (k, s, true))
        } {
            if !e.slots.contains_key(k) {
                continue;
            }
            let requested = match job {
                Job::Draw => Outputs::Draw,
                Job::Hit => Outputs::Hit,
                _ => Outputs::Both,
            };
            #[cfg(test)]
            {
                assert!((pass as usize) >= PaintContext as usize || self.rank == e.depths(k)[1]);
                self.trace.push((pass, e.slots[k].id, requested));
            }
            match pass {
                Context => self.context(e, k, initial),
                Measure => {
                    if e.slots[k].change.wrap_operand != changes::WrapFit::Clean
                        && e.refit_wrap(k, self)
                    {
                        // Changed widths must be measured before consuming the row.
                        continue;
                    }
                    self.refresh_length_operand(e, k, 0);
                    self.measure(e, k, initial);
                    if let Some(w) = &mut work {
                        w.measures += 1;
                        w.reused_measure &= e.slots[k].parent.is_some();
                    }
                }
                Flow => self.flow(e, k),
                Reflow => {
                    self.refresh_length_operand(e, k, 1);
                    self.reflow(e, k, initial)
                }
                Place => {
                    match job {
                        Job::Move | Job::Resize => self.adjust_box(e, k, job),
                        _ => self.place(e, k),
                    }
                    if let Some(w) = &mut work {
                        w.placements += 1;
                        w.reused_placement &= e.slots[k].parent.is_some();
                    }
                }
                PaintContext => self.paint_context(e, k),
                Compose => {
                    if let Some(outputs) = paint::compose(self, e, k, requested)
                        && let Some(p) = e.slots[k].parent
                    {
                        #[cfg(test)]
                        if crate::tree::tests::WORK_TRACE.get() {
                            eprintln!("compose {k:?} -> {p:?} {outputs:?}");
                        }
                        self.note_projected_change(e, k, p);
                        if job == Job::Rebase {
                            self.rebase_local(e, k, outputs);
                        } else {
                            self.retire_local(k, outputs, self.parts.at(k));
                        }
                        if let Some(port) = scroll::order_port(e, p)
                            && let Some(i) = self.scroll.ordinal(k)
                            && let Some(w) = self.scroll.recording(port)
                            && w.key == Some(port)
                        {
                            out.retire_local(w, i, k, outputs);
                        }
                        self.jobs[Compose as usize].push(e.depth(p), p, outputs.into());
                    }
                    if !self.scroll.exhaustive() && self.paint[k].scrollport {
                        self.projection_jobs
                            .schedule(e.depth(k), k, ProjectionWake::Composition);
                    }
                }
                Project => {
                    #[cfg(test)]
                    let prior = crate::tree::tests::WORK_TRACE.get().then(|| {
                        (
                            self.projection(k).map(|p| p.ctx),
                            out.recorded(),
                            out.assembly().0,
                        )
                    });
                    self.project(e, k, out, full || self.children_incomplete);
                    #[cfg(test)]
                    if let Some((ctx, [d, h], ord)) = prior {
                        let [draw, hit] = out.recorded();
                        eprintln!(
                            "project {k:?} id={} ctx_changed={} recorded_draw={} recorded_hit={} ordinals={}",
                            e.slots[k].id,
                            ctx != self.projection(k).map(|p| p.ctx),
                            draw - d,
                            hit - h,
                            out.assembly().0 - ord
                        );
                    }
                }
            }
        }
        #[cfg(test)]
        {
            self.draining = None;
        }
    }
    #[cfg(test)]
    pub fn flow_width(&self, k: Key) -> f32 {
        self.width[k].outer
    }
    pub(super) fn reads_early_height(e: &Elements, k: Key) -> bool {
        let b = e.attrs[k].sizing;
        e.slots[k].shape.projects_height(&e.attrs[k])
            || (e.slots[k].shape == Shape::WrappedColumn
                && !matches!(b.width, Length::Px(_))
                && b.height.weight().is_some())
    }
    pub(super) fn invalidate_early_heights(&mut self, e: &Elements, p: Key) {
        for &c in e.children(p) {
            if e.slots[c].stats.children.height_reader
                && e.attrs[c].sizing.height.weight().is_some()
            {
                self.enqueue(Context, c, e);
            }
            if Self::reads_early_height(e, c) {
                self.enqueue(Measure, c, e);
            }
        }
    }
    pub(super) fn has_height_group(&self, k: Key) -> bool {
        self.height_shares.contains_key(k)
    }
    pub(super) fn has_group_reader(e: &Elements, p: Key) -> bool {
        (matches!(e.attrs[p].sizing.height, Length::Px(_)) || e.slots[p].stats.own.height_reader)
            && e.children(p)
                .iter()
                .any(|&c| e.reads_column_share(c, e.attrs[p].sizing))
    }
    fn root_height(&self, e: &Elements, k: Key) -> f32 {
        if e.attrs[k].rotation.swaps_axes() {
            self.viewport.width
        } else {
            self.viewport.height
        }
    }
    fn known_height_edge(&self, e: &Elements, k: Key) -> Option<Constraint> {
        let Some(p) = e.slots[k].parent else {
            return Some(Constraint::Available(self.root_height(e, k)));
        };
        if let Some(slot) = e.slots[k].slot {
            return slot
                .host_height()
                .then(|| Constraint::Available(self.sites[p].height));
        }
        // A span's declared height contributes demand, not an allocation for its Text.
        if self.context[p].inline_host.is_some() {
            return None;
        }
        let style = e.attrs[p].sizing;
        if e.slots[p].shape == Shape::TextColumn && e.float_side(k).is_none() {
            return Some(document::BLOCK_HEIGHT);
        }
        if let Some(px) = e.slots[p].shape.cross_height_px(style) {
            let s = e.layout_scale(p);
            Some(Constraint::Available(
                (pixels(px, s) - (pixels(style.padding[0], s) + pixels(style.padding[2], s)))
                    .max(0.),
            ))
        } else if e.slots[p].shape.passes_cross_height() && e.slots[k].stats.own.height_reader {
            self.context.get(p)?.inner_offer.map(Constraint::Available)
        } else {
            self.height_shares
                .get(p)?
                .assigned_height(e, k)
                .map(Constraint::Assigned)
        }
    }
    fn independent_inner(&self, e: &Elements, k: Key) -> Option<f32> {
        let m = &e.slots[k];
        let b = e.attrs[k].sizing;
        let s = e.layout_scale(k);
        let outer = match b.height {
            Length::Px(px) => pixels(px, s),
            h if m.stats.own.height_reader && h.weight().is_some() => {
                let edge = self.known_height_edge(e, k)?;
                if !h.independent_fill() && !matches!(edge, Constraint::Assigned(_)) {
                    return None;
                }
                edge.resolve_height(e, k, 0.)
            }
            _ => return None,
        };
        Some((outer - (pixels(b.padding[0], s) + pixels(b.padding[2], s))).max(0.))
    }
    pub(super) fn exit_frame(
        &mut self,
        e: &Elements,
        workspace: Option<std::sync::Arc<std::sync::Mutex<storage::Grant>>>,
    ) -> Option<motion::exit::Frame> {
        self.exits.frame(
            e,
            |k| {
                let ctx = self.context[k];
                motion::exit::Installed::at(
                    k,
                    e,
                    self.frames.get(k).map(Cell::get),
                    &self.paint,
                    ctx.inputs.size,
                    ctx.spacing.0,
                )
            },
            &self.sites,
            &self.scroll,
            workspace,
        )
    }
    fn effective_inputs(&self, e: &Elements, k: Key) -> Inputs {
        let inputs = e.layout_inputs(k);
        if self.text.strikes.styled() || inputs.upper_scale != 0. {
            let parent = e.slots[k]
                .parent
                .map(|p| self.context[p].inputs)
                .unwrap_or_default();
            inputs.with_inherited_font(parent, &e.attrs[k])
        } else {
            inputs
        }
    }
    fn context(&mut self, e: &Elements, k: Key, initial: bool) {
        let m = &e.slots[k];
        let shape = m.shape;
        let attrs = &e.attrs[k];
        let inline_host = e.inline_host(k);
        let inner = if inline_host.is_none()
            && (shape == Shape::Column
                || (shape.passes_cross_height() && m.stats.own.height_reader))
        {
            self.independent_inner(e, k)
        } else {
            None
        };
        if shape == Shape::Column {
            let shares = shapes::FillShares::declared_column(e, k, inner);
            if shares != self.height_shares.get(k).copied() {
                if let Some(value) = shares {
                    self.height_shares.insert(k, value);
                } else {
                    self.height_shares.remove(k);
                }
                self.invalidate_early_heights(e, k);
            }
        }
        let ctx = self.effective_inputs(e, k);
        if shape.uses_glyphs() {
            self.text.samples.set(
                k,
                (ctx.upper_scale != 0. && e.attrs.version.is_some()).then(|| ctx.into()),
                inline_host.is_some(),
            );
        }
        let parent = m.parent.map(|p| &self.context[p]);
        let text_align = attrs
            .text_align
            .or_else(|| parent.map(|p| p.text_align))
            .unwrap_or_default();
        let spacing = text::Spacing::inherit(
            parent.map(|p| p.spacing).unwrap_or_default(),
            attrs.font_spacing,
            |i| attrs.metric_scale(i + 1, ctx.scale, || parent.unwrap().inputs.scale),
        );
        let next = LayoutContext {
            inputs: ctx,
            spacing,
            inline_host,
            inner_offer: inner,
            text_align,
        };
        let old = self.context.insert(k, next);
        if old != Some(next) {
            let inputs_changed = old.is_none_or(|c| c.inputs != ctx || c.spacing != spacing);
            if inputs_changed && attrs.animation.has_exit() {
                self.exits.changed(k);
            }
            if initial {
                return;
            }
            let old_scale = old.map(|c| c.inputs.scale);
            let scale_changed = old_scale != Some(ctx.scale);
            let metrics_only =
                e.attrs.version.is_some() && old.is_some_and(|c| c.inputs.same_layout_inputs(ctx));
            let height_changed = old.and_then(|c| c.inner_offer) != inner;
            let site_changed = old.is_some_and(|c| c.inline_host != inline_host);
            if site_changed {
                if m.stats.own.height_reader || (shape == Shape::Text && attrs.multiline) {
                    self.enqueue(Measure, k, e);
                }
                self.enqueue(Place, k, e);
                self.enqueue(PaintContext, k, e);
            }
            if height_changed && shape.passes_cross_height() && m.stats.children.height_reader {
                self.refresh_child_offers(e, k);
            }
            if shape == Shape::Paragraph && old.is_none_or(|p| p.text_align != text_align) {
                self.enqueue(Reflow, k, e);
            }
            if let Some(prev) = old
                && shape == Shape::Text
                && prev.text_align != text_align
            {
                self.enqueue(PaintContext, k, e);
                let width = attrs.sizing.width;
                if prev.text_takes_offer(width) != next.text_takes_offer(width)
                    && !e.parent_shape(k).is_some_and(Shape::allots_width)
                {
                    self.enqueue(Flow, k, e);
                    if let Some(p) = e.layout_parent(k)
                        && e.slots[p]
                            .shape
                            .measures_packed_width(e.attrs[p].sizing.width)
                    {
                        self.enqueue(Measure, p, e);
                    }
                }
            }
            if (shape.uses_glyphs() && inputs_changed) || scale_changed {
                self.enqueue(Measure, k, e);
            }
            if scale_changed {
                self.invalidate_linear_operand(e, k);
                if attrs.sizing.padding != [0.; 4]
                    && let Some(p) = inline_host
                {
                    self.enqueue(Reflow, p, e);
                }
                if shape.cross_height_px(attrs.sizing).is_some() {
                    self.invalidate_early_heights(e, k);
                }
                // The parent's offer reads the bound at the child's scale,
                // even if the child's intrinsic box remains exactly the same.
                if let Some(old) = old_scale {
                    let moved = |l: Length| {
                        matches!(l, Length::Formula(_))
                            || matches!(l, Length::BoundedFill { bounds, .. } if bounds.device(old) != bounds.device(ctx.scale))
                    };
                    if let Some(p) = e.layout_parent(k)
                        && e.slots[p].shape == Shape::WrappedColumn
                    {
                        if moved(attrs.sizing.width)
                            && !matches!(e.attrs[p].sizing.width, Length::Px(_))
                        {
                            self.enqueue(Measure, p, e);
                        }
                        if attrs.height_floor.is_some() {
                            self.enqueue(Reflow, p, e);
                            if !matches!(e.attrs[p].sizing.width, Length::Px(_)) {
                                self.enqueue(Measure, p, e);
                            }
                        }
                    }
                    let b = attrs.sizing;
                    self.invalidate_offer_readers(
                        e,
                        k,
                        moved(b.width).then_some(FlowInput::ChildSplit),
                        moved(b.height),
                    );
                }
                if shape.offers_inner_height() {
                    self.enqueue(Place, k, e); // scaled padding/gap, even at equal fit
                }
                for p in [Flow, Reflow, PaintContext] {
                    self.enqueue(p, k, e);
                }
            }
            for &c in e.owned(k) {
                if inputs_changed && (!metrics_only || e.slots[c].stats.text_readers.any())
                    || (site_changed && shape == Shape::El && e.slots[c].shape == Shape::Text)
                    || (old.is_none_or(|p| p.text_align != text_align)
                        && e.attrs[c].text_align.is_none())
                {
                    self.enqueue(Context, c, e);
                }
                if height_changed && e.slots[c].slot.is_none() && e.slots[c].stats.own.height_reader
                {
                    self.enqueue(Context, c, e);
                    if Self::reads_early_height(e, c) {
                        self.enqueue(Measure, c, e);
                    }
                }
            }
        }
    }
    fn child_demand(&self, e: &Elements, p: Key, c: Key, heights: HeightOffers) -> Demand {
        let Pair {
            local,
            occupied: mut m,
        } = self.measures[c];
        if e.is_row_charge(c)
            && let Some(fit) = self.constrained_fit(c)
        {
            m.w = fit.size.w;
        }
        let content_column = e.slots[p].shape == Shape::Column
            && matches!(
                e.attrs[p].sizing.width,
                Length::Content | Length::BoundedContent(_)
            );
        if !content_column && matches!(heights, HeightOffers::Independent) {
            return m;
        }
        let a = &e.attrs[c];
        if content_column && a.rotation.mixes_axes() && a.sizing.height.weight().is_some() {
            // A Column does not grow its content width to a turned child's
            // empty allocation. The occupied slot still advances and clips normally.
            m.w = a.rotation.extent(local.w, local.h).0;
            return m;
        }
        if let Some(h) = heights.for_child(self, e, c) {
            m.w = a.rotation.extent(self.projected_local_width(e, c, h), h).0;
        }
        if content_column && e.slots[c].shape == Shape::Image && a.sizing.width_from_height() {
            m.w = m.w.max(local.min_w);
        }
        m
    }
    fn intrinsic_box(&mut self, e: &Elements, k: Key, b: BoxStyle, scale: f32) -> Demand {
        let shape = e.slots[k].shape;
        let plain = matches!(shape, Shape::Empty | Shape::El | Shape::Row | Shape::Column);
        #[cfg(test)]
        let plain = plain && !self.intrinsic.exhaustive;
        // Both outer dimensions and the automatic minimum resolve to pixels.
        // Do not skip the occurrence-specific work on either side of this call.
        if plain && let (Length::Px(w), Length::Px(h)) = (b.width, b.height) {
            #[cfg(test)]
            {
                self.intrinsic.fixed += 1;
            }
            let w = pixels(w, scale);
            return Demand {
                w,
                h: pixels(h, scale),
                min_w: w,
            };
        }
        // With no content, both intrinsic widths are just the resolved
        // padding. Even a memo hit costs more than sizing the empty box.
        if plain && e.slots[k].stats.direct == 0 {
            return Demand::default().outer(b, scale);
        }
        let heights = self.child_heights(e, k, None);
        let key = plain
            .then(|| {
                intrinsic::Input::new(
                    shape,
                    b,
                    scale,
                    e.children(k)
                        .iter()
                        .map(|&child| self.child_demand(e, k, child, heights)),
                )
            })
            .flatten();
        let miss = if let Some(key) = key {
            let (slot, hit) = self.intrinsic.lookup(key);
            if let Some(d) = hit {
                return d;
            }
            Some((slot, key))
        } else {
            None
        };
        let value = self.measure_box(e, k, b, heights, scale);
        if let Some((slot, key)) = miss {
            self.intrinsic.store(slot, key, value);
        }
        value
    }
    fn measure_box(
        &mut self,
        e: &Elements,
        k: Key,
        b: BoxStyle,
        heights: HeightOffers,
        scale: f32,
    ) -> Demand {
        let content = e.slots[k].shape.measure(
            e,
            k,
            &mut Measuring {
                layers: self,
                e,
                k,
                heights,
                gap: b.spacing.map(|v| pixels(v, scale)),
            },
        );
        content.outer(b, scale)
    }
    pub(super) fn invalidate_linear_operand(&mut self, e: &Elements, k: Key) {
        let pass = match (e.slots[k].shape, e.attrs[k].motion_effect) {
            (Shape::Row, MotionEffect::ContentWidth) => Measure,
            (Shape::Column, MotionEffect::ContentHeight | MotionEffect::OpeningHeight) => Reflow,
            _ => return,
        };
        e.attrs.motion.set_intrinsic_operand(k, None);
        self.enqueue(pass, k, e);
    }
    // Do not feed the sampled pixel size back into its own content goal.
    fn natural_measure(&mut self, e: &Elements, k: Key, axis: usize) -> Demand {
        let mut b = e.attrs[k].sizing;
        if axis == 0 {
            b.width = Length::Content;
        } else {
            b.height = Length::Content;
        }
        self.measure_box(
            e,
            k,
            b,
            self.child_heights(e, k, None),
            self.context[k].inputs.scale,
        )
    }
    // Independent content operands become available in dependency order: a
    // child's preferred width before Measure, or its wrapped height before
    // Reflow. Refresh the installed curve, not the result of the layout pass.
    fn refresh_length_operand(&mut self, e: &mut Elements, k: Key, i: usize) {
        if e.attrs.version.is_none() {
            return;
        }
        let a = &e.attrs[k];
        let effect = a.motion_effect;
        if i == 0
            && a.reflow_change() == Some(0)
            && e.attrs.authored(k).sizing.width == Length::Content
        {
            let w = self.natural_measure(e, k, 0).w;
            e.attrs
                .motion
                .reflow_operand(k, 0, w / self.context[k].inputs.scale);
            self.constrained.discard(k);
            return;
        }
        let natural = match (i, effect) {
            (0, MotionEffect::ContentWidth)
            | (1, MotionEffect::ContentHeight | MotionEffect::OpeningHeight) => false,
            (0, MotionEffect::RowKeyframes(true)) | (1, MotionEffect::ColumnKeyframes(true)) => {
                true
            }
            _ => return,
        };
        let scale = self.context[k].inputs.scale;
        let b = a.sizing;
        let opening = effect == MotionEffect::OpeningHeight;
        let column =
            opening || effect == MotionEffect::ContentHeight && e.slots[k].shape == Shape::Column;
        let row = effect == MotionEffect::ContentWidth && e.slots[k].shape == Shape::Row;
        let content = if column || row {
            // Read the ordinary intrinsic demand, not the sampled box.
            e.attrs.motion.intrinsic_operand(k).unwrap_or_else(|| {
                #[cfg(test)]
                {
                    self.content_operand_edges += e.children(k).len();
                }
                if row {
                    return self.natural_measure(e, k, 0).w;
                }
                let mut cx = self.reflow_context(e, k, Basis::Offered, Length::Content);
                let height = Shape::Column.reflow(e, k, &mut cx).fit;
                if opening { height / scale } else { height }
            })
        } else {
            e.children(k).first().map_or(0., |&c| {
                if i == 0 {
                    self.measures[c].occupied.w
                } else {
                    self.fit[c].size.h
                }
            })
        };
        if natural {
            let [top, right, bottom, left] = b.padding.map(|v| pixels(v, scale));
            let target = if i == 0 {
                content + (left + right)
            } else {
                content + top + bottom
            };
            e.measured_length_operand(k, i, target, self.viewport);
        } else if opening {
            e.attrs.motion.open_height(k, content);
        } else {
            e.attrs.bind_measured_size(k, content, scale);
            if column || row {
                e.attrs.motion.set_intrinsic_operand(k, Some(content));
            }
        }
        if e.attrs[k].sizing.axis(i) != b.axis(i) {
            self.constrained.discard(k);
        }
        if matches!(
            effect,
            MotionEffect::ContentHeight | MotionEffect::OpeningHeight
        ) && let Length::Px(px) = e.attrs[k].sizing.height
            && self
                .fit
                .get(k)
                .is_none_or(|old| old.size.h != pixels(px, scale))
            && let Some(p) = e.layout_parent(k)
        {
            self.constrained.discard(p);
        }
    }
    pub(super) fn measured_wrap_width(&self, c: Key) -> (f32, f32) {
        let measure = self.measures[c];
        (measure.occupied.w, measure.local.min_w)
    }
    fn measure(&mut self, e: &mut Elements, k: Key, initial: bool) {
        let c = self.context[k].inputs;
        let attrs = &e.attrs[k];
        // A new leaf has no child shares or cross offers to clear. Neither
        // literal nor filling widths need projection at a fixed height. Keep
        // the shape's own work (including glyphs and editor metrics).
        if initial
            && e.slots[k].stats.direct == 0
            && attrs.sizing.width.definite()
            && matches!(attrs.sizing.height, Length::Px(_))
            && !attrs.rotation.projects_box()
            && attrs.line_floor.is_none()
        {
            let local = self.intrinsic_box(e, k, attrs.sizing, c.scale);
            self.measures.bind(
                k,
                e.slots[k].index,
                Pair {
                    local,
                    occupied: local,
                },
            );
            return;
        }
        let b = attrs.sizing.without_weights();
        let shape = e.slots[k].shape;
        let cross = (shape.passes_cross_height()
            && self.context[k].inline_host.is_none()
            && e.slots[k].stats.children.height_reader
            && self.context[k].inner_offer.is_none())
        .then(|| {
            let pad = pixels(b.padding[0], c.scale) + pixels(b.padding[2], c.scale);
            let one = self.measure_cross_slots(e, k);
            let natural = b.height.resolve(one + pad, || c.scale);
            let outer = self
                .known_height_edge(e, k)
                .map_or(natural, |edge| edge.resolve_height(e, k, natural));
            (outer - pad).max(0.)
        });
        let old_cross = match cross {
            Some(h) => self.natural_cross.insert(k, h),
            None => self.natural_cross.remove(k),
        };
        if old_cross != cross {
            self.refresh_child_offers(e, k);
        }
        if e.slots[k].stats.children.late_nonfill() && shape.allots_width() {
            for &c in e.children(k) {
                if e.is_row_charge(c) {
                    let old = self.constrained.fits.get(c).map(|f| f.size.w);
                    let w = self
                        .intrinsic_fit(e, c, Constraint::Assigned(self.measures[c].local.w))
                        .size
                        .w;
                    if old != Some(w) {
                        self.enqueue(Flow, k, e);
                    }
                }
            }
        }
        if shape == Shape::Column {
            self.measure_column_slots(e, k);
        }
        let m = self.intrinsic_box(e, k, b, c.scale);

        // Keep the site-independent demand in the memo, including on a closed move.
        if shape == Shape::WrappedColumn
            && (shape.measures_packed_width(b.width) || e.slots[k].stats.children.height_reader)
        {
            if b.height.limits_column_height() || e.slots[k].stats.children.height_reader {
                let inner = self.single_inner(e, k, m.w);
                let known_inner =
                    matches!(b.width, Length::Px(_)) || Self::uses_single_column(e, k);
                for &child in e.children(k) {
                    if e.slots[child].stats.own.reflows_height
                        && !e.fit_reads_height_offer(child)
                        && (known_inner || !self.reads_width_offer(e, child))
                    {
                        self.intrinsic_fit(e, child, Constraint::Available(inner));
                    }
                }
            }
            if e.slots[k].stats.children.height_reader {
                self.refresh_child_offers(e, k);
            }
        }
        let mut m = if shape.measures_packed_width(b.width) {
            self.packed_demand(e, k, m, self.known_height_edge(e, k))
        } else {
            m
        };
        let edge = if shape.projects_height(&e.attrs[k]) {
            if e.intrinsic_prose_box(k) {
                Some(document::intrinsic_edge(e, k, m))
            } else {
                self.known_height_edge(e, k)
            }
        } else {
            None
        };
        if shape == Shape::Image
            && b.width_from_height()
            && let Some(edge) = edge
            && let Some(w) = shapes::image_width_at_height(e, k, edge.resolve_height(e, k, m.h))
        {
            m.w = w;
        }
        // A height-filled linear wrapper keeps its intrinsic minimum when a
        // projected child shrinks. El instead follows the child's final width.
        if matches!(shape, Shape::Row | Shape::Column)
            && e.slots[k].stats.own.height_reader
            && b.height.weight().is_some()
        {
            m.w = m.w.max(m.min_w);
        }
        let floor = e.attrs[k]
            .line_floor
            .filter(|_| e.parent_shape(k) == Some(Shape::WrappedRow));
        m.min_w = wrap_minimum(floor, m.w, m.min_w, || c.scale);
        let rotation = e.attrs[k].rotation;
        let local = m;
        if rotation.projects_box() {
            let h = if b.height.weight().is_some() {
                edge.map_or(m.h, |edge| edge.resolve_height(e, k, m.h))
            } else {
                m.h
            };
            let (w, h) = rotation.extent(m.w, h);
            m = Demand {
                w,
                h,
                min_w: rotation.extent(m.min_w, m.h).0,
            };
        }
        let previous = self.measures.get(k).copied();
        self.measures
            .bind(k, e.slots[k].index, Pair { local, occupied: m });
        if initial {
            return;
        }
        let old_local = previous.map(|p| p.local);
        if old_local.is_none_or(|s| s.w != local.w) {
            self.enqueue(Flow, k, e);
        }
        if old_local.is_none_or(|s| s.h != local.h) {
            self.enqueue(Reflow, k, e);
            // An unsplit Column offers this fill its local natural height,
            // even if a quarter turn hides that change on the occupied axis.
            if rotation.mixes_axes()
                && b.height.weight().is_some()
                && let Some(p) = e.layout_parent(k)
                && e.slots[p].shape == Shape::Column
                && !e.attrs[p].sizing.height.definite()
            {
                self.enqueue(Place, p, e);
            }
        }
        if rotation.projects_box()
            && b.width.weight().is_some()
            && old_local.is_none_or(|s| s.w != local.w || s.min_w != local.min_w)
            && e.parent_shape(k).is_some_and(Shape::allots_width)
        {
            self.parent(Flow, k, e);
        }
        let old = previous.map(|p| p.occupied);
        if old != Some(m) {
            self.parent(Measure, k, e);
            if let Some(p) = e.layout_parent(k)
                && e.partitions_wrap(p)
                && e.attrs.version.is_some()
                && e.attrs.authored(k).motion_effect.keyframe_axis().is_none()
                && old
                    .is_none_or(|s| s.w != m.w || s.min_w != m.min_w && b.width.weight().is_some())
            {
                e.slots[p].change.wrap_operand = changes::WrapFit::Partition;
            }
            if old.is_none_or(|s| s.w != m.w) {
                self.enqueue(Flow, k, e);
                if let Some(p) = e.layout_parent(k) {
                    let parent = e.slots[p].shape;
                    if parent == Shape::Row
                        && e.attrs[p].motion_effect == MotionEffect::ContentWidth
                    {
                        // Parent Measure is already enqueued above.
                        e.attrs.motion.set_intrinsic_operand(p, None);
                    }
                    if parent.reads_flow(
                        e.attrs[p].sizing.width,
                        FlowInput::ChildWidth(e.attrs[k].sizing.width),
                    ) {
                        self.enqueue(Flow, p, e);
                    }
                }
            }
            if old.is_none_or(|s| s.min_w != m.min_w)
                && e.attrs[k].sizing.width.weight().is_some()
                && e.parent_shape(k) == Some(Shape::WrappedRow)
            {
                self.parent(Flow, k, e);
            }
            // Column's natural demand charges a fill child's measured basis,
            // independent of the child's width-dependent fit.
            if old.is_none_or(|s| s.h != m.h)
                && e.attrs[k].sizing.height.weight().is_some()
                && let Some(p) = e.layout_parent(k)
                && e.slots[p].shape.allots_height()
                && e.attrs[p].sizing.height.fits_content_height()
            {
                self.enqueue(Reflow, p, e);
            }
            if old.is_none_or(|s| s.w != m.w || s.h != m.h) {
                self.enqueue(Reflow, k, e);
                // A side float searches for a band with its *measured*
                // dimensions before placing the reflowed box. Its actual fit
                // and even the document's aggregate measure can stay equal.
                if e.intrinsic_prose_box(k) {
                    self.parent(Reflow, k, e);
                }
            }
        }
    }
    pub fn text_changed(&mut self, k: Key, e: &Elements) {
        if e.slots[k].shape == Shape::Text {
            self.text.samples.text_changed(k);
        }
        if let Some(r) = self.runs.get_mut(k) {
            r.invalid = true
        }
        self.enqueue(Measure, k, e);
    }
    fn width_for(&self, e: &Elements, k: Key, edge: Constraint, height: Option<f32>) -> Width {
        let b = e.attrs[k].sizing;
        let outer = if let Constraint::Imposed(w) = edge {
            w
        } else if matches!(b.width, Length::Px(_)) {
            // A pixel width needs no incoming offer, including before its Row's split.
            self.measures[k].local.w
        } else if let Constraint::Assigned(w) = edge
            && b.width.weight().is_some()
        {
            // The allocator has already applied the child's bounds and content.
            w
        } else {
            self.resolved_width(
                e,
                k,
                edge,
                height.map_or_else(
                    || self.measures[k].local.w,
                    |h| self.projected_local_width(e, k, h),
                ),
            )
        };
        let scale = self.context[k].inputs.scale;
        let [_, r, _, l] = b.padding.map(|v| pixels(v, scale));
        let inner = if !matches!(edge, Constraint::Imposed(_)) && Self::uses_single_column(e, k) {
            // Child offers use the single-column basis, never the packed width.
            let one = e
                .children(k)
                .iter()
                .map(|c| self.measures[*c].occupied.w)
                .fold(0., f32::max);
            (b.width.resolve(one + (r + l), || scale) - (r + l)).max(0.)
        } else {
            (outer - (r + l)).max(0.)
        };
        Width {
            outer,
            inner,
            new_edge: false,
            child_height: height.filter(|_| {
                e.slots[k].stats.children.height_reader
                    && (e.slots[k].shape.passes_cross_height() || e.slots[k].shape.allots_height())
            }),
        }
    }
    fn store_width(&mut self, k: Key, width: Width) -> Option<Width> {
        // The shared fragments belong to the width that produced them. A
        // different ordinary solve retires, rather than overwrites, that proof.
        if !self.constrained.accepts(k, width) {
            self.constrained.discard(k);
        }
        self.width.insert(k, width)
    }
    fn flow(&mut self, e: &mut Elements, k: Key) {
        if let Some(slot) = e.slots[k].slot {
            let p = e.slots[k].parent.expect("mounted root");
            let h = self.known_height_edge(e, k).filter(|_| {
                e.slots[k].stats.own.height_reader && e.attrs[k].sizing.height.weight().is_some()
            });
            self.offers.insert(
                k,
                WidthOffer {
                    axis: if slot.host_width() {
                        Constraint::Available(self.sites[p].width)
                    } else {
                        Constraint::Natural
                    },
                    break_before: false,
                    projected_height: h
                        .map(|edge| edge.resolve_height(e, k, self.measures[k].local.h)),
                },
            );
        }
        let edge = self.offers[k];
        let width = self.width_for(e, k, edge.axis, edge.projected_height);
        let Width { outer, inner, .. } = width;
        let old = self.store_width(k, width);
        if old.is_some_and(|w| w.outer != outer || w.inner != inner) {
            self.enqueue(Reflow, k, e);
        }
        if e.slots[k].stats.direct == 0 {
            return;
        }
        let offer_children = old
            .is_none_or(|w| w.inner != inner || w.new_edge || w.child_height != width.child_height);
        self.child_widths(e, k, inner, offer_children, Basis::Offered);
    }
    fn in_document_flow(&self, e: &Elements, k: Key) -> bool {
        e.slots[k].shape == Shape::Paragraph
            && e.parent_shape(k) == Some(Shape::TextColumn)
            && !e.attrs[k].rotation.mixes_axes()
            && e.float_side(k).is_none()
    }
    fn reflow_context(
        &mut self,
        e: &Elements,
        k: Key,
        basis: Basis,
        height: Length,
    ) -> ReflowCx<'_> {
        let b = e.attrs[k].sizing;
        let scale = self.context[k].inputs.scale;
        ReflowCx {
            basis,
            gap: b.spacing.map(|v| pixels(v, scale)),
            padding: b.padding.map(|v| pixels(v, scale)),
            height,
            scale,
            measured_height: match height {
                Length::Px(px) => pixels(px, scale),
                _ => self.measures[k].local.h,
            },
            row_offer: 0.,
            layers: self,
        }
    }
    fn box_fit(&mut self, e: &Elements, k: Key, width: Width, basis: Basis, a: &Attrs) -> Fit {
        let height = a.sizing.height;
        // A fixed box needs no content fit. Use the current declaration, not
        // Measure's height: a content animation can bind its first pixel value
        // just before Reflow. Prose still owes fragments and inline sites.
        if let Length::Px(px) = height
            && !e.slots[k].shape.has_prose_sites()
        {
            let h = pixels(px, self.context[k].inputs.scale);
            return Fit::from_heights(a, width.outer, h.into(), 0.);
        }
        let mut cx = self.reflow_context(e, k, basis, height);
        let heights = e.slots[k].shape.reflow(e, k, &mut cx);
        Fit::from_heights(a, width.outer, heights, cx.row_offer)
    }
    fn reflow(&mut self, e: &mut Elements, k: Key, initial: bool) {
        let n = &e.slots[k];
        let a = &e.attrs[k];
        let b = a.sizing;
        let width = self.width[k];
        // Resolve the natural operand with the current width. Reuse the sites
        // that this ordinary pass produced; never lay out a paragraph twice.
        let (known, a) = if e.attrs.version.is_some()
            && a.reflow_change() == Some(1)
            && e.attrs.authored(k).sizing.height == Length::Content
        {
            let scale = self.context[k].inputs.scale;
            let measured = self.natural_measure(e, k, 1).h;
            let mut cx = self.reflow_context(e, k, Basis::Offered, Length::Content);
            cx.measured_height = measured;
            let content = n.shape.reflow(e, k, &mut cx).fit;
            let offer = cx.row_offer;
            e.attrs.motion.reflow_operand(k, 1, content / scale);
            self.constrained.discard(k);
            let sampled = &e.attrs[k];
            let h = sampled.sizing.height.resolve(content, || scale);
            (
                Some(Fit::from_heights(sampled, width.outer, h.into(), offer)),
                sampled,
            )
        } else {
            (self.use_fit(k, width), a)
        };
        if self.in_document_flow(e, k)
            && n.parent
                .is_none_or(|p| self.use_fit(p, self.width[p]).is_none())
        {
            self.constrained.discard(k);
            self.paragraphs.invalidate_lines(k);
            self.parent(Reflow, k, e);
            return;
        }
        let next = known.unwrap_or_else(|| self.box_fit(e, k, width, Basis::Offered, a));
        let Fit {
            size: fit, local, ..
        } = next;
        let h = fit.h;
        let previous = self.fit.insert(k, next);
        if initial {
            return;
        }
        let old = previous.map(|f| f.size);
        if n.shape.allots_height()
            || matches!(
                n.shape,
                Shape::WrappedRow | Shape::Paragraph | Shape::TextColumn
            )
            || old != Some(fit)
            || previous.is_none_or(|p| p.local != local)
        {
            self.enqueue(Place, k, e);
        }
        if a.rotation.mixes_axes()
            && b.height.reads_fill_content()
            && previous.is_none_or(|f| f.local.h != local.h)
            && e.parent_shape(k).is_some_and(Shape::allots_height)
        {
            // Vertical sharing reads local content, not the rotated slot.
            self.parent(Place, k, e);
        }
        if n.shape.packs_width(b.width)
            || (a.rotation.mixes_axes() && previous.is_none_or(|f| f.local != local))
        {
            self.packed_width_reader(e, k);
        }
        if old != Some(fit)
            && let Some(p) = e.layout_parent(k)
        {
            let height_changed = old.is_none_or(|s| s.h != h);
            match e.slots[p].shape {
                host if host.offers_inner_height() => {
                    if old.is_none_or(|s| s.min_h != fit.min_h || s.h != h)
                        && (e.attrs[p].sizing.height.fits_content_height()
                            || matches!(
                                e.attrs[p].motion_effect,
                                MotionEffect::ContentHeight
                                    | MotionEffect::ReflowParent(1)
                                    | MotionEffect::ColumnKeyframes(true)
                            ))
                    {
                        self.enqueue(Reflow, p, e);
                    }
                    if (height_changed
                        && (host == Shape::Slider || e.alignment(k, 1) != Alignment::Start))
                        || (old.is_none_or(|s| s.w != fit.w) && host.reads_placed_width(e, k))
                    {
                        self.enqueue(Place, p, e);
                    }
                }
                Shape::WrappedColumn => {
                    self.enqueue(Reflow, p, e);
                    self.enqueue(Place, p, e);
                }
                Shape::Column => {
                    if old.is_none_or(|s| s.w != fit.w || height_changed)
                        && Shape::Column.reads_placed_width(e, k)
                    {
                        self.enqueue(Place, p, e);
                    }
                    if old.is_none_or(|s| s.min_h != fit.min_h)
                        && e.attrs[p].sizing.height.fits_content_height()
                    {
                        self.enqueue(Reflow, p, e);
                    }
                    if height_changed {
                        self.invalidate_linear_operand(e, p);
                        if e.attrs[p].sizing.height.fits_content_height()
                            && b.height.weight().is_none()
                        {
                            self.enqueue(Reflow, p, e);
                        }
                        if e.attrs[p].sizing.height.definite()
                            && (b.height.weight().is_none() || b.height.reads_fill_content())
                        {
                            self.enqueue(Place, p, e);
                        }
                    }
                }
                _ => self.enqueue(Reflow, p, e),
            }
        }
    }
    pub(super) fn slider_track(&self, e: &Elements, k: Key, scale: f32) -> [f64; 2] {
        let track = self.authored(e.slider_slot(k, 0).expect("public slider track"));
        [track.x - self.authored(k).x, track.width].map(|v| f64::from(v) / f64::from(scale))
    }
    fn adjust_box(&mut self, e: &Elements, k: Key, job: Job) {
        #[cfg(test)]
        {
            self.placement_work.moves += usize::from(job == Job::Move);
            self.placement_work.resizes += usize::from(job == Job::Resize);
        }
        let Placement::Box { offset: [x, y], .. } = self.placement[k] else {
            unreachable!()
        };
        let site = &mut self.sites[k];
        site.x = x;
        site.y = y;
        if job == Job::Resize {
            // Only unturned leaves without child offers can arrive here.
            site.width = self.fit[k].local.w;
            self.frames[k].get_mut().width = site.width;
            self.exits.visual_changed(k);
            self.box_changed(e, k, &e.attrs[k]);
        } else {
            self.site_changed(e, k);
        }
    }
    fn box_changed(&mut self, e: &Elements, k: Key, attrs: &Attrs) {
        if attrs.animation.has_exit() || e.slots[k].stats.captures_fill() {
            self.exits.changed(k);
        }
        if attrs.scroll.port() {
            self.scroll.resize(k);
        }
        self.site_changed(e, k);
    }
    fn site_changed(&mut self, e: &Elements, k: Key) {
        if let Some(p) = e.layout_parent(k) {
            if e.attrs[p].scroll.port() {
                self.scroll.resize(p);
                self.enqueue(PaintContext, p, e);
            }
            if !e.sliders.is_empty()
                && e.slots[p].shape == Shape::Slider
                && e.slider_slot(p, 0) == Some(k)
            {
                self.navigation_changed = true;
            }
        }
        if !self.jobs[PaintContext as usize].contains(k) {
            self.enqueue(PaintContext, k, e);
        }
    }
    fn place(&mut self, e: &Elements, k: Key) {
        #[cfg(test)]
        {
            self.placement_work.solves += 1;
            if e.slots[k].shape == Shape::Paragraph {
                self.paragraphs.assert_final_width(k, self.width[k].inner);
            }
        }
        let attrs = &e.attrs[k];
        let rotation = attrs.rotation;
        let placed = |size: Size, [x, y]: [f32; 2]| {
            let local = Rect {
                x,
                y,
                width: size.w,
                height: size.h,
            };
            (rotation.slot(local), local)
        };
        let role = e.slots[k].slot;
        let (slot, local) = if let Some(slot) = role {
            self.placement.remove(k);
            let host = self.sites[e.slots[k].parent.expect("mounted root")];
            let height = if slot.host_height() {
                Constraint::Available(host.height)
            } else {
                Constraint::Natural
            };
            let size = Fit::local_at(&self.fit, e, k, height, attrs);
            placed(size, slot.offset(host, size.turned(rotation), attrs))
        } else {
            match self.placement[k] {
                Placement::Inline(_) => {
                    let local = self.paragraphs.site(k);
                    (rotation.slot(local), local)
                }
                Placement::Occupied(_) => {
                    let slot = self.paragraphs.site(k);
                    let local = if rotation.mixes_axes() {
                        let edge = if e.intrinsic_prose_box(k) {
                            document::intrinsic_edge(e, k, self.measures[k].local)
                        } else {
                            document::BLOCK_HEIGHT
                        };
                        let size = Fit::local_at(&self.fit, e, k, edge, attrs);
                        Rect {
                            width: size.w,
                            height: size.h,
                            ..slot
                        }
                    } else {
                        slot
                    };
                    (slot, local)
                }
                Placement::Box { offset, height } => {
                    placed(Fit::local_at(&self.fit, e, k, height, attrs), offset)
                }
            }
        };
        let old = self.sites.insert(k, local);
        let changed = old != Some(local);
        let Rect { width, height, .. } = local;
        if changed {
            self.exits.visual_changed(k);
        }
        if changed && e.slots[k].stats.mounts != 0 {
            let dw = old.is_none_or(|f| f.width != width);
            let dh = old.is_none_or(|f| f.height != height);
            for (slot, c) in e.nearby(k) {
                if dw && slot.host_width() && self.reads_width_offer(e, c) {
                    self.enqueue(Flow, c, e);
                }
                if dh && slot.host_height() && e.slots[c].stats.reads_anchor_height {
                    for p in [Context, Measure, Flow] {
                        self.enqueue(p, c, e);
                    }
                }
                if slot.reads_placement(dw, dh, &e.attrs[c]) {
                    self.enqueue(Place, c, e);
                }
            }
        }
        let frame = self.frames.entry(k).unwrap().or_default().get_mut();
        let resized = frame.width != slot.width || frame.height != slot.height;
        if resized || changed {
            frame.width = slot.width;
            frame.height = slot.height;
            self.box_changed(e, k, attrs);
        }
        // Nearby already consumed the settled extents above. A leaf has no
        // outgoing offers, so don't load its context and row basis again.
        if e.slots[k].stats.direct == 0 {
            return;
        }
        e.slots[k].shape.place_children(
            e,
            k,
            &mut PlaceCx {
                scale: self.context[k].inputs.scale,
                row_offer: self.fit[k].row_offer,
                layers: self,
                e,
                height,
                width,
            },
        );
    }
    fn paint_context(&mut self, e: &Elements, k: Key) {
        let (local, moved) = self.resolve_world(e, k);
        let parent = e.slots[k].parent;
        let a = &e.attrs[k];
        let inherited = parent.map(|p| self.paint[p]);
        let scale = self.context[k].inputs.scale;
        let content = parent.and_then(|p| {
            if self.scroll.exhaustive() {
                None
            } else if e.slots[k].slot.is_none() && e.attrs[p].scroll.port() {
                Some(p)
            } else {
                self.paint[p].content
            }
        });
        if moved && a.scroll.port() {
            // Direct overflow uses rounded world edges. A translated port can
            // change pixel phase without changing any of its local extents.
            self.scroll.resize(k);
        }
        let previous = self.scroll.view(k);
        let editor = paint::editor_viewport(e, self, k, scale, self.context[k].text_align);
        let geometry = Coordinates {
            sites: &self.sites,
            frames: &self.frames,
            placement: &self.placement,
        };
        let view = self.scroll.settle(e, k, local, geometry, scale, editor);
        if !e.slots[k].stats.stops.is_empty()
            && (view.range != previous.range
                || view.policy != previous.policy
                || view.scale != previous.scale
                || view.emit != previous.emit
                || view.axes.map(|p| p.epoch) != previous.axes.map(|p| p.epoch))
        {
            self.focus_ports_changed = true;
        }
        if view != previous {
            self.exits.visual_changed(k);
            if self.scroll.recorded(k).is_some() {
                self.enqueue(Project, k, e);
            }
            let draw = view.policy != previous.policy
                || view.scale != previous.scale
                || view.range != previous.range
                || view.offset() != previous.offset();
            self.invalidate_composition(
                k,
                e.depth(k),
                if draw { Outputs::Both } else { Outputs::Hit },
            );
        }
        let gradient = if a.font_gradient.len != 0 {
            Some((k, e.slots[k].ink_revision))
        } else if a.color.is_some() {
            None
        } else {
            inherited.and_then(|p| p.gradient)
        };
        let color = if gradient.is_some() {
            0xff
        } else {
            a.color
                .or_else(|| inherited.map(|p| p.color))
                .unwrap_or(0xff)
        };
        let rules = [a.underline, a.strike]
            .into_iter()
            .enumerate()
            .fold(0u8, |mask, (i, b)| {
                mask | (u8::from(
                    b.unwrap_or_else(|| inherited.is_some_and(|p| p.rules & (1 << i) != 0)),
                ) << i)
            });
        let shape = e.slots[k].shape;
        let ctx = self.context[k];
        let escaping = e.slots[k].slot.is_some_and(Slot::escapes);
        let next = paint::PaintContext {
            content,
            color,
            gradient,
            rules,
            scale,
            content_scroll: view.offset(),
            scrollport: a.scroll.port(),
            bars: view.range != [0.; 2],
            transformed: a.posed() || inherited.is_some_and(|p| p.transformed),
            zoom: inherited.map_or(1., |p| p.zoom) * a.pose.zoom.abs(),
            text_align: ctx.text_align,
            ..Default::default()
        }
        .geometry(e, k, local, self.viewport, inherited, content.is_none());
        let (f, clip, outer, offset) = (next.frame, next.clip, next.boundary, next.offset);
        let old = self.paint.get(k).copied();
        if !moved && old == Some(next) {
            return;
        }
        self.paint.insert(k, next);
        if old.is_some_and(|p| p.frame != f || p.content != next.content) {
            self.outer_window_changed(e, k);
        }
        if !moved
            && self.scroll.recorded(k).is_some()
            && shape != Shape::Multiline
            && old.is_some_and(|p| {
                PaintContext {
                    content_scroll: next.content_scroll,
                    ..p
                } == next
            })
        {
            self.enqueue(Project, k, e);
            return;
        }
        if !e.slots[k].stats.stops.is_empty()
            && old.is_none_or(|p| {
                p.frame != f
                    || p.zoom != next.zoom
                    || (e.slots[k].shape == Shape::Slider && p.scale != next.scale)
            })
        {
            self.navigation_changed = true;
        }
        let content_edge = old.and_then(|p| p.content) != content;
        if content_edge {
            // Initialize storage when a key enters scroll content, not up to a
            // distant ordinal on its first reveal. None is not a projection.
            if content.is_some() {
                self.projection_jobs.prepare_slot(k);
                self.hit_locals.remove(k);
                self.projected.insert(k, Default::default());
                #[cfg(test)]
                {
                    self.scroll.counts.content_slots += 1;
                }
            } else {
                self.projected.remove(k);
                self.hit_locals.remove(k);
            }
        }
        // A local recording starts at (0,0) in an open plane. An origin-only
        // change invalidates reach and the parent's call, not the shell. A
        // leaf can also keep its whole program. Independent edits win.
        if content.is_some()
            && !content_edge
            && e.order(k).tags.is_empty()
            && ctx.inline_host.is_none()
            && !shape.editor()
            && !shape.has_prose_sites()
            && !a.scroll.tracked()
            && !a.has_art()
            && !a.posed()
            && !a.decor.active()
            && !matches!(shape, Shape::Image | Shape::Video)
            && old.is_some_and(|p| {
                p.frame.width == f.width
                    && p.frame.height == f.height
                    && paint::PaintContext {
                        frame: f,
                        clip: f,
                        child_clip: f,
                        ..p
                    } == next
            })
        {
            let job = if e.children(k).is_empty() {
                Job::Rebase
            } else {
                // The shell can be shared, but child calls still need their
                // final origins (including inherited f32 rounding).
                for &child in e.children(k) {
                    self.enqueue(PaintContext, child, e);
                }
                Job::Full
            };
            self.jobs[Compose as usize].push(e.depth(k), k, job);
            return;
        }
        if content_edge
            || (content.is_some() && old.is_none_or(|p| p.frame != f || p.zoom != next.zoom))
        {
            self.invalidate_composition(k, e.depth(k), Outputs::Both);
        }
        if let Some(p) = ctx.inline_host {
            let hit =
                a.actions.any() && old.is_none_or(|ctx| ctx.scale != next.scale || ctx.frame != f);
            self.invalidate_composition(
                p,
                e.depth(p),
                if hit { Outputs::Both } else { Outputs::Draw },
            );
        }
        let child_clip_changed = old.is_none_or(|p| p.child_clip != next.child_clip);
        let geometry_changed = old
            .is_none_or(|p| p.frame != f || p.clip != clip || p.boundary != outer)
            || (a.posed() && child_clip_changed);
        let color_changed = old.is_none_or(|p| p.color != color || p.gradient != gradient);
        if color_changed && a.animation.has_exit() {
            self.exits.changed(k);
        }
        let space_changed =
            old.is_none_or(|p| p.transformed != next.transformed || p.zoom != next.zoom);
        let inputs_changed =
            space_changed || old.is_none_or(|p| p.rules != rules || p.offset != offset);
        let port_changed =
            old.is_none_or(|p| p.scrollport != next.scrollport || p.bars != next.bars);
        let port_changed = (next.scrollport || old.is_some_and(|p| p.scrollport))
            && (port_changed
                || geometry_changed
                || child_clip_changed
                || old.is_none_or(|p| p.scale != next.scale || p.escape_clip != next.escape_clip));
        if port_changed && next.scrollport && self.scroll.recorded(k).is_some() {
            self.enqueue(Project, k, e);
        }
        let guarded = a.clip_nearby && e.slots[k].stats.escapes > 0;
        let draw = port_changed
            || guarded
            || a.posed()
            || (space_changed && (a.background.is_some() || a.has_art()))
            || shape == Shape::Paragraph
            || a.decor.active()
            || shape.reads_paint_context(a, old, next);
        let hit = port_changed
            || (guarded
                || escaping
                || a.posed()
                || a.actions.any()
                || shape == Shape::Paragraph
                || a.decor.radius != [0.; 4])
                && (geometry_changed || old.is_none_or(|p| p.scale != next.scale));
        if let Some(outputs) = Outputs::changed(draw, hit) {
            self.invalidate_composition(k, e.depth(k), outputs);
        }
        let outer_clip_changed = old.is_none_or(|p| p.clip != clip);
        let frame_changed = moved || old.is_none_or(|p| p.frame != f);
        let deferred = old.is_some_and(|p| p.deferred_children);
        let origin_changed =
            deferred || moved || old.is_none_or(|p| p.frame.x != f.x || p.frame.y != f.y);
        let escape_clip_changed = old.is_none_or(|p| p.escape_clip != next.escape_clip);
        let content_changed = old.is_none_or(|p| {
            (self.scroll.exhaustive() && p.content_scroll != next.content_scroll)
                || p.scrollport != next.scrollport
        });
        // Layout-only branches have no paint, clips, navigation, scroll or
        // input readers. Don't replace a Place sweep with a PaintContext sweep.
        // A new reader reopens the deferred boundary in invalidate_changes.
        if old.is_some()
            && (origin_changed || child_clip_changed || outer_clip_changed)
            && !color_changed
            && !inputs_changed
            && !content_changed
            && !content_edge
            && !escape_clip_changed
            && content.is_none()
            && e.slots[k].stats.direct != 0
            && e.slots[k].stats.mounts == 0
            && !e.slots[k].stats.draw.needs_world()
        {
            self.paint[k].deferred_children = true;
            self.has_deferred_paint = true;
            // A changed stationary clip alone cannot move a layout frame.
            if moved {
                self.pending_origins.set(true);
            }
            return;
        }
        if deferred
            || child_clip_changed
            || escape_clip_changed
            || color_changed
            || inputs_changed
            || outer_clip_changed
            || frame_changed
            || content_edge
        {
            for &child in e.owned(k) {
                if deferred && let Some(p) = self.paint.get_mut(child) {
                    p.deferred_children = true;
                }
                if origin_changed
                    || content_edge
                    || (content_changed && e.slots[child].slot.is_none())
                    || escape_clip_changed
                    || child_clip_changed
                    || inputs_changed
                    || (color_changed && e.attrs[child].color.is_none())
                    || (outer_clip_changed && e.slots[child].shape == Shape::Image)
                    || (frame_changed && e.attrs[child].posed())
                {
                    self.enqueue(PaintContext, child, e);
                }
            }
        } else if content_changed {
            // A position-only update need not even inspect host-owned mounts.
            for &child in e.children(k) {
                self.enqueue(PaintContext, child, e);
            }
        }
    }
}

#[cfg(test)]
impl Layers {
    pub(super) fn assert_same_mount(&self, k: Key, other: &Self, peer: Key) {
        assert_eq!(self.context[k], other.context[peer], "context {k:?}");
        assert!(self.measures[k] == other.measures[peer]);
        self.assert_same_layout(k, other, peer);
    }
    pub(super) fn assert_same_layout(&self, k: Key, other: &Self, peer: Key) {
        assert!(self.width[k] == other.width[peer]);
        assert_eq!(self.offers[k], other.offers[peer]);
        assert_eq!(self.fit[k], other.fit[peer]);
        assert_eq!(self.placement.get(k), other.placement.get(peer));
        assert_eq!(self.occupied_site(k), other.occupied_site(peer));
    }
    pub(super) fn profile_measurements(&self) {
        self.measures.profile();
        self.intrinsic.profile();
    }
}
impl Layers {
    pub(super) fn base_bytes<const FUNDED: bool>(keys: u128, owners: u128, mounts: u128) -> u128 {
        use base_price::{array, secondary_field};
        macro_rules! bill { ($($map:ident),+) => { 0 $(+ secondary_field::<FUNDED,_,_>(keys, |s: &Self| &s.$map))+ }; }
        let queues = Project as u128 * WorkSet::<Job>::base_bytes::<FUNDED>(keys, owners);
        let ranks = if mounts != 0 {
            WorkSet::<u8>::base_bytes::<FUNDED>(keys, mounts.min(MAX_DEPTH as u128) + 1)
        } else {
            0
        };
        let trace = 0;
        #[cfg(test)]
        let trace = trace + array::<FUNDED, (Pass, u64, Outputs)>((Project as u128 + 1) * owners);
        queues
            + trace
            + ranks
            + layer_maps!(bill)
            + constrained::Constrained::base_bytes::<FUNDED>(keys)
            + Measurements::base_bytes::<FUNDED>(keys, owners)
            + intrinsic::Intrinsic::base_bytes::<FUNDED>(owners)
            + array::<FUNDED, capacity::Bound>(2 * owners.max(1).next_power_of_two())
    }
}
