//! A change run owns timing; its mount owns the last *displayed* logical size.
//! Immutable scene receipts publish the sampled value only after successful draw.
use super::*;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

pub(in crate::tree) struct Run {
    shown: Arc<AtomicU64>,
    first: OnceLock<Instant>,
    done: AtomicBool,
    from: f64,
    pub(super) to: f64,
    duration: Duration,
    curve: wire::regular::Curve,
}
impl Run {
    pub(super) fn finished(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }
    pub(super) fn sample(&self, at: Instant) -> (Sample, bool) {
        let t = self.first.get().map_or(0., |start| {
            at.saturating_duration_since(*start).as_secs_f64() / self.duration.as_secs_f64()
        });
        if t >= 1. || self.from == self.to {
            (Sample::Value(self.to), true)
        } else {
            (
                Sample::Value({
                    let u = self.curve.ease(t);
                    if self.from.signum() == self.to.signum() {
                        self.from + (self.to - self.from) * u
                    } else {
                        self.from * (1. - u) + self.to * u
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
    fn axis_run(&self, i: usize) -> Option<(&Arc<Run>, f64)> {
        match &self.property {
            Property::ChangeGroup(g) => g.get(fields::Field::ALL[i]),
            Property::ChangeSize(r) if axis(&self.source.attrs) == i => {
                Some((r, self.current.value().unwrap()))
            }
            _ => None,
        }
    }
    fn receipts(&self) -> arrayvec::ArrayVec<Receipt, 7> {
        match &self.property {
            Property::ChangeGroup(g) => g.receipts().map(|(r, v, d)| Receipt(r, v, d)).collect(),
            Property::ChangeSize(r) => std::iter::once(Receipt(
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
    fn timing(source: &declaration::Block) -> [Option<wire::AxisTiming>; 7] {
        let data = wire::Reader(&source.raw[source.attrs.animation.offset()..])
            .block()
            .unwrap();
        wire::change_timing(data).unwrap()
    }
    fn run(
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
    pub(in crate::tree) fn pool_lengths(&self, k: Key) -> [Length; 2] {
        let t = &self.tracks[&k];
        t.property.spec().unwrap().pool_lengths(
            &t.source.raw,
            t.source.attrs.shape_at[3],
            t.current.value().unwrap(),
        )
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
        spec.pool_sample(pos, ends)
    }
    pub(in crate::tree) fn allocation(&self, k: Key) -> Option<(u64, u32, u32)> {
        self.tracks.get(&k)?.allocation.map(|v| v.0)
    }
    pub(in crate::tree) fn clear_allocation(&mut self, k: Key) {
        if let Some(t) = self.tracks.get_mut(&k) {
            t.allocation = None;
        }
    }
    pub(in crate::tree) fn set_allocation(
        &mut self,
        k: Key,
        basis: (u64, u32, u32),
        ends: [f32; 2],
    ) {
        self.tracks.get_mut(&k).unwrap().allocation = Some((basis, ends));
    }
    pub(in crate::tree) fn allocation_charge(&self, k: Key, scale: f32) -> Option<f32> {
        let t = self.tracks.get(&k)?;
        let pos = t.current.value()?;
        Some(if t.source.attrs.motion_effect.keyframe_axis().is_some() {
            t.property.spec()?.pool_sample(pos, t.allocation?.1)
        } else {
            scale::pixels(pos, scale)
        })
    }
    pub(in crate::tree) fn measured_size(
        &mut self,
        k: Key,
        source: &Arc<declaration::Block>,
        target: f32,
        scale: f32,
    ) -> f32 {
        let to = f64::from(target) / f64::from(scale);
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
        #[cfg(test)]
        let duration = run.duration;
        self.remove(k);
        let mut pose = source.attrs.clone();
        Sample::Value(from).apply(&mut pose, &source.raw, None);
        self.insert(
            k,
            Track {
                allocation: None,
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
        from
    }
    pub(in crate::tree) fn size_frame(&mut self) -> Option<Frame> {
        if self.sizes.slots.is_empty() {
            return Some(Frame::default());
        }
        let mut receipts = self
            .active
            .iter()
            .flat_map(|k| self.tracks[k].receipts())
            .peekable();
        if receipts.peek().is_none() {
            return Some(Frame::default());
        }
        let slots = &mut self.sizes.slots;
        let Some(index) = slots.iter().position(|r| Arc::strong_count(r) == 1) else {
            let last = &slots[self.sizes.latest];
            return (last.iter().all(|s| {
                receipts
                    .next()
                    .is_some_and(|r| Arc::ptr_eq(&r.0, &s.0) && r.1 == s.1 && r.2 == s.2)
            }) && receipts.next().is_none())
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
struct Receipt(Arc<Run>, f64, bool);
#[derive(Clone, Default)]
pub(crate) struct Frame(Option<Arc<Vec<Receipt>>>);
impl Frame {
    pub(crate) fn observe(&self, at: Instant) {
        if let Some(batch) = &self.0 {
            for Receipt(r, size, done) in batch.iter() {
                r.shown.store(size.to_bits(), Ordering::Release);
                r.first.get_or_init(|| at);
                if *done {
                    r.done.store(true, Ordering::Release);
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
