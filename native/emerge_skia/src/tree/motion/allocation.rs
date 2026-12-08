//! Sparse regular length allocations. Cache device endpoints until the offer,
//! declaration or participating cycle changes. No passive slot owns a clock.
use super::*;

pub(in crate::tree) type Basis = (u64, u32, u32);
#[derive(Clone, Copy)]
pub(super) struct Allocation {
    basis: Basis,
    dirty: bool,
    ends: [f32; 2],
    cycle: u32,
    anchor: f64,
}
// Freeze this interval's inputs before replacing *any* sibling's endpoints.
#[derive(Clone, Copy)]
pub(in crate::tree) struct Interval {
    pub keys: [Length; 2],
    pub boundary: Instant,
    pub phase: f64,
    pub eased: f64,
    pub current: Option<f32>,
    pub previous: Option<([f32; 2], f64)>,
}
impl Interval {
    pub fn source(self, boundary: Instant) -> Length {
        if self.boundary == boundary {
            return self.keys[0];
        }
        // Different unobserved intervals in the same sampling opportunity:
        // main freezes their ordinary sampled declarations, not a future charge.
        match self.keys {
            [_, goal] if self.phase == 1. => goal,
            [Length::Weighted(a), Length::Weighted(b)] => {
                Length::Weighted(a + (b - a) * self.eased)
            }
            [from, _] => from,
        }
    }
}

impl Motion {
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
        spec.pool_sample_since(pos, ends, 0.)
    }
    pub(in crate::tree) fn allocation(&self, k: Key) -> Option<Basis> {
        self.tracks
            .get(&k)?
            .allocation
            .filter(|a| !a.dirty)
            .map(|v| v.basis)
    }
    pub(in crate::tree) fn interval(&self, k: Key, scale: f32) -> Interval {
        let t = &self.tracks[&k];
        let spec = t.property.spec().unwrap();
        let pos = t.current.value().unwrap();
        let previous = t.allocation.filter(|a| a.cycle == t.cycle).map(|a| {
            let factor = f64::from(scale) / f64::from(f32::from_bits(a.basis.2));
            (a.ends.map(|v| (f64::from(v) * factor) as f32), a.anchor)
        });
        Interval {
            keys: self.pool_lengths(k),
            boundary: t
                .first
                .as_ref()
                .and_then(|p| p.get())
                .copied()
                .unwrap_or(t.start)
                + spec.cycle_offset(t.cycle),
            phase: pos,
            eased: spec.eased(pos),
            current: previous.map(|(ends, anchor)| spec.pool_sample_since(pos, ends, anchor)),
            previous,
        }
    }
    pub(in crate::tree) fn invalidate_pool(&mut self, k: Key) {
        if let Some(a) = self.tracks.get_mut(&k).and_then(|t| t.allocation.as_mut()) {
            a.dirty = true;
        }
    }
    pub(in crate::tree) fn clear_allocation(&mut self, k: Key) {
        if let Some(t) = self.tracks.get_mut(&k) {
            t.allocation = None;
        }
    }
    pub(in crate::tree) fn set_allocation(&mut self, k: Key, basis: Basis, ends: [f32; 2]) {
        self.anchor_allocation(k, basis, ends, 0.);
    }
    pub(in crate::tree) fn anchor_allocation(
        &mut self,
        k: Key,
        basis: Basis,
        ends: [f32; 2],
        anchor: f64,
    ) {
        let t = self.tracks.get_mut(&k).unwrap();
        t.allocation = Some(Allocation {
            basis,
            dirty: false,
            ends,
            cycle: t.cycle,
            anchor,
        });
    }
    pub(in crate::tree) fn allocation_charge(&self, k: Key, scale: f32) -> Option<f32> {
        let t = self.tracks.get(&k)?;
        let pos = t.current.value()?;
        Some(if t.source.attrs.motion_effect.keyframe_axis().is_some() {
            let a = t.allocation?;
            t.property.spec()?.pool_sample_since(pos, a.ends, a.anchor)
        } else {
            scale::pixels(pos, scale)
        })
    }
}
