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
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Inputs {
    pub face: Face,
    pub scale: f32,
    // Descendants inherit a declaration's device size, not a resolved fallback.
    declared_size: Option<f32>,
    wide_label_path: bool,
    height_site: HeightSite,
    // Low bits: independent cross/unary offers passed to direct children.
    // Bits 2–3: distributing pool. Bits 4–5: independent *linear cross*
    // offer (not an El unary offer). Clear all six at a Nearby edge.
    offers: u8,
}
impl Attrs {
    pub(super) fn card_basis(&self, subtree: &super::Subtree) -> Option<f32> {
        (self.motion_effect == MotionEffect::ScaleTurn && subtree.height >= 2)
            .then(|| f32::from_bits(self.shape_at[2]))
    }
    pub(super) fn wide_label_metrics(&self) -> bool {
        self.animation.0 & super::AnimationDecl::WIDE_GAP != 0
            || self.states.wide_metrics
            || self
                .font_size
                .into_iter()
                .chain(self.font_spacing.into_iter().flatten())
                .any(|n| !(0. ..=LABEL_METRIC_LIMIT).contains(&n))
    }
}
fn factor(parent: f32, local: f64, nested: bool) -> f32 {
    if nested {
        (parent * local as f32).max(f32::EPSILON)
    } else {
        pixels(local, parent)
    }
}
impl super::Elements {
    pub(super) fn layout_scale(&self, k: super::Key) -> f32 {
        let m = &self.slots[k];
        if !m.stats.own.samples_scale() || self.attrs.version.is_none() {
            return m.admitted.scale;
        }
        // A leaf samples its layout scale; a label card keeps its first-key
        // domain and projects the relative zoom. Both have an ordinary parent.
        let parent = m.parent.map(|p| self.slots[p].admitted.scale);
        factor(
            parent.unwrap_or(m.admitted.scale),
            self.attrs[k].layout_scale.unwrap(),
            parent.is_some(),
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
    pub fn display(scale: f32) -> Self {
        Self {
            scale,
            offers: 3,
            ..Self::default()
        }
    }
    pub fn font_size(self) -> f32 {
        self.declared_size
            .unwrap_or_else(|| pixels(16., self.scale))
    }
    pub fn font(self, a: &Attrs, scale: f32) -> Self {
        Self {
            face: Face {
                family: a.family.unwrap_or(self.face.family),
                weight: a.weight.unwrap_or(self.face.weight),
                italic: a.italic.unwrap_or(self.face.italic),
            },
            height_site: self.height_site,
            offers: self.offers,
            wide_label_path: self.wide_label_path
                || a.wide_label_metrics()
                || !(1. / 65536. ..=65536.).contains(&scale),
            declared_size: a.font_size.map(|s| pixels(s, scale)).or(self.declared_size),
            scale,
        }
    }
    pub fn ordinary(mut self, yes: bool) -> Self {
        if !yes {
            self.offers = 0;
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
        let local = a
            .card_basis(subtree)
            .map(f64::from)
            .or(a.layout_scale)
            .unwrap_or(1.);
        // Main's flat root path multiplies the wire f64 before narrowing. Its
        // nested path composes f32 factors and floors each edge at EPSILON.
        let scale = factor(self.scale, local, nested);
        if !scale.is_finite() || scale <= 0. {
            return Err("layout scale exceeds device range".into());
        }
        let mut next = self.font(a, scale);
        let viewport = a.motion_effect.viewport_axis();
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
        if (a.font_size.is_some() || shape.uses_glyphs()) && !next.font_size().is_finite() {
            return Err("font size exceeds device range".into());
        }
        let upper = if a.animation.0 & super::AnimationDecl::SCALE != 0 {
            let [lo, hi] = [1, 3]
                .map(|i| factor(self.scale, f64::from(f32::from_bits(a.shape_at[i])), nested));
            if lo <= 0. || !hi.is_finite() {
                return Err("animated layout scale exceeds device range".into());
            }
            hi.max(scale)
        } else {
            scale
        };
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
