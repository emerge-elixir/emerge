//! Solve sum(child_length(unit)) = remaining outer pixels. A min/max tree is
//! piecewise either a fixed extent or a ray through zero. Find the interval
//! containing the shared unit, then divide its residual among the free rays.
//! No second child order, intermediate layout or per-child scratch.
use super::*;
mod restarts;
#[cfg(test)]
mod tests;
mod wrapped;
#[cfg(test)]
thread_local! {
    static ENDPOINT_GROUPS: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
    static WRAP_EDGES: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
}

#[derive(Clone, Copy)]
pub(super) struct Slot<'a> {
    length: Length,
    content: f32,
    minimum: f32, // additional outer constraint supplied by the group, in device pixels
    scale: f32,
    raw: &'a [u8],
}
impl<'a> Slot<'a> {
    pub(super) fn new(e: &'a Elements, k: Key, length: Length, content: f32) -> Self {
        Self {
            length,
            content,
            minimum: 0.,
            scale: e.layout_scale(k),
            raw: if matches!(length, Length::Formula(_)) {
                e.raw(k)
            } else {
                &[]
            },
        }
    }
    fn endpoint(e: &'a Elements, c: Key, length: Length, scale: f32) -> Self {
        let fixed = match length {
            Length::Px(px) => scale::pixels(px, scale),
            _ => 0.,
        };
        Self {
            scale,
            ..Self::new(e, c, length, fixed)
        }
    }
    // A fill can grow from this measurement; a non-fill charges it as-is.
    pub(super) fn with_basis(mut self, outer: f32) -> Self {
        if self.length.weight().is_some() {
            self.minimum = outer;
        } else {
            self.content = outer;
        }
        self
    }
    fn eval(self, share: impl Fn(f64) -> f32) -> f32 {
        self.length
            .allotted(self.raw, self.content, self.scale, share)
            .max(self.minimum)
    }
    fn active(self, w: f64, r: &mut Region) -> Term {
        let term = if let Length::Formula(f) = self.length {
            f.eval(
                self.raw,
                Term::Px(self.content),
                |v| Term::Px(scale::pixels(v, self.scale)),
                Term::Weight,
                |min, a, b| r.select(min, a, b),
            )
        } else if let Some(b) = self.length.bounds() {
            let b = b.device(self.scale);
            let above_floor = r.select(false, Term::Weight(w), Term::Px(b.floor));
            r.select(true, above_floor, Term::Px(b.cap))
        } else {
            Term::Weight(w)
        };
        if self.minimum > 0. {
            r.select(false, term, Term::Px(self.minimum))
        } else {
            term
        }
    }
}

impl<'e> Mounted<'e, Children> {
    pub(super) fn width_slot<const WRAP: bool>(&self, cx: &FlowCx<'_>, c: Key) -> Slot<'e> {
        let width = self.elements.attrs[c].sizing.width;
        let slot = |content| Slot::new(self.elements, c, width, content);
        if !WRAP {
            return slot(cx.measured_width(c, width));
        }
        // Only a content operand in a fill expression needs the preferred
        // width as well as the line minimum.
        let basis = cx.line_measure(c, width);
        let content = if width.reads_fill_content() {
            cx.measured_width(c, width)
        } else {
            basis
        };
        slot(content).with_basis(basis)
    }
}

impl FlowCx<'_> {
    /// The caller has already chosen group membership and the child measurements.
    pub(super) fn assign_group<'e>(
        &mut self,
        children: &[Key],
        available: Option<f32>,
        charge: f32,
        break_before: bool,
        slot: impl Fn(&Self, Key) -> Slot<'e>,
    ) {
        #[cfg(test)]
        if available.is_some() {
            self.count_split();
        }
        let split = FillShares::group(available, charge, children, |c| slot(self, c));
        for (i, &c) in children.iter().enumerate() {
            let s = slot(self, c);
            let width = split
                .and_then(|shares| shares.offer(s))
                .unwrap_or(s.content);
            self.assign_width(c, width, i == 0 && break_before);
        }
    }
}

#[derive(Clone, Copy)]
enum Term {
    Px(f32),
    Weight(f64),
}
// Within [left,right), every comparison made at probe picks the same term.
struct Region {
    probe: f64,
    left: f64,
    right: f64,
}
impl Region {
    fn select(&mut self, min: bool, a: Term, b: Term) -> Term {
        use Term::*;
        let smaller_a = match (a, b) {
            (Px(x), Px(y)) => x <= y,
            (Weight(x), Weight(y)) => x <= y,
            (Weight(w), Px(px)) => self.below(w, px),
            (Px(px), Weight(w)) => !self.below(w, px),
        };
        if smaller_a == min { a } else { b }
    }
    fn below(&mut self, w: f64, px: f32) -> bool {
        // sqrt(px / weight) without overflow for any f32 size / finite f64 weight.
        let at = f64::from(px).abs().sqrt() / w.sqrt();
        if self.probe < at {
            self.right = self.right.min(at);
            true
        } else {
            self.left = self.left.max(at);
            false
        }
    }
}

// Ordinary groups charge their slots in order. A WrappedRow can do this
// during its greedy walk, before it knows where the group ends.
#[derive(Default)]
pub(super) struct Group {
    fixed: f32,
    total: f32,
    largest: f64,
    wide: bool,
    pub(super) bounded: bool,
}
impl Group {
    // True if the final allocation must wait for the other charges.
    pub(super) fn charge(&mut self, length: Length, content: f32, minimum: f32) -> bool {
        let Some(w) = length.weight() else {
            self.fixed += content;
            return false;
        };
        self.largest = self.largest.max(w);
        let w = w as f32;
        self.total += w;
        self.wide |= !w.is_normal();
        self.bounded |=
            minimum > 0. || length.bounds().is_some() || matches!(length, Length::Formula(_));
        true
    }
    // Count all members for gaps, but only revisit weights for the solve.
    pub(super) fn split<'a, I: Iterator<Item = Slot<'a>>>(
        self,
        inner: f32,
        gap: f32,
        count: usize,
        slots: impl Fn() -> I,
    ) -> Option<FillShares> {
        let largest = self.largest;
        if largest == 0. {
            return None;
        }
        let gaps = gap * count.saturating_sub(1) as f32;
        let room = FillShares::remaining(inner, self.fixed, gaps);
        // Preserve ordinary f32 sum/divide/multiply rounding when no bound binds.
        let unit = room / self.total;
        let initial = if !self.wide
            && self.total.is_finite()
            && (unit.is_normal() || room == 0.)
            && (unit * largest as f32).is_finite()
        {
            FillShares::Device(unit)
        } else {
            let units: f64 = slots()
                .filter_map(|s| s.length.weight())
                .map(|w| w / largest)
                .sum();
            FillShares::Relative {
                largest,
                pixels_per_unit: f64::from(room) / units,
            }
        };
        if !self.bounded {
            return Some(initial);
        }
        Some(initial.redistribute(f64::from(room), slots))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(in crate::tree) enum FillShares {
    Device(f32),
    Relative { largest: f64, pixels_per_unit: f64 },
    // sqrt(unit) at a boundary of a flat or exhausted interval.
    Boundary(f64),
}
#[derive(Clone, Copy, PartialEq)]
enum Split {
    Start,
    Current,
    Goal,
}
impl FillShares {
    #[cfg(test)]
    pub(in crate::tree) fn count_endpoint_group() {
        ENDPOINT_GROUPS.set(ENDPOINT_GROUPS.get() + 1);
    }
    #[cfg(test)]
    pub(in crate::tree) fn take_endpoint_groups() -> usize {
        ENDPOINT_GROUPS.replace(0)
    }
    // Only direct participants of this Row or Column share the pool.
    pub(in crate::tree) fn prepare_regular(
        e: &mut Elements,
        k: Key,
        inner: f32,
        axis: usize,
        owner: Key,
        natural: impl Fn(&Elements, Key) -> f32,
    ) {
        let scale = e.layout_scale(k);
        let basis = (e.topology, inner.to_bits(), scale.to_bits());
        let kids = e.children(k);
        let stats = &e.slots[k].stats;
        if stats.children.feedback(axis)
            && kids.len() == 2
            && (stats.children.projected_pair
                || e.attrs[k].motion_effect == MotionEffect::MainPixels)
        {
            let [a, b] = *kids else { unreachable!() };
            let (finite, peer) = if e.attrs.authored(a).shape_at[2] == PIXEL_TO_FILL {
                (a, b)
            } else {
                (b, a)
            };
            let project = |c| {
                let a = &e.attrs[c];
                let turn = a.rotation;
                let cross = a.sizing.axis(1 - axis).resolve(0., || e.layout_scale(c));
                move |length| turn.extent(length, cross).0
            };
            let charge = project(finite);
            let visible = project(peer);
            let local = e.layout_scale(finite);
            let gap = scale::pixels(e.attrs[k].main_spacing(axis).charge(), scale);
            e.attrs.motion.forecast_pair(
                (finite, local),
                [peer],
                basis,
                |debit| {
                    [debit.map_or_else(
                        || Self::remaining(inner, 0., gap) / 2.,
                        |v| Self::remaining(inner, charge(v), gap),
                    )]
                },
                |[v]| Self::remaining(inner, visible(v), gap),
            );
            return;
        }
        if stats.loop_pair(axis) {
            let [a, b, c] = *kids else { unreachable!() };
            let looping = |k| e.attrs.authored(k).feedback_loop(axis);
            let (finite, loops) = if !looping(a) {
                (a, [b, c])
            } else if !looping(b) {
                (b, [a, c])
            } else {
                (c, [a, b])
            };
            let gap = scale::pixels(e.attrs[k].main_spacing(axis).charge(), scale);
            let keys = loops.map(|k| e.attrs.motion.pool_lengths(k)[1]);
            e.attrs.motion.forecast_pair(
                (finite, scale),
                loops,
                basis,
                |debit| {
                    let all = [keys[0], keys[1], Length::Fill];
                    let operands = if debit.is_some() { &all[..2] } else { &all[..] };
                    let room = Self::remaining(inner, debit.unwrap_or(0.), 2. * gap);
                    let shares = Self::group(Some(room), 0., operands, |length| Slot {
                        length,
                        content: 0.,
                        minimum: 0.,
                        scale,
                        raw: &[],
                    })
                    .unwrap();
                    keys.map(|l| shares.share(l.weight().unwrap()))
                },
                |values| Self::remaining(inner, values[0] + values[1], 2. * gap),
            );
            return;
        }
        if stats.children.feedback(axis) && (kids.len() == 2 || stats.finite_pool(axis)) {
            // Take one snapshot of bounded direct charges; do not attach a
            // receipt to a passive sibling or read an already fitted pose.
            let slots: arrayvec::ArrayVec<_, 33> = kids
                .iter()
                .map(|&c| {
                    let a = e.attrs.authored(c);
                    (
                        c,
                        a.loop_axis() == Some(axis),
                        match (a.motion_effect.keyframe_axis(), a.sizing.axis(axis)) {
                            (None, Length::Px(v)) => Some(scale::pixels(v, e.layout_scale(c))),
                            _ => None,
                        },
                    )
                })
                .collect();
            let peer = slots.iter().find(|s| s.1).expect("one looping owner").0;
            let finite: arrayvec::ArrayVec<_, 32> = slots
                .iter()
                .filter(|s| !s.1 && s.2.is_none())
                .map(|s| s.0)
                .collect();
            let fixed = slots.iter().filter_map(|s| s.2).sum::<f32>();
            let gap = scale::pixels(e.attrs[k].main_spacing(axis).charge(), scale);
            let gaps = gap * (slots.len() - 1) as f32;
            let room = Self::remaining(inner, fixed, gaps);
            let unit = Slot {
                length: Length::Fill,
                content: 0.,
                minimum: 0.,
                scale,
                raw: &[],
            };
            let split = |visible: Option<f32>| {
                Self::group(Some(inner), gap, &slots, |(_, looping, px)| {
                    (if looping { visible } else { px }).map_or(unit, |v| Slot {
                        length: Length::Px(0.),
                        content: v,
                        ..unit
                    })
                })
                .unwrap()
            };
            e.attrs.motion.forecast(
                finite.iter().copied(),
                peer,
                basis,
                motion::allocation::Site::Linear(room),
                |_, debit| {
                    debit.map_or_else(
                        || split(None).share(1.),
                        |v| Self::remaining(inner, fixed + v, gaps),
                    )
                },
                |m, v, forecast| forecast.divide(m, finite.iter().copied(), split(Some(v)), None),
            );
            return;
        }
        let peer = if e.slots[k].stats.children.literal_pair(axis) {
            let [a, b] = *kids else {
                unreachable!("validated literal/forward pair")
            };
            Some(if a == owner { b } else { a })
        } else {
            None
        };
        if let Some(peer) = peer
            && let Some(cycle) = e.attrs.motion.loop_cycle(peer)
        {
            let [Length::Px(from), Length::Fill] = e.attrs.motion.pool_lengths(owner) else {
                unreachable!("validated forward peer")
            };
            // Exactly one fixed pixel charge, one gap and one plain fill.
            let gap = scale::pixels(e.attrs[k].main_spacing(axis).charge(), scale);
            let ends = [
                scale::pixels(from, e.layout_scale(owner)),
                Self::remaining(inner, natural(e, peer), gap),
            ];
            e.attrs
                .motion
                .follow_literal(owner, peer, basis, (cycle, gap.to_bits()), ends);
            return;
        }
        // A released change is no longer a pool key. Price its authored
        // destination once, not its intermediate width on each sample. The
        // remaining regular owner continues at the installed boundary.
        if let [a, b] = *kids
            && stats.children.multiple(axis)
        {
            let other = if owner == a { b } else { a };
            let other_stats = &e.slots[other].stats;
            let released_scale = other_stats.enter_geometry & Subtree::ENTER_SCALE != 0
                && matches!(e.attrs[other].motion_effect, MotionEffect::PaintOnly(_));
            if other_stats.captured_mixed_fill() == Some(axis)
                && (released_scale || e.attrs[other].size_alpha_change(axis))
            {
                let boundary = e.attrs.motion.take_change_boundary(other);
                if boundary.is_some() || e.attrs.motion.allocation(owner) != Some(basis) {
                    let [Length::Px(from), Length::Fill] = e.attrs.motion.pool_lengths(owner)
                    else {
                        unreachable!("qualified forward sibling")
                    };
                    let goal = Self::endpoint_split(e, k, inner, axis, scale, |c| {
                        if c == owner {
                            Length::Fill
                        } else {
                            e.attrs.authored(c).sizing.axis(axis)
                        }
                    })
                    .unwrap()
                    .share(1.);
                    e.attrs.motion.continue_segment(
                        owner,
                        other,
                        basis,
                        [scale::pixels(from, scale), goal],
                        false,
                        boundary,
                    );
                }
                // The released paint table owns no size clock. Keep its
                // ordinary joint share, not the growing peer’s residual.
                if released_scale {
                    e.install_length(other, axis, e.attrs.motion.joint_goal(owner));
                }
                return;
            }
        }
        if e.attrs.motion.allocation(owner) == Some(basis) {
            return;
        }
        #[cfg(test)]
        Self::count_endpoint_group();
        if let Some(peer) = peer {
            let [Length::Px(from), to] = e.attrs.motion.pool_lengths(owner) else {
                unreachable!("forward participant")
            };
            let goal = Self::joint_split(e, k, inner, axis, Split::Goal)
                .unwrap()
                .offer(Slot::new(e, owner, to, 0.))
                .unwrap();
            e.attrs.motion.continue_segment(
                owner,
                peer,
                basis,
                [scale::pixels(from, e.layout_scale(owner)), goal],
                true,
                None,
            );
            return;
        }
        let adjacent = e.slots[k].stats.children.adjacent_pool(axis);
        // A reoffer from a stationary parent is not a fresh run. Do not
        // apply this hold to every tick of a continuously moving parent.
        let continuations = kids.len() == 2
            && e.slots[k].stats.children.multiple(axis)
            && !e.attrs[k].animation.sampled()
            && matches!(
                [e.attrs[k].sizing.width, e.attrs[k].sizing.height][axis],
                Length::Px(_)
            )
            && kids.iter().all(|&c| e.attrs.motion.once_pair(c));
        if continuations || adjacent {
            let [a, b] = *kids else {
                unreachable!("validated finite pair")
            };
            let goal = Self::joint_split(e, k, inner, axis, Split::Goal);
            // Freeze both current charges before installing either interval. New
            // owners split the residual; two new owners share the initial solve.
            let source = (continuations
                && [a, b].into_iter().any(|c| {
                    e.attrs.motion.needs_source(c)
                        && e.attrs.motion.pool_lengths(c)[0].weight().is_some()
                }))
            .then(|| Self::joint_split(e, k, inner, axis, Split::Current))
            .flatten();
            let boundary = [a, b]
                .into_iter()
                .find_map(|c| e.attrs.motion.return_boundary(c));
            for (c, peer) in [(a, b), (b, a)] {
                let [from, to] = e.attrs.motion.pool_lengths(c);
                let px = |l| match l {
                    Length::Px(v) => scale::pixels(
                        v,
                        if e.slots[c].stats.enter_geometry & Subtree::ENTER_SCALE != 0 {
                            e.attrs.motion.start_scale(c, scale)
                        } else {
                            e.layout_scale(c)
                        },
                    ),
                    _ => 0.,
                };
                let end = goal
                    .and_then(|s| s.offer(Slot::new(e, c, to, 0.)))
                    .unwrap_or_else(|| px(to));
                // On an adjacent segment the track supplies its preceding goal, not
                // a fresh split at the other owner's current width.
                let start =
                    if continuations && from.weight().is_some() && e.attrs.motion.needs_source(c) {
                        source
                            .expect("new fill source")
                            .offer(Slot::new(e, c, from, 0.))
                            .unwrap()
                    } else {
                        px(from)
                    };
                e.attrs.motion.continue_segment(
                    c,
                    peer,
                    basis,
                    [start, end],
                    continuations,
                    boundary,
                );
            }
            if continuations {
                e.attrs.motion.mark_pair(k, a, b);
            }
            return;
        }
        if e.slots[k].stats.children.restart_pool(axis) {
            Self::restart_intervals(e, k, inner, axis, basis);
            return;
        }
        if e.slots[k].stats.children.multiple(axis) {
            Self::joint_regular(e, k, inner, axis, basis);
            return;
        }
        let ends = e.attrs.motion.pool_lengths(owner).map(|l| {
            if l == Length::Content {
                return natural(e, owner);
            }
            if let Length::Px(px) = l {
                return scale::pixels(px, e.layout_scale(owner));
            }
            let slot = |c| {
                let length = if c == owner {
                    l
                } else {
                    let b = e.attrs[c].sizing;
                    [b.width, b.height][axis]
                };
                let fixed = if let Length::Px(v) = length {
                    scale::pixels(v, e.layout_scale(c))
                } else {
                    0.
                };
                Slot::new(e, c, length, fixed)
            };
            Self::group(
                Some(inner),
                scale::pixels(e.attrs[k].main_spacing(axis).charge(), scale),
                kids,
                slot,
            )
            .unwrap()
            .offer(slot(owner))
            .unwrap()
        });
        e.attrs.motion.set_allocation(owner, basis, ends);
    }
    // Each end substitutes the same key index for every participating sibling.
    // Literal starts need no split. Compute the source split lazily, once, if
    // any owner starts at fill; passive peers retain their ordinary lengths.
    fn joint_split(e: &Elements, k: Key, inner: f32, axis: usize, split: Split) -> Option<Self> {
        let key = usize::from(split == Split::Goal);
        let gap = scale::pixels(e.attrs[k].main_spacing(axis).charge(), e.layout_scale(k));
        let freeze = split == Split::Current;
        Self::group(Some(inner), gap, e.children(k), |c| {
            if freeze && let Some(v) = e.attrs.motion.allocation_charge(c, e.layout_scale(c)) {
                return Slot::new(e, c, Length::Px(0.), v);
            }
            let a = &e.attrs[c];
            let l = if a.motion_effect.keyframe_axis() == Some(axis) {
                e.attrs.motion.pool_lengths(c)[key]
            } else if a.motion_effect.literal_axis() == Some(axis) {
                e.attrs.motion.literal_keys(c)[key]
            } else {
                [a.sizing.width, a.sizing.height][axis]
            };
            Slot::endpoint(e, c, l, e.layout_scale(c))
        })
    }
    fn joint_regular(e: &mut Elements, k: Key, inner: f32, axis: usize, basis: (u64, u32, u32)) {
        let goal = Self::joint_split(e, k, inner, axis, Split::Goal).unwrap();
        let mut source = None;
        for i in 0..e.children(k).len() {
            let c = e.children(k)[i];
            if e.attrs[c].motion_effect.keyframe_axis() != Some(axis) {
                continue;
            }
            let [from, to] = e.attrs.motion.pool_lengths(c);
            let start = if let Length::Px(px) = from {
                scale::pixels(px, e.layout_scale(c))
            } else {
                source
                    .get_or_insert_with(|| {
                        Self::joint_split(e, k, inner, axis, Split::Start).unwrap()
                    })
                    .offer(Slot::new(e, c, from, 0.))
                    .unwrap()
            };
            let end = goal.offer(Slot::new(e, c, to, 0.)).unwrap();
            e.attrs.motion.set_joint_allocation(c, basis, [start, end]);
        }
    }
    #[cfg(test)]
    pub(in crate::tree) fn take_wrap_edges() -> usize {
        WRAP_EDGES.replace(0)
    }
    // Resolve fixed and fill operands without sampling the active frame.
    pub(in crate::tree) fn endpoint_split(
        e: &Elements,
        k: Key,
        inner: f32,
        axis: usize,
        scale: f32,
        operand: impl Fn(Key) -> Length,
    ) -> Option<Self> {
        let gap = scale::pixels(e.attrs[k].main_spacing(axis).charge(), scale);
        let slot = |c| Slot::endpoint(e, c, operand(c), scale);
        Self::group(Some(inner), gap, e.children(k), slot)
    }
    pub(in crate::tree) fn prepare_change(
        e: &mut Elements,
        k: Key,
        inner: f32,
        axis: usize,
        resized: bool,
        previous: Option<(f32, f32)>,
    ) {
        let effect = [MotionEffect::ShareWidth, MotionEffect::ShareHeight][axis];
        let scale = e.layout_scale(k);
        let basis = (e.topology, inner.to_bits(), scale.to_bits());
        let kids = e.children(k);
        if !kids.iter().any(|&c| {
            e.attrs[c].allocation_effect() == effect && e.attrs.motion.allocation(c) != Some(basis)
        }) {
            return;
        }
        // Admission excludes local scales on participants in a change pool.
        let split = |room, s| {
            Self::endpoint_split(e, k, room, axis, s, |c| {
                e.attrs.authored(c).sizing.axis(axis)
            })
            .expect("admitted fill owner")
        };
        let shares = split(inner, scale);
        let prior = previous.map(|(room, s)| (split(room, s), s));
        for i in 0..kids.len() {
            let c = e.children(k)[i];
            let a = e.attrs.authored(c);
            if a.allocation_effect() == effect {
                let length = a.sizing.axis(axis);
                let dest = shares.offer(Slot::new(e, c, length, 0.)).unwrap();
                let old = e.attrs[c].sizing.axis(axis);
                let previous_goal = prior.map(|(split, s)| {
                    f64::from(split.offer(Slot::endpoint(e, c, length, s)).unwrap()) / f64::from(s)
                });
                if !resized
                    || !e.attrs.motion.reoffer_size(
                        c,
                        axis,
                        f64::from(dest) / f64::from(scale),
                        previous_goal,
                    )
                {
                    e.attrs.bind_measured_size(c, dest, scale);
                }
                if old != e.attrs[c].sizing.axis(axis) {
                    e.prior_length(c, axis, old);
                }
                e.attrs.motion.set_allocation(c, basis, [0.; 2]);
            }
        }
    }
    fn remaining(inner: f32, fixed: f32, gaps: f32) -> f32 {
        // A negative gap returns room to fill children, possibly beyond
        // the largest representable offer. Preserve normal f32 rounding.
        coordinate((inner - fixed - gaps).max(0.))
    }
    pub(super) fn group<'a, C: Copy>(
        available: Option<f32>,
        gap: f32,
        children: &[C],
        slot: impl Fn(C) -> Slot<'a>,
    ) -> Option<Self> {
        let inner = available?;
        let mut group = Group::default();
        for &c in children {
            let s = slot(c);
            group.charge(s.length, s.content, s.minimum);
        }
        group.split(inner, gap, children.len(), || {
            children.iter().copied().map(&slot)
        })
    }
    // Before width Flow only use independently known slot charges. Image
    // metadata (or its pending fallback) is already settled for this turn.
    fn declared_slot(e: &Elements, c: Key) -> Slot<'_> {
        let h = e.attrs[c].sizing.height;
        let basis = if h.declared_height_slot() {
            h.resolve(0., || e.layout_scale(c))
        } else {
            image::independent_height(e, c)
        };
        let basis = if e.attrs[c].rotation.mixes_axes() && h.weight().is_none() {
            let w = e.attrs[c].sizing.width.resolve(0., || e.layout_scale(c));
            e.attrs[c].rotation.extent(w, basis).1
        } else {
            basis
        };
        Slot::new(e, c, h, basis)
    }
    pub(in crate::tree) fn declared_column(
        e: &Elements,
        k: Key,
        inner: Option<f32>,
    ) -> Option<Self> {
        let inner = inner?;
        let b = e.attrs[k].sizing;
        let kids = e.children(k);
        if !kids.iter().any(|&c| e.reads_column_share(c, b))
            || !kids
                .iter()
                .all(|&c| e.slots[c].shape.independent_height_slot(&e.attrs[c]))
        {
            return None;
        }
        let s = e.layout_scale(k);
        let charge = scale::pixels(e.attrs[k].main_spacing(linear::Y).charge(), s);
        Self::group(Some(inner), charge, kids, |c| Self::declared_slot(e, c))
    }
    pub(in crate::tree) fn measured_column(
        e: &Elements,
        k: Key,
        inner: f32,
        basis: impl Fn(Key) -> f32,
    ) -> Option<Self> {
        let gap = scale::pixels(
            e.attrs[k].main_spacing(linear::Y).charge(),
            e.layout_scale(k),
        );
        Self::group(Some(inner), gap, e.children(k), |c| {
            Slot::new(e, c, e.attrs[c].sizing.height, basis(c))
        })
    }
    pub(in crate::tree) fn height(self, e: &Elements, c: Key, basis: f32) -> Option<f32> {
        self.offer(Slot::new(e, c, e.attrs[c].sizing.height, basis))
    }
    pub(in crate::tree) fn assigned_height(self, e: &Elements, c: Key) -> Option<f32> {
        self.offer(Self::declared_slot(e, c))
    }
    pub(in crate::tree) fn share(self, w: f64) -> f32 {
        match self {
            Self::Device(unit) => {
                if (w as f32).is_normal() {
                    unit * w as f32
                } else {
                    (f64::from(unit) * w) as f32
                }
            }
            Self::Boundary(root) => (root * w.sqrt()).powi(2) as f32,
            Self::Relative {
                pixels_per_unit: 0.,
                ..
            } => 0.,
            Self::Relative {
                largest,
                pixels_per_unit,
            } => (pixels_per_unit * (w / largest)) as f32,
        }
    }
    pub(super) fn offer(self, s: Slot<'_>) -> Option<f32> {
        s.length.weight().map(|_| s.eval(|w| self.share(w)))
    }
    fn sqrt_unit(self) -> f64 {
        match self {
            Self::Boundary(root) => root,
            Self::Device(u) => f64::from(u).sqrt(),
            Self::Relative {
                largest,
                pixels_per_unit,
            } => pixels_per_unit.sqrt() / largest.sqrt(),
        }
    }
    fn redistribute<'a, I>(self, room: f64, slots: impl Fn() -> I) -> Self
    where
        I: Iterator<Item = Slot<'a>>,
    {
        let mut probe = self.sqrt_unit();
        let (mut low, mut high) = (0, f64::INFINITY.to_bits());
        let mut first = true;
        loop {
            let mut free = Weights::default();
            let mut locked = Charges::default();
            let mut floors = Charges::default();
            let mut region = Region {
                probe,
                left: 0.,
                right: f64::INFINITY,
            };
            let mut changed = false;
            for s in slots() {
                let Some(w) = s.length.weight() else { continue };
                if first {
                    changed |= self.share(w) != s.eval(|v| self.share(v));
                    floors.add(f64::from(s.eval(|_| 0.)));
                }
                match s.active(w, &mut region) {
                    Term::Px(p) => locked.add(f64::from(p)),
                    Term::Weight(w) => free.add(w),
                }
            }
            let Region { left, right, .. } = region;
            if first {
                if floors.remaining(room) <= 0. {
                    return Self::Boundary(0.);
                }
                if !changed {
                    return self;
                }
            }
            let residual = locked.remaining(room);
            let next = free.split(residual.max(0.));
            let target = next.map_or(f64::INFINITY, Self::sqrt_unit);
            if residual >= 0. {
                if let Some(unit) = next {
                    if (left..=right).contains(&target) {
                        return unit;
                    }
                } else if residual == 0. || right.is_infinite() {
                    return Self::Boundary(left);
                }
            }
            if residual >= 0. && target > probe {
                low = right.to_bits();
            } else {
                high = left.to_bits();
            }
            if high.saturating_sub(low) <= 1 {
                return Self::Boundary(f64::from_bits(low.min(high)));
            }
            let key = target.to_bits();
            // Try the analytic target once, then bisect positive f64 bit keys:
            // at most 64 bisections, independent of child count or weights.
            probe = f64::from_bits(if first && key >= low && key < high {
                key
            } else {
                low.midpoint(high)
            });
            first = false;
        }
    }
}

// Don't lose a small bound next to a viewport-sized one. The residual can
// be much smaller than either room or the sum of charges.
#[derive(Default)]
struct Charges {
    sum: f64,
    error: f64,
}
impl Charges {
    fn add(&mut self, px: f64) {
        let next = self.sum + px;
        self.error += if self.sum >= px {
            (self.sum - next) + px
        } else {
            (px - next) + self.sum
        };
        self.sum = next;
    }
    fn remaining(&self, room: f64) -> f64 {
        (room - self.sum) - self.error
    }
}

// Positive weights, renormalized to the largest *free* weight. Subtracting
// frozen weights from a total would lose tiny survivors to cancellation.
#[derive(Default)]
struct Weights {
    largest: f64,
    units: f64,
}
impl Weights {
    fn add(&mut self, w: f64) {
        if w > self.largest {
            self.units *= self.largest / w;
            self.largest = w;
        }
        self.units += w / self.largest;
    }
    fn split(&self, room: f64) -> Option<FillShares> {
        (self.largest > 0.).then(|| FillShares::Relative {
            largest: self.largest,
            pixels_per_unit: room / self.units,
        })
    }
}
