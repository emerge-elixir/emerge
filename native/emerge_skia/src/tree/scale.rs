//! Resource inputs at the most recently accepted site. No geometry, glyph run,
//! drawing, or callback is computed or installed by admission.
use super::{Attrs, Length, MotionEffect, Rotation, Shape, text::Face};

// A label can present an inherited text width, then move to another scale.
// Bound the declaring scale, font/gap magnitude, and receiving scale on that
// path only. This bit also covers dormant interactive font/spacing variants.
// Other branches may continue to use any ordinarily admitted text metrics.
pub(super) const LABEL_METRIC_LIMIT: f64 = 65536.;
pub(super) fn pixels(authored: f64, factor: f32) -> f32 {
    (authored * f64::from(factor)) as f32
}
// Two independently inherited gaps per step, including unacknowledged
// edits up to the u16 limit, with headroom for f32 summation rounding.
pub(super) fn pen_extent(gap: f64) -> f64 {
    gap.abs() * (4. * u16::MAX as f64)
}
// A definite-height host isolates the Column's vertical reflow from any
// width calculation above the host. Carry this through ordinary admission so
// changing an ancestor of a closed accordion revalidates the site too.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum HeightSite {
    #[default]
    Root,
    FixedHost,
    Column,
    Other,
}
// An undeclared size defaults to 16 at each glyph site, not at the
// ancestor that starts an exit. Only that first segment needs both terms.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum FontSize {
    #[default]
    Inherit,
    Px(f64),
    FromDefault {
        px: f64,
        remaining: f32,
    },
}
impl FontSize {
    pub fn local(self) -> Option<f64> {
        match self {
            Self::Inherit => None,
            Self::Px(px) | Self::FromDefault { px, .. } => Some(px),
        }
    }
    fn resolve(self, parent: ResolvedSize, scale: f32) -> ResolvedSize {
        match self {
            Self::Inherit => parent,
            Self::Px(px) => ResolvedSize {
                device: pixels(px, scale),
                fallback: 0.,
            },
            Self::FromDefault { px, remaining } => ResolvedSize {
                device: pixels(px, scale),
                fallback: remaining,
            },
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ResolvedSize {
    device: f32,
    fallback: f32,
}
impl ResolvedSize {
    fn at(self, scale: f32) -> f32 {
        self.device + self.fallback * scale
    }
    pub fn freeze(self, scale: f32) -> FontSize {
        let px = f64::from(self.device) / f64::from(scale);
        if self.fallback == 0. {
            FontSize::Px(px)
        } else {
            FontSize::FromDefault {
                px,
                remaining: self.fallback,
            }
        }
    }
}
impl Default for ResolvedSize {
    fn default() -> Self {
        Self {
            device: 0.,
            fallback: 16.,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Inputs {
    pub face: Face,
    pub scale: f32,
    // Nonzero beneath a sampled scale or font size. Propagated by admission,
    // including across sparse edits and display rebases, never used for layout.
    pub upper_scale: f32,
    // Descendants inherit a declaration's device size, not a resolved fallback.
    pub size: ResolvedSize,
    wide_label_path: bool,
    height_site: HeightSite,
    // Low bits: independent cross/unary offers passed to direct children.
    // Bits 2–3: distributing pool. Bits 4–5: independent *linear cross*
    // offer (not an El unary offer). Clear all six at a Nearby edge.
    offers: u8,
    // Unlike a regular allocation clock, a turning exit only reads a
    // definite cross offer. Preserve the installed site's proof at a cut.
    turn_offers: u8,
    pub cross_turn_site: bool,
}
impl Attrs {
    pub(super) fn wide_label_metrics(&self) -> bool {
        self.animation.0 & super::AnimationDecl::WIDE_GAP != 0
            || self.states.wide_metrics
            || self
                .font_size
                .local()
                .into_iter()
                .chain(self.font_spacing.into_iter().flatten())
                .any(|n| !(0. ..=LABEL_METRIC_LIMIT).contains(&n))
    }
}
// The wire prohibits zero. Keep ordinary layout's optional positive f64 in
// one word, leaving the curve envelope independent of widget payload offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Factor(std::num::NonZeroU64);
impl Factor {
    pub fn from_positive(value: f64) -> Self {
        debug_assert!(value.is_finite() && value > 0.);
        Self(std::num::NonZeroU64::new(value.to_bits()).expect("validated positive layout scale"))
    }
    pub(super) fn value(self) -> f64 {
        f64::from_bits(self.0.get())
    }
}
pub(super) fn animated_range([lo, hi]: [f64; 2]) -> [f32; 2] {
    let (l, h) = (lo as f32, hi as f32);
    [
        if f64::from(l) > lo { l.next_down() } else { l },
        if f64::from(h) < hi { h.next_up() } else { h },
    ]
}
fn factor(parent: f32, local: f64, nested: bool) -> f32 {
    if nested {
        (parent * local as f32).max(f32::EPSILON)
    } else {
        pixels(local, parent)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FixedMetrics(u8);
impl FixedMetrics {
    pub fn new(fixed: [bool; 3]) -> Self {
        Self(
            fixed
                .into_iter()
                .enumerate()
                .fold(0, |mask, (i, yes)| mask | (u8::from(yes) << i)),
        )
    }
    pub fn has(self, i: usize) -> bool {
        self.0 & (1 << i) != 0
    }
}
impl Attrs {
    // Inherited size, letter and word spacing are frozen in installed root
    // units. Compose their original factor, not a ratio of two authored
    // factors: either device scale may have hit the nested EPSILON floor.
    pub(super) fn metric_scale(&self, i: usize, local: f32, parent: impl FnOnce() -> f32) -> f32 {
        if self.motion_effect.fixed_metrics().has(i) {
            factor(parent(), f64::from(self.motion_scale_range[0]), true)
        } else {
            local
        }
    }
}
impl super::Elements {
    pub(super) fn layout_scale(&self, k: super::Key) -> f32 {
        let m = &self.slots[k];
        if m.admitted.upper_scale == 0. || self.attrs.version.is_none() {
            return m.admitted.scale;
        }
        let (display, nested) = self.sample_domain;
        let parent = m.parent.map_or(display, |p| self.layout_scale(p));
        factor(
            parent,
            self.attrs[k].layout_scale.map_or(1., Factor::value),
            nested,
        )
    }
    pub(super) fn layout_inputs(&self, k: super::Key) -> Inputs {
        Inputs {
            scale: self.layout_scale(k),
            ..self.slots[k].admitted
        }
    }
}
impl Inputs {
    const LINEAR: u8 = 4;
    pub fn display(scale: f32) -> Self {
        Self {
            scale,
            offers: 3,
            turn_offers: 3,
            ..Self::default()
        }
    }
    pub(super) fn same_layout_inputs(self, other: Self) -> bool {
        Self {
            size: other.size,
            face: other.face,
            ..self
        } == other
    }
    pub fn font_size(self) -> f32 {
        self.size.at(self.scale)
    }
    pub(super) fn with_inherited_font(self, parent: Self, a: &Attrs) -> Self {
        let font = parent.font(a, self.scale);
        Self {
            face: font.face,
            size: font.size,
            ..self
        }
    }
    pub fn font(self, a: &Attrs, scale: f32) -> Self {
        Self {
            face: Face {
                family: a.family.unwrap_or(self.face.family),
                weight: a.weight.unwrap_or(self.face.weight),
                italic: a.italic.unwrap_or(self.face.italic),
            },
            upper_scale: self.upper_scale,
            height_site: self.height_site,
            offers: self.offers,
            turn_offers: self.turn_offers,
            cross_turn_site: self.cross_turn_site,
            wide_label_path: self.wide_label_path
                || a.wide_label_metrics()
                || !(1. / 65536. ..=65536.).contains(&scale),
            size: a
                .font_size
                .resolve(self.size, a.metric_scale(0, scale, || self.scale)),
            scale,
        }
    }
    pub fn ordinary(mut self, yes: bool) -> Self {
        if !yes {
            self.offers = 0;
            self.turn_offers = 0;
            self.height_site = HeightSite::Other;
        }
        self
    }
    pub fn child(
        self,
        a: &Attrs,
        shape: Shape,
        nested: bool,
        subtree: &super::Subtree,
    ) -> Result<Self, String> {
        let local = a.layout_scale.map_or(1., Factor::value);
        // Main's flat root path multiplies the wire f64 before narrowing. Its
        // nested path composes f32 factors and floors each edge at EPSILON.
        let scale = factor(self.scale, local, nested);
        if !scale.is_finite() || scale <= 0. {
            return Err("layout scale exceeds device range".into());
        }
        let mut next = self.font(a, scale);
        let fill = a.transforms.turn_fill();
        next.cross_turn_site = fill.is_some_and(|i| {
            self.turn_offers & Self::LINEAR != 0 && self.turn_offers & (1 << i) != 0
        });
        if fill.is_some() && !next.cross_turn_site && a.needs_turn_basis() {
            return Err("layout rotation exit with fill requires an independent cross offer from a Row or Column".into());
        }
        // A fixed axis starts a new offer. Only a unary or cross fill can
        // pass an incoming one through; never infer it from a divided pool.
        let offered = |i: usize| match a.sizing.axis(i) {
            Length::Px(_) => 1 << i,
            Length::Fill | Length::Weighted(_) => self.turn_offers & (1 << i),
            _ => 0,
        };
        next.turn_offers = match shape {
            Shape::Row => Self::LINEAR | offered(1),
            Shape::Column => Self::LINEAR | offered(0),
            Shape::El => offered(0) | offered(1),
            _ => 0,
        };
        let viewport = a.motion_effect.viewport_axis();
        if matches!(a.motion_effect, MotionEffect::BoxKeys(_))
            && (shape == Shape::El) == (self.height_site == HeightSite::Root)
        {
            return Err("a paired linear parent must own the viewport".into());
        }
        let cross = |axis| {
            self.offers & (16u8 << axis) != 0
                && (axis == 0 || a.align[1].is_none_or(|v| v == super::Alignment::Start))
        };
        if let MotionEffect::NaturalParent(i) = a.motion_effect
            && self.height_site != HeightSite::Root
            && !(a.shape_at[3] == 1
                && (subtree.unary_natural(usize::from(i)) || subtree.loop_children(usize::from(i)))
                && cross(usize::from(i)))
        {
            return Err("content parent keyframes need a linear viewport root or independently cross-offered ordinary loop leaves".into());
        }
        if viewport.is_some()
            && !a.weighted_parent()
            && self.height_site != HeightSite::Root
            && !viewport.is_some_and(cross)
        {
            return Err("length keys need the viewport or a definite ordinary cross offer".into());
        }
        if a.motion_effect.keyframe_axis().is_some_and(|axis| {
            let upward = a.loop_axis() == Some(axis) && self.offers & (64 << axis) != 0;
            !upward
                && self.offers & (4 << axis) == 0
                && !(a.loop_axis() == Some(axis) && cross(axis))
        }) {
            return Err(
                "regular length pool requires an independently offered linear main axis".into(),
            );
        }
        let plain = a.rotation == Rotation::default()
            && a.layout_scale.is_none()
            && !a.scroll.port()
            && !a.animation.sampled();
        let definite = [a.sizing.width, a.sizing.height]
            .into_iter()
            .enumerate()
            .fold(0u8, |mask, (i, l)| {
                let fixed = matches!(l,Length::Px(v) if v<=super::wire::CHANGE_WIDTH_LIMIT);
                let fill = plain && l == Length::Fill && self.offers & (1 << i) != 0;
                mask | (u8::from(fixed || fill || viewport == Some(i)) << i)
            });
        // A pool on the distributing axis does not confer an independent
        // offer on its participants. Only the unary/cross path passes one on.
        next.offers = match shape {
            _ if matches!(a.motion_effect, MotionEffect::NaturalParent(_)) => {
                if shape == Shape::Row { 64 } else { 128 }
            }
            Shape::Row | Shape::Column => {
                let main = if shape == Shape::Row { 1 } else { 2 };
                let cross = if plain { definite & !main } else { 0 };
                ((definite & main) << 2) | cross | (cross << 4)
            }
            Shape::Slider => 4, // rail widths are imposed in Flow, never divided
            Shape::WrappedRow if plain => (definite & 1) << 2,
            Shape::El if plain => definite,
            _ => 0,
        };
        let plain_width = matches!(a.sizing.width, Length::Fill | Length::Px(_))
            && a.rotation == Rotation::default()
            && !a.animation.sampled();
        // A fill/fill El at the viewport has a definite height before its
        // Column reflows. A nested fill El need not have that guarantee.
        let viewport_host = self.height_site == HeightSite::Root
            && plain
            && a.sizing.width == Length::Fill
            && a.sizing.height == Length::Fill;
        next.height_site = match shape {
            // The Row fixes both axes before allocating the parent Column's
            // width. The descendant reveal cannot feed either offer back.
            Shape::Row
                if plain
                    && matches!(a.sizing.width, Length::Px(_))
                    && matches!(a.sizing.height, Length::Px(_)) =>
            {
                HeightSite::FixedHost
            }
            Shape::El
                if viewport_host || plain_width && matches!(a.sizing.height, Length::Px(_)) =>
            {
                HeightSite::FixedHost
            }
            Shape::Column
                if plain_width
                    && matches!(self.height_site, HeightSite::Root | HeightSite::FixedHost)
                    && matches!(a.sizing.height, Length::Auto | Length::Content) =>
            {
                HeightSite::Column
            }
            _ => HeightSite::Other,
        };
        if a.motion_effect == MotionEffect::ContentHeight
            && (self.height_site != HeightSite::Column || next.wide_label_path)
        {
            return Err("content height change requires a bounded metric path and an independently sized accordion Column".into());
        }
        if a.motion_effect == MotionEffect::ContentWidth && next.wide_label_path {
            return Err("content label metric or scale exceeds source envelope".into());
        }
        if (matches!(a.font_size, FontSize::Px(_)) || shape.uses_glyphs())
            && !next.font_size().is_finite()
        {
            return Err("font size exceeds device range".into());
        }
        let parent_max = self.upper_scale.max(self.scale);
        let captured_scale = subtree.enter_geometry & super::Subtree::ENTER_SCALE != 0;
        let upper = if captured_scale || a.animation.0 & super::AnimationDecl::SCALE != 0 {
            // A later declaration may no longer contain the mounted table.
            let range = if captured_scale {
                [1. / 65536., 65536.]
            } else {
                a.motion_scale_range
            };
            let [lo, hi] = range.map(|v| factor(parent_max, f64::from(v), nested));
            if lo <= 0. || !hi.is_finite() {
                return Err("animated layout scale exceeds device range".into());
            }
            next.upper_scale = hi.max(scale);
            next.upper_scale
        } else if self.upper_scale > 0. || a.motion_effect.samples_font_size() {
            next.upper_scale = factor(parent_max, local, nested);
            next.upper_scale
        } else {
            scale
        };
        let size_upper = a.metric_scale(0, upper, || parent_max);
        if !upper.is_finite()
            || a.declared_font_sizes()
                .any(|v| !pixels(v, size_upper).is_finite())
            || (shape.uses_glyphs() && !next.size.at(upper).is_finite())
        {
            return Err("animated layout scale exceeds device range".into());
        }
        if let MotionEffect::Frozen { fixed_metrics, .. } = a.motion_effect {
            for (i, gap) in a.font_spacing.into_iter().enumerate() {
                if fixed_metrics.has(i + 1)
                    && let Some(v) = gap
                    && !pixels(pen_extent(v), a.metric_scale(i + 1, upper, || parent_max))
                        .is_finite()
                {
                    return Err("scaled length exceeds device range".into());
                }
            }
        }
        let b = a.sizing;
        if !std::iter::once(a.largest_length_px)
            .chain(b.padding)
            .chain(b.spacing)
            .chain(a.offset)
            .chain(a.decor.radius)
            .chain(a.decor.border)
            .chain([a.decor.max_shadow])
            .all(|v| pixels(v, upper).is_finite())
        {
            return Err("scaled length exceeds device range".into());
        }
        Ok(next)
    }
}
