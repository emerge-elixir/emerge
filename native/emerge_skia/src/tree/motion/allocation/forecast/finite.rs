//! Freeze finite charges before the loop forecast. Only an early finisher
//! needs a second, linear interval ending at the already-admitted deadline.
use super::*;

pub(super) struct Group<'a> {
    pub now: Instant,
    pub basis: Basis,
    pub stamp: Peers,
    pub natural: bool,
    pub foreign: &'a Point,
    pub loop_valid: bool,
}
pub(super) type Remaining = (f64, Option<Point>);
#[derive(Default)]
pub(super) struct Inputs {
    pub charge: f32,
    pub changed: bool,
    pub running: bool,
    pub waiting: bool,
    pub latest: Option<Remaining>,
}
impl Group<'_> {
    fn prior(&self, t: &Track) -> f32 {
        let s = t.property.spec().unwrap();
        let scale = f32::from_bits(self.basis.2);
        t.allocation.map_or_else(
            || t.first_pixel(s, scale),
            |a| a.presentation(t, s, t.current.value().unwrap(), scale, self.now),
        )
    }
    pub fn same(&self, t: &Track) -> bool {
        t.allocation.is_some_and(|p| {
            p.peers == self.stamp
                && (!self.natural || p.basis.0 == self.basis.0)
                && p.basis.1 == self.basis.1
                && p.basis.2 == self.basis.2
                && if p.hold_end > 0. {
                    self.loop_valid
                } else {
                    t.peer_clock
                        .as_ref()
                        .is_some_and(|c| Arc::ptr_eq(c, self.foreign))
                }
        })
    }
    pub fn inspect(&self, mut group: Inputs, t: &Track) -> Inputs {
        group.charge += self.prior(t);
        group.changed |= !self.same(t);
        group.waiting |=
            t.end.as_ref().is_none_or(|p| p.get().is_none()) || t.holding_at(Some(self.now));
        if !t.terminal {
            group.running = true;
            let remaining = t
                .property
                .spec()
                .unwrap()
                .remaining_seconds(t.current.value().unwrap());
            if group
                .latest
                .as_ref()
                .is_none_or(|(sec, _)| remaining >= *sec)
            {
                group.latest = Some((
                    remaining,
                    t.first.as_ref().filter(|p| p.get().is_none()).cloned(),
                ));
            }
        }
        group
    }
    pub fn resolve(
        &self,
        t: &mut Track,
        dest: f32,
        stays: bool,
        pending: Option<&Remaining>,
    ) -> f32 {
        let s = t.property.spec().unwrap();
        let pos = t.current.value().unwrap();
        let now = self.now;
        let elapsed = t.elapsed(now).as_secs_f64();
        let prior = self.prior(t);
        let old = t.allocation;

        let (ends, anchor, hold, clock) = match old {
            Some(p) if p.hold_end > 0. => {
                // A longer replacement can outlive this already-admitted
                // hold. At its original boundary follow the native share;
                // do not manufacture a second hold at the next pulse.
                if t.peer_clock
                    .as_ref()
                    .is_some_and(|point| point.get().is_none())
                {
                    // A not-yet-displayed finite peer can itself be replaced.
                    // The obsolete point must never release the waiting hold.
                    let clock = pending.and_then(|(_, p)| p.clone());
                    (
                        [prior, dest],
                        elapsed,
                        elapsed + (p.hold_end - p.anchor),
                        clock,
                    )
                } else if stays || t.hold_elapsed(p, now) >= p.hold_end {
                    (
                        [p.ends[0], dest],
                        p.anchor,
                        p.hold_end,
                        t.peer_clock.clone(),
                    )
                } else {
                    (
                        [prior, dest],
                        elapsed,
                        elapsed + p.hold_end - t.hold_elapsed(p, now),
                        None,
                    )
                }
            }
            Some(_)
                if t.terminal
                    && t.end.as_ref().is_some_and(|p| p.get().is_some())
                    && pending.is_some()
                    && prior != dest =>
            {
                let (left, clock) = pending.unwrap();
                t.end = Some(Default::default());

                ([prior, dest], elapsed, elapsed + left, clock.clone())
            }
            Some(p) if stays => ([p.ends[0], dest], p.anchor, 0., Some(self.foreign.clone())),
            _ => (
                [prior, dest],
                if old.is_some() { pos } else { 0. },
                0.,
                Some(self.foreign.clone()),
            ),
        };
        t.cache_interval(self.basis, ends, anchor, hold, self.stamp);
        t.peer_clock = clock;

        t.allocation
            .unwrap()
            .presentation(t, s, pos, f32::from_bits(self.basis.2), now)
    }
}
