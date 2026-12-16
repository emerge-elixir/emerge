//! Final declaration topology and a conservative port aperture. Both ingress
//! paths fold the same proof; layout rechecks it on the consuming display.
use super::*;

// Count both seek probes and candidate inspections, not just emitted leaves.
#[cfg(test)]
std::thread_local! { pub(in crate::tree) static ROW_HIT_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
// Each count is bounded by the validated wire node count (<= 1M).
pub(in crate::tree) struct HitTopology {
    // Integer authored heights; zero is unproved. Keep children's reduction
    // separate from own extent: attrs-only edits reuse the former.
    extent: u16,
    smallest: u16,
    largest: u16,
    column: bool,
    descendants: u32,
    branches: u32,
    largest_child: u32,
    own: bool,
    mouse: u8,
    child_mouse: u8,
    direct_port: bool,
    complex_children: bool,
    complex: bool,
}
impl HitTopology {
    pub(in crate::tree) fn mouse_mask(self) -> u32 {
        Actions::mouse_mask(self.mouse)
    }
    pub(super) fn hover_children(self) -> bool {
        Actions::mouse_mask(self.child_mouse) & Actions::HOVER_PATH != 0
    }
    #[cfg(any(test, feature = "bench-diagnostics"))]
    fn scratch_bound_bytes(&self) -> usize {
        // Only used to bound hit compiler scratch. Omit row pitches and all
        // topology predicates shared with windowed drawing admission.
        size_of_val(&self.largest_child)
    }
    fn sites(self) -> u32 {
        self.descendants + u32::from(self.own)
    }
    pub(in crate::tree) fn child(&mut self, slot: Option<Slot>, child: Self) {
        let sites = child.sites() + u32::from(!child.own && slot.is_some_and(Slot::escapes));
        let h = child.extent;
        self.smallest = if self.largest == 0 {
            h
        } else {
            self.smallest.min(h)
        };
        self.largest = self.largest.max(h.max(1)); // also marks a seen, unproved child
        self.child_mouse |= child.mouse;
        self.complex_children |= child.complex;
        self.descendants += sites;
        self.branches += child.branches + u32::from(child.descendants != 0);
        self.largest_child = self.largest_child.max(sites);
    }
    pub(in crate::tree) fn owner(&mut self, shape: Shape, a: &Attrs, enter: bool) {
        let plain = !enter
            && !a.animation.has_exit()
            && !a.animation.sampled()
            && !a.states.any()
            && a.layout_scale.is_none()
            && !a.transforms.plane()
            && a.rotation == rotation::Rotation::default()
            && a.offset == [0.; 2];
        let fixed = match a.sizing.height {
            Length::Px(px) if px >= 1. && px <= f64::from(u16::MAX) && px.fract() == 0. => {
                px as u16
            }
            _ => 0,
        };
        self.extent = if plain
            && matches!(shape, Shape::Row | Shape::Column | Shape::El | Shape::Empty)
            && a.align[1].unwrap_or_default() == Alignment::Start
        {
            fixed
        } else {
            0
        };
        self.column = plain
            && shape == Shape::Column
            && a.scroll.enabled[1]
            && !a.material()
            && a.sizing.padding == [0.; 4]
            && a.sizing.spacing[1] == 0.
            && !a.space_evenly;
        // Ports, prose and escaping edges can emit even without actions.
        self.mouse = self.child_mouse | a.actions.mouse_bits();
        self.own = a.actions.any() || a.scroll.tracked() || shape == Shape::Paragraph;
        self.complex = enter
            || a.animation.has_exit()
            || self.complex_children
            || a.animation.sampled()
            || a.states.any()
            || a.transforms.plane()
            || a.material()
            || shape.has_prose_sites()
            || a.scroll.tracked();
        self.direct_port = a.scroll.port() && matches!(shape, Shape::Row | Shape::Column);
    }
}
impl Subtree {
    pub(in crate::tree) fn hover_links(self, tracked: usize) -> usize {
        if self.hit.mouse_mask() & Actions::STYLE_OVER != 0 {
            self.hit.sites() as usize
        } else {
            tracked
        }
    }
    pub(in crate::tree) fn affects_navigation(self, styled: bool) -> bool {
        self.indexed() || styled && self.hit.sites() != 0
    }
    pub(in crate::tree) fn indexed(self) -> bool {
        !self.stops.is_empty() || self.hit.mouse_mask() & Actions::HOVER_PATH != 0
    }
    // The packed stop count summarizes actions.focusable() (focus/blur/press)
    // for navigation and its admission. Even a click-only mount reserves
    // the field. Do not charge the surrounding shared topology to input.
    #[cfg(any(test, feature = "bench-diagnostics"))]
    pub(in crate::tree) fn listener_summary_bytes(&self) -> usize {
        self.hit.scratch_bound_bytes()
            + size_of_val(&self.stops)
            + size_of_val(&self.hit.mouse)
            + size_of_val(&self.hit.child_mouse)
    }
    // A hit-side Owner binding is published only for nonzero counts. Its
    // entire body is passive unless it contains a target, a port, a prose
    // owner or an escaping edge. sites() includes all four; branches counts
    // non-root ancestors with such descendants. Overlap is conservative.
    pub(in crate::tree) fn hit_program_owners(self) -> usize {
        let h = self.hit;
        self.count
            .min(h.sites() as usize + h.branches as usize + usize::from(h.descendants != 0))
    }
    pub(super) fn has_row_targets(self) -> bool {
        self.hit.descendants != 0
    }
    pub(in crate::tree) fn bounded_hit_column(self) -> bool {
        self.packed_hit_window() && self.hit.column && self.hit.smallest > 0
    }
    pub(super) fn set_pitch_bounds(&mut self, min: u16, max: u16) {
        self.hit.smallest = min;
        self.hit.largest = max;
    }
    pub(super) fn pitches(self, scale: f32) -> Option<(f64, f64, f64)> {
        if !self.bounded_hit_column() || self.hit.largest == 0 || scale < f32::EPSILON {
            return None;
        }
        let device = |h: u16| f64::from(scale::pixels(h.into(), scale));
        let (p, b) = (device(self.hit.smallest), device(self.hit.largest));
        // At <=1M additions, (1+eps)^n < 2. Bound a full ulp per
        // advance and reject a cursor that might saturate.
        let cursor = 2. * self.direct as f64 * b;
        let err = cursor * f64::from(f32::EPSILON);
        (cursor < f64::from(f32::MAX) && err < p).then_some((p, b, err))
    }
    // Query only settled row starts, never previously emitted listeners. Use
    // the largest body, not the average pitch. Actual point/capture tests
    // still use each member's exact rectangle.
    pub(in crate::tree::paint) fn member_interval(
        self,
        l: &Layers,
        kids: &[Key],
        clip: Rect,
        shift: f32,
        scale: f32,
    ) -> std::ops::Range<usize> {
        if self.hit.largest == 0 {
            return 0..kids.len();
        }
        if l.parts.compact() {
            // Fixed authored heights and monotone settled starts. Even when
            // cursor precision spoils the pitch-based *capacity* proof, an
            // upper bound on one row's bottom is monotone in its start.
            if clip.width <= 0. || clip.height <= 0. {
                return 0..0;
            }
            let height = scale::pixels(self.hit.largest.into(), scale);
            let start = |k: Key| {
                #[cfg(test)]
                ROW_HIT_READS.set(ROW_HIT_READS.get() + 1);
                l.paint[k].frame.y + shift
            };
            let first = kids.partition_point(|&k| start(k) + height <= clip.y);
            let end = kids.partition_point(|&k| start(k) < clip.y + clip.height);
            first..end.max(first)
        } else {
            self.aperture_interval(l, kids, clip, shift, scale, 0.)
        }
    }
    pub(super) fn aperture_interval(
        self,
        l: &Layers,
        kids: &[Key],
        clip: Rect,
        shift: f32,
        scale: f32,
        outset: f64,
    ) -> std::ops::Range<usize> {
        let Some((_, b, _)) = self.pitches(scale) else {
            return 0..kids.len();
        };
        if clip.height <= 0. || clip.width <= 0. {
            return 0..0;
        }
        let start = |k: Key| l.paint[k].frame.y + shift;
        let lo = kids.partition_point(|&k| clip.y - start(k) > b as f32 + outset as f32);
        let hi = kids.partition_point(|&k| start(k) <= clip.y + clip.height + outset as f32);
        lo..hi
    }
    // Every visible row has positive, ordinary, fixed height in a single
    // start-aligned column. An authored root cap needs no display on upload.
    // A real display aperture also bounds the port even for Fill or Auto.
    pub(in crate::tree) fn window_members(self, display_height: Option<f32>, scale: f32) -> usize {
        (self.hit.descendants as usize).min(self.window_rows(display_height, scale, 0.))
    }
    pub(super) fn window_rows(self, display_height: Option<f32>, scale: f32, outset: f64) -> usize {
        let h = self.hit;
        let all = self.direct;
        let Some((p, b, err)) = self.pitches(scale) else {
            return all;
        };
        let device = |x: u16| f64::from(scale::pixels(f64::from(x), scale));
        let height = display_height
            .map(f64::from)
            .unwrap_or(f64::INFINITY)
            .min(if h.extent != 0 {
                device(h.extent)
            } else {
                f64::INFINITY
            });
        // Round outward for translated edges, including inclusive containment.
        all.min(((height + b + 2. * outset + 4. * err) / (p - err)).ceil() as usize)
    }
    // Only the root port's flat shell can be scoped. Its ordinary row programs
    // have at most one Listener on the row itself; no actions in descendants.
    pub(in crate::tree::paint) fn packed_hit_window(self) -> bool {
        self.hit.direct_port
            && self.mounts == 0
            && !self.hit.complex_children
            && self.hit.branches == 0
    }
}
#[derive(Clone, Copy, Default)]
pub(in crate::tree) struct HitDemand {
    pub flat: usize,
    pub scratch: usize,
    pub frozen: usize,
    pub ordinals: usize,
    pub members: usize,
}
impl HitDemand {
    pub(in crate::tree) fn new(
        t: Subtree,
        sites: Sites,
        words: usize,
        exhaustive: bool,
        height: Option<f32>,
        scale: f32,
    ) -> Self {
        let h = t.hit;
        let inline = 2 * words; // wrapper and source can both listen on every line
        let body = if sites.ports != 0 && sites.instances != 0 {
            sites.owners // banded Owner calls can replace listener-free ancestors
        } else {
            h.sites() as usize
        };
        let full = body + inline + 2 * sites.ports + sites.markers();
        if sites.ports == 0 {
            return Self {
                flat: full,
                ..Self::default()
            };
        }
        // A sole, nondelegated root port with no Nearby edges cannot be
        // banded. Project prepares its window before the shell is packed.
        // The exhaustive reference intentionally inlines the entire body.
        let shell = !exhaustive && h.direct_port && sites.ports == 1 && t.mounts == 0;
        // All content targets are direct children and use the scalar inline
        // form. Passive descendants cannot emit a hit-side child call.
        let scalar = shell && t.packed_hit_window();
        Self {
            ordinals: if scalar { 0 } else { sites.owners },
            members: if scalar {
                t.window_members(height, scale)
            } else {
                0
            },
            flat: if shell { 4 } else { full }, // own + Port + Bars + Content
            scratch: if shell {
                h.largest_child as usize + inline + 1 // one partition's Children call
            } else {
                full + 1
            },
            // Every nonempty local body is owned once. Split ancestors can
            // add one Children call, even if they have no listener themselves.
            frozen: if scalar {
                0
            } else {
                full + h.branches as usize + usize::from(h.descendants != 0)
            },
        }
    }
    pub(in crate::tree) const fn bank_unit(readers: usize) -> usize {
        (readers + 1) * size_of::<Hit>()
    }
}
