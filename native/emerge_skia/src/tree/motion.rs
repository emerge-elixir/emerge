//! Actor-local effective attrs. Only running owners are visited at a display
//! opportunity. A regular terminal pose stays effective without a ticking run.
use super::*;
pub(in crate::tree) mod fields;
use size::Pending;
use std::{
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use wire::regular::Spec;

pub(super) mod allocation;
pub(super) mod exit;
mod fit;
mod paint_size;
pub(super) mod size;
type Point = Arc<OnceLock<Instant>>;

// A scene covers all earlier edits, including replacements and pair splits.
// A late observation cannot commit a newer edit, even at the same timestamp.
#[derive(Clone, Default)]
struct Edits {
    latest: u64,
    installed: Arc<AtomicU64>,
}
impl Edits {
    fn credit() -> u128 {
        base_price::allocation::<true>((size_of::<AtomicU64>() + 2 * size_of::<usize>()) as u128)
    }
    fn issue(&mut self, generation: u64) -> u64 {
        // Separations and replacements in one publication share its receipt.
        debug_assert!(generation >= self.latest && generation != 0);
        self.latest = generation;
        generation
    }
    fn observe(&self) {
        self.installed.fetch_max(self.latest, Ordering::Release);
    }
    fn pending(&self, ticket: u64) -> bool {
        ticket > self.installed.load(Ordering::Acquire)
    }
}

// One installed regular origin, not a chain of replacements or sampled poses.
// The immutable block keeps its own storage grant and is used only for equality.
struct Interrupted {
    source: Arc<declaration::Block>,
    start: Instant,
    natural: Option<f64>,
    ticket: u64,
}

fn same_regular(
    old: Spec,
    before: &declaration::Block,
    spec: Spec,
    next: &declaration::Block,
) -> bool {
    if before.attrs.motion_effect.length_table() || next.attrs.motion_effect.length_table() {
        before.attrs.motion_effect == next.attrs.motion_effect
            && old.identical(&before.raw, spec, &next.raw)
    } else {
        old.same(&before.raw, spec, &next.raw)
    }
}

#[derive(Clone, Default)]
pub(crate) struct Endpoints {
    points: Option<Arc<[Point]>>,
    retires_exit: bool,
    edits: Option<Edits>,
}
impl Endpoints {
    #[cfg(test)]
    pub(in crate::tree) fn edit_generation(&self) -> Option<u64> {
        self.edits.as_ref().map(|e| e.latest)
    }
    #[cfg(test)]
    pub(in crate::tree) fn single_point(&self) -> std::sync::Weak<OnceLock<Instant>> {
        let Some([point]) = self.points.as_deref() else {
            panic!("expected one motion receipt")
        };
        Arc::downgrade(point)
    }
    pub fn observe(&self, at: Instant) -> bool {
        if let Some(edits) = &self.edits {
            edits.observe();
        }
        let mut observed = false;
        for p in self.points.as_deref().unwrap_or_default() {
            observed |= p.set(at).is_ok();
        }
        self.retires_exit && observed
    }
}
pub(super) enum Property {
    Regular(Spec),
    NaturalStart(Spec, Arc<OnceLock<f64>>), // first display-installed logical content extent
    PaintSize(Spec, Arc<size::Run>, f64, bool), // regular clock + size receipt
    Enter(Spec, Arc<declaration::Block>, Pending),
    Exit(Spec, exit::Pose),
    ChangeSize(Arc<size::Run>),
    ChangeGroup(Option<Spec>, Box<fields::Group>),
    #[cfg(test)]
    Width(f64, f64),
    #[cfg(test)]
    Background([u8; 4], [u8; 4]),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Sample {
    // The pinned declaration determines whether this is a regular row position
    // or a logical size change; keep passive pose-before slots one scalar.
    Value(f64),
    #[cfg(test)]
    Base,
    #[cfg(test)]
    Width(f32),
    #[cfg(test)]
    Background(u32),
}
impl Sample {
    pub(super) fn value(self) -> Option<f64> {
        match self {
            Self::Value(pos) => Some(pos),
            #[cfg(test)]
            _ => None,
        }
    }
    pub fn apply(self, a: &mut Attrs, raw: &declaration::Block, cached: Option<Spec>) -> bool {
        self.apply_selected(a, raw, cached, 0)
    }
    pub fn apply_selected(
        self,
        a: &mut Attrs,
        raw: &declaration::Block,
        cached: Option<Spec>,
        mask: u8,
    ) -> bool {
        match self {
            Self::Value(v)
                if cached.is_none() && a.changes_size() && !a.motion_effect.paired_paint() =>
            {
                let axis = if matches!(
                    a.motion_effect,
                    MotionEffect::ReflowParent(1)
                        | MotionEffect::ContentHeight
                        | MotionEffect::ShareHeight
                        | MotionEffect::ChangeHeight
                ) {
                    &mut a.sizing.height
                } else {
                    &mut a.sizing.width
                };
                let changed = *axis != Length::Px(v);
                *axis = Length::Px(v);
                changed
            }
            Self::Value(pos) if cached.is_some_and(|s| s.fill_scalar) => {
                cached.unwrap().apply(&raw.raw, pos, a)
            }
            Self::Value(_)
                if a.reflow_change().is_some()
                    || a.motion_effect.resolved_axis().is_some()
                    || matches!(a.motion_effect, MotionEffect::BoxKeys(_)) =>
            {
                false
            }
            Self::Value(pos) => {
                let (spec, pos) = raw
                    .raw
                    .window(cached, pos)
                    .unwrap_or_else(|| (Spec::from_attrs(a, &raw.raw), pos));
                spec.apply_selected(&raw.raw, pos, a, None, mask)
            }
            #[cfg(test)]
            Self::Base => false,
            #[cfg(test)]
            Self::Width(x) => {
                a.sizing.width = Length::Px(x.into());
                true
            }
            #[cfg(test)]
            Self::Background(c) => {
                a.background = Some(c);
                true
            }
        }
    }
}
struct Track {
    interrupted: Option<Interrupted>,
    allocation: Option<allocation::Allocation>,
    detour: Option<allocation::Detour>,
    // A natural endpoint independent of the sampled pose. Reflow-driven
    // clocks and content entrances sample logical units; allocation fits use device pixels.
    // Layout invalidations can forget it without publishing an edit.
    intrinsic_operand: Cell<Option<f32>>,
    peer_clock: Option<Point>,
    cycle: u32,
    source: Arc<declaration::Block>,
    pose: Attrs,
    property: Property,
    start: Instant,
    #[cfg(test)]
    duration: Duration,
    first: Option<Point>,
    end: Option<Point>,
    current: Sample,
    terminal: bool,
    slot: Option<usize>,
}
impl Property {
    fn size(&self) -> Option<&Arc<size::Run>> {
        match self {
            Self::ChangeSize(w) => Some(w),
            _ => None,
        }
    }
    fn spec(&self) -> Option<Spec> {
        match self {
            Self::Regular(spec) | Self::NaturalStart(spec, _) | Self::PaintSize(spec, ..) => {
                Some(*spec)
            }
            Self::Exit(..) | Self::Enter(..) | Self::ChangeSize(_) | Self::ChangeGroup(None, _) => {
                None
            }
            Self::ChangeGroup(Some(spec), _) => Some(*spec),
            #[cfg(test)]
            _ => None,
        }
    }
}
impl Track {
    fn interrupt(&mut self, edits: &mut Option<Edits>, generation: u64) -> Option<Interrupted> {
        self.property.spec()?;
        let start = match &self.first {
            None => self.start, // installed entrance handoff
            Some(first) => match first.get() {
                Some(&at) => at,
                None => {
                    return self
                        .interrupted
                        .take()
                        .filter(|old| edits.as_ref().is_some_and(|e| e.pending(old.ticket)));
                }
            },
        };
        Some(Interrupted {
            source: self.source.clone(),
            start,
            natural: match &self.property {
                Property::NaturalStart(_, from) => from.get().copied(),
                _ => None,
            },
            ticket: edits.get_or_insert_default().issue(generation),
        })
    }
    fn needs_length_fit(&self) -> bool {
        !matches!(self.property, Property::ChangeSize(_) | Property::Exit(..))
            && (self.source.attrs.motion_effect.resolved_axis().is_some()
                || matches!(self.source.attrs.motion_effect, MotionEffect::BoxKeys(_)))
    }
    fn remember(&mut self, change: &mut changes::Change) {
        if change.cold
            || !change.prior.empty()
            // An exit's policy is separate from its frozen visual. A patch
            // can republish that visual on the same tick as a phase change.
            || !matches!(self.property, Property::Exit(..))
                && change
                    .before
                    .as_ref()
                    .is_some_and(|r| !Arc::ptr_eq(&r.block, &self.source))
        {
            return;
        }
        if matches!(self.pose.motion_effect, MotionEffect::BoxKeys(_))
            || self.pose.cross_keys()
            || matches!(
                self.pose.motion_effect,
                MotionEffect::PaintSize(_, PaintDemand::Reflow)
            )
        {
            change.prior = changes::Prior::BoxSize(self.pose.pixel_keys());
            return;
        }
        if self.pose.motion_effect == MotionEffect::OpeningHeight
            && let Length::Px(height) = self.pose.sizing.height
        {
            change.prior = changes::Prior::Length(1, height);
            return;
        }
        if let Some((axis, value)) = self.fitted() {
            change.prior = if self
                .pool_key()
                .is_some_and(|(_, b)| b.attrs.enter_geometry & Subtree::ENTER_SCALE != 0)
            {
                changes::Prior::ScaledLength(axis as u8, value, self.pose.layout_scale)
            } else if self.pool_key().is_some_and(|(s, _)| s.fill_scalar) {
                changes::Prior::FadedLength(axis as u8, value, self.pose.opacity)
            } else {
                changes::Prior::Length(axis as u8, value)
            };
            return;
        }
        if self.needs_length_fit() {
            return;
        }
        if let Some((_, value, _)) = self.paint_size() {
            change.prior = changes::Prior::PaintSize(self.current.value().unwrap(), value);
            return;
        }
        if let Property::ChangeGroup(paint, g) = &mut self.property {
            change.prior = changes::Prior::Fields(g.previous(paint.and(self.current.value())));
            return;
        }
        if self.terminal
            && !self.at_fill_endpoint()
            && let Property::Enter(_, _, pending) = &mut self.property
        {
            let paint = self.source.attrs.animation.follows().then_some(0.);
            change.prior = match pending {
                Pending::Group(g, _) => changes::Prior::Fields(g.previous(paint)),
                Pending::One(_, run) if paint.is_some() => changes::Prior::PaintSize(0., run.from),
                Pending::One(_, run) => {
                    changes::Prior::Sample(Sample::Value(run.from), self.source.clone())
                }
                Pending::None if paint.is_some() => {
                    changes::Prior::Sample(Sample::Value(0.), self.source.clone())
                }
                Pending::None => return,
            };
            return;
        }
        let source = match &self.property {
            Property::Enter(_, captured, _) => captured,
            _ => &self.source,
        };
        change.enter_before = matches!(self.property, Property::Enter(..));
        change.exit_before = matches!(self.property, Property::Exit(..));
        change.prior = changes::Prior::Sample(self.current, source.clone());
    }
    // The installed release already contains regular row zero and/or the
    // pending size source. Their clocks share this origin, not a duration.
    fn handoff(&mut self, installed: Instant) -> bool {
        let Property::Enter(_, captured, pending) = &mut self.property else {
            return false;
        };
        let paint = self
            .source
            .attrs
            .animation
            .follows()
            .then(|| Spec::from_attrs(&self.source.attrs, &self.source.raw));
        let (property, value, done) = match std::mem::take(pending) {
            Pending::Group(mut g, measured) => {
                g.install_sources(installed);
                if measured.is_some() {
                    self.pose.clone_from(&self.source.attrs);
                    g.write(&mut self.pose);
                    self.start_return();
                }
                let done = paint.is_none() && g.finished();
                (Property::ChangeGroup(paint, g), 0., done)
            }
            Pending::One(_, run) => {
                let from = run.install_source(installed);
                let done = run.finished();
                if captured.attrs.has_fill_enter() {
                    self.pose.clone_from(&self.source.attrs);
                    self.pose.sizing.width = Length::Px(from);
                }
                match paint {
                    Some(spec) => (Property::PaintSize(spec, run, from, done), 0., false),
                    None => (Property::ChangeSize(run), from, done),
                }
            }
            Pending::None => match paint {
                Some(spec) => (Property::Regular(spec), 0., false),
                None => return false,
            },
        };
        if paint.is_some_and(|s| s.fill_scalar) {
            self.start_return();
        }
        self.property = property;
        self.first = None;
        self.end = paint.map(|_| Default::default());
        self.start = installed;
        self.current = Sample::Value(value);
        self.terminal = done;
        true
    }
    fn copy_inks(&mut self, mask: u8, inks: u8) {
        let a = self.source.styled(mask);
        if inks & wire::states::BACKGROUND != 0 {
            self.pose.background = a.background;
            self.pose.decor.background_gradient = a.decor.background_gradient;
            self.pose.backdrop = a.backdrop;
            self.pose.backdrop_fit = a.backdrop_fit;
            self.pose.backdrop_mix = a.backdrop_mix;
        }
        if inks & wire::states::FONT != 0 {
            self.pose.color = a.color;
            self.pose.font_gradient = a.font_gradient;
        }
        if inks & wire::states::BORDER != 0 {
            self.pose.decor.border_color = a.decor.border_color;
            self.pose.decor.border_gradient = a.decor.border_gradient;
        }
        if inks & wire::states::OPACITY != 0 {
            self.pose.opacity = a.opacity;
        }
    }
    fn select_colors(&mut self, mask: u8) {
        let states = &self.source.attrs.states;
        let inks = states.ink_mask(states.present());
        let masked = states.ink_mask(mask);
        self.copy_inks(mask, inks);
        if inks == masked {
            return;
        }
        // Leaving a state can expose a sample without a clock tick. Until
        // presentation, the release pose already belongs to the successors.
        if let Property::Enter(spec, captured, _) = &self.property {
            if self.terminal {
                self.release_enter(mask);
            } else {
                spec.apply_selected(
                    &captured.raw,
                    self.current.value().unwrap(),
                    &mut self.pose,
                    None,
                    masked,
                );
            }
            return;
        }
        if let Some(spec) = self.property.spec() {
            self.current
                .apply_selected(&mut self.pose, &self.source, Some(spec), masked);
        }
        if let Property::ChangeGroup(_, g) = &self.property
            && masked & wire::states::OPACITY == 0
            && let Some((_, value)) = g.get(fields::Field::Alpha)
        {
            fields::Field::Alpha.write(value, &mut self.pose);
        }
    }
    fn release_enter(&mut self, style: u8) {
        self.pose.clone_from(&self.source.attrs);
        if self.source.attrs.animation.follows() {
            Spec::from_attrs(&self.source.attrs, &self.source.raw).apply(
                &self.source.raw,
                0.,
                &mut self.pose,
            );
        }
        match &self.property {
            Property::Enter(_, _, Pending::One(field, run)) => {
                field.write(run.from, &mut self.pose);
            }
            Property::Enter(_, captured, Pending::Group(g, measured)) => {
                g.write(&mut self.pose);
                if measured.is_some() {
                    Spec::bind_fill_axis(captured, &mut self.pose);
                }
            }
            Property::Enter(s, captured, _)
                if s.fill_scalar
                    && !(captured.attrs.enter_geometry & Subtree::ENTER_SCALE != 0
                        && self.source.attrs.animation.follows())
                    && self
                        .source
                        .attrs
                        .sizing
                        .axis(captured.attrs.mixed_fill_axis().unwrap())
                        == Length::Fill =>
            {
                Spec::bind_fill_axis(captured, &mut self.pose)
            }
            _ => (),
        }
        if style != 0 {
            self.copy_inks(style, self.source.attrs.states.ink_mask(style));
        }
    }
    fn fill_entrance(&self) -> bool {
        matches!(&self.property,Property::Enter(_,b,_) if b.attrs.has_fill_enter())
    }
    fn at_fill_endpoint(&self) -> bool {
        self.terminal
            && self.pose.motion_effect == MotionEffect::RowKeyframes(false)
            && self.fill_entrance()
    }
    fn pending_fill_change(&self) -> bool {
        if matches!(
            &self.property,
            Property::Enter(_, _, Pending::Group(_, Some(_)))
        ) {
            return true;
        }
        matches!(&self.property, Property::Enter(_, b, Pending::One(..)) if b.attrs.has_fill_enter())
    }
    fn needs_plain_width(&self) -> bool {
        self.at_fill_endpoint()
            && !self.pending_fill_change()
            && self.source.attrs.sizing.width != Length::Fill
    }
    fn sample_fill_entrance(
        &mut self,
        pos: Sample,
        done: bool,
        change: &mut changes::Change,
    ) -> bool {
        if self.terminal {
            // A fill base already has exactly this allocation. A distinct plain
            // base needs its own release *after* the fill endpoint was displayed.
            if !self.needs_plain_width() || self.end.as_ref().is_none_or(|p| p.get().is_none()) {
                return false;
            }
            self.remember(change);
            self.release_enter(0);
            self.end = Some(Default::default());
        } else {
            if self.current == pos && !done {
                return false;
            }
            self.current = pos;
            self.terminal = done;
        }
        true
    }
    fn elapsed(&self, at: Instant) -> Duration {
        self.first.as_ref().map_or_else(
            || at.saturating_duration_since(self.start),
            |p| {
                p.get()
                    .map_or(Duration::ZERO, |s| at.saturating_duration_since(*s))
            },
        )
    }
    fn value(&self, at: Instant) -> (Sample, bool, u32) {
        let elapsed = self.elapsed(at);
        match self.property {
            Property::ChangeGroup(..) => unreachable!("group sampled together"),
            Property::ChangeSize(ref w) => {
                let (v, done) = if let MotionEffect::ReflowParent(i) =
                    self.source.attrs.motion_effect
                    && self.source.attrs.sizing.axis(i as usize) == Length::Content
                {
                    w.natural(at, self.intrinsic_operand.get().map_or(w.from, f64::from))
                } else {
                    w.sample(at)
                };
                (v, done, 0)
            }
            Property::Exit(spec, _)
            | Property::Enter(spec, ..)
            | Property::Regular(spec)
            | Property::NaturalStart(spec, _)
            | Property::PaintSize(spec, ..) => {
                let (pos, done, cycle) = spec.position(elapsed);
                (Sample::Value(pos), done, cycle)
            }
            #[cfg(test)]
            _ => {
                let u = if self.first.as_ref().is_some_and(|p| p.get().is_none()) {
                    0.
                } else if self.duration.is_zero() {
                    1.
                } else {
                    (elapsed.as_secs_f64() / self.duration.as_secs_f64()).min(1.)
                };
                let lerp = |x, y| x + (y - x) * u;
                let sample = match self.property {
                    Property::Width(x, y) => Sample::Width(lerp(x, y) as f32),
                    Property::Background(x, y) => {
                        Sample::Background(u32::from_be_bytes(std::array::from_fn(|i| {
                            lerp(f64::from(x[i]), f64::from(y[i])).round() as u8
                        })))
                    }
                    Property::Exit(..)
                    | Property::Regular(_)
                    | Property::NaturalStart(..)
                    | Property::PaintSize(..)
                    | Property::ChangeGroup(..)
                    | Property::ChangeSize(_)
                    | Property::Enter(..) => {
                        unreachable!()
                    }
                };
                (sample, u == 1., 0)
            }
        }
    }
}
#[derive(Default)]
pub(super) struct Motion {
    pub(super) generation: u64,
    pub(super) sizes: size::Bank,
    sampled_at: Option<Instant>, // layout reads the same opportunity as the owners
    tracks: HashMap<Key, Track>,
    active: Vec<Key>,
    fits: Vec<fit::Member>,
    fit_topology: Option<u64>,
    edits: Option<Edits>,
    fit_view: [u32; 3],
    distributed: HashMap<Key, (Key, usize, Attrs)>,
}
impl Motion {
    pub fn sizes_axis(&self, k: Key, axis: usize) -> bool {
        self.tracks.get(&k).is_some_and(
            |t| matches!(t.property, Property::Regular(s) if s.sizes_axis(&t.source.raw,axis)),
        )
    }
    #[cfg(test)]
    pub(in crate::tree) fn ticking(&self, k: Key) -> bool {
        self.tracks.get(&k).is_some_and(|t| t.slot.is_some())
    }
    #[cfg(test)]
    pub(in crate::tree) fn reverse_active(&mut self) {
        self.active.reverse();
        for (i, k) in self.active.iter().enumerate() {
            self.tracks.get_mut(k).unwrap().slot = Some(i);
        }
    }
    pub fn has_tracks(&self) -> bool {
        !self.tracks.is_empty()
    }
    pub fn reserve(&mut self, n: usize, distributed: usize) -> Result<(), String> {
        self.tracks
            .try_reserve(2 * n)
            .map_err(pool::capacity_error)?;
        self.distributed
            .try_reserve(distributed)
            .map_err(pool::capacity_error)?;
        pool::reserve(&mut self.fits, n)?;
        pool::reserve(&mut self.active, n)
    }
    // Pose and clock are inline in the owner map. A replaced run may also
    // have an acknowledgement in each sealed reader. Allow a building and a
    // replacing bank, including conversion of the temporary Vec to Arc<[Point]>.
    pub fn credit(n: usize, distributed: usize) -> u128 {
        let n = n as u128;
        base_price::hash::<true, Key, (Key, usize, Attrs)>(distributed as u128)
            + base_price::hash::<true, Key, Track>(2 * n)
            + base_price::array::<true, Key>(n)
            + base_price::array::<true, fit::Member>(n)
            // A live enter owns both a start and a completion point. Each
            // older reader can retain one distinct point after replacement.
            + n * (SESSION_READERS as u128 + 3)
                * base_price::allocation::<true>(
                    (size_of::<OnceLock<Instant>>() + 2 * size_of::<usize>()) as u128,
                )
            + (SESSION_READERS as u128 + 2) * base_price::array::<true, Point>(2 * n)
            // Interrupted clocks and pair intervals are inline in Track. One
            // installation counter covers all edits and their readers.
            + if n > 0 { Edits::credit() } else { 0 }
    }
    pub fn get(&self, k: Key) -> Option<&Attrs> {
        if !self.distributed.is_empty()
            && let Some((_, _, a)) = self.distributed.get(&k)
        {
            return Some(a);
        }
        if self.tracks.is_empty() {
            None
        } else {
            self.tracks.get(&k).map(|t| &t.pose)
        }
    }
    // Color-only state selection changes ink, not the sampled geometry or clock.
    pub fn select_style(&mut self, k: Key, mask: u8, c: &mut changes::Change) {
        if let Some(t) = self.tracks.get_mut(&k) {
            t.remember(c);
        }
        self.select_colors(k, mask);
    }
    pub fn select_colors(&mut self, k: Key, mask: u8) {
        if let Some(t) = self.tracks.get_mut(&k) {
            t.select_colors(mask);
        }
    }
    fn unlist(&mut self, slot: usize) {
        let k = self.active.swap_remove(slot);
        self.tracks.get_mut(&k).unwrap().slot = None;
        if let Some(k) = self.active.get(slot) {
            self.tracks.get_mut(k).unwrap().slot = Some(slot);
        }
    }
    pub fn freeze(&mut self, k: Key) {
        if let Some(i) = self.tracks.get(&k).and_then(|t| t.slot) {
            self.unlist(i);
        }
    }
    pub fn remove(&mut self, k: Key) {
        self.freeze(k);
        if self.tracks.remove(&k).is_some() {
            self.fit_topology = None;
        }
    }
    fn insert(&mut self, k: Key, mut t: Track, running: bool) {
        t.slot = running.then(|| {
            self.active.push(k);
            self.active.len() - 1
        });
        self.fit_topology = None;
        self.tracks.insert(k, t);
    }
    pub fn inherit(&mut self, old: &mut Self, v: &declaration::Records) {
        self.sampled_at = old.sampled_at;
        self.fit_view = old.fit_view;
        for (k, t) in old.tracks.drain().filter(|(k, t)| {
            (v.public(*k).is_some() || matches!(t.property, Property::Exit(..)))
                && v.get(*k).is_some_and(|r| {
                    r.stats.mounted_enter
                        || r.block.attrs.animation.sampled()
                        || r.block.attrs.animation.has_exit()
                })
        }) {
            let running = t.slot.is_some();
            self.insert(k, t, running);
        }
        if !self.tracks.is_empty() {
            self.edits = old.edits.take();
        }
        if self.tracks.len() == 1
            && let Some(t) = self.tracks.values_mut().next()
        {
            t.detour = None;
        }
    }
    pub fn open_height(&mut self, k: Key, content: f32) {
        let t = self.tracks.get_mut(&k).unwrap();
        let Property::Enter(spec, captured, _) = &t.property else {
            unreachable!()
        };
        t.intrinsic_operand.set(Some(content));
        spec.open_height(
            &captured.raw,
            t.current.value().unwrap(),
            f64::from(content),
            &mut t.pose,
        );
    }
    pub fn bind_exit(
        &mut self,
        k: Key,
        branch: &declaration::DepartingBranch,
        change: &mut changes::Change,
        at: Instant,
    ) {
        if self
            .tracks
            .get(&k)
            .is_some_and(|t| matches!(t.property, Property::Exit(..)))
        {
            return;
        }
        self.withdraw(k, change);
        let (source, from) = (&branch.policy, branch.from);
        let root = &branch.members[0].1;
        let visual = root.block.styled(root.frozen_style);
        let spec = Spec::from_exit(&source.attrs, &source.raw, from.swatch_bytes().is_some());
        let mut pose = visual.clone();
        pose.transforms.reserve(source.attrs.exit_geometry.pose());
        pose.largest_length_px = pose.largest_length_px.max(branch.geometry_bound());
        if source.attrs.exit_inks.has(wire::regular::Material::Shadows) {
            pose.decor.max_shadow = pose.decor.max_shadow.max(source.attrs.decor.max_shadow);
            // Carry the bound through display rebases and enclosing cuts.
            pose.largest_length_px = pose.largest_length_px.max(4. * pose.decor.max_shadow);
        }
        from.apply(&mut pose);
        self.insert(
            k,
            Track {
                interrupted: None,
                allocation: None,
                detour: None,
                intrinsic_operand: Default::default(),
                peer_clock: None,
                cycle: 0,
                source: source.clone(),
                pose,
                property: Property::Exit(spec, from),
                start: at,
                #[cfg(test)]
                duration: Duration::ZERO,
                first: Some(Default::default()),
                end: Some(branch.done.clone()),
                current: Sample::Value(0.),
                terminal: false,
                slot: None,
            },
            true,
        );
    }
    pub fn prior_exit(&self, k: Key, s: Sample, a: &mut Attrs, root: &declaration::Record) {
        let t = &self.tracks[&k];
        let Property::Exit(spec, from) = t.property else {
            unreachable!()
        };
        from.apply(a);
        spec.apply_exit(&t.source, s.value().unwrap(), a, from, Some(root));
    }
    // A borrowed width/height must not keep the old declaration's other
    // fields (notably image offsets) visible between publication and layout.
    fn withdraw_cell(&mut self, k: Key, change: &mut changes::Change) {
        if !self.distributed.is_empty()
            && let Some((_, i, a)) = self.distributed.remove(&k)
            && change.prior.empty()
            && let Length::Px(v) = a.sizing.axis(i)
        {
            change.prior = changes::Prior::Length(i as u8, v);
        }
    }
    pub fn withdraw(&mut self, k: Key, change: &mut changes::Change) {
        self.withdraw_cell(k, change);
        if let Some(t) = self.tracks.get_mut(&k) {
            t.remember(change);
            self.remove(k);
        }
    }
    pub fn bind(
        &mut self,
        k: Key,
        source: &Arc<declaration::Block>,
        change: &mut changes::Change,
        at: Instant,
        mounted_enter: bool,
        released_width: impl FnOnce() -> Option<Length>,
    ) {
        self.withdraw_cell(k, change);
        let released_width = std::cell::LazyCell::new(released_width);
        let mut keep_fill = false;
        if let Some(t) = self.tracks.get_mut(&k) {
            let retire = if let Some(installed) = t.end.as_ref().and_then(|p| p.get()).copied() {
                if t.pending_fill_change() {
                    t.remember(change);
                }
                !t.handoff(installed)
            } else {
                keep_fill = t.at_fill_endpoint();
                // A distinct plain release can only be prepared after the fill endpoint
                // appeared. If the release was dropped, the installed width is still fill.
                t.fill_entrance() && t.terminal && !t.at_fill_endpoint()
            };
            if retire && released_width.is_some() {
                t.remember(change);
                self.remove(k);
            }
        }
        if let Some(t) = self.tracks.get_mut(&k)
            && matches!(t.property, Property::Enter(..))
        {
            if !Arc::ptr_eq(&t.source, source) {
                t.remember(change);
                t.pose.clone_from(&source.attrs);
                if let Property::Enter(spec, captured, pending) = &mut t.property {
                    pending.prepare(
                        source,
                        &t.source.attrs,
                        *spec,
                        captured,
                        keep_fill || spec.fill_scalar && t.terminal,
                    );
                    if !t.terminal || keep_fill {
                        spec.apply_enter(captured, t.current.value().unwrap(), &mut t.pose);
                    }
                }
                t.source = source.clone();
                if t.terminal {
                    if !keep_fill {
                        t.release_enter(0);
                    }
                    t.end = Some(Default::default());
                }
            }
            return;
        }
        if matches!(
            source.attrs.motion_effect,
            MotionEffect::Enter | MotionEffect::FillEnter
        ) && !mounted_enter
        {
            self.withdraw(k, change);
            return;
        }
        if !source.attrs.animation.sampled() {
            self.withdraw(k, change);
            return;
        }
        if source.attrs.changes() && !source.attrs.motion_effect.paired_paint() && !mounted_enter {
            if !self.tracks.contains_key(&k)
                && let Some(Length::Px(from)) = *released_width
            {
                // A proved literal release, or the latest display-installed Row allocation.
                self.install_size(
                    k,
                    source,
                    at,
                    size::Run::for_field(source, fields::Field::Width, from),
                    from,
                );
            } else {
                self.bind_size(k, source, change, at);
            }
            return;
        }
        if self
            .tracks
            .get(&k)
            .is_some_and(|t| Arc::ptr_eq(&t.source, source))
        {
            return;
        }
        let changes = if mounted_enter {
            None
        } else {
            self.paired_changes(k, source)
        };
        let spec = if mounted_enter {
            Spec::from_enter(&source.attrs, &source.raw)
        } else {
            Spec::from_attrs(&source.attrs, &source.raw)
        };
        let mut interrupted = None;
        if let Some(t) = self.tracks.get_mut(&k) {
            t.remember(change);
            if t.property
                .spec()
                .is_some_and(|old| same_regular(old, &t.source, spec, source))
            {
                t.pose.clone_from(&source.attrs);
                t.current.apply(&mut t.pose, source, Some(spec));
                if changes.is_some() && t.slot.is_none() {
                    t.slot = Some(self.active.len());
                    self.active.push(k);
                }
                if let Property::NaturalStart(s, _) = &mut t.property {
                    *s = spec;
                } else {
                    t.property = Property::regular(spec, changes, &mut t.pose);
                }
                t.source = source.clone();
                return;
            }
            if !mounted_enter {
                interrupted = t.interrupt(&mut self.edits, self.generation);
            }
            self.remove(k);
        }
        let mut pose = source.attrs.clone();
        let mut first = OnceLock::new();
        let mut natural = OnceLock::new();
        let mut position = (0., false, 0);
        if let Some(old) = &interrupted
            && same_regular(
                Spec::from_attrs(&old.source.attrs, &old.source.raw),
                &old.source,
                spec,
                source,
            )
        {
            first = OnceLock::from(old.start);
            if let Some(from) = old.natural {
                natural = OnceLock::from(from);
            }
            position = spec.position(at.saturating_duration_since(old.start));
            interrupted = None;
        }
        let property = if source.attrs.starts_at_natural() {
            Property::NaturalStart(spec, Arc::new(natural))
        } else if mounted_enter {
            spec.apply_enter(source, 0., &mut pose);
            let mut pending = Pending::None;
            pending.prepare(source, &source.attrs, spec, source, false);
            Property::Enter(spec, source.clone(), pending)
        } else {
            if first.get().is_some() {
                Sample::Value(position.0).apply(&mut pose, source, Some(spec));
            } else if source.attrs.animation.follows()
                || source.attrs.animation.0 & AnimationDecl::SCALE != 0
            {
                spec.apply(&source.raw, 0., &mut pose);
            }
            Property::regular(spec, changes, &mut pose)
        };
        self.insert(
            k,
            Track {
                interrupted,
                allocation: None,
                detour: None,
                intrinsic_operand: Default::default(),
                peer_clock: None,
                cycle: position.2,
                source: source.clone(),
                pose,
                property,
                start: at,
                #[cfg(test)]
                duration: Duration::ZERO,
                // Predicted pulses can run before display installation. Keep the
                // initial pose until this particular run has appeared on screen.
                first: Some(Arc::new(first)),
                end: Some(Default::default()),
                current: Sample::Value(position.0),
                terminal: position.1,
                slot: None,
            },
            true,
        );
    }
}
impl Tree {
    pub(crate) fn motion_active(&mut self) -> bool {
        let e = &mut self.elements;
        for i in (0..e.attrs.motion.active.len()).rev() {
            let k = e.attrs.motion.active[i];
            let m = &mut e.attrs.motion;
            let t = m.tracks.get_mut(&k).unwrap();
            if t.interrupted.is_some() && t.first.as_ref().is_some_and(|p| p.get().is_some()) {
                t.interrupted = None;
            }
            let mut placed = false;
            let retired = if let Some(at) = t.end.as_ref().and_then(|p| p.get()).copied() {
                if t.needs_plain_width() {
                    continue;
                }
                placed = t.pending_fill_change();
                if placed {
                    t.remember(&mut e.slots[k].change);
                }
                m.fit_topology = None;
                !t.handoff(at)
            } else {
                false
            };
            if retired
                && t.paint_size().is_none_or(|(run, _, _)| run.finished())
                && !matches!(&t.property,Property::ChangeGroup(_,g) if !g.finished())
                || t.property.size().is_some_and(|w| w.finished())
                || matches!(&t.property,Property::ChangeGroup(None,r) if r.finished())
            {
                if matches!(t.property, Property::Enter(..)) {
                    if t.fitted().is_some() {
                        t.remember(&mut e.slots[k].change);
                        placed = true;
                    }
                    m.remove(k);
                } else {
                    m.unlist(i);
                }
            }
            if placed {
                e.touch(k);
            }
        }
        !e.attrs.motion.active.is_empty()
    }
    pub(crate) fn sample_motion(&mut self, at: Instant) -> bool {
        let previous = self.elements.attrs.motion.sampled_at.replace(at);
        let mut changed = false;
        let e = &mut self.elements;
        for i in 0..e.attrs.motion.active.len() {
            let k = e.attrs.motion.active[i];
            let t = e.attrs.motion.tracks.get_mut(&k).unwrap();
            let style = if t.source.attrs.states.any() {
                e.attrs.active.get(&k).copied().unwrap_or(0)
            } else {
                0
            };
            let masked = t.source.attrs.states.ink_mask(style);
            if let Property::ChangeGroup(spec, g) = &t.property {
                let paint =
                    spec.map(|s| (s, s.position(t.elapsed(at))))
                        .map(|(spec, (p, done, _))| {
                            let sample = Sample::Value(p);
                            let ink = t.current != sample
                                && sample.apply_selected(
                                    &mut t.pose,
                                    &t.source,
                                    Some(spec),
                                    masked,
                                );
                            (sample, done, ink)
                        });
                let (extent, samples) = g.samples(at, &mut t.pose, masked);
                let dirty = extent || paint.is_some_and(|(_, _, ink)| ink);
                if dirty {
                    if e.slots[k].change.before.is_none() {
                        e.slots[k].change.style_before = style;
                    }
                    t.remember(&mut e.slots[k].change);
                }
                let Property::ChangeGroup(_, g) = &mut t.property else {
                    unreachable!()
                };
                let fields_done = g.advance(samples);
                if let Some((pos, done, _)) = paint {
                    t.current = pos;
                    t.terminal = done;
                } else {
                    t.terminal = fields_done;
                }
                if dirty {
                    self.layers.exits.changed(k);
                    e.touch(k);
                    changed = true;
                }
                continue;
            }
            let (v, done, cycle) = t.value(at);
            if matches!(t.property, Property::PaintSize(..)) {
                if t.sample_paint_size(at, v, done, masked, &mut e.slots[k].change) {
                    if e.slots[k].change.before.is_none() {
                        e.slots[k].change.style_before = style;
                    }
                    self.layers.exits.changed(k);
                    e.touch(k);
                    changed = true;
                }
                continue;
            }
            if t.fill_entrance() {
                if t.sample_fill_entrance(v, done, &mut e.slots[k].change) {
                    if t.terminal && !t.at_fill_endpoint() {
                        e.attrs.motion.fit_topology = None;
                    }
                    e.touch(k);
                    changed = true;
                }
                continue;
            }
            let release = done && !t.terminal && matches!(t.property, Property::Enter(..));
            let wrap = std::mem::replace(&mut t.cycle, cycle) != cycle
                && t.source
                    .attrs
                    .motion_effect
                    .keyframe_axis()
                    .is_some_and(|axis| {
                        e.slots[k]
                            .parent
                            .is_some_and(|p| e.slots[p].stats.children.restart_pool(axis))
                    });
            let forecast = t.begin_forecast(at);
            if t.current == v && !forecast && !release && !wrap && !t.holding_at(previous) {
                t.terminal = done;
                continue;
            }
            let fade = t.pool_key().is_some_and(|(s, _)| s.fill_scalar);
            if fade {
                // Save both parts of the old pose before writing alpha. Ordinary
                // fitting writes the size later, even on a constant-alpha span.
                t.remember(&mut e.slots[k].change);
            } else if t.needs_length_fit() {
                let mut adjacent = false;
                if let Some(axis) = t.source.attrs.motion_effect.keyframe_axis()
                    && let Some(s) = t.property.spec()
                    && s.segment_index(t.current.value().unwrap())
                        != s.segment_index(v.value().unwrap())
                {
                    adjacent = e.slots[k]
                        .parent
                        .is_some_and(|p| e.slots[p].stats.children.adjacent_pool(axis));
                    if !adjacent {
                        t.allocation = None;
                    }
                }
                t.current = v;
                t.terminal = done;
                if wrap || adjacent {
                    e.attrs.motion.invalidate_pool(k);
                }
                e.touch(k);
                changed = true;
                continue;
            }
            let opening = t.pose.motion_effect == MotionEffect::OpeningHeight;
            if opening {
                // The old height came from a measured operand, not just a keyframe position.
                t.remember(&mut e.slots[k].change);
            }
            let dirty = match &t.property {
                Property::Exit(spec, from) => {
                    // Read the frozen declaration, never the previous tick. An
                    // unshown replacement policy may supply different targets.
                    let a = &t.source.attrs;
                    let installed = (a.exit_geometry.any() || from.local_box())
                        .then(|| e.attrs.version.as_ref().unwrap().get(k).unwrap().as_ref());
                    spec.apply_exit(&t.source, v.value().unwrap(), &mut t.pose, *from, installed)
                }
                Property::Enter(spec, captured, _) if opening && !done => {
                    spec.open_height(
                        &captured.raw,
                        v.value().unwrap(),
                        f64::from(t.intrinsic_operand.get().unwrap_or_default()),
                        &mut t.pose,
                    );
                    true
                }
                Property::Enter(spec, captured, _) if !done => spec.apply_selected(
                    &captured.raw,
                    v.value().unwrap(),
                    &mut t.pose,
                    None,
                    masked,
                ),
                Property::Enter(..) => {
                    t.release_enter(style);
                    true
                }
                _ => v.apply_selected(&mut t.pose, &t.source, t.property.spec(), masked),
            } || fade;
            if dirty {
                if e.slots[k].change.before.is_none() {
                    e.slots[k].change.style_before = style;
                }
                t.remember(&mut e.slots[k].change);
            }
            t.current = v;
            t.terminal = done;
            if release && fade && t.pose.motion_effect.keyframe_axis().is_none() {
                let peer = t.leave_pair();
                e.attrs.motion.fit_topology = None;
                if let Some(peer) = peer {
                    e.attrs.motion.invalidate_pool(peer);
                }
            }
            if dirty {
                self.layers.exits.changed(k);
                e.touch(k);
                changed = true;
            }
        }
        changed
    }
    pub(crate) fn motion_endpoints(&self) -> Endpoints {
        let m = &self.elements.attrs.motion;
        let mut retires_exit = false;
        let points: Vec<_> = m
            .active
            .iter()
            .filter_map(|k| {
                let t = &m.tracks[k];
                if let Some(first) = &t.first
                    && first.get().is_none()
                {
                    #[cfg(test)]
                    if t.current == Sample::Base {
                        return None;
                    }
                    return Some(first.clone());
                }
                let end = t.end.as_ref().filter(|p| {
                    t.terminal
                        && !t.holding_at(m.sampled_at)
                        && !m.waits_for_fill_peer(t)
                        && p.get().is_none()
                })?;
                retires_exit |= matches!(t.property, Property::Exit(..));
                Some(end.clone())
            })
            .collect();
        Endpoints {
            points: (!points.is_empty()).then(|| points.into()),
            retires_exit,
            edits: m.edits.as_ref().filter(|s| s.pending(s.latest)).cloned(),
        }
    }
    #[cfg(test)]
    pub(super) fn linear(
        &mut self,
        key: Key,
        property: Property,
        start: Instant,
        duration: Duration,
        first: bool,
    ) {
        let e = &mut self.elements;
        let b = e
            .attrs
            .version
            .as_ref()
            .unwrap()
            .get(key)
            .unwrap()
            .block
            .clone();
        e.attrs.motion.insert(
            key,
            Track {
                interrupted: None,
                allocation: None,
                detour: None,
                intrinsic_operand: Default::default(),
                peer_clock: None,
                cycle: 0,
                source: b.clone(),
                pose: b.attrs.clone(),
                property,
                start,
                duration,
                first: first.then(Default::default),
                end: Some(Default::default()),
                current: Sample::Base,
                terminal: false,
                slot: None,
            },
            true,
        );
    }
}

impl Elements {
    // Only the animated span is sampled. Other materials on the same owner
    // (e.g. a gradient border) still read the immutable declaration directly.
    pub(super) fn visit_material(
        &self,
        k: Key,
        span: decoration::Bytes,
        mut emit: impl FnMut(&[u8]),
    ) {
        if let Some(kind) = span.exit_kind() {
            let t = &self.attrs.motion.tracks[&k];
            let Property::Exit(spec, _) = t.property else {
                unreachable!()
            };
            return spec.visit_exit_ink(
                &t.source.raw,
                t.current.value().unwrap(),
                kind,
                (self.attrs.selected(k).unwrap(), self.raw(k)),
                emit,
            );
        }
        if let Some(t) = self.attrs.motion.tracks.get(&k)
            && let Some(spec) = t.property.spec()
            && let Some(table) = spec.material
            && let Some(kind) = table.kinds().find(|k| k.source_span(&t.pose) == span)
            && let Some(pos) = t.current.value()
        {
            let (spec, pos) = t.source.raw.window(Some(spec), pos).unwrap();
            return spec.blend(&t.source.raw, pos, kind).visit(emit);
        }
        emit(span.get(self.raw(k)));
    }
}
