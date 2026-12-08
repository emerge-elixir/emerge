//! Freeze the finite and looping presentations before querying either native
//! goal. A sibling frees a residual slot; a content parent consumes the loop's
//! visible size. Only the latter needs distinct visible and reserved charges.
use super::*;
mod finite;

#[derive(Clone, Copy)]
pub(in crate::tree) enum Site {
    Siblings(f32),
    Natural,
}
impl Allocation {
    pub(super) fn debits(self, scale: f32) -> [f32; 2] {
        if let Peers::Upward { debits, .. } | Peers::ReleasedUpward { debits, .. } = self.peers {
            let ratio = f64::from(scale) / f64::from(f32::from_bits(self.basis.2));
            debits.map(|v| (f64::from(v) * ratio) as f32)
        } else {
            self.at_scale(scale)
        }
    }
}
impl Track {
    fn first_pixel(&self, s: Spec, scale: f32) -> f32 {
        let [Length::Px(v), _] =
            s.pool_lengths(&self.source.raw, self.source.attrs.shape_at[3], 0.)
        else {
            unreachable!("validated pixel source")
        };
        scale::pixels(v, scale)
    }
}
// Both the old presentation and allocation must be sampled before changing a goal.
struct LoopStep {
    visible: [f32; 2],
    debits: [f32; 2],
    shown: f32,
    reserved: f32,
    anchor: f64,
    phase: f64,
    continuing: bool,
}
impl LoopStep {
    fn new(t: &Track, old: Option<Allocation>, scale: f32) -> Self {
        let s = t.property.spec().unwrap();
        let phase = t.current.value().unwrap();
        let (visible, debits, anchor) = old.map_or_else(
            || {
                let z = t.first_pixel(s, scale);
                ([z; 2], [z; 2], 0.)
            },
            |p| (p.at_scale(scale), p.debits(scale), p.anchor),
        );
        Self {
            visible,
            debits,
            anchor,
            phase,
            shown: s.pool_sample_since(phase, visible, anchor),
            reserved: s.pool_sample_since(phase, debits, anchor),
            continuing: old.is_some(),
        }
    }
    fn aim(self, shown: f32, reserved: f32) -> ([f32; 2], [f32; 2], f64) {
        if self.continuing && self.visible[1] == shown && self.debits[1] == reserved {
            (self.visible, self.debits, self.anchor)
        } else {
            (
                [self.shown, shown],
                [self.reserved, reserved],
                if self.continuing { self.phase } else { 0. },
            )
        }
    }
}
impl Motion {
    pub(in crate::tree) fn reserved(&self, k: Key, visible: f32, scale: f32) -> f32 {
        let t = &self.tracks[&k];
        let Some(a) = t
            .allocation
            .filter(|a| matches!(a.peers, Peers::Upward { .. } | Peers::ReleasedUpward { .. }))
        else {
            return visible;
        };
        t.property.spec().unwrap().pool_sample_since(
            t.current.value().unwrap(),
            a.debits(scale),
            a.anchor,
        )
    }
    /// The finite trajectories and independently clocked loops at their real
    /// allocation. Siblings borrow the finite charge; a natural parent offers
    /// its own prior extent. Compute all reservations before mutating any track.
    pub(in crate::tree) fn forecast(
        &mut self,
        finite: &[Key],
        loops: &[Key],
        basis: Basis,
        site: Site,
        goal: impl Fn(Option<f32>, f32) -> f32,
        finite_goal: impl Fn(f32) -> f32,
    ) -> f32 {
        let a = &self.tracks[&finite[0]];
        let b = &self.tracks[&loops[0]];
        let now = self.sampled_at.unwrap_or(a.start.max(b.start));
        let scale = f32::from_bits(basis.2);
        let sa = a.property.spec().unwrap();
        let x = a.current.value().unwrap();
        let first = b.end.clone().unwrap();
        let parent_end = a.end.clone().unwrap();
        let old_loop = |t: &Track| {
            let s = t.property.spec().unwrap();
            let cycle = s.loop_cycle(t.elapsed(now)).unwrap();
            (
                cycle,
                t.allocation
                    .filter(|_| t.forecast_cycle().is_none_or(|old| old == cycle)),
            )
        };
        let natural = matches!(site, Site::Natural);
        let stamp = Peers::Feedback {
            cycle: old_loop(b).0,
            gap: match site {
                Site::Siblings(g) => g.to_bits(),
                Site::Natural => 0,
            },
        };
        let group = finite::Group {
            now,
            basis,
            stamp,
            natural,
            foreign: &first,
            loop_valid: old_loop(b).1.is_some(),
        };
        let inputs = finite.iter().fold(finite::Inputs::default(), |inputs, k| {
            group.inspect(inputs, &self.tracks[k])
        });
        let (prior, same, terminal, released) = (
            inputs.charge,
            !inputs.changed,
            !inputs.running,
            !inputs.waiting,
        );
        let (reserved, shown, same, clean) = loops.iter().fold(
            (0f64, 0f32, same, true),
            |(sum, visible, same, clean), id| {
                let t = &self.tracks[id];
                let (cycle, old) = old_loop(t);
                let step = LoopStep::new(t, old, scale);
                (
                    sum + f64::from(step.reserved),
                    visible + step.shown,
                    same && (loops.len() == 1
                        || old.is_some()
                            && t.peer_clock
                                .as_ref()
                                .is_some_and(|p| Arc::ptr_eq(p, &parent_end))),
                    clean
                        && old.is_some_and(|p| {
                            !p.dirty
                                && p.basis == basis
                                && match site {
                                    Site::Natural => matches!(p.peers, Peers::Upward { .. }),
                                    Site::Siblings(_) => {
                                        p.peers
                                            == Peers::LoopForecast {
                                                cycle,
                                                native: released,
                                            }
                                    }
                                }
                        }),
                )
            },
        );
        if same && clean {
            return if natural && released { shown } else { prior };
        }
        #[cfg(test)]
        shapes::FillShares::count_endpoint_group();
        let visible = loops
            .iter()
            .map(|id| {
                let b = self.tracks.get_mut(id).unwrap();
                let s = b.property.spec().unwrap();
                let (cycle, old) = old_loop(b);
                let step = LoopStep::new(b, old, scale);
                let loop_stamp = Peers::LoopForecast {
                    cycle,
                    native: released,
                };
                let nominal = match site {
                    Site::Natural if terminal => 0.,
                    Site::Siblings(_)
                        if released && same && old.is_some_and(|p| p.peers == loop_stamp) =>
                    {
                        old.unwrap().ends[1]
                    }
                    _ => goal(
                        (!released).then_some(prior),
                        (reserved - f64::from(step.reserved)) as f32,
                    ),
                };
                let target = if natural {
                    nominal * (1. - sa.eased(x) as f32)
                } else {
                    nominal
                };
                let y = step.phase;
                let frozen = step.shown;
                let (ends, debits, u) = step.aim(target, nominal);
                b.cache_interval(
                    basis,
                    ends,
                    u,
                    0.,
                    if natural {
                        Peers::Upward { cycle, debits }
                    } else {
                        loop_stamp
                    },
                );
                if natural {
                    b.peer_clock = Some(parent_end.clone());
                }
                if terminal {
                    s.pool_sample_since(y, ends, u)
                } else {
                    frozen
                }
            })
            .sum();
        let dest = finite_goal(visible);
        finite
            .iter()
            .map(|k| {
                let t = self.tracks.get_mut(k).unwrap();
                let stays = group.same(t) && (loops.len() == 1 || same);
                let size = group.resolve(t, dest, stays, inputs.latest.as_ref());
                if t.slot.is_none() && t.holding_at(Some(now)) {
                    t.slot = Some(self.active.len());
                    self.active.push(*k);
                }
                size
            })
            .sum()
    }
}
