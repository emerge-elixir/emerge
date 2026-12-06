//! Actor-local effective attrs. Only running owners are visited at a display
//! opportunity. A regular terminal pose stays effective without a ticking run.
use super::*;
use std::{
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use wire::turn::Turn;

type Point = Arc<OnceLock<Instant>>;
#[derive(Clone, Default)]
pub(crate) struct Endpoints(Option<Arc<[Point]>>);
impl Endpoints {
    pub fn observe(&self, at: Instant) {
        for p in self.0.as_deref().unwrap_or_default() {
            let _ = p.set(at);
        }
    }
}
#[derive(Clone, Copy)]
pub(super) enum Property {
    Turn(Turn),
    #[cfg(test)]
    OffsetX(f64, f64),
    #[cfg(test)]
    Width(f64, f64),
    #[cfg(test)]
    Background([u8; 4], [u8; 4]),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Sample {
    Base,
    Layout(f32),
    Paint(f32),
    #[cfg(test)]
    OffsetX(f32),
    #[cfg(test)]
    Width(f32),
    #[cfg(test)]
    Background(u32),
}
impl Sample {
    pub fn apply(self, a: &mut Attrs) {
        match self {
            Self::Base => (),
            Self::Layout(d) => (a.pose.degrees, a.rotation) = Rotation::degrees(d.into()),
            Self::Paint(d) => a.pose.degrees = d,
            #[cfg(test)]
            Self::OffsetX(x) => a.offset[0] = x.into(),
            #[cfg(test)]
            Self::Width(x) => a.sizing.width = Length::Px(x.into()),
            #[cfg(test)]
            Self::Background(c) => a.background = Some(c),
        }
    }
}
struct Track {
    source: Arc<declaration::Block>,
    pose: Attrs,
    property: Property,
    start: Instant,
    #[cfg(test)]
    duration: Duration,
    first: Option<Point>,
    end: Point,
    current: Sample,
    terminal: bool,
    slot: Option<usize>,
}
impl Track {
    fn remember(&self, change: &mut changes::Change) {
        if change.cold
            || change.pose_before.is_some()
            || change
                .before
                .as_ref()
                .is_some_and(|r| !Arc::ptr_eq(&r.block, &self.source))
        {
            return;
        }
        change.pose_before = Some((self.current, self.source.clone()));
    }
    fn value(&self, at: Instant) -> (Sample, bool) {
        let elapsed = self.first.as_ref().map_or_else(
            || at.saturating_duration_since(self.start),
            |p| {
                p.get()
                    .map_or(Duration::ZERO, |s| at.saturating_duration_since(*s))
            },
        );
        match self.property {
            Property::Turn(turn) => turn.sample(&self.source.raw, elapsed),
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
                    Property::OffsetX(x, y) => Sample::OffsetX(lerp(x, y) as f32),
                    Property::Width(x, y) => Sample::Width(lerp(x, y) as f32),
                    Property::Background(x, y) => {
                        Sample::Background(u32::from_be_bytes(std::array::from_fn(|i| {
                            lerp(f64::from(x[i]), f64::from(y[i])).round() as u8
                        })))
                    }
                    Property::Turn(_) => unreachable!(),
                };
                (sample, u == 1.)
            }
        }
    }
}
#[derive(Default)]
pub(super) struct Motion {
    tracks: HashMap<Key, Track>,
    active: Vec<Key>,
}
impl Motion {
    pub fn has_tracks(&self) -> bool {
        !self.tracks.is_empty()
    }
    pub fn reserve(&mut self, n: usize) -> Result<(), String> {
        self.tracks
            .try_reserve(2 * n)
            .map_err(pool::capacity_error)?;
        pool::reserve(&mut self.active, n)
    }
    // Pose and clock are inline in the owner map. A replaced run may also
    // have an acknowledgement in each sealed reader. Allow a building and a
    // replacing bank, including conversion of the temporary Vec to Arc<[Point]>.
    pub fn credit(n: usize) -> u128 {
        let n = n as u128;
        base_price::hash::<true, Key, Track>(2 * n)
            + base_price::array::<true, Key>(n)
            + n * (SESSION_READERS as u128 + 2)
                * base_price::allocation::<true>(
                    (size_of::<OnceLock<Instant>>() + 2 * size_of::<usize>()) as u128,
                )
            + (SESSION_READERS as u128 + 2) * base_price::array::<true, Point>(2 * n)
    }
    pub fn get(&self, k: Key) -> Option<&Attrs> {
        if self.tracks.is_empty() {
            None
        } else {
            self.tracks.get(&k).map(|t| &t.pose)
        }
    }
    fn unlist(&mut self, slot: usize) {
        let k = self.active.swap_remove(slot);
        self.tracks.get_mut(&k).unwrap().slot = None;
        if let Some(k) = self.active.get(slot) {
            self.tracks.get_mut(k).unwrap().slot = Some(slot);
        }
    }
    pub fn remove(&mut self, k: Key) {
        if let Some(i) = self.tracks.get(&k).and_then(|t| t.slot) {
            self.unlist(i);
        }
        self.tracks.remove(&k);
    }
    fn insert(&mut self, k: Key, mut t: Track, running: bool) {
        t.slot = running.then(|| {
            self.active.push(k);
            self.active.len() - 1
        });
        self.tracks.insert(k, t);
    }
    pub fn inherit(&mut self, old: &mut Self, v: &declaration::Records) {
        for (k, t) in old
            .tracks
            .drain()
            .filter(|(k, _)| v.get(*k).is_some_and(|r| r.block.attrs.turn_at != 0))
        {
            let running = t.slot.is_some();
            self.insert(k, t, running);
        }
    }
    pub fn withdraw(&mut self, k: Key, change: &mut changes::Change) {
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
    ) {
        if source.attrs.turn_at == 0 {
            return;
        }
        let turn = Turn::from_block(source);
        if let Some(t) = self.tracks.get_mut(&k) {
            if Arc::ptr_eq(&t.source, source) {
                return;
            }
            t.remember(change);
            #[allow(irrefutable_let_patterns)]
            if let Property::Turn(old) = t.property
                && old.same(&t.source.raw, turn, &source.raw)
            {
                t.pose.clone_from(&source.attrs);
                t.current.apply(&mut t.pose);
                t.property = Property::Turn(turn);
                t.source = source.clone();
                return;
            }
            self.remove(k);
        }
        self.insert(
            k,
            Track {
                source: source.clone(),
                pose: source.attrs.clone(),
                property: Property::Turn(turn),
                start: at,
                #[cfg(test)]
                duration: Duration::ZERO,
                first: None,
                end: Default::default(),
                current: turn.sample(&source.raw, Duration::ZERO).0,
                terminal: false,
                slot: None,
            },
            true,
        );
    }
}
impl Tree {
    pub(crate) fn motion_active(&mut self) -> bool {
        let m = &mut self.elements.attrs.motion;
        for i in (0..m.active.len()).rev() {
            if m.tracks[&m.active[i]].end.get().is_some() {
                m.unlist(i);
            }
        }
        !m.active.is_empty()
    }
    pub(crate) fn sample_motion(&mut self, at: Instant) -> bool {
        let mut changed = false;
        let e = &mut self.elements;
        for i in 0..e.attrs.motion.active.len() {
            let k = e.attrs.motion.active[i];
            let t = e.attrs.motion.tracks.get_mut(&k).unwrap();
            let (v, done) = t.value(at);
            t.terminal = done;
            if t.current != v {
                t.remember(&mut e.slots[k].change);
                v.apply(&mut t.pose);
                t.current = v;
                e.touch(k);
                changed = true;
            }
        }
        changed
    }
    pub(crate) fn motion_endpoints(&self) -> Endpoints {
        let m = &self.elements.attrs.motion;
        let points: Vec<_> = m
            .active
            .iter()
            .filter_map(|k| {
                let t = &m.tracks[k];
                t.first
                    .as_ref()
                    .filter(|p| t.current != Sample::Base && p.get().is_none())
                    .or_else(|| (t.terminal && t.end.get().is_none()).then_some(&t.end))
                    .cloned()
            })
            .collect();
        Endpoints((!points.is_empty()).then(|| points.into()))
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
                source: b.clone(),
                pose: b.attrs.clone(),
                property,
                start,
                duration,
                first: first.then(Default::default),
                end: Default::default(),
                current: Sample::Base,
                terminal: false,
                slot: None,
            },
            true,
        );
    }
}
