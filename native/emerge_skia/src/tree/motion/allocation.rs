//! Sparse regular length allocations. Cache device endpoints until the offer,
//! declaration or participating cycle changes. No passive slot owns a clock.
use super::*;
mod forecast;
pub(in crate::tree) use forecast::{Forecast, Site};

pub(in crate::tree) type Basis = (u64, u32, u32);
#[derive(Clone, Copy, PartialEq)]
enum Peers {
    Independent,
    Returning, // first fit after an installed fill entrance
    JointOnce,
    Continuing,
    Pair {
        parent: Key,
        peer: Key,
    },
    WrappedLoop(u64),
    LiteralLoop {
        cycle: u64,
        gap: u32,
    },
    Feedback {
        cycle: u64,
        room: u32,
        count: usize,
    }, // finite owner, borrowing a symbolic loop
    WrapFeedback {
        cycle: u64,
        line: [u32; 2],
    },
    LoopForecast {
        cycle: u64,
        native: bool,
        region: Option<[u32; 2]>,
    },
    ReleasedLoop(u64), // keep the anchor only to the end of this interval
}
#[derive(Clone, Copy)]
pub(super) struct Allocation {
    basis: Basis,
    dirty: bool,
    peers: Peers,
    segment: u8,
    hold_end: f64, // nonzero: linear hold, in seconds since this owner started
    ends: [f32; 2],
    cycle: u32,
    anchor: f64,
}
// A move can separate an installed finite pair for several layout opportunities
// without the two new allocations ever appearing. Keep one interval per run,
// never sampled poses. Both halves must still own the same separation.
pub(super) struct Detour {
    allocation: Allocation,
    peer_clock: Option<Point>,
    split: u64,
}

impl Motion {
    pub(in crate::tree) fn mark_pair(&mut self, parent: Key, a: Key, b: Key) {
        for (k, peer) in [(a, b), (b, a)] {
            let t = self.tracks.get_mut(&k).unwrap();
            t.allocation.as_mut().unwrap().peers = Peers::Pair { parent, peer };
        }
    }

    fn separated(&self, k: Key) -> Option<(Key, Key)> {
        let saved = self.tracks.get(&k)?.detour.as_ref()?;
        let Peers::Pair { parent, peer } = saved.allocation.peers else {
            return None;
        };
        // A restart or remount has no matching half, even with identical keys.
        let other = self.tracks.get(&peer)?.detour.as_ref()?;
        (saved.split == other.split
            && other.allocation.peers == (Peers::Pair { parent, peer: k })
            && self.edits.as_ref()?.pending(saved.split))
        .then_some((parent, peer))
    }
}

impl Elements {
    // Run before either lane is fitted, regardless of the ordering of the jobs.
    pub(super) fn reconcile_pair(&mut self, k: Key) {
        let motion = &self.attrs.motion;
        let Some(t) = motion.tracks.get(&k) else {
            return;
        };
        if let Some((parent, peer)) = motion.separated(k) {
            if self.layout_parent(k) == Some(parent)
                && self.layout_parent(peer) == Some(parent)
                && self.children(parent).len() == 2
            {
                for key in [k, peer] {
                    let t = self.attrs.motion.tracks.get_mut(&key).unwrap();
                    let saved = t.detour.take().unwrap();
                    // Refit against the current offer and phase, including
                    // any genuine resize that accompanied the reversal.
                    t.allocation = Some(Allocation {
                        dirty: true,
                        ..saved.allocation
                    });
                    t.peer_clock = saved.peer_clock;
                }
            }
            return;
        }
        let Some(Peers::Pair { parent, peer }) = t.allocation.map(|a| a.peers) else {
            return;
        };
        if self.layout_parent(k) == Some(parent) {
            return;
        }
        let Some(other) = motion.tracks.get(&peer) else {
            return;
        };
        if other.allocation.map(|a| a.peers) != Some(Peers::Pair { parent, peer: k })
            || t.slot.is_none() && other.slot.is_none()
            || motion.separated(peer).is_some()
            || [t, other]
                .iter()
                .any(|t| t.first.as_ref().is_none_or(|p| p.get().is_none()))
        {
            return;
        }
        let m = &mut self.attrs.motion;
        let split = m.edits.get_or_insert_default().issue(self.topology);
        for key in [k, peer] {
            let t = m.tracks.get_mut(&key).unwrap();
            t.detour = Some(Detour {
                allocation: t.allocation.unwrap(),
                peer_clock: t.peer_clock.clone(),
                split,
            });
        }
    }
}
impl Allocation {
    fn presentation(self, t: &Track, spec: Spec, pos: f64, scale: f32, now: Instant) -> f32 {
        let ends = self.at_scale(scale);
        if self.hold_end > 0. {
            hold_charge(ends, self.anchor, self.hold_end, t.hold_elapsed(self, now))
        } else {
            spec.pool_sample_since(pos, ends, self.anchor)
        }
    }
    fn at_scale(self, scale: f32) -> [f32; 2] {
        if self.basis.2 == scale.to_bits() {
            return self.ends;
        }
        let ratio = f64::from(scale) / f64::from(f32::from_bits(self.basis.2));
        self.ends.map(|v| (f64::from(v) * ratio) as f32)
    }
}
// Freeze this interval's inputs before replacing *any* sibling's endpoints.
#[derive(Clone, Copy)]
pub(in crate::tree) struct Interval {
    pub keys: [Length; 2],
    pub boundary: Instant,
    pub phase: f64,
    pub eased: f64,
    pub current: Option<f32>,
    pub previous: Option<([f32; 2], f64)>,
}
impl Interval {
    pub fn source(self, boundary: Instant) -> Length {
        if self.boundary == boundary {
            return self.keys[0];
        }
        // Different unobserved intervals in the same sampling opportunity:
        // main freezes their ordinary sampled declarations, not a future charge.
        match self.keys {
            [_, goal] if self.phase == 1. => goal,
            [Length::Weighted(a), Length::Weighted(b)] => {
                Length::Weighted(a + (b - a) * self.eased)
            }
            [from, _] => from,
        }
    }
}

impl Track {
    pub(super) fn leave_pair(&mut self) -> Option<Key> {
        match self.allocation.take()?.peers {
            Peers::Pair { peer, .. } => Some(peer),
            _ => None,
        }
    }
    pub(super) fn start_return(&mut self) {
        if let Some(a) = &mut self.allocation {
            a.dirty = true;
            a.peers = Peers::Returning;
        }
    }
    fn cache_interval(
        &mut self,
        basis: Basis,
        ends: [f32; 2],
        anchor: f64,
        hold_end: f64,
        peers: Peers,
    ) {
        self.peer_clock = None;
        self.allocation = Some(Allocation {
            basis,
            dirty: false,
            peers,
            segment: self.pool_key().map_or(0, |(s, _)| {
                s.segment_index(self.current.value().unwrap()) as u8
            }),
            hold_end,
            ends,
            cycle: self.cycle,
            anchor,
        });
    }

    fn forecast_cycle(&self) -> Option<u64> {
        match self.allocation?.peers {
            Peers::LoopForecast { cycle, .. }
            | Peers::ReleasedLoop(cycle)
            | Peers::WrappedLoop(cycle) => Some(cycle),
            _ => None,
        }
    }
    // A second pulse at the same timestamp may refine the *next* goal without
    // moving either box. A second layout pass within that pulse must not.
    pub(super) fn begin_forecast(&mut self, at: Instant) -> bool {
        match self.allocation.map(|a| a.peers) {
            Some(Peers::WrappedLoop(old)) => {
                let cycle = self
                    .property
                    .spec()
                    .unwrap()
                    .loop_cycle(self.elapsed(at))
                    .unwrap();
                if cycle == old {
                    return false;
                }
                let a = self.allocation.unwrap();
                self.cache_interval(
                    a.basis,
                    [self.first_pixel(f32::from_bits(a.basis.2)), a.ends[1]],
                    0.,
                    0.,
                    Peers::WrappedLoop(cycle),
                );
                true
            }
            Some(Peers::LoopForecast { .. }) => {
                self.allocation.as_mut().unwrap().dirty = true;
                true
            }
            Some(Peers::ReleasedLoop(cycle))
                if self.property.spec().unwrap().loop_cycle(self.elapsed(at)) != Some(cycle) =>
            {
                self.allocation = None;
                true
            }
            _ => false,
        }
    }
    fn hold_elapsed(&self, a: Allocation, at: Instant) -> f64 {
        self.peer_clock.as_ref().map_or_else(
            || self.elapsed(at).as_secs_f64(),
            |point| {
                a.anchor
                    + point.get().map_or(0., |start| {
                        at.saturating_duration_since(*start).as_secs_f64()
                    })
            },
        )
    }
    pub(super) fn holding_at(&self, at: Option<Instant>) -> bool {
        self.allocation.is_some_and(|a| {
            a.hold_end > 0. && self.hold_elapsed(a, at.unwrap_or(self.start)) < a.hold_end
        })
    }
    fn passive_parent(&mut self, spec: Spec, pos: f64, natural: f32, scale: f32) -> f32 {
        let lengths = spec.pool_lengths(&self.source.raw, self.source.attrs.shape_at[3], pos);
        let [from, to] = lengths.map(|l| match l {
            Length::Px(v) => scale::pixels(v, scale),
            Length::Content => natural,
            _ => unreachable!("validated natural parent"),
        });
        if let Property::NaturalStart(_, first) = &self.property {
            let from = first.get().map_or(from, |v| scale::pixels(*v, scale));
            let ends = [from, to];
            self.cache_interval((0, 0, scale.to_bits()), ends, 0., 0., Peers::Independent);
            return spec.pool_sample_since(pos, ends, 0.);
        }
        if pos >= 1. {
            return to;
        }
        // A natural source is frozen when the run is shown. A changed
        // destination reanchors from the old trajectory, not its new goal.
        let basis = (0, 0, scale.to_bits());
        let (ends, anchor) = match self.allocation {
            Some(a)
                if self
                    .first
                    .as_ref()
                    .is_none_or(|first| first.get().is_some()) =>
            {
                let old = a.at_scale(scale);
                if old[1] == to {
                    (old, a.anchor)
                } else {
                    ([spec.pool_sample_since(pos, old, a.anchor), to], pos)
                }
            }
            _ => ([from, to], 0.),
        };
        self.cache_interval(basis, ends, anchor, 0., Peers::Independent);
        spec.pool_sample_since(pos, ends, anchor)
    }
    pub(super) fn initial_extent(&self) -> f64 {
        let a = self.allocation.expect("measured natural source");
        f64::from(a.ends[0]) / f64::from(f32::from_bits(a.basis.2))
    }
    fn first_pixel(&self, scale: f32) -> f32 {
        let attrs = &self.source.attrs;
        if attrs.cross_keys() {
            return scale::pixels(
                attrs.pixel_keys()[attrs.motion_effect.keyframe_axis().unwrap()],
                scale,
            );
        }
        let mask = if attrs.motion_effect.literal_axis().is_some() {
            3
        } else {
            attrs.shape_at[3]
        };
        let spec = self.property.spec().unwrap();
        let Length::Px(px) = spec.pool_lengths(&self.source.raw, mask, 0.)[0] else {
            unreachable!("qualified pixel start")
        };
        scale::pixels(px, scale)
    }
    // Enter reads the immutable mount table, even after its declaration is gone.
    pub(super) fn pool_key(&self) -> Option<(Spec, &declaration::Block)> {
        match &self.property {
            Property::Enter(s, b, _)
                if b.attrs.has_fill_enter()
                    || s.fill_scalar && self.pose.motion_effect.keyframe_axis().is_some() =>
            {
                Some((*s, b))
            }
            Property::Regular(s) if self.source.attrs.motion_effect.keyframe_axis().is_some() => {
                Some((*s, &self.source))
            }
            _ => None,
        }
    }
}
impl Motion {
    pub(in crate::tree) fn joint_goal(&self, k: Key) -> f32 {
        self.tracks[&k].allocation.expect("fitted pair").ends[1]
    }
    pub(in crate::tree) fn start_scale(&self, k: Key, parent: f32) -> f32 {
        let (s, b) = self.tracks[&k].pool_key().unwrap();
        (parent * s.first_scale(&b.raw)).max(f32::EPSILON)
    }
    pub(in crate::tree) fn pool_lengths(&self, k: Key) -> [Length; 2] {
        let t = &self.tracks[&k];
        let (s, b) = t.pool_key().unwrap();
        s.pool_lengths(&b.raw, b.attrs.shape_at[3], t.current.value().unwrap())
    }
    pub(in crate::tree) fn literal_keys(&self, k: Key) -> [Length; 2] {
        let t = &self.tracks[&k];
        t.property
            .spec()
            .unwrap()
            .pool_lengths(&t.source.raw, 3, 0.)
    }
    pub(in crate::tree) fn first_pixel(&self, k: Key, scale: f32) -> f32 {
        self.tracks[&k].first_pixel(scale)
    }
    pub(in crate::tree) fn natural_parent(&mut self, k: Key, natural: f32, scale: f32) -> f32 {
        let t = self.tracks.get_mut(&k).unwrap();
        t.passive_parent(
            t.property.spec().unwrap(),
            t.current.value().unwrap(),
            natural,
            scale,
        )
    }
    // The definite endpoint distributes the real available space. The natural
    // endpoint leaves each child its own demand, even at the same outer size.
    pub(in crate::tree) fn distribution(&self, k: Key) -> f32 {
        let t = &self.tracks[&k];
        let u = t.property.spec().unwrap().eased(t.current.value().unwrap());
        (if t.source.attrs.shape_at[3] == 2 {
            u
        } else {
            1. - u
        }) as f32
    }
    // The root has no allocating parent: plain fill receives exactly its viewport edge.
    pub(in crate::tree) fn viewport_extent(&self, k: Key, offer: f32, scale: f32) -> f32 {
        let t = &self.tracks[&k];
        let spec = t.property.spec().unwrap();
        let pos = t.current.value().unwrap();
        let ends = spec
            .pool_lengths(&t.source.raw, t.source.attrs.shape_at[3], pos)
            .map(|l| match l {
                Length::Px(px) => scale::pixels(px, scale),
                Length::Fill => offer,
                _ => unreachable!("validated viewport key"),
            });
        spec.pool_sample_since(pos, ends, 0.)
    }
    pub(in crate::tree) fn allocation(&self, k: Key) -> Option<Basis> {
        self.tracks
            .get(&k)?
            .allocation
            .filter(|a| !a.dirty)
            .map(|v| v.basis)
    }
    pub(in crate::tree) fn forecast_region(&self, k: Key) -> Option<[u32; 2]> {
        match self.tracks.get(&k)?.allocation?.peers {
            Peers::LoopForecast { region, .. } => region,
            _ => None,
        }
    }
    pub(in crate::tree) fn wrap_basis(&self, k: Key) -> Option<Basis> {
        Some(self.tracks.get(&k)?.allocation?.basis)
    }
    pub(in crate::tree) fn loop_cycle(&self, k: Key) -> Option<u64> {
        let t = &self.tracks[&k];
        t.property
            .spec()?
            .loop_cycle(t.elapsed(self.sampled_at.unwrap_or(t.start)))
    }
    // Freeze the old trajectory once on the first observed opportunity in a
    // different peer interval. Inside an interval only the destination moves.
    pub(in crate::tree) fn follow_literal(
        &mut self,
        k: Key,
        peer: Key,
        basis: Basis,
        interval: (u64, u32),
        ends: [f32; 2],
    ) {
        let [Some(t), Some(p)] = self.tracks.get_disjoint_mut([&k, &peer]) else {
            unreachable!("validated literal/forward pair")
        };
        let (cycle, gap) = interval;
        let peers = Peers::LiteralLoop { cycle, gap };
        // Identity, not a second deadline: a looping track never retires its end receipt.
        let run = p.end.as_ref().expect("regular peer receipt");
        let (from, anchor) = match &mut t.allocation {
            Some(a)
                if a.peers == peers
                    && a.basis.1 == basis.1
                    && a.basis.2 == basis.2
                    && t.peer_clock.as_ref().is_some_and(|p| Arc::ptr_eq(p, run)) =>
            {
                a.basis = basis;
                a.dirty = false;
                a.ends[1] = ends[1];
                return;
            }
            Some(a) => {
                let pos = t.current.value().unwrap();
                let old = a.at_scale(f32::from_bits(basis.2));
                (
                    t.property
                        .spec()
                        .unwrap()
                        .pool_sample_since(pos, old, a.anchor),
                    pos,
                )
            }
            None => (ends[0], 0.),
        };
        t.cache_interval(basis, [from, ends[1]], anchor, 0., peers);
        t.peer_clock = Some(run.clone());
    }
    // Without a successor, dropping the charge would give the early finisher
    // all residual space. Its paint has already reverted to the base.
    pub(super) fn waits_for_fill_peer(&self, t: &Track) -> bool {
        matches!(t.property, Property::Enter(..))
            && !t.source.attrs.animation.follows()
            && !t.pending_fill_change()
            && matches!(t.allocation.map(|a|a.peers), Some(Peers::Pair{peer,..}) if self.tracks.get(&peer).is_some_and(|p| !p.terminal))
    }
    pub(in crate::tree) fn take_change_boundary(&mut self, k: Key) -> Option<Instant> {
        let at = self.return_boundary(k)?;
        self.tracks.get_mut(&k).unwrap().allocation = None;
        Some(at)
    }
    pub(in crate::tree) fn return_boundary(&self, k: Key) -> Option<Instant> {
        let t = self.tracks.get(&k)?;
        (t.allocation?.peers == Peers::Returning).then_some(t.start)
    }
    pub(in crate::tree) fn once_pair(&self, k: Key) -> bool {
        self.tracks
            .get(&k)
            .and_then(Track::pool_key)
            .is_some_and(|(s, _)| s.once_pair())
    }
    pub(in crate::tree) fn remaining(&self, k: Key) -> f64 {
        let t = &self.tracks[&k];
        t.property
            .spec()
            .unwrap()
            .remaining_seconds(t.current.value().unwrap())
    }
    pub(in crate::tree) fn needs_source(&self, k: Key) -> bool {
        self.tracks[&k].allocation.is_none()
    }
    pub(in crate::tree) fn interval(&self, k: Key, scale: f32) -> Interval {
        let t = &self.tracks[&k];
        let spec = t.property.spec().unwrap();
        let pos = t.current.value().unwrap();
        let previous = t
            .allocation
            .filter(|a| a.cycle == t.cycle)
            .map(|a| (a.at_scale(scale), a.anchor));
        Interval {
            keys: self.pool_lengths(k),
            boundary: t
                .first
                .as_ref()
                .and_then(|p| p.get())
                .copied()
                .unwrap_or(t.start)
                + spec.cycle_offset(t.cycle),
            phase: pos,
            eased: spec.eased(pos),
            current: previous.map(|(ends, anchor)| spec.pool_sample_since(pos, ends, anchor)),
            previous,
        }
    }
    pub(in crate::tree) fn invalidate_pool(&mut self, k: Key) {
        if let Some(a) = self.tracks.get_mut(&k).and_then(|t| t.allocation.as_mut()) {
            a.dirty = true;
        }
    }
    pub(in crate::tree) fn set_allocation(&mut self, k: Key, basis: Basis, ends: [f32; 2]) {
        self.allocate(k, basis, ends, false);
    }
    pub(in crate::tree) fn set_joint_allocation(&mut self, k: Key, basis: Basis, ends: [f32; 2]) {
        self.allocate(k, basis, ends, true);
    }
    fn allocate(&mut self, k: Key, basis: Basis, ends: [f32; 2], joint: bool) {
        let t = self.tracks.get(&k).unwrap();
        // Removing the foreign loop restores ordinary joint goals, not a
        // license to jump a finite owner's still-running terminal hold.
        if let Some(old) = t.allocation.filter(|a| {
            matches!(
                a.peers,
                Peers::Feedback { .. }
                    | Peers::WrapFeedback { .. }
                    | Peers::Continuing
                    | Peers::Pair { .. }
            ) && a.hold_end > 0.
        }) {
            let now = self.sampled_at.unwrap_or(t.start);
            let elapsed = t.hold_elapsed(old, now);
            if elapsed < old.hold_end {
                let prev = old.at_scale(f32::from_bits(basis.2));
                let clock = t.peer_clock.clone();
                let from = hold_charge(prev, old.anchor, old.hold_end, elapsed);
                let anchor = t.elapsed(now).as_secs_f64();
                let t = self.tracks.get_mut(&k).unwrap();
                t.cache_interval(
                    basis,
                    [from, ends[1]],
                    anchor,
                    anchor + (old.hold_end - elapsed),
                    Peers::Continuing,
                );
                t.peer_clock = clock.filter(|p| p.get().is_none());
                return;
            }
        }
        let preserve = match &t.property {
            Property::Enter(s, ..) => Some(*s),
            Property::Regular(s)
                if !t.terminal
                    && t.allocation.is_some_and(|a| {
                        matches!(
                            a.peers,
                            Peers::Continuing
                                | Peers::Pair { .. }
                                | Peers::LiteralLoop { .. }
                                | Peers::Feedback { .. }
                                | Peers::WrapFeedback { .. }
                        ) || t
                            .forecast_cycle()
                            .is_some_and(|cycle| self.loop_cycle(k) == Some(cycle))
                            || !joint && a.peers == Peers::JointOnce
                    }) =>
            {
                Some(*s)
            }
            _ => None,
        };
        let (ends, anchor, peers) = if let Some(s) = preserve
            && let Some(old) = t.allocation
        {
            // Withdrawal changes the destination, not the clock. Keep this anchor
            // on later publications even if they don't change either endpoint.
            let prev = old.at_scale(f32::from_bits(basis.2));
            let pos = t.current.value().unwrap();
            let (ends, anchor) = if prev[1] == ends[1] {
                (prev, old.anchor)
            } else {
                ([s.pool_sample_since(pos, prev, old.anchor), ends[1]], pos)
            };
            let peers = t
                .forecast_cycle()
                .map_or(Peers::Continuing, Peers::ReleasedLoop);
            (ends, anchor, peers)
        } else {
            (
                ends,
                0.,
                if joint && t.property.spec().is_some_and(Spec::once) {
                    Peers::JointOnce
                } else {
                    Peers::Independent
                },
            )
        };
        self.tracks
            .get_mut(&k)
            .unwrap()
            .cache_interval(basis, ends, anchor, 0., peers);
    }
    pub(in crate::tree) fn anchor_allocation(
        &mut self,
        k: Key,
        basis: Basis,
        ends: [f32; 2],
        anchor: f64,
    ) {
        self.tracks.get_mut(&k).unwrap().cache_interval(
            basis,
            ends,
            anchor,
            0.,
            Peers::Independent,
        );
    }
    pub(in crate::tree) fn continue_wrap(
        &mut self,
        k: Key,
        peer: Key,
        basis: Basis,
        initial: f32,
        end: f32,
    ) {
        if let Some(cycle) = self.loop_cycle(k)
            && self.tracks[&k]
                .forecast_cycle()
                .is_some_and(|old| old != cycle)
        {
            self.tracks.get_mut(&k).unwrap().allocation = None;
        }
        self.continue_segment(k, peer, basis, [initial, end], true, None);
        if let Some(cycle) = self.loop_cycle(k) {
            self.tracks
                .get_mut(&k)
                .unwrap()
                .allocation
                .as_mut()
                .unwrap()
                .peers = Peers::WrappedLoop(cycle);
        }
    }
    pub(in crate::tree) fn continue_segment(
        &mut self,
        k: Key,
        peer: Key,
        basis: Basis,
        [initial, end]: [f32; 2],
        paired: bool,
        boundary: Option<Instant>,
    ) {
        let t = &self.tracks[&k];
        let spec = t
            .pool_key()
            .map(|(s, _)| s)
            .or_else(|| t.property.spec())
            .unwrap();
        let pos = boundary.map_or_else(
            || t.current.value().unwrap(),
            |at| spec.position(t.elapsed(at)).0,
        );
        let phase = spec.segment_phase(pos);
        let now = self.sampled_at.unwrap_or(t.start);
        let elapsed = t.elapsed(now).as_secs_f64();
        let peer_track = &self.tracks[&peer];
        let pending = || {
            peer_track
                .first
                .as_ref()
                .filter(|p| p.get().is_none())
                .cloned()
        };
        let mut clock = None;
        let (from, anchor, hold_end) = match t.allocation {
            None => (initial, 0., 0.),
            Some(old) => {
                let ends = old.at_scale(f32::from_bits(basis.2));
                if old.peers == Peers::Returning
                    || usize::from(old.segment) != spec.segment_index(pos)
                {
                    (ends[1], 0., 0.)
                } else if ends[1] == end {
                    clock = match &t.peer_clock {
                        Some(p) if p.get().is_none() => pending(),
                        p => p.clone(),
                    };
                    (ends[0], old.anchor, old.hold_end)
                } else {
                    let previous = t.hold_elapsed(old, now);
                    let current = if old.hold_end > 0. {
                        hold_charge(ends, old.anchor, old.hold_end, previous)
                    } else {
                        spec.pool_sample_since(pos, ends, old.anchor)
                    };
                    let hold_end = if t.terminal
                        && !matches!(peer_track.property, Property::ChangeGroup(..))
                        && boundary.is_none_or(|_| pos >= 1.)
                    {
                        // A changed target may move an early finisher until the group's
                        // remaining deadline. Replacing the peer cannot restart that hold.
                        let p = &self.tracks[&peer];
                        if old.hold_end > previous {
                            if t.peer_clock.as_ref().is_some_and(|p| p.get().is_none()) {
                                clock = pending();
                            }
                            elapsed + (old.hold_end - previous)
                        } else if old.hold_end == 0. && !p.terminal {
                            // An unshown replacement has no deadline yet. Its first
                            // installed scene anchors this newly admitted hold.
                            if paired {
                                clock = pending();
                            }
                            elapsed
                                + p.pool_key()
                                    .map(|(s, _)| s)
                                    .or_else(|| p.property.spec())
                                    .unwrap()
                                    .remaining_seconds(p.current.value().unwrap())
                        } else {
                            0.
                        }
                    } else {
                        0.
                    };
                    if hold_end > elapsed && current != end {
                        (current, elapsed, hold_end)
                    } else {
                        (current, phase, 0.)
                    }
                }
            }
        };
        if hold_end > elapsed
            && t.allocation
                .is_some_and(|old| old.at_scale(f32::from_bits(basis.2))[1] != end)
        {
            // Its original terminal may already have been presented. Only the
            // new final allocation may retire this remaining linear interval.
            let t = self.tracks.get_mut(&k).unwrap();
            t.end = Some(Default::default());
            if t.slot.is_none() {
                t.slot = Some(self.active.len());
                self.active.push(k);
            }
        }
        let t = self.tracks.get_mut(&k).unwrap();
        t.cache_interval(
            basis,
            [from, end],
            anchor,
            hold_end,
            if paired {
                Peers::Continuing
            } else {
                Peers::Independent
            },
        );
        t.peer_clock = clock;
    }
    pub(in crate::tree) fn allocation_charge(&self, k: Key, scale: f32) -> Option<f32> {
        let t = self.tracks.get(&k)?;
        if matches!(t.source.attrs.motion_effect, MotionEffect::PaintSize(..)) {
            return t
                .paint_size()
                .map(|(_, value, _)| scale::pixels(value, scale));
        }
        let pos = t.current.value()?;
        Some(if let Some((spec, _)) = t.pool_key() {
            let a = t.allocation?;
            // A new fill source can ask for its continuing peer before the
            // peer's interval has been rebased to the new layout scale.
            a.presentation(t, spec, pos, scale, self.sampled_at.unwrap_or(t.start))
        } else {
            scale::pixels(pos, scale)
        })
    }
}

fn hold_charge(ends: [f32; 2], start: f64, end: f64, elapsed: f64) -> f32 {
    let [a, b] = ends.map(f64::from);
    (a + (b - a) * ((elapsed - start) / (end - start)).clamp(0., 1.)) as f32
}
