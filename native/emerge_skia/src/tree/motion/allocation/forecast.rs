//! A finite sibling group and one looping sibling share the same parent offer.
use super::*;
mod finite;
impl Motion {
    pub(in crate::tree) fn forecast(
        &mut self,
        finite: &[Key],
        peer: Key,
        basis: Basis,
        room: f32,
        goal: impl Fn(Option<f32>) -> f32,
        finite_goal: impl Fn(f32) -> f32,
    ) {
        let a = &self.tracks[&finite[0]];
        let b = &self.tracks[&peer];
        let now = self.sampled_at.unwrap_or(a.start.max(b.start));
        let scale = f32::from_bits(basis.2);
        let first = b.end.clone().unwrap();
        let s = b.property.spec().unwrap();
        let cycle = s.loop_cycle(b.elapsed(now)).unwrap();
        let old = b
            .allocation
            .filter(|_| b.forecast_cycle().is_none_or(|old| old == cycle));
        let group = finite::Group {
            now,
            basis,
            stamp: Peers::Feedback {
                cycle,
                room: room.to_bits(),
                count: finite.len() as u8,
            },
            foreign: &first,
            loop_valid: old.is_some(),
        };
        let inputs = finite.iter().fold(finite::Inputs::default(), |inputs, k| {
            group.inspect(inputs, &self.tracks[k])
        });
        let same = !inputs.changed;
        let released = !inputs.waiting;
        let stamp = Peers::LoopForecast {
            cycle,
            native: released,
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
            goal((!released).then_some(inputs.charge))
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
        let dest = finite_goal(if !inputs.running {
            s.pool_sample_since(phase, ends, anchor)
        } else {
            frozen
        });
        for k in finite {
            let t = self.tracks.get_mut(k).unwrap();
            group.resolve(t, dest, group.same(t), inputs.latest.as_ref());
            if t.slot.is_none() && t.holding_at(Some(now)) {
                t.slot = Some(self.active.len());
                self.active.push(*k);
            }
        }
    }
}
