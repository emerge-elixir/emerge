//! Optional exact-input memo for the pure, small-fanout box kernel. Use the
//! effective device operands, not a wire index (nor the occurrence's address).
//! A wider order is never read just to find out whether there is a memo hit.
use super::{layers::Demand, *};
use std::hash::{DefaultHasher, Hash, Hasher};

const MAX_SLOTS: usize = 256;
const FANOUT: usize = 2;
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(super) struct Input {
    shape: u8,
    count: u8,
    // None means take the content basis. More involved length policies
    // bypass this shortcut, not the measure pass.
    axes: [Option<u32>; 2],
    padding_gap: [u32; 4],
    children: [[u32; 3]; FANOUT],
}
impl Input {
    pub fn new(
        shape: Shape,
        b: BoxStyle,
        scale: f32,
        children: impl ExactSizeIterator<Item = Demand>,
    ) -> Option<Self> {
        if children.len() > FANOUT {
            return None;
        }
        let axis = |l: Length| match l {
            Length::Px(px) => {
                let px = scale::pixels(px, scale);
                px.is_finite().then_some(Some(px.to_bits()))
            }
            Length::Auto | Length::Content | Length::Fill | Length::Weighted(_) => Some(None),
            _ => None,
        };
        let [t, r, d, l] = b.padding.map(|v| scale::pixels(v, scale));
        let [x, y] = b.spacing.map(|v| scale::pixels(v, scale));
        let padding_gap = [l + r, t + d, x, y];
        if !padding_gap.iter().all(|n| n.is_finite()) {
            return None;
        }
        let mut key = Self {
            shape: shape as u8,
            count: children.len() as u8,
            axes: [axis(b.width)?, axis(b.height)?],
            padding_gap: padding_gap.map(f32::to_bits),
            children: Default::default(),
        };
        for (dest, c) in key.children.iter_mut().zip(children) {
            let dims = [c.w, c.h, c.min_w];
            if !dims.iter().all(|n| n.is_finite()) {
                return None;
            }
            *dest = dims.map(f32::to_bits);
        }
        Some(key)
    }
}
#[derive(Default)]
pub(super) struct Intrinsic {
    #[cfg(test)]
    pub exhaustive: bool,
    slots: Vec<Option<(Input, Demand)>>,
    #[cfg(test)]
    pub misses: usize,
    #[cfg(test)]
    pub hits: usize,
    #[cfg(test)]
    pub fixed: usize,
}
impl Intrinsic {
    pub fn reserve(&mut self, n: usize) -> Result<(), String> {
        let cap = n.saturating_mul(2).saturating_add(1).min(MAX_SLOTS);
        pool::reserve(&mut self.slots, cap)?;
        self.slots.resize(cap, None);
        Ok(())
    }
    pub fn lookup(&mut self, key: Input) -> (usize, Option<Demand>) {
        let mut h = DefaultHasher::new();
        key.hash(&mut h);
        let i = h.finish() as usize % self.slots.len();
        let value = self.slots[i].filter(|(k, _)| *k == key).map(|p| p.1);
        #[cfg(test)]
        {
            self.hits += usize::from(value.is_some());
            self.misses += usize::from(value.is_none());
        }
        (i, value)
    }
    pub fn store(&mut self, slot: usize, key: Input, value: Demand) {
        self.slots[slot] = Some((key, value));
    }
    #[cfg(test)]
    pub fn profile(&self) {
        eprintln!(
            "intrinsic: {} memo slots x {} B; {} fixed, {} memo hits, {} misses",
            self.slots.capacity(),
            size_of::<Option<(Input, Demand)>>(),
            self.fixed,
            self.hits,
            self.misses
        );
    }
}
impl Intrinsic {
    pub(super) fn base_bytes<const FUNDED: bool>(n: u128) -> u128 {
        base_price::array::<FUNDED, Option<(Input, Demand)>>((2 * n + 1).min(MAX_SLOTS as u128))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wide_orders_are_not_read_and_one_slot_never_aliases_inputs() {
        let d = Demand::default();
        let key = |n: f32| {
            Input::new(
                Shape::Row,
                BoxStyle::default(),
                1.,
                [Demand { w: n, ..d }].into_iter(),
            )
            .unwrap()
        };
        assert!(
            Input::new(
                Shape::Row,
                BoxStyle::default(),
                1.,
                (0..100_000).map(|_| panic!("wide key walked a child"))
            )
            .is_none()
        );
        let mut memo = Intrinsic::default();
        memo.reserve(0).unwrap(); // all inputs collide
        let (slot, first) = memo.lookup(key(0.));
        assert!(first.is_none());
        memo.store(slot, key(0.), d);
        assert_eq!(memo.lookup(key(0.)).1, Some(d));
        assert_eq!(memo.lookup(key(-0.)).1, None);
        assert_eq!(memo.lookup(key(3.)).1, None);
    }
}
