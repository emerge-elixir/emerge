//! Fixed fields and borrowed ranges into one validated attribute block. A
//! prepared drawing copies variable inputs once per contributing owner.
use super::*;
// Bound replay scratch for animated gradients. Static gradients can still spill.
pub(super) const INLINE_STOPS: usize = 256;
pub(super) const CROSSFADE: u8 = 4;
pub(super) const TINT_COVERAGE: u8 = 5;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Bytes {
    pub start: u32,
    pub len: u32,
}
impl Bytes {
    // Private sample, not a byte offset. The swatch writer resolves it from
    // two pinned blocks, emitting at most two canonical ramps and a weight.
    const BACKGROUND: u32 = u32::MAX;
    const BORDER: u32 = u32::MAX - 1;
    const FONT: u32 = u32::MAX - 2;
    const SVG: u32 = u32::MAX - 3;
    const SHADOWS: u32 = u32::MAX - 4;
    pub fn exit_swatch(kind: wire::regular::Material, len: impl Into<u32>) -> Self {
        let start = match kind {
            wire::regular::Material::Background => Self::BACKGROUND,
            wire::regular::Material::Border => Self::BORDER,
            wire::regular::Material::Font => Self::FONT,
            wire::regular::Material::Svg => Self::SVG,
            wire::regular::Material::Shadows => Self::SHADOWS,
        };
        Self {
            start,
            len: len.into(),
        }
    }
    pub fn exit_kind(self) -> Option<wire::regular::Material> {
        match self.start {
            Self::BACKGROUND => Some(wire::regular::Material::Background),
            Self::BORDER => Some(wire::regular::Material::Border),
            Self::FONT => Some(wire::regular::Material::Font),
            Self::SVG => Some(wire::regular::Material::Svg),
            Self::SHADOWS => Some(wire::regular::Material::Shadows),
            _ => None,
        }
    }
    pub fn check_exit_stops(self, raw: &[u8]) -> Result<usize, String> {
        // A regular color-to-gradient table can reference a solid first key.
        let [3, rest @ ..] = self.get(raw) else {
            return Ok(0);
        };
        let stops = wire::Reader(rest).long()?;
        if stops > INLINE_STOPS {
            return Err("exit gradient exceeds 256 stops".into());
        }
        Ok(stops)
    }
    pub fn of(raw: &[u8], part: &[u8]) -> Self {
        Self {
            start: wire::range(raw, part).start as u32,
            len: part.len() as u32,
        }
    }
    pub fn get(self, raw: &[u8]) -> &[u8] {
        &raw[self.start as usize..self.start as usize + self.len as usize]
    }
    pub fn differs(self, raw: &[u8], other: Self, next: &[u8]) -> bool {
        self.exit_kind().is_some()
            || other.exit_kind().is_some()
            || self.get(raw) != other.get(next)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Decor {
    pub max_shadow: f64,
    pub radius: [f64; 4],
    pub border: [f64; 4],
    pub border_color: Option<u32>,
    // Keep authored padding separate from the combined inset, even if a
    // large width swallows a small pad. Both offsets fit beside border style.
    pub padding_at: u32,
    pub(super) outline: u32,
    pub border_gradient: Bytes,
    pub background_gradient: Bytes,
    pub shadows: Bytes,
}
impl Decor {
    const STYLE: u32 = 3;
    const SAMPLED_PAD: u32 = 4;
    const WIDTH_EXIT: u32 = 8;
    const PAD_EXIT: u32 = 16;
    const INSET_SHIFT: u32 = 5;
    pub fn style(&self) -> u8 {
        (self.outline & Self::STYLE) as u8
    }
    pub fn set_style(&mut self, style: u8) {
        self.outline = (self.outline & !Self::STYLE) | u32::from(style);
    }
    pub fn sampled_padding(&self) -> bool {
        self.outline & Self::SAMPLED_PAD != 0
    }
    pub fn set_sampled_padding(&mut self, sampled: bool) {
        self.outline =
            (self.outline & !Self::SAMPLED_PAD) | (u32::from(sampled) * Self::SAMPLED_PAD);
    }
    // A single animated inset needs the largest operand's offset so it can
    // be combined with a different installed peer at removal. When both
    // animate, the policy already bounds the sum at each key.
    pub fn set_inset_exit(&mut self, at: u32, padding: bool, width: bool) {
        const {
            assert!(wire::MAX_BYTES <= (u32::MAX >> Decor::INSET_SHIFT) as usize);
        }
        self.outline |= (at << Self::INSET_SHIFT)
            | (u32::from(padding) * Self::PAD_EXIT)
            | (u32::from(width) * Self::WIDTH_EXIT);
    }
    pub fn width_exit(&self) -> bool {
        self.outline & Self::WIDTH_EXIT != 0
    }
    pub fn padding_exit(&self) -> bool {
        self.outline & Self::PAD_EXIT != 0
    }
    pub fn exit_inset(&self, raw: &[u8]) -> f64 {
        let at = (self.outline >> Self::INSET_SHIFT) as usize;
        wire::Reader(&raw[at..]).number().expect("validated inset")
    }
    pub fn paint(self) -> Self {
        Self {
            padding_at: 0,
            outline: self.outline & Self::STYLE,
            ..self
        }
    }
    pub fn active(self) -> bool {
        // An exit-only extent reserves no visible decoration while mounted.
        Self {
            max_shadow: 0.,
            ..self.paint()
        } != Self::default()
    }
    pub fn differs(self, raw: &[u8], other: Self, next: &[u8]) -> bool {
        self.paint() != other.paint()
            || self.shadows.differs(raw, other.shadows, next)
            || self
                .border_gradient
                .differs(raw, other.border_gradient, next)
            || self
                .background_gradient
                .differs(raw, other.background_gradient, next)
    }
}
pub(super) fn opacity(value: f64) -> Option<u8> {
    let a = (value.clamp(0., 1.) as f32 * 255.).round() as u8;
    (a != 255).then_some(a)
}
impl Attrs {
    pub fn material(&self) -> bool {
        self.decor.active() || self.font_gradient.len != 0 || self.svg_gradient.len != 0
    }
    pub fn material_bytes(&self) -> usize {
        [
            self.font_gradient,
            self.svg_gradient,
            self.decor.shadows,
            self.decor.background_gradient,
            self.decor.border_gradient,
        ]
        .into_iter()
        .map(|s| s.len as usize)
        .sum::<usize>()
            + if self.motion_effect.material() {
                if matches!(self.motion_effect, MotionEffect::ChangeGroup(_, Some(_))) {
                    self.shape_at[0] as usize
                } else {
                    self.shape_at[2] as usize
                }
            } else {
                0
            }
    }
    pub fn priced_material(&self) -> bool {
        self.material()
            || self.states.material
            || self.animation.0 & super::AnimationDecl::BORDER != 0
    }
    pub fn priced_bytes(&self) -> usize {
        self.material_bytes().max(self.states.bytes as usize)
    }
    pub fn priced_rules(&self) -> bool {
        self.has_rules() || self.states.rules
    }
    pub fn priced_group(&self) -> bool {
        self.mixed_fill_axis().is_some()
            || matches!(self.motion_effect, MotionEffect::ChangeGroup(m, _) if m & super::motion::fields::Field::Alpha.bit()!=0)
            || matches!(
                self.motion_effect,
                MotionEffect::Alpha
                    | MotionEffect::PaintOnly(true)
                    | MotionEffect::PaintSize(_, super::PaintDemand::Alpha)
                    | MotionEffect::ChangeGroup(_, Some(super::PaintDemand::Alpha))
            )
            || self.opacity.is_some()
            || self.states.group
    }
    pub fn priced_pose(&self) -> bool {
        self.pose_declared || self.states.pose
    }
    pub fn declared_font_sizes(&self) -> impl Iterator<Item = f64> {
        self.font_size.into_iter().chain(self.states.fonts.sizes())
    }
    pub fn has_rules(&self) -> bool {
        self.underline == Some(true) || self.strike == Some(true)
    }
}
