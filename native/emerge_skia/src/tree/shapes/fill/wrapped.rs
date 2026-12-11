//! Partition destination slots, then fit only the owners on each line.
use super::*;

#[derive(Clone, Copy)]
enum Widths {
    Native,
    FrozenFinite(Key),
    FrozenLoop(Key, f32),
}
struct Pool<'a, M> {
    version: &'a declaration::Records,
    keys: &'a [Key],
    basis: motion::allocation::Basis,
    gap: f32,
    measured: M,
}
impl<'a, M: Fn(Key) -> (f32, f32)> Pool<'a, M> {
    fn new(
        version: &'a declaration::Records,
        parent: Key,
        basis: motion::allocation::Basis,
        measured: M,
    ) -> Self {
        let parent = version.get(parent).unwrap();
        Self {
            version,
            keys: parent.children.edges().children(),
            basis,
            gap: scale::pixels(
                parent.block.attrs.sizing.spacing[0],
                f32::from_bits(basis.2),
            ),
            measured,
        }
    }
    fn owner(&self, k: Key) -> bool {
        #[cfg(test)]
        WRAP_EDGES.set(WRAP_EDGES.get() + 1);
        self.version
            .get(k)
            .unwrap()
            .block
            .attrs
            .motion_effect
            .keyframe_axis()
            == Some(0)
    }
    fn slot(&self, m: &motion::Motion, k: Key, widths: Widths) -> Slot<'_> {
        #[cfg(test)]
        WRAP_EDGES.set(WRAP_EDGES.get() + 1);
        let b = &self.version.get(k).unwrap().block;
        let scale = f32::from_bits(self.basis.2); // direct slots have no local layout scale
        if b.attrs.motion_effect.keyframe_axis().is_none() {
            let (outer, minimum) = (self.measured)(k);
            let length = b.attrs.sizing.width;
            return Slot {
                length,
                content: outer,
                minimum: 0.,
                scale,
                raw: &b.raw,
            }
            .with_basis(if length.weight().is_some() {
                minimum
            } else {
                outer
            });
        }
        let px = match widths {
            Widths::FrozenFinite(peer) if k != peer => Some(
                m.allocation_charge(k, scale)
                    .unwrap_or_else(|| m.first_pixel(k, scale)),
            ),
            Widths::FrozenLoop(peer, v) if k == peer => Some(v),
            _ => None,
        };
        Slot {
            length: px.map_or_else(|| m.pool_lengths(k)[1], |_| Length::Px(0.)),
            content: px.unwrap_or(0.),
            minimum: 0.,
            scale,
            raw: &[],
        }
    }
    fn line_end(&self, m: &motion::Motion, start: usize, widths: Widths) -> usize {
        let line = linear::Groups(&self.keys[start..])
            .measured(true, f32::from_bits(self.basis.1), self.gap, |k| {
                let s = self.slot(m, k, widths);
                if s.length.weight().is_some() {
                    s.minimum
                } else {
                    s.content
                }
            })
            .unwrap();
        start + line.len()
    }
    fn split(&self, m: &motion::Motion, line: &[Key], widths: Widths) -> FillShares {
        FillShares::group(Some(f32::from_bits(self.basis.1)), self.gap, line, |k| {
            self.slot(m, k, widths)
        })
        .expect("line with a symbolic goal")
    }
    // Earlier greedy breaks cannot depend on the first owner; stop after the
    // line of the last owner. Do not retain displayed or predicted line breaks.
    fn region(&self, m: &motion::Motion) -> [u32; 2] {
        let first = self.keys.iter().position(|&k| self.owner(k)).unwrap();
        let last = self.keys.iter().rposition(|&k| self.owner(k)).unwrap();
        let mut start = 0;
        while start < first {
            let end = self.line_end(m, start, Widths::Native);
            if end > first {
                break;
            }
            start = end;
        }
        [start as u32, last as u32]
    }
    fn loop_goal(&self, m: &motion::Motion, peer: Key, region: [u32; 2], widths: Widths) -> f32 {
        let mut start = region[0] as usize;
        loop {
            let end = self.line_end(m, start, widths);
            let line = &self.keys[start..end];
            if line.contains(&peer) {
                return self.split(m, line, widths).share(1.);
            }
            start = end;
        }
    }
    fn divide(
        &self,
        m: &mut motion::Motion,
        region: [u32; 2],
        widths: Widths,
        forecast: Option<motion::allocation::Forecast>,
    ) {
        let mut start = region[0] as usize;
        let foreign = match widths {
            Widths::FrozenLoop(k, _) => Some(k),
            _ => None,
        };
        while start <= region[1] as usize {
            let end = self.line_end(m, start, widths);
            let line = &self.keys[start..end];
            let finite = line
                .iter()
                .copied()
                .filter(|&k| Some(k) != foreign && self.owner(k));
            if let Some(latest) = finite
                .clone()
                .max_by(|a, b| m.remaining(*a).total_cmp(&m.remaining(*b)))
            {
                let shares = self.split(m, line, widths);
                if let Some(f) = &forecast
                    && foreign.is_some_and(|k| line.contains(&k))
                {
                    f.divide(m, finite, shares, Some([start as u32, end as u32]));
                } else {
                    for k in finite {
                        let goal = shares.share(m.pool_lengths(k)[1].weight().unwrap());
                        m.continue_wrap(
                            k,
                            latest,
                            self.basis,
                            m.first_pixel(k, f32::from_bits(self.basis.2)),
                            goal,
                        );
                    }
                }
            }
            start = end;
        }
    }
}
impl FillShares {
    pub(in crate::tree) fn wrapped_forward(
        e: &mut Elements,
        p: Key,
        basis: motion::allocation::Basis,
        measured: impl Fn(Key) -> (f32, f32),
    ) {
        #[cfg(test)]
        Self::count_endpoint_group();
        let pool = Pool::new(e.attrs.version.as_ref().unwrap(), p, basis, measured);
        pool.divide(
            &mut e.attrs.motion,
            [0, pool.keys.len() as u32 - 1],
            Widths::Native,
            None,
        );
    }
    // Two endpoint questions, both from the same opportunity. The looping
    // destination substitutes old finite widths (symbolic goals after release).
    // Finite destinations substitute the loop charge, not its new fill goal.
    pub(in crate::tree) fn wrapped_forecast(
        e: &mut Elements,
        p: Key,
        peer: Key,
        finite: impl Iterator<Item = Key> + Clone,
        basis: motion::allocation::Basis,
        prior: Option<[u32; 2]>,
        measured: impl Fn(Key) -> (f32, f32),
    ) {
        let pool = Pool::new(e.attrs.version.as_ref().unwrap(), p, basis, measured);
        let region = prior.unwrap_or_else(|| pool.region(&e.attrs.motion));
        e.attrs.motion.forecast(
            finite,
            peer,
            basis,
            motion::allocation::Site::Wrapped {
                region,
                repartition: prior.is_none(),
            },
            |m, debit| {
                pool.loop_goal(
                    m,
                    peer,
                    region,
                    if debit.is_some() {
                        Widths::FrozenFinite(peer)
                    } else {
                        Widths::Native
                    },
                )
            },
            |m, px, f| pool.divide(m, region, Widths::FrozenLoop(peer, px), Some(f)),
        );
    }
}
