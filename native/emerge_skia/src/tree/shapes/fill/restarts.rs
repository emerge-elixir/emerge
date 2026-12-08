//! Finite two-key siblings: one ordinary goal split, and one source split
//! per distinct new fill boundary. All projections read the same frozen inputs.
use super::*;
use crate::tree::motion::allocation::{Basis, Interval};
use arrayvec::ArrayVec;
use std::time::Instant;

impl FillShares {
    pub(super) fn restart_intervals(
        e: &mut Elements,
        k: Key,
        inner: f32,
        axis: usize,
        basis: Basis,
    ) {
        let kids = e.children(k);
        let scale = e.layout_scale(k);
        let frozen: ArrayVec<_, RESET_POOL_LIMIT> = kids
            .iter()
            .copied()
            .filter(|&c| e.attrs[c].motion_effect.keyframe_axis() == Some(axis))
            .map(|c| (c, e.attrs.motion.interval(c, scale)))
            .collect();
        let goal = Self::joint_split(e, k, inner, axis, Split::Goal).unwrap();
        let gap = scale::pixels(e.attrs[k].main_spacing(axis).charge(), scale);
        let slot = |c, when| {
            let length = match frozen.iter().find(|(key, _)| *key == c) {
                Some((
                    _,
                    Interval {
                        current: Some(charge),
                        ..
                    },
                )) => return Slot::new(e, c, Length::Px(0.), *charge),
                Some((_, p)) => p.source(when),
                None => {
                    let b = e.attrs[c].sizing;
                    [b.width, b.height][axis]
                }
            };
            let px = if let Length::Px(px) = length {
                scale::pixels(px, e.layout_scale(c))
            } else {
                0.
            };
            Slot::new(e, c, length, px)
        };
        let mut sources: ArrayVec<(Instant, Self), RESET_POOL_LIMIT> = ArrayVec::new();
        for (_, p) in &frozen {
            if p.current.is_none()
                && p.keys[0].weight().is_some()
                && !sources.iter().any(|(t, _)| *t == p.boundary)
            {
                let split = Self::group(Some(inner), gap, kids, |c| slot(c, p.boundary))
                    .expect("the restarting owner fills");
                sources.push((p.boundary, split));
            }
        }
        for (c, p) in frozen {
            let end = goal.offer(Slot::new(e, c, p.keys[1], 0.)).unwrap();
            let (start, anchor) = match (p.previous, p.current) {
                (Some((ends, anchor)), _) if ends[1] == end => (ends[0], anchor),
                (_, Some(current)) => (current, p.phase),
                _ => {
                    let start = match p.keys[0] {
                        Length::Px(px) => scale::pixels(px, e.layout_scale(c)),
                        l => sources
                            .iter()
                            .find(|(t, _)| *t == p.boundary)
                            .unwrap()
                            .1
                            .offer(Slot::new(e, c, l, 0.))
                            .unwrap(),
                    };
                    (start, 0.)
                }
            };
            e.attrs
                .motion
                .anchor_allocation(c, basis, [start, end], anchor);
        }
    }
}
