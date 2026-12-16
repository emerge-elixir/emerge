//! Per-generation drawing banks. Certified clipped row orders can evict
//! off-screen drawings. Everything else keeps full pricing.
use super::*;

const LEAF: u8 = 1;
const ROW: u8 = 2;
const COLUMN: u8 = 4;
const OTHER: u8 = 8;
const VIDEO: u8 = 16;
const IMAGE: u8 = 32;
// Orthogonal to the recording admission proof. A plain, passive layout
// branch has no world-coordinate reader until an edit or explicit export.
const WORLD: u8 = 64;
mod framed;
pub(in crate::tree) use framed::{HEADER_GLYPHS, HEADER_NODES};
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::tree) struct DrawTopology {
    glyphs: u32,
    max_glyphs: u32,
    max_nodes: u32,
    children: u8,
    kind: u8,
    flow: framed::Flow,
}
impl DrawTopology {
    pub(in crate::tree) fn needs_world(self) -> bool {
        self.kind & WORLD != 0
    }
    pub(super) fn has_image_child(self) -> bool {
        self.children & IMAGE != 0
    }
    pub(in crate::tree) fn has_video(self) -> bool {
        self.kind & VIDEO != 0
    }
    pub(in crate::tree) fn child(&mut self, c: Subtree) {
        self.flow.child(c.draw.flow);
        self.children |= c.draw.kind;
        self.glyphs = self.glyphs.saturating_add(c.draw.glyphs);
        self.max_glyphs = self.max_glyphs.max(c.draw.glyphs);
        self.max_nodes = self.max_nodes.max(c.count as u32);
    }
    pub(in crate::tree) fn owner(&mut self, shape: Shape, a: &Attrs, enter: bool) {
        if shape == Shape::Text {
            self.glyphs = a.glyph_count as u32;
        }
        let plain = !enter
            && !a.animation.has_exit()
            && !a.animation.sampled()
            && !a.states.any()
            && !a.has_art()
            && !a.material()
            && a.opacity.is_none()
            && !a.transforms.plane()
            && a.rotation == rotation::Rotation::default()
            && !a.clip_nearby
            && a.layout_scale.is_none()
            && a.offset == [0.; 2];
        let world = self.children & WORLD != 0
            || !plain
            || a.actions.any()
            || a.background.is_some()
            || a.decor.active()
            || a.scroll.tracked()
            || !matches!(
                shape,
                Shape::El
                    | Shape::Empty
                    | Shape::Column
                    | Shape::Row
                    | Shape::WrappedRow
                    | Shape::WrappedColumn
            );
        let children = self.children & !WORLD;
        self.flow.owner(shape, a, plain);
        let plain = plain
            && a.sizing.padding == [0.; 4]
            && a.align[1].unwrap_or_default() == Alignment::Start;
        self.kind = match shape {
            Shape::Text | Shape::Empty if plain && !a.scroll.tracked() && children == 0 => LEAF,
            Shape::Row
                if plain
                    && shape.clips_children(a)
                    && !a.scroll.tracked()
                    && children & !LEAF == 0 =>
            {
                ROW
            }
            Shape::Column if plain && a.scroll.enabled == [false, true] && children == ROW => {
                COLUMN
            }
            // Only a direct child can borrow this owner's border mask.
            Shape::Image => IMAGE,
            _ => OTHER,
        } | (children & VIDEO)
            | if world { WORLD } else { 0 }
            | if shape == Shape::Video { VIDEO } else { 0 };
    }
}
impl Subtree {
    pub(in crate::tree) fn window_draw_demand(
        self,
        height: Option<f32>,
        scale: f32,
    ) -> Option<DrawDemand> {
        if !self.prices_draw_window() {
            return None;
        }
        let rows = self
            .window_rows(height, scale, self.draw_outset(scale))
            .saturating_add(1)
            .min(self.direct); // include both touching endpoints
        let records = rows
            .saturating_mul(self.draw.max_nodes as usize)
            .min(self.count - 1);
        // Split row: background and child call. Each text: background, glyph
        // command, underline and strike. No image, group, mask or local plane.
        let commands = 4 * records;
        let glyphs = rows
            .saturating_mul(self.draw.max_glyphs as usize)
            .min(self.draw.glyphs as usize);
        // Each selected row can need a whole midpoint path even if its
        // neighbours are culled; descendant orders have <= one node per child.
        let depth = self.direct.ilog2() as usize + 1;
        let nodes = self.direct.min(rows.saturating_mul(depth)) + records + 2;
        Some(DrawDemand {
            records,
            saved: Streams {
                commands,
                ids: glyphs,
                positions: glyphs,
            },
            nodes,
            intervals: [1, rows.div_ceil(2)],
            compiler: Streams {
                commands: 4,
                ids: self.draw.max_glyphs as usize,
                positions: self.draw.max_glyphs as usize,
            },
        })
    }
    pub(in crate::tree) fn prices_draw_window(self) -> bool {
        // A policy switch only. The proof uses the heaviest reachable rows,
        // not these bytes or a first-frame utilization ratio.
        self.draw.kind & !WORLD == COLUMN
            && self.bounded_hit_column()
            && self.count * size_of::<Local>() > 64 * 1024
    }
    pub(in crate::tree::paint) fn draw_outset(self, scale: f32) -> f64 {
        // Row clips every ordinary text/fill primitive. No media bleed,
        // shadow, transformed plane or escaping attachment. Allow snapped
        // device edges plus outward rounding when moving to/from row space.
        self.pitches(scale).map_or(0., |(_, _, err)| 2. + 4. * err)
    }
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::tree) struct Streams {
    pub commands: usize,
    pub ids: usize,
    // Selection and rule bands emit points without a corresponding glyph ID.
    pub positions: usize,
}
impl Streams {
    fn grow(self, need: Self, f: impl Fn(usize, usize) -> usize) -> Self {
        Self {
            commands: f(self.commands, need.commands),
            ids: f(self.ids, need.ids),
            positions: f(self.positions, need.positions),
        }
    }
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::tree) struct DrawDemand {
    pub records: usize,
    pub saved: Streams,
    pub nodes: usize,
    pub intervals: [usize; 2], // programs, total run endpoints (pairs)
    pub compiler: Streams,     // one local shell
}
impl DrawDemand {
    pub(in crate::tree) fn full(sites: Sites, hits: HitDemand, d: [usize; 8]) -> Self {
        let n = sites.owners;
        let sides = 1 + usize::from(hits.ordinals != 0);
        let compiler = Streams {
            commands: d[0],
            ids: d[1],
            positions: d[2],
        };
        Self {
            records: n,
            saved: Streams {
                commands: d[0] + n,
                ..compiler
            },
            nodes: n + hits.ordinals + 2,
            intervals: [sides * sites.ports, sides * n],
            compiler,
        }
    }
    pub(in crate::tree) fn grow(self, need: Self, b: Budget) -> Self {
        let f = |a, n| if n > a { b.capacity(n) } else { a };
        Self {
            records: f(self.records, need.records),
            saved: self.saved.grow(need.saved, f),
            nodes: f(self.nodes, need.nodes),
            intervals: std::array::from_fn(|i| f(self.intervals[i], need.intervals[i])),
            compiler: self.compiler.grow(need.compiler, f),
        }
    }
}
