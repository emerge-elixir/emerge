//! Freeze the finite and looping presentations before querying either native
//! goal. A sibling frees a residual slot; a content parent consumes the loop's
//! visible size. Only the latter needs distinct visible and reserved charges.
use super::*;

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
    pub(in crate::tree) fn forecast_pair(
        &mut self,
        keys: [Key; 2],
        basis: Basis,
        site: Site,
        goal: impl Fn(Option<f32>) -> f32,
    ) -> f32 {
        let [Some(a), Some(b)] = self.tracks.get_disjoint_mut([&keys[0], &keys[1]]) else {
            unreachable!("validated finite/loop pair")
        };
        let now = self.sampled_at.unwrap_or(a.start.max(b.start));
        let scale = f32::from_bits(basis.2);
        let [x, y] = [&*a, &*b].map(|t| t.current.value().unwrap());
        let [sa, sb] = [&*a, &*b].map(|t| t.property.spec().unwrap());
        let cycle = sb.loop_cycle(b.elapsed(now)).unwrap();
        let run = b.end.as_ref().unwrap();
        let gap = match site {
            Site::Siblings(g) => g,
            Site::Natural => 0.,
        };
        let stamp = Peers::Feedback {
            cycle,
            gap: gap.to_bits(),
        };
        let same = a.allocation.is_some_and(|p| {
            p.peers == stamp
                && (!matches!(site, Site::Natural) || p.basis.0 == basis.0)
                && p.basis.1 == basis.1
                && p.basis.2 == basis.2
        }) && a.peer_clock.as_ref().is_some_and(|p| Arc::ptr_eq(p, run));
        let released = a.end.as_ref().is_some_and(|p| p.get().is_some());
        let loop_stamp = Peers::LoopForecast {
            cycle,
            native: released,
        };
        let old_a = a.allocation.map(|p| (p.at_scale(scale), p.anchor));
        let prior = old_a.map_or_else(
            || a.first_pixel(sa, scale),
            |(ends, u)| sa.pool_sample_since(x, ends, u),
        );
        let old_b = b
            .allocation
            .filter(|_| b.forecast_cycle().is_none_or(|old| old == cycle));
        if same
            && let Some(p) = old_b.filter(|p| {
                !p.dirty
                    && p.basis == basis
                    && match site {
                        Site::Siblings(_) => p.peers == loop_stamp,
                        Site::Natural => matches!(p.peers, Peers::Upward { .. }),
                    }
            })
        {
            return if released && matches!(site, Site::Natural) {
                sb.pool_sample_since(y, p.ends, p.anchor)
            } else {
                prior
            };
        }
        #[cfg(test)]
        shapes::FillShares::count_endpoint_group();
        // A sibling projects a frozen charge (Some) or the ordinary joint split
        // after release (None). A natural parent instead offers its old extent;
        // at native release it no longer offers a definite space at all.
        let nominal = match site {
            Site::Natural if a.terminal => 0.,
            Site::Siblings(_)
                if released && same && old_b.is_some_and(|p| p.peers == loop_stamp) =>
            {
                old_b.unwrap().ends[1]
            }
            _ => goal((!released).then_some(prior)),
        };
        let target = match site {
            Site::Natural => nominal * (1. - sa.eased(x) as f32),
            Site::Siblings(_) => nominal,
        };
        let (old, anchor, charges) = old_b.map_or_else(
            || {
                let z = b.first_pixel(sb, scale);
                ([z; 2], 0., [z; 2])
            },
            |p| (p.at_scale(scale), p.anchor, p.debits(scale)),
        );
        let frozen = sb.pool_sample_since(y, old, anchor);
        let (ends, debits, u) = if old_b.is_some() && old[1] == target && charges[1] == nominal {
            (old, charges, anchor)
        } else {
            (
                [frozen, target],
                [sb.pool_sample_since(y, charges, anchor), nominal],
                if old_b.is_some() { y } else { 0. },
            )
        };
        // A missed loop boundary does not get replayed. A finite owner first
        // seeing it can borrow only the new source, except at native release.
        let child = if a.terminal {
            sb.pool_sample_since(y, ends, u)
        } else {
            frozen
        };
        let dest = match site {
            Site::Natural => child,
            Site::Siblings(_) => goal(Some(child)),
        };
        let (from, v) = if same {
            let (ends, v) = old_a.unwrap();
            (ends[0], v)
        } else {
            (prior, if old_a.is_some() { x } else { 0. })
        };
        a.cache_interval(basis, [from, dest], v, 0., stamp);
        a.peer_clock = Some(run.clone());
        b.cache_interval(
            basis,
            ends,
            u,
            0.,
            match site {
                Site::Natural => Peers::Upward { cycle, debits },
                Site::Siblings(_) => loop_stamp,
            },
        );
        if matches!(site, Site::Natural) {
            b.peer_clock = a.end.clone();
        }
        sa.pool_sample_since(x, [from, dest], v)
    }
}
