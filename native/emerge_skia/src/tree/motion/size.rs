//! A change run owns timing; its mount owns the last *displayed* logical size.
//! Immutable scene receipts publish the sampled value only after successful draw.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub(in crate::tree) struct Run {
    shown: Arc<AtomicU64>,
    // Display time and logical source must come from the same installed scene.
    first: OnceLock<(Instant, f64)>,
    done: AtomicBool,
    pub(super) from: f64,
    pub(super) to: f64,
    duration: Duration,
    curve: wire::regular::Curve,
}
impl Run {
    // The entrance still owns the frame. Only prepare the latest successor;
    // a first-mount/unchanged target releases directly to plain width.
    pub(super) fn defer_width(
        slot: &mut Option<Arc<Self>>,
        source: &declaration::Block,
        previous: Length,
        spec: Spec,
        captured: &declaration::Block,
        renew_boundary: bool,
    ) {
        if source.attrs.motion_effect != MotionEffect::ChangeWidth {
            *slot = None;
            return;
        }
        let Length::Px(to) = source.attrs.sizing.width else {
            unreachable!()
        };
        if !renew_boundary && slot.as_ref().is_some_and(|r| r.to == to) {
            return;
        }
        if captured.attrs.has_fill_enter() && previous == Length::Px(to) && slot.is_none() {
            // No target change. Display the ordinary plain release, without a successor clock.
            return;
        }
        let from = if captured.attrs.has_fill_enter() || previous == Length::Px(to) {
            to
        } else {
            spec.final_width(&captured.raw)
        };
        *slot = Some(Self::width(source, from));
    }
    pub(super) fn width(source: &declaration::Block, from: f64) -> Arc<Self> {
        let Length::Px(to) = source.attrs.sizing.width else {
            unreachable!()
        };
        let (duration, curve) = Motion::timing(source)[0].unwrap();
        Arc::new(Self {
            shown: Arc::new(AtomicU64::new(from.to_bits())),
            first: Default::default(),
            done: Default::default(),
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
    pub(super) fn finished(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }
    pub(super) fn sample(&self, at: Instant) -> (Sample, bool) {
        let (t, from) = self.first.get().map_or((0., self.from), |&(start, from)| {
            (
                at.saturating_duration_since(start).as_secs_f64() / self.duration.as_secs_f64(),
                from,
            )
        });
        if t >= 1. || from == self.to {
            (Sample::Value(self.to), true)
        } else {
            (
                Sample::Value({
                    let u = self.curve.ease(t);
                    if from.signum() == self.to.signum() {
                        from + (self.to - from) * u
                    } else {
                        from * (1. - u) + self.to * u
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
        MotionEffect::ChangeHeight | MotionEffect::ShareHeight | MotionEffect::ContentHeight
    ))
}
impl Track {
    pub(super) fn axis_run(&self, i: usize) -> Option<(&Arc<Run>, f64)> {
        match &self.property {
            Property::ChangeGroup(g) => g.get(fields::Field::ALL[i]),
            Property::OpacitySize(..)
                if self.source.attrs.motion_effect == MotionEffect::OpacitySize(i as u8) =>
            {
                self.opacity_size().map(|(r, v, _)| (r, v))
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
            Property::Enter(_, _, Some(run)) if self.at_fill_endpoint() => std::iter::once(
                Receipt::Fill(run.clone(), placed.width(k).expect("placed fill owner")),
            )
            .collect(),
            Property::ChangeGroup(g) => g
                .receipts()
                .map(|(r, v, d)| Receipt::Size(r, v, d))
                .collect(),
            Property::OpacitySize(..) => self
                .opacity_size()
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
        if let MotionEffect::ChangeGroup(mask) = source.attrs.motion_effect {
            let times = Self::timing(source);
            let mut pose = source.attrs.clone();
            let g = fields::Group::new(
                fields::Field::of(mask).map(|f| {
                    let (r, v) = self.run(
                        k,
                        f as usize,
                        f.target(&source.attrs, &source.raw),
                        times[f as usize].unwrap(),
                    );
                    (f, r, v)
                }),
                &mut pose,
            );
            let terminal = g.receipts().all(|(_, _, d)| d);
            self.remove(k);
            self.insert(
                k,
                Track {
                    allocation: None,
                    peer_clock: None,
                    cycle: 0,
                    source: source.clone(),
                    pose,
                    property: Property::ChangeGroup(g),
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
        let to = if source.attrs.motion_effect.content_pass().is_some() {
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
    pub(super) fn timing(source: &declaration::Block) -> [Option<wire::AxisTiming>; 7] {
        let offset = if matches!(source.attrs.motion_effect, MotionEffect::OpacitySize(_)) {
            source.attrs.shape_at[1] as usize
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
        let old = self.tracks.get(&k).and_then(|t| t.axis_run(i));
        if let Some((run, value)) = old
            && run.to == to
        {
            return (run.clone(), value);
        }
        let shown = old
            .map(|(r, _)| r.shown.clone())
            .unwrap_or_else(|| Arc::new(AtomicU64::new(f64::NAN.to_bits())));
        let last = f64::from_bits(shown.load(Ordering::Acquire));
        let from = if last.is_finite() { last } else { to };
        (
            Arc::new(Run {
                shown,
                first: Default::default(),
                done: Default::default(),
                from,
                to,
                duration,
                curve,
            }),
            from,
        )
    }
    pub(in crate::tree) fn measured_size(
        &mut self,
        k: Key,
        source: &Arc<declaration::Block>,
        target: f32,
        scale: f32,
    ) -> f32 {
        let to = f64::from(target) / f64::from(scale);
        if let Some(i) = source.attrs.shared_opacity_axis() {
            let t = &self.tracks[&k];
            if let Some((r, value, _)) = t.opacity_size()
                && r.to == to
            {
                return scale::pixels(value, scale);
            }
            let (run, value) = self.run(k, i, to, Self::timing(source)[i].unwrap());
            let t = self.tracks.get_mut(&k).unwrap();
            let spec = t.property.spec().expect("validated regular opacity");
            t.property = Property::OpacitySize(spec, run, value, value == to);
            if t.slot.is_none() {
                t.slot = Some(self.active.len());
                self.active.push(k);
            }
            return scale::pixels(value, scale);
        }
        if let Some(t) = self.tracks.get(&k)
            && t.property.size().is_some_and(|r| r.to == to)
        {
            return scale::pixels(t.current.value().unwrap(), scale);
        }
        scale::pixels(self.start_size(k, source, to, Instant::now()), scale)
    }
    fn start_size(
        &mut self,
        k: Key,
        source: &Arc<declaration::Block>,
        to: f64,
        at: Instant,
    ) -> f64 {
        let i = axis(&source.attrs);
        let (run, from) = self.run(k, i, to, Self::timing(source)[i].unwrap());
        self.install_size(k, source, at, run, from);
        from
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
        Sample::Value(from).apply(&mut pose, &source.raw, None);
        self.insert(
            k,
            Track {
                allocation: None,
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
