//! Resource inputs at the most recently accepted site. No geometry, glyph run,
//! drawing, or callback is computed or installed by admission.
use super::{Attrs, Shape, text::Face};

// A label can present an inherited text width, then move to another scale.
// Bound the declaring scale, font/gap magnitude, and receiving scale on that
// path only. This bit also covers dormant interactive font/spacing variants.
// Other branches may continue to use any ordinarily admitted text metrics.
pub(super) const LABEL_METRIC_LIMIT: f64 = 65536.;
pub(super) fn pixels(authored: f64, factor: f32) -> f32 {
    (authored * f64::from(factor)) as f32
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Inputs {
    pub face: Face,
    pub scale: f32,
    // Descendants inherit a declaration's device size, not a resolved fallback.
    declared_size: Option<f32>,
    wide_label_path: bool,
}
impl Attrs {
    pub(super) fn wide_label_metrics(&self) -> bool {
        self.states.wide_metrics
            || self
                .font_size
                .into_iter()
                .chain(self.font_spacing.into_iter().flatten())
                .any(|n| !(0. ..=LABEL_METRIC_LIMIT).contains(&n))
    }
}
impl Inputs {
    pub fn display(scale: f32) -> Self {
        Self {
            scale,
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
            wide_label_path: self.wide_label_path
                || a.wide_label_metrics()
                || !(1. / 65536. ..=65536.).contains(&scale),
            declared_size: a.font_size.map(|s| pixels(s, scale)).or(self.declared_size),
            scale,
        }
    }
    pub fn child(self, a: &Attrs, shape: Shape, nested: bool) -> Result<Self, String> {
        let local = a.layout_scale.unwrap_or(1.);
        // Main's flat root path multiplies the wire f64 before narrowing. Its
        // nested path composes f32 factors and floors each edge at EPSILON.
        let scale = if nested {
            (self.scale * local as f32).max(f32::EPSILON)
        } else {
            pixels(local, self.scale)
        };
        if !scale.is_finite() || scale <= 0. {
            return Err("layout scale exceeds device range".into());
        }
        let next = self.font(a, scale);
        if a.motion_effect == super::MotionEffect::ContentWidth && next.wide_label_path {
            return Err("content label metric or scale exceeds source envelope".into());
        }
        if (a.font_size.is_some() || shape.uses_glyphs()) && !next.font_size().is_finite() {
            return Err("font size exceeds device range".into());
        }
        let b = a.sizing;
        if !std::iter::once(a.largest_length_px)
            .chain(b.padding)
            .chain(b.spacing)
            .chain(a.offset)
            .chain(a.decor.radius)
            .chain(a.decor.border)
            .chain([a.decor.max_shadow])
            .all(|v| pixels(v, scale).is_finite())
        {
            return Err("scaled length exceeds device range".into());
        }
        Ok(next)
    }
}
