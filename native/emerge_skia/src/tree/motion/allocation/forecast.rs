//! A finite sibling group and one looping sibling share the same parent offer.
use super::*;
mod finite;
pub(in crate::tree) enum Site {
    Linear(f32),
    Wrapped { region: [u32; 2], repartition: bool },
}
impl Motion {
    pub(in crate::tree) fn forecast(
        &mut self,
        finite: impl Iterator<Item = Key> + Clone,
        peer: Key,
        basis: Basis,
        site: Site,
        goal: impl Fn(&Motion, Option<f32>) -> f32,
        fit: impl FnOnce(&mut Motion, f32, Forecast),
    ) {
        let a = &self.tracks[&finite.clone().next().expect("finite forecast owner")];
        let b = &self.tracks[&peer];
        let now = self.sampled_at.unwrap_or(a.start.max(b.start));
        let scale = f32::from_bits(basis.2);
        let first = b.end.clone().unwrap();
        let s = b.property.spec().unwrap();
        let cycle = s.loop_cycle(b.elapsed(now)).unwrap();
        let old = b
            .allocation
            .filter(|_| b.forecast_cycle().is_none_or(|old| old == cycle));
        let (room, region, renew) = match site {
            Site::Linear(room) => (room.to_bits(), None, false),
            Site::Wrapped {
                region,
                repartition,
            } => (0, Some(region), repartition),
        };
        let group = finite::Group {
            now,
            basis,
            stamp: Peers::Feedback {
                cycle,
                room,
                count: finite.clone().count(),
            },
            foreign: &first,
            loop_valid: old.is_some(),
        };
        let inputs = finite.clone().fold(finite::Inputs::default(), |inputs, k| {
            group.inspect(inputs, &self.tracks[&k])
        });
        let same = !renew && (region.is_some() || !inputs.changed);
        let released = !inputs.waiting;
        let stamp = Peers::LoopForecast {
            cycle,
            native: released,
            region,
        };
        if same && old.is_some_and(|p| !p.dirty && p.basis == basis && p.peers == stamp) {
            return;
        }
        #[cfg(test)]
        shapes::FillShares::count_endpoint_group();
        let phase = b.current.value().unwrap();
        let (ends, anchor) = old.map_or_else(
            || ([b.first_pixel(scale); 2], 0.),
            |p| (p.at_scale(scale), p.anchor),
        );
        let frozen = s.pool_sample_since(phase, ends, anchor);
        let target = if released && same && old.is_some_and(|p| p.peers == stamp) {
            ends[1]
        } else {
            goal(self, (!released).then_some(inputs.charge))
        };
        let (ends, anchor) = if old.is_some() && ends[1] == target {
            (ends, anchor)
        } else {
            ([frozen, target], if old.is_some() { phase } else { 0. })
        };
        self.tracks
            .get_mut(&peer)
            .unwrap()
            .cache_interval(basis, ends, anchor, 0., stamp);
        let px = if !inputs.running {
            s.pool_sample_since(phase, ends, anchor)
        } else {
            frozen
        };
        fit(
            self,
            px,
            Forecast {
                group,
                renew,
                cycle,
            },
        );
    }
}

pub(in crate::tree) struct Forecast<'a> {
    group: finite::Group<'a>,
    renew: bool,
    cycle: u64,
}
impl Forecast<'_> {
    pub(in crate::tree) fn divide(
        &self,
        m: &mut Motion,
        finite: impl Iterator<Item = Key> + Clone,
        shares: shapes::FillShares,
        line: Option<[u32; 2]>,
    ) {
        let group = finite::Group {
            stamp: line.map_or(self.group.stamp, |line| Peers::WrapFeedback {
                cycle: self.cycle,
                line,
            }),
            ..self.group
        };
        let latest = finite
            .clone()
            .fold(None, |left, k| group.deadline(left, &m.tracks[&k]));
        for k in finite {
            let dest = shares.share(m.pool_lengths(k)[1].weight().unwrap());
            let t = m.tracks.get_mut(&k).unwrap();
            group.resolve(t, dest, !self.renew && group.same(t), latest.as_ref());
            if t.slot.is_none() && t.holding_at(Some(group.now)) {
                t.slot = Some(m.active.len());
                m.active.push(k);
            }
        }
    }
}

impl Motion {
    // All loops see one snapshot of the finite owner. A reset on one loop
    // doesn't restart the other or require walking the skipped periods.
    pub(in crate::tree) fn forecast_pair<const N: usize>(
        &mut self,
        (finite, local): (Key, f32),
        loops: [Key; N],
        basis: Basis,
        goals: impl FnOnce(Option<f32>) -> [f32; N],
        residual: impl FnOnce([f32; N]) -> f32,
    ) {
        let t = &self.tracks[&finite];
        let now = self.sampled_at.unwrap_or(t.start);
        let scale = f32::from_bits(basis.2);
        let native = t.end.as_ref().is_some_and(|p| p.get().is_some());
        let prior = t.allocation.map_or_else(
            || t.first_pixel(local),
            |a| {
                a.presentation(
                    t,
                    t.property.spec().unwrap(),
                    t.current.value().unwrap(),
                    local,
                    now,
                )
            },
        );
        let start = t.first_pixel(local);
        let cycles = loops.map(|k| self.loop_cycle(k).unwrap());
        let stamps = cycles.map(|cycle| Peers::LoopForecast {
            cycle,
            native,
            region: None,
        });
        let valid = |i: usize| {
            self.tracks[&loops[i]]
                .allocation
                .is_some_and(|a| a.basis == basis && a.peers == stamps[i])
        };
        let renew = !(0..N).all(valid);
        let targets = renew.then(|| goals((!native).then_some(prior)));
        #[cfg(test)]
        shapes::FillShares::count_endpoint_group();
        let values = std::array::from_fn(|i| {
            let t = self.tracks.get_mut(&loops[i]).unwrap();
            let phase = t.current.value().unwrap();
            let s = t.property.spec().unwrap();
            let old = t
                .allocation
                .filter(|_| Some(cycles[i]) == t.forecast_cycle());
            let (ends, anchor) = match (old, targets) {
                (Some(a), Some(goals)) if a.at_scale(scale)[1] != goals[i] => {
                    ([a.presentation(t, s, phase, scale, now), goals[i]], phase)
                }
                (Some(a), _) => (a.at_scale(scale), a.anchor),
                (None, Some(goals)) => ([t.first_pixel(scale), goals[i]], 0.),
                _ => unreachable!(),
            };
            t.cache_interval(basis, ends, anchor, 0., stamps[i]);
            s.pool_sample_since(phase, ends, anchor)
        });
        self.tracks.get_mut(&finite).unwrap().cache_interval(
            (basis.0, basis.1, local.to_bits()),
            [start, residual(values)],
            0.,
            0.,
            Peers::JointOnce,
        );
    }
}
