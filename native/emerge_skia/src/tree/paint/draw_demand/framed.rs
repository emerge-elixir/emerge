//! An unwrapped text row, optionally through a padded El, has a height
//! bounded by active font metrics. The scrollport can therefore be nested
//! below a small stationary header without pricing the entire order per scene.
use super::*;

const TEXT: u8 = 1;
const CELL: u8 = 2;
const LINE: u8 = 4;
const PORT: u8 = 8;
const FRAME: u8 = 16;
const INVALID: u8 = 32;
const MAX_INSET: f64 = 16.;
pub(in crate::tree) const HEADER_NODES: usize = 32;
pub(in crate::tree) const HEADER_GLYPHS: usize = 512;

// Fits in the previous DrawTopology tail padding. Kept-child reduction stays
// separate from own classification for attr-only edits.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Flow {
    children: u8,
    kind: u8,
}
impl Flow {
    pub(super) fn child(&mut self, c: Self) {
        self.children |= c.kind;
    }
    pub(super) fn owner(&mut self, shape: Shape, a: &Attrs, plain: bool) {
        let natural = matches!(a.sizing.height, Length::Auto | Length::Content);
        let [top, _, bottom, _] = a.sizing.padding;
        let padded = (0.0..=MAX_INSET).contains(&top) && (0.0..=MAX_INSET).contains(&bottom);
        let start = a.align[1].unwrap_or_default() == Alignment::Start;
        let flow = self.children;
        self.kind = match shape {
            Shape::Text if plain && natural && padded && !a.scroll.tracked() => TEXT,
            Shape::El if plain && natural && padded && !a.scroll.tracked() && flow == TEXT => CELL,
            Shape::Row
                if plain
                    && natural
                    && padded
                    && start
                    && !a.scroll.tracked()
                    && flow != 0
                    && flow & !(TEXT | CELL) == 0 =>
            {
                LINE
            }
            Shape::Column
                if plain
                    && start
                    && a.sizing.height == Length::Fill
                    && a.sizing.padding == [0.; 4]
                    && !a.space_evenly
                    && a.sizing.spacing[1] == 0. =>
            {
                if a.scroll.enabled == [false, true] && flow == LINE {
                    PORT
                } else if !a.scroll.tracked() && flow == (LINE | PORT) {
                    FRAME
                } else {
                    INVALID
                }
            }
            _ => INVALID,
        };
    }
}
impl Subtree {
    pub(in crate::tree) fn framed_candidate(self) -> bool {
        self.draw.flow.kind == FRAME && self.direct == 2 && self.mounts == 0
    }
    // The decision to fund a row-edit window is structural. Its actual
    // pitch (and therefore the number of backed rows) still uses font metrics.
    pub(in crate::tree) fn framed_rows(self, [head, mut port]: [Subtree; 2]) -> Option<Subtree> {
        if !self.framed_candidate()
            || head.draw.flow.kind != LINE
            || head.count >= HEADER_NODES
            || head.draw.glyphs as usize > HEADER_GLYPHS
            || port.draw.flow.kind != PORT
            || !port.packed_hit_window()
            || port.direct < 4
        {
            return None;
        }
        port.draw.kind = COLUMN;
        port.set_pitch_bounds(1, 0);
        port.prices_draw_window().then_some(port)
    }
    pub(in crate::tree) fn framed_port(
        self,
        kids: [Subtree; 2],
        heights: [f32; 2],
        scale: f32,
    ) -> Option<Subtree> {
        let mut port = self.framed_rows(kids)?;
        // Row = max(child natural heights) + vertical insets. At most three
        // padding pairs (row/El/text), each <=32 authored units, no wrapping,
        // aspect ratios, transforms or height expressions. Use a generous
        // outward margin for device conversions; never assume equal metrics.
        let [lo, hi] = heights.map(|h| f64::from(h) / f64::from(scale));
        let margin = 16. * f64::from(f32::EPSILON);
        let floor = (lo * (1. - margin)).floor();
        let ceiling = ((hi + 6. * MAX_INSET) * (1. + margin)).ceil();
        if floor >= 1. && floor <= ceiling && ceiling <= f64::from(u16::MAX) {
            port.set_pitch_bounds(floor as u16, ceiling as u16);
        }
        Some(port)
    }
}
