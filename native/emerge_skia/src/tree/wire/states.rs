//! Counted decorative overrides; offsets always refer to the original block.
//! The writer validates every reachable combination before publishing any.
use super::*;
use std::sync::{Arc, OnceLock};

// Bits in the selected paint mask, in States::inks order.
pub(in crate::tree) const BACKGROUND: u8 = 1;
pub(in crate::tree) const FONT: u8 = 2;
pub(in crate::tree) const OPACITY: u8 = 4;
pub(in crate::tree) const BORDER: u8 = 8;

// Unstyled definitions pay one nullable pointer, never seven copies of Attrs.
#[derive(Clone, Debug, Default)]
pub(in crate::tree) struct Handle(Option<Arc<Info>>);
#[derive(Debug)]
struct Info {
    spec: States,
    grant: Option<storage::Grant>,
    variants: OnceLock<(Box<[Attrs]>, storage::Grant)>,
}
impl std::ops::Deref for Handle {
    type Target = States;
    fn deref(&self) -> &States {
        const EMPTY: States = States {
            at: [0; 3],
            padding_at: 0,
            layout_degrees: 0.,
            mask: 0,
            inks: [0; 4],
            lifecycle_ink: false,
            wide_metrics: false,
            pose: false,
            art: false,
            fonts: text::StyleFonts {
                faces: 0,
                sizes: [0; 3],
            },
            material: false,
            group: false,
            rules: false,
            bytes: 0,
        };
        self.0.as_ref().map_or(&EMPTY, |i| &i.spec)
    }
}
impl Handle {
    pub fn any(&self) -> bool {
        self.0.is_some()
    }
    pub(super) fn new(spec: States, quota: Option<&mut storage::Allowance>) -> Result<Self> {
        let grant = quota
            .map(|q| q.reserve(size_of::<Info>() + 64))
            .transpose()?;
        Ok(Self(Some(Arc::new(Info {
            spec,
            grant,
            variants: OnceLock::new(),
        }))))
    }
    pub(in crate::tree) fn metadata_credit(&self) -> usize {
        self.0
            .as_ref()
            .and_then(|i| i.grant.as_ref())
            .map_or(0, storage::Grant::bytes)
    }
    pub(in crate::tree) fn compile(
        &self,
        a: &Attrs,
        raw: &[u8],
        shape: Shape,
        backing: &mut storage::Grant,
        catalog: &text::Catalog,
    ) {
        if let Some(info) = &self.0 {
            let grant = backing.split(info.spec.credit());
            let mut variants = Vec::with_capacity(info.spec.count());
            variants.extend(
                info.spec
                    .variants(a, raw, shape, catalog)
                    .map(|v| v.expect("validated interaction style").0),
            );
            info.variants
                .set((variants.into_boxed_slice(), grant))
                .expect("fresh definition");
        }
    }
    pub(in crate::tree) fn get(&self, mask: u8) -> Option<&Attrs> {
        let info = self.0.as_ref()?;
        let i = info.spec.index(mask).checked_sub(1)?;
        Some(&info.variants.get().expect("compiled live style").0[i])
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::tree) struct States {
    at: [u32; 3],
    pub(super) padding_at: u32,
    // Rotation's unsigned layout coefficients cannot recover the signed turn
    // when an interaction replaces just the paint angle.
    pub(super) layout_degrees: f32,
    pub(in crate::tree) pose: bool,
    mask: u8,
    inks: [u8; 4],
    pub(in crate::tree) lifecycle_ink: bool,
    pub(in crate::tree) wide_metrics: bool,
    pub(in crate::tree) art: bool,
    pub(in crate::tree) fonts: text::StyleFonts,
    pub(in crate::tree) material: bool,
    pub(in crate::tree) group: bool,
    pub(in crate::tree) rules: bool,
    pub(in crate::tree) bytes: u32,
}
impl States {
    pub(in crate::tree) fn present(self) -> u8 {
        self.mask
    }
    pub(in crate::tree) fn any(self) -> bool {
        self.mask != 0
    }
    pub(in crate::tree) fn index(self, mask: u8) -> usize {
        let mut index = 0;
        let mut bit = 1;
        for i in 0..3 {
            if self.mask & (1 << i) != 0 {
                if mask & (1 << i) != 0 {
                    index |= bit;
                }
                bit <<= 1;
            }
        }
        index
    }
    fn count(self) -> usize {
        (1usize << self.mask.count_ones()) - 1
    }
    pub(in crate::tree) fn credit(self) -> usize {
        if self.any() {
            self.count() * size_of::<Attrs>() + 64
        } else {
            0
        }
    }
    pub(super) fn record(&mut self, tag: u8, raw: &[u8], r: &mut Reader) -> Result<()> {
        let i = match tag {
            46 => 0,
            59 => 1,
            _ => 2,
        };
        if self.at[i] != 0 {
            return Err("duplicate interaction state".into());
        }
        self.at[i] = (raw.len() - r.0.len()) as u32;
        let bytes = r.block()?;
        if bytes != [0, 0] {
            self.mask |= 1 << i;
        }
        Ok(())
    }
    pub(in crate::tree) fn ink_mask(self, selected: u8) -> u8 {
        if selected == 0 {
            return 0;
        }
        self.inks
            .into_iter()
            .enumerate()
            .fold(0, |mask, (i, owners)| {
                mask | (u8::from(owners & selected != 0) << i)
            })
    }
    pub(super) fn paint_channels(self, ink: bool, alpha: bool, border: bool) -> bool {
        let allowed = 1 | (u8::from(ink) << 1) | (u8::from(alpha) << 2) | (u8::from(border) << 3);
        self.ink_mask(self.present()) & !allowed == 0
    }
    pub(super) fn classify_ink(&mut self, raw: &[u8]) -> Result<bool> {
        for (i, at) in self.at.into_iter().enumerate().filter(|(_, at)| *at != 0) {
            let mut r = Reader(Reader(&raw[at as usize..]).block()?);
            for _ in 0..r.count()? {
                match r.byte()? {
                    12 if r.byte()? == 0 => self.inks[0] |= 1 << i,
                    35 => {
                        if !(0. ..=1.).contains(&r.signed()?) {
                            return Ok(false);
                        }
                        self.inks[2] |= 1 << i;
                        continue;
                    }
                    17 => self.inks[1] |= 1 << i,
                    15 => self.inks[3] |= 1 << i,
                    _ => return Ok(false),
                }
                if r.0.first() == Some(&3) {
                    return Ok(false);
                }
                r.color()?;
            }
            if !r.0.is_empty() {
                return Err("trailing interaction style bytes".into());
            }
        }
        Ok(true)
    }
    pub(super) fn turn(&self, paint: f32) -> f32 {
        (self.layout_degrees + paint) % 360.
    }
    pub(in crate::tree) fn variants(
        self,
        a: &Attrs,
        raw: &[u8],
        shape: Shape,
        catalog: &text::Catalog,
    ) -> impl Iterator<Item = Result<(Attrs, text::StyleFonts)>> {
        (1..8u8)
            .filter(move |m| m & !self.mask == 0)
            .map(move |mask| {
                let mut next = a.clone();
                next.states = Handle::default(); // compiled variants must not retain their own table
                let mut fonts = text::StyleFonts::default();
                for (i, at) in self.at.into_iter().enumerate() {
                    if mask & (1 << i) == 0 {
                        continue;
                    }
                    let mut r = Reader(Reader(&raw[at as usize..]).block()?);
                    let mut seen = 0u64;
                    for _ in 0..r.count()? {
                        let tag = r.byte()?;
                        if tag >= 64 || seen & (1u64 << tag) != 0 {
                            return Err("invalid or duplicate interaction style attribute".into());
                        }
                        seen |= 1u64 << tag;
                        match tag {
                            12 => {
                                next.backdrop = Default::default();
                                next.background = None;
                                next.decor.background_gradient = Default::default();
                                r.background(&mut next, raw, shape)?;
                                if a.file_exit() {
                                    next.bind_exit_file(raw, a.backdrop, a.backdrop_fit)?;
                                }
                            }
                            63 if shape == Shape::Image && next.svg_expected => {
                                (next.svg_color, next.svg_gradient) = r.ink(raw)?
                            }
                            63 => {
                                return Err(
                                    "Svg.color/1 requires svg/2 in interaction styles".into()
                                );
                            }
                            16 | 18..=20 => {
                                r.font_attr(tag, &mut next, catalog)?;
                                if tag == 16 {
                                    fonts.sizes[i] = next.font_size.unwrap().to_bits() + 1;
                                } else {
                                    fonts.faces |= match tag {
                                        18 => next.family.unwrap().bit(),
                                        19 => next.weight.unwrap().bit(),
                                        20 => text::Face::slant_bit(next.italic.unwrap()),
                                        _ => unreachable!(),
                                    };
                                }
                            }
                            30 => next.text_align = Some(r.alignment("text alignment")?),
                            13..=15 | 17 | 31..=35 | 47..=52 => {
                                r.decorative(tag, raw, shape, &mut next, Some(&self))?
                            }
                            _ => {
                                return Err(format!(
                                    "unsupported interaction style attribute {tag}"
                                ));
                            }
                        }
                    }
                    if !r.0.is_empty() {
                        return Err("trailing interaction style bytes".into());
                    }
                }
                let padding = if self.padding_at == 0 {
                    [0.; 4]
                } else {
                    Reader(&raw[self.padding_at as usize..]).padding()?
                };
                next.sizing.padding = std::array::from_fn(|i| padding[i] + next.decor.border[i]);
                Ok((next, fonts))
            })
    }
}
impl Reader<'_> {
    pub(super) fn decorative(
        &mut self,
        tag: u8,
        raw: &[u8],
        shape: Shape,
        a: &mut Attrs,
        state: Option<&States>,
    ) -> Result<()> {
        match tag {
            13 => {
                a.decor.radius = self.quad()?;
                a.image_host_clip = true;
            }
            14 => {
                a.decor.border = self.quad()?;
                a.image_host_clip = true;
            }
            15 => (a.decor.border_color, a.decor.border_gradient) = self.ink(raw)?,
            49 | 50 => {
                let slot = &mut a.font_spacing[(tag - 49) as usize];
                if state.is_none() && slot.is_some() {
                    return Err("duplicate font spacing".into());
                }
                *slot = Some(self.signed()?);
            }
            51 => {
                a.decor.style = self.byte()?;
                if a.decor.style > 2 {
                    return Err("invalid border style".into());
                }
            }
            52 => (a.decor.shadows, a.decor.max_shadow) = self.shadows(raw)?,
            33 => {
                let paint = self.signed()?;
                let turn = match state {
                    Some(s) if a.layout_turn => f64::from(s.turn((paint % 360.) as f32)),
                    _ => paint,
                };
                a.pose.set_angle(turn);
            }
            34 => {
                a.pose.zoom = self.signed()? as f32;
                if !a.pose.zoom.is_finite() {
                    return Err(if shape == Shape::Image {
                        "image paint scale exceeds device range"
                    } else {
                        "paint scale exceeds device range"
                    }
                    .into());
                }
            }
            35 => a.opacity = decoration::opacity(self.signed()?),
            31 => a.offset[0] = self.signed()?,
            32 => a.offset[1] = self.signed()?,
            47 => a.underline = Some(self.flag()?),
            48 => a.strike = Some(self.flag()?),
            17 => (a.color, a.font_gradient) = self.ink(raw)?,
            _ => unreachable!(),
        }
        Ok(())
    }
}
