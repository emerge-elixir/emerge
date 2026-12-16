//! A change run owns timing; its mount owns the last *displayed* logical size.
//! Immutable scene receipts publish the sampled value only after successful draw.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub(in crate::tree) struct Run {
    shown: Arc<AtomicU64>,
    // Display time and logical source must come from the same installed scene.
    first: OnceLock<(Instant, f64)>,
    done: AtomicBool,
    // A resize can temporarily put a moving goal exactly on its source.
    coincident: bool,
    pub(super) from: f64,
    pub(super) to: f64,
    duration: Duration,
    curve: wire::regular::Curve,
}
// The entrance's installed endpoint, not sealing this group, starts its runs.
#[derive(Default)]
pub(in crate::tree) enum Pending {
    #[default]
    None,
    One(fields::Field, Arc<Run>),
    Group(Box<fields::Group>, Option<usize>), // axis sourced from the installed joint allocation
}
impl Pending {
    pub(super) fn prepare(
        &mut self,
        source: &declaration::Block,
        previous: &Attrs,
        spec: Spec,
        captured: &declaration::Block,
        renew_fill: bool,
    ) {
        let Some(mask) = source.attrs.deferred_fields() else {
            *self = Self::None;
            return;
        };
        if let Self::Group(g, _) = self
            && !renew_fill
            && g.matches_targets(source, mask)
        {
            return;
        }
        let fill = captured.attrs.has_fill_enter();
        let run = |field: fields::Field| {
            let to = field.target(&source.attrs, &source.raw);
            let old = match &*self {
                Self::One(f, r) if *f == field => Some(r),
                Self::Group(g, _) => g.get(field).map(|(r, _)| r),
                _ => None,
            };
            if !renew_fill
                && let Some(r) = old
                && r.to == to
            {
                return r.clone();
            }
            // The first paint target is immediate. Compare later goals with the exact
            // authored scalar (in particular, not the quantized opacity byte).
            let unchanged = match field {
                fields::Field::Width | fields::Field::Height => {
                    previous.sizing.axis(field as usize) == Length::Px(to)
                }
                fields::Field::Alpha if spec.fill_scalar => {
                    old.is_none() && previous.opacity == source.attrs.opacity
                }
                _ => old.is_none(),
            };
            let measured = spec.fill_scalar && (field.bit() & 3 != 0);
            let from = if fill || measured || unchanged {
                to
            } else {
                spec.final_operand(&captured.raw, field)
            };
            Run::for_field(source, field, from)
        };
        *self = if matches!(source.attrs.motion_effect, MotionEffect::ChangeGroup(..)) {
            let measured = captured.attrs.mixed_fill_axis().filter(|&i| {
                previous.sizing.axis(i) != source.attrs.sizing.axis(i)
                    || matches!(self, Self::Group(_, Some(_)))
            });
            Self::Group(
                fields::Group::new(fields::Field::of(mask).map(|f| {
                    let r = run(f);
                    let from = r.from;
                    (f, r, from)
                })),
                measured,
            )
        } else if fill
            && previous.sizing.width == source.attrs.sizing.width
            && matches!(self, Self::None)
        {
            Self::None // unchanged sharing entrance needs no width receipt
        } else {
            let f = if mask == 1 {
                fields::Field::Width
            } else {
                fields::Field::Height
            };
            Self::One(f, run(f))
        };
    }
}
impl Run {
    pub(super) fn retarget(
        old: Option<&Arc<Self>>,
        goal: Option<f64>,
        (duration, curve): wire::AxisTiming,
    ) -> (Arc<Self>, f64) {
        let shown = old
            .map(|r| r.shown.clone())
            .unwrap_or_else(|| Arc::new(AtomicU64::new(f64::NAN.to_bits())));
        let last = f64::from_bits(shown.load(Ordering::Acquire));
        let to = goal.unwrap_or(0.);
        let from = if last.is_finite() { last } else { to };
        (
            Arc::new(Run {
                shown,
                first: Default::default(),
                done: Default::default(),
                coincident: goal.is_none(),
                from,
                to,
                duration,
                curve,
            }),
            from,
        )
    }
    pub(super) fn for_field(
        source: &declaration::Block,
        field: fields::Field,
        from: f64,
    ) -> Arc<Self> {
        let to = field.target(&source.attrs, &source.raw);
        let (duration, curve) = Motion::timing(source)[field as usize].unwrap();
        Arc::new(Self {
            shown: Arc::new(AtomicU64::new(from.to_bits())),
            first: Default::default(),
            done: Default::default(),
            coincident: false,
            from,
            to,
            duration,
            curve,
        })
    }
    pub(super) fn install_source(&self, at: Instant) -> f64 {
        let (_, from) = *self.first.get_or_init(|| (at, self.from));
        self.done.store(from == self.to, Ordering::Release);
        from
    }
    pub(in crate::tree) fn finished(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }
    pub(super) fn sample(&self, at: Instant) -> (Sample, bool) {
        self.toward(at, self.to)
    }
    // Reflow changes the measured operand, not this run's source or deadline.
    pub(super) fn natural(&self, at: Instant, to: f64) -> (Sample, bool) {
        if self.finished()
            || self.first.get().is_none()
                && !f64::from_bits(self.shown.load(Ordering::Acquire)).is_finite()
        {
            return (Sample::Value(to), true);
        }
        self.toward(at, to)
    }
    fn toward(&self, at: Instant, to: f64) -> (Sample, bool) {
        let (t, from) = self.first.get().map_or((0., self.from), |&(start, from)| {
            (
                at.saturating_duration_since(start).as_secs_f64() / self.duration.as_secs_f64(),
                from,
            )
        });
        if t >= 1. || from == to && !self.coincident {
            (Sample::Value(to), true)
        } else {
            (
                Sample::Value({
                    let u = self.curve.ease(t);
                    if from.signum() == to.signum() {
                        from + (to - from) * u
                    } else {
                        from * (1. - u) + to * u
                    }
                }),
                false,
            )
        }
    }
}
fn axis(a: &Attrs) -> usize {
    usize::from(matches!(
        a.motion_effect,
        MotionEffect::ReflowParent(1)
            | MotionEffect::ChangeHeight
            | MotionEffect::ShareHeight
            | MotionEffect::ContentHeight
    ))
}
impl Track {
    pub(super) fn axis_run(&self, i: usize) -> Option<(&Arc<Run>, f64)> {
        match &self.property {
            Property::ChangeGroup(_, g) => g.get(fields::Field::ALL[i]),
            Property::PaintSize(..) if matches!(self.source.attrs.motion_effect,MotionEffect::PaintSize(axis,_) if usize::from(axis)==i) => {
                self.paint_size().map(|(r, v, _)| (r, v))
            }
            Property::ChangeSize(r) if axis(&self.source.attrs) == i => {
                Some((r, self.current.value().unwrap()))
            }
            _ => None,
        }
    }
    fn receipts(&self, k: Key, placed: &ExitFrame) -> arrayvec::ArrayVec<Receipt, 7> {
        match &self.property {
            Property::NaturalStart(_, first) if first.get().is_none() => {
                std::iter::once(Receipt::Content(first.clone(), self.initial_extent())).collect()
            }
            Property::Enter(_, _, Pending::Group(g, Some(axis))) if self.terminal => {
                let axis = *axis;
                let (run, _) = g.get(fields::Field::ALL[axis]).unwrap();
                let from = placed.get(k).expect("placed fill owner").length(axis);
                std::iter::once(Receipt::Fill(run.clone(), from)).collect()
            }
            Property::Enter(_, _, Pending::One(_, run)) if self.at_fill_endpoint() => {
                std::iter::once(Receipt::Fill(
                    run.clone(),
                    placed.width(k).expect("placed fill owner"),
                ))
                .collect()
            }
            Property::ChangeGroup(_, g) => g
                .receipts()
                .map(|(r, v, d)| Receipt::Size(r, v, d))
                .collect(),
            Property::PaintSize(..) => self
                .paint_size()
                .map(|(r, v, d)| Receipt::Size(r.clone(), v, d))
                .into_iter()
                .collect(),
            Property::ChangeSize(r) => std::iter::once(Receipt::Size(
                r.clone(),
                self.current.value().unwrap(),
                self.terminal,
            ))
            .collect(),
            _ => Default::default(),
        }
    }
}
impl Motion {
    // A new viewport is not a new declaration. Keep the installed clock and
    // source, but give this goal its own terminal receipt: an older ready
    // frame may still install and update `shown`, not finish this interval.
    pub(in crate::tree) fn reoffer_size(
        &mut self,
        k: Key,
        axis: usize,
        to: f64,
        previous_goal: Option<f64>,
    ) -> bool {
        let Some(t) = self.tracks.get_mut(&k) else {
            return false;
        };
        let Some((old, _)) = t.axis_run(axis) else {
            return false;
        };
        if previous_goal.is_some_and(|goal| old.to != goal) {
            return false;
        }
        if old.to == to {
            return true;
        }
        let moving = !old.finished() && (old.from != old.to || old.coincident);
        let from = if moving { old.from } else { to };
        let run = Arc::new(Run {
            shown: old.shown.clone(),
            first: if moving {
                old.first.clone()
            } else {
                OnceLock::new()
            },
            done: Default::default(),
            coincident: moving && from == to,
            from,
            to,
            duration: old.duration,
            curve: old.curve,
        });
        let (sample, done) = run.sample(self.sampled_at.unwrap_or(t.start));
        let value = sample.value().unwrap();
        fields::Field::ALL[axis].write(value, &mut t.pose);
        match &mut t.property {
            Property::ChangeSize(r) => {
                *r = run;
                t.current = sample;
                t.terminal = done;
            }
            Property::PaintSize(_, r, size, terminal) => {
                *r = run;
                *size = value;
                *terminal = done;
            }
            Property::ChangeGroup(None, g) => g.set_share(axis, run, value, done),
            _ => unreachable!("admitted share policy"),
        }
        if t.slot.is_none() {
            t.slot = Some(self.active.len());
            self.active.push(k);
        }
        true
    }
    pub(super) fn bind_size(
        &mut self,
        k: Key,
        source: &Arc<declaration::Block>,
        change: &mut changes::Change,
        at: Instant,
    ) {
        if let Some(t) = self.tracks.get_mut(&k) {
            if Arc::ptr_eq(&t.source, source) {
                return;
            }
            t.remember(change);
        }
        let group = match source.attrs.motion_effect {
            MotionEffect::ChangeGroup(mask, None) => Some(self.change_group(k, source, mask)),
            MotionEffect::ChangePadding => {
                let old = self.tracks.get(&k).and_then(|t| match &t.property {
                    Property::ChangeGroup(None, g)
                        if t.source.attrs.motion_effect == MotionEffect::ChangePadding =>
                    {
                        Some(g.as_ref())
                    }
                    _ => None,
                });
                Some(fields::Group::padding(
                    old,
                    source.attrs.sizing.padding,
                    Self::timing(source)[wire::PADDING].unwrap(),
                ))
            }
            _ => None,
        };
        if let Some(g) = group {
            let mut pose = source.attrs.clone();
            g.write(&mut pose);
            let terminal = g.receipts().all(|(_, _, d)| d);
            self.remove(k);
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
                    property: Property::ChangeGroup(None, g),
                    start: at,
                    #[cfg(test)]
                    duration: Duration::ZERO,
                    first: None,
                    end: None,
                    current: Sample::Value(0.),
                    terminal,
                    slot: None,
                },
                true,
            );
            return;
        }
        let i = axis(&source.attrs);
        if matches!(source.attrs.motion_effect, MotionEffect::ReflowParent(_))
            && source.attrs.sizing.axis(i) == Length::Content
        {
            let (r, v) = self.run_toward(k, i, None, Self::timing(source)[i].unwrap());
            self.install_size(k, source, at, r, v);
            return;
        }
        let to = if source.attrs.motion_effect.resolved_axis().is_some() {
            let Some((r, _)) = self.tracks.get(&k).and_then(|t| t.axis_run(i)) else {
                self.remove(k);
                return;
            };
            r.to
        } else if let Length::Px(px) = [source.attrs.sizing.width, source.attrs.sizing.height][i] {
            px
        } else {
            unreachable!()
        };
        self.start_size(k, source, to, at);
    }
    pub(super) fn change_group(
        &self,
        k: Key,
        source: &declaration::Block,
        mask: u8,
    ) -> Box<fields::Group> {
        let times = Self::timing(source);
        let share = source.attrs.group_share_axis();
        fields::Group::new(fields::Field::of(mask).filter_map(|f| {
            let i = f as usize;
            // Preserve the installed source until the ordinary endpoint split
            // supplies the new goal. A fresh fill has no run before that split.
            let (r, v) = if share == Some(i) {
                let (old, value) = self.tracks.get(&k)?.axis_run(i)?;
                (old.clone(), value)
            } else {
                self.run(
                    k,
                    i,
                    f.target(&source.attrs, &source.raw),
                    times[i].unwrap(),
                )
            };
            Some((f, r, v))
        }))
    }
    pub(super) fn timing(source: &declaration::Block) -> wire::ChangeTiming {
        let offset = if matches!(
            source.attrs.motion_effect,
            MotionEffect::ChangeGroup(_, Some(_))
        ) {
            source.attrs.secondary_policy_at as usize
        } else if matches!(source.attrs.motion_effect, MotionEffect::PaintSize(..)) {
            source.attrs.shape_at[0] as usize
        } else {
            source.attrs.animation.offset()
        };
        let data = wire::Reader(&source.raw[offset..]).block().unwrap();
        wire::change_timing(data).unwrap()
    }
    pub(super) fn run(
        &self,
        k: Key,
        i: usize,
        to: f64,
        (duration, curve): wire::AxisTiming,
    ) -> (Arc<Run>, f64) {
        self.run_toward(k, i, Some(to), (duration, curve))
    }
    pub(super) fn run_toward(
        &self,
        k: Key,
        i: usize,
        goal: Option<f64>,
        (duration, curve): wire::AxisTiming,
    ) -> (Arc<Run>, f64) {
        let old = self.tracks.get(&k).and_then(|t| t.axis_run(i));
        if let Some((run, value)) = old
            && (if self.tracks[&k].source.attrs.reflow_change() == Some(i)
                && self.tracks[&k].source.attrs.sizing.axis(i) == Length::Content
            {
                None
            } else {
                Some(run.to)
            }) == goal
        {
            return (run.clone(), value);
        }
        Run::retarget(old.map(|(r, _)| r), goal, (duration, curve))
    }
    pub(in crate::tree) fn intrinsic_operand(&self, k: Key) -> Option<f32> {
        self.tracks.get(&k)?.intrinsic_operand.get()
    }
    pub(in crate::tree) fn set_intrinsic_operand(&self, k: Key, extent: Option<f32>) {
        if let Some(t) = self.tracks.get(&k) {
            t.intrinsic_operand.set(extent);
        }
    }
    fn bind_measured_size(
        &mut self,
        k: Key,
        source: &Arc<declaration::Block>,
        target: f32,
        scale: f32,
        style: u8,
    ) {
        let to = f64::from(target) / f64::from(scale);
        if let Some(i) = source
            .attrs
            .shared_paint_axis()
            .or_else(|| source.attrs.group_share_axis())
        {
            let t = &self.tracks[&k];
            if let Some((r, _)) = t.axis_run(i)
                && r.to == to
            {
                return;
            }
            let (run, value) = self.run(k, i, to, Self::timing(source)[i].unwrap());
            let t = self.tracks.get_mut(&k).unwrap();
            fields::Field::ALL[i].write(value, &mut t.pose);
            if let Property::ChangeGroup(None, g) = &mut t.property {
                g.set_share(i, run, value, value == to);
            } else {
                let spec = t.property.spec().expect("validated regular paint");
                t.property = Property::PaintSize(spec, run, value, value == to);
            }
            if t.slot.is_none() {
                t.slot = Some(self.active.len());
                self.active.push(k);
            }
            return;
        }
        if let Some(t) = self.tracks.get(&k)
            && t.property.size().is_some_and(|r| r.to == to)
        {
            return;
        }
        self.start_size(k, source, to, Instant::now());
        if style != 0 {
            self.select_colors(k, style);
        }
    }
    fn start_size(&mut self, k: Key, source: &Arc<declaration::Block>, to: f64, at: Instant) {
        let i = axis(&source.attrs);
        let (run, from) = self.run(k, i, to, Self::timing(source)[i].unwrap());
        self.install_size(k, source, at, run, from);
    }
    pub(super) fn install_size(
        &mut self,
        k: Key,
        source: &Arc<declaration::Block>,
        at: Instant,
        run: Arc<Run>,
        from: f64,
    ) {
        let to = run.to;
        #[cfg(test)]
        let duration = run.duration;
        self.remove(k);
        let mut pose = source.attrs.clone();
        Sample::Value(from).apply(&mut pose, source, None);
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
                property: Property::ChangeSize(run),
                start: at,
                #[cfg(test)]
                duration,
                first: None,
                end: None,
                current: Sample::Value(from),
                terminal: from == to,
                slot: None,
            },
            true,
        );
    }
    pub(in crate::tree) fn size_frame(&mut self, placed: &ExitFrame) -> Option<Frame> {
        if self.sizes.slots.is_empty() {
            return Some(Frame::default());
        }
        let mut receipts = self
            .active
            .iter()
            .flat_map(|k| self.tracks[k].receipts(*k, placed))
            .peekable();
        if receipts.peek().is_none() {
            return Some(Frame::default());
        }
        let slots = &mut self.sizes.slots;
        let Some(index) = slots.iter().position(|r| Arc::strong_count(r) == 1) else {
            let last = &slots[self.sizes.latest];
            return (last
                .iter()
                .all(|s| receipts.next().is_some_and(|r| r.same(s)))
                && receipts.next().is_none())
            .then(|| Frame(Some(last.clone())));
        };
        self.sizes.latest = index;
        let slot = &mut slots[index];
        let values = Arc::get_mut(slot).unwrap();
        values.clear();
        values.extend(receipts);
        Some(Frame(Some(slot.clone())))
    }
}
enum Receipt {
    Size(Arc<Run>, f64, bool),
    Fill(Arc<Run>, f64),
    Content(Arc<OnceLock<f64>>, f64),
}
impl Receipt {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Size(a, v, d), Self::Size(b, w, e)) => Arc::ptr_eq(a, b) && v == w && d == e,
            (Self::Fill(a, v), Self::Fill(b, w)) => Arc::ptr_eq(a, b) && v == w,
            (Self::Content(a, v), Self::Content(b, w)) => Arc::ptr_eq(a, b) && v == w,
            _ => false,
        }
    }
}
#[derive(Clone, Default)]
pub(crate) struct Frame(Option<Arc<Vec<Receipt>>>);
impl Frame {
    #[cfg(test)]
    pub(in crate::tree) fn is_empty(&self) -> bool {
        self.0.as_ref().is_none_or(|batch| batch.is_empty())
    }

    #[cfg(test)]
    pub(in crate::tree) fn single_run(&self) -> std::sync::Weak<Run> {
        let [Receipt::Size(run, _, _)] = self.0.as_ref().unwrap().as_slice() else {
            panic!("expected one size receipt");
        };
        Arc::downgrade(run)
    }

    pub(crate) fn observe(&self, at: Instant) {
        if let Some(batch) = &self.0 {
            for receipt in batch.iter() {
                match receipt {
                    Receipt::Content(first, value) => {
                        first.get_or_init(|| *value);
                    }
                    Receipt::Fill(r, size) => {
                        // Latch the same first terminal scene as the entrance endpoint,
                        // even if another ready reoffer installs before the actor resumes.
                        r.first.get_or_init(|| {
                            r.shown.store(size.to_bits(), Ordering::Release);
                            (at, *size)
                        });
                    }
                    Receipt::Size(r, size, done) => {
                        r.shown.store(size.to_bits(), Ordering::Release);
                        r.first.get_or_init(|| (at, r.from));
                        if *done {
                            r.done.store(true, Ordering::Release);
                        }
                    }
                }
            }
        }
    }
}
#[derive(Default)]
pub(in crate::tree) struct Bank {
    latest: usize,
    slots: Vec<Arc<Vec<Receipt>>>,
}
impl Bank {
    pub(in crate::tree) fn provision(n: usize) -> Result<Self, String> {
        let mut bank = Self::default();
        if n == 0 {
            return Ok(bank);
        }
        pool::reserve(&mut bank.slots, SESSION_READERS)?;
        for _ in 0..SESSION_READERS {
            let mut rows = Vec::new();
            pool::reserve(&mut rows, n)?;
            bank.slots.push(Arc::new(rows));
        }
        Ok(bank)
    }
    pub(in crate::tree) fn credit(n: usize, field_sets: usize) -> u128 {
        if n == 0 {
            return 0;
        }
        let n = n as u128;
        let s = SESSION_READERS as u128;
        let arc = 2 * size_of::<usize>();
        2 * field_sets as u128
            * (base_price::allocation::<true>(size_of::<fields::Group>() as u128)
                + base_price::allocation::<true>((arc + size_of::<fields::Snapshot>()) as u128))
            + base_price::array::<true, Arc<Vec<Receipt>>>(s)
            + s * (base_price::allocation::<true>((arc + size_of::<Vec<Receipt>>()) as u128)
                + base_price::array::<true, Receipt>(n))
            + (s + 2)
                * n
                * (base_price::allocation::<true>((arc + size_of::<Run>()) as u128)
                    + base_price::allocation::<true>((arc + size_of::<AtomicU64>()) as u128))
    }
}

impl Bank {
    pub(super) fn funded(&self) -> bool {
        !self.slots.is_empty()
    }
}

impl declaration::Attributes {
    pub(in crate::tree) fn bind_measured_size(&mut self, k: Key, target: f32, scale: f32) {
        let owner = self
            .version
            .as_ref()
            .expect("live content operand")
            .get(k)
            .unwrap();
        let style = self.active.get(&k).copied().unwrap_or(0);
        self.motion
            .bind_measured_size(k, &owner.block, target, scale, style);
    }
}
