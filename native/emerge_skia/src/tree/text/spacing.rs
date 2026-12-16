//! Scaled run positions, independent of the strike's raw glyph metrics.
use super::Break;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::tree) struct Spacing(pub [f32; 2]);
impl Spacing {
    pub fn inherit(parent: Self, local: [Option<f64>; 2], scale: impl Fn(usize) -> f32) -> Self {
        Self(std::array::from_fn(|i| {
            local[i].map_or(parent.0[i], |n| crate::tree::scale::pixels(n, scale(i)))
        }))
    }
    pub fn gap(self, after: Break) -> f32 {
        self.0[0] + if after != Break::None { self.0[1] } else { 0. }
    }
    pub fn may_reverse(self) -> bool {
        self.0[0] < 0. || self.gap(Break::Space) < 0.
    }
    pub fn active(self) -> bool {
        self != Self::default()
    }
}
// A wrapped row has no gap at either end. Its caret stops are completed
// prefix widths; glyph origins include the gap before that glyph.
#[derive(Clone, Copy, Default)]
pub(in crate::tree) struct Pen {
    pub end: f32,
    gap: f32,
}
impl Pen {
    pub fn step(&mut self, (br, advance): (Break, f32), spacing: Spacing) -> f32 {
        let origin = self.end + self.gap;
        self.end = origin + advance;
        self.gap = spacing.gap(br);
        origin
    }
}
/// main's left-to-right midpoint rule also works for coincident or reversed
/// stops. Never partition a line that signed spacing may have made unsorted.
impl Spacing {
    pub fn pick(self, edges: &[f32], end: f32, x: f32) -> usize {
        if !self.may_reverse() {
            let right = edges.partition_point(|&v| v < x);
            if right == 0 {
                return 0;
            }
            let left = edges[right - 1];
            return right
                - usize::from(x <= left + (edges.get(right).copied().unwrap_or(end) - left) * 0.5);
        }

        edges
            .iter()
            .copied()
            .zip(edges.iter().copied().skip(1).chain([end]))
            .position(|(a, b)| x <= a + (b - a) * 0.5)
            .unwrap_or(edges.len())
    }
}
