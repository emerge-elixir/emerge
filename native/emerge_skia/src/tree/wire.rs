//! EMRG v11 message-local attribute tables. One replacement proof and commit for all declaration entry points.
use super::*;
mod batch;
mod length;
pub(super) mod media;
mod patch;
pub(crate) mod publisher;
pub(crate) mod stream;
mod upload;
#[derive(Default)]
pub(super) struct Scratch {
    patch: Option<batch::Batch>,
}
type Result<T> = std::result::Result<T, String>;
pub(super) const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAGIC: &[u8; 5] = b"EMRG\x0b";
const HEADER: usize = 29;

// Bound a full export after sparse edits, even if every occurrence needs
// a distinct definition (5 bytes of framing plus its raw attributes).
fn check_declarations(nodes: usize, raw: usize, mounts: usize, media: usize) -> Result<()> {
    if nodes > 1_000_000
        || media
            .saturating_add(HEADER + raw + (18 + 5) * nodes + 8 * nodes.saturating_sub(1) + mounts)
            > MAX_BYTES
    {
        return Err("patched declarations exceed storage limit".into());
    }
    Ok(())
}

// The record count is already bounded to one million; reject impossible
// table framing before reserving decoded definitions.
fn table_length(n: usize, records: usize, remaining: usize) -> Result<usize> {
    if n > records || 7 * n + 10 * records > remaining {
        Err("invalid attribute table count".into())
    } else {
        Ok(n)
    }
}
pub(super) struct Reader<'a>(pub(super) &'a [u8]);
impl<'a> Reader<'a> {
    pub(super) fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (v, rest) = self.0.split_at_checked(n).ok_or("truncated EMRG data")?;
        self.0 = rest;
        Ok(v)
    }
    fn magic(&mut self) -> Result<()> {
        if self.take(MAGIC.len())? != MAGIC {
            return Err("expected EMRG version 11".into());
        }
        Ok(())
    }
    fn table_count(&mut self, records: usize) -> Result<usize> {
        let n = self.long()?;
        table_length(n, records, self.0.len())
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into().unwrap())
    }
    pub(super) fn byte(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }
    pub(super) fn count(&mut self) -> Result<usize> {
        Ok(u16::from_be_bytes(self.array()?) as usize)
    }
    pub(super) fn long(&mut self) -> Result<usize> {
        Ok(u32::from_be_bytes(self.array()?) as usize)
    }
    fn id(&mut self) -> Result<u64> {
        Ok(u64::from_be_bytes(self.array()?))
    }
    fn alignment(&mut self, name: &str) -> Result<Alignment> {
        Ok(match self.byte()? {
            0 => Alignment::Start,
            1 => Alignment::Center,
            2 => Alignment::End,
            v => return Err(format!("invalid {name} {v}")),
        })
    }
    pub(super) fn number(&mut self) -> Result<f64> {
        let n = f64::from_be_bytes(self.array()?);
        if n.is_finite() && n >= 0. {
            Ok(n)
        } else {
            Err("expected finite non-negative size".into())
        }
    }
    pub(super) fn block(&mut self) -> Result<&'a [u8]> {
        let n = self.long()?;
        self.take(n)
    }
    pub(super) fn string(&mut self) -> Result<&'a str> {
        let n = self.count()?;
        std::str::from_utf8(self.take(n)?).map_err(|_| "invalid UTF-8".into())
    }
    fn children(&mut self) -> Result<&'a [u8]> {
        let n = self.count()?;
        self.take(n * 8)
    }
    pub(super) fn artwork(&mut self, raw: &[u8], inline: bool) -> Result<decoration::Bytes> {
        let start = self.0;
        match self.byte()? {
            1 if crate::raster_assets::valid_logical(self.string()?) => (),
            2 if crate::raster_assets::valid_absolute(self.string()?) => (),
            3 if inline => {
                self.take(32)?;
                let len = self.long()?;
                if len == 0 {
                    return Err("empty inline image".into());
                }
                self.take(len)?;
            }
            4 if inline => {
                self.take(32)?;
            }
            _ => return Err("invalid image source".into()),
        }
        Ok(decoration::Bytes::of(
            raw,
            &start[..start.len() - self.0.len()],
        ))
    }
    pub(super) fn image_fit(&mut self, tiles: bool) -> Result<ImageFit> {
        match self.byte()? {
            0 => Ok(ImageFit::Contain),
            1 => Ok(ImageFit::Cover),
            2 if tiles => Ok(ImageFit::Repeat),
            3 if tiles => Ok(ImageFit::RepeatX),
            4 if tiles => Ok(ImageFit::RepeatY),
            _ => Err("invalid image fit for this site".into()),
        }
    }
    pub(super) fn signed(&mut self) -> Result<f64> {
        let v = f64::from_be_bytes(self.array()?);
        if v.is_finite() {
            Ok(v)
        } else {
            Err("expected finite number".into())
        }
    }
    fn spacing(&mut self, tag: u8) -> Result<[f64; 2]> {
        let x = self.signed()?;
        Ok([x, if tag == 36 { self.signed()? } else { x }])
    }
    pub(super) fn flag(&mut self) -> Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(format!("invalid boolean {v}")),
        }
    }
    fn background(&mut self, a: &mut Attrs, raw: &[u8], shape: Shape) -> Result<()> {
        match self.byte()? {
            0 if a.backdrop.len == 0 => {
                (a.background, a.decor.background_gradient) = self.ink(raw)?
            }
            2 if shape.paints_box()
                && a.backdrop.len == 0
                && a.background.is_none()
                && a.decor.background_gradient.len == 0 =>
            {
                a.backdrop = self.artwork(raw, false)?;
                a.backdrop_fit = self.image_fit(true)?;
            }
            _ => return Err("unsupported background declaration or site".into()),
        }
        Ok(())
    }
    fn font_attr(&mut self, tag: u8, a: &mut Attrs, catalog: &text::Catalog) -> Result<()> {
        match tag {
            16 => a.font_size = scale::FontSize::Px(self.number()?),
            18 if self.byte()? <= 1 => a.family = Some(catalog.family(self.string()?)?),
            19 => {
                a.weight = Some(match self.string()? {
                    "normal" | "regular" => text::Weight::Regular,
                    "bold" => text::Weight::Bold,
                    "thin" => text::Weight::Thin,
                    "extra_light" => text::Weight::ExtraLight,
                    "light" => text::Weight::Light,
                    "medium" => text::Weight::Medium,
                    "semi_bold" => text::Weight::SemiBold,
                    "extra_bold" => text::Weight::ExtraBold,
                    "black" => text::Weight::Black,
                    s => return Err(format!("unsupported font weight {s}")),
                })
            }
            20 => {
                a.italic = Some(match self.string()? {
                    "italic" => true,
                    "normal" => false,
                    s => return Err(format!("unsupported font style {s}")),
                })
            }
            _ => return Err("invalid font declaration".into()),
        }
        Ok(())
    }
    fn padding(&mut self) -> Result<[f64; 4]> {
        Ok(match self.byte()? {
            0 => [self.number()?; 4],
            1 | 2 => [
                self.number()?,
                self.number()?,
                self.number()?,
                self.number()?,
            ],
            v => return Err(format!("unsupported padding {v}")),
        })
    }
    fn quad(&mut self) -> Result<[f64; 4]> {
        match self.byte()? {
            0 => Ok([self.number()?; 4]),
            1 => Ok([
                self.number()?,
                self.number()?,
                self.number()?,
                self.number()?,
            ]),
            v => Err(format!("invalid four-edge value {v}")),
        }
    }
    pub(super) fn ink(&mut self, raw: &[u8]) -> Result<(Option<u32>, decoration::Bytes)> {
        if self.0.first() != Some(&3) {
            return Ok((Some(self.color()?), Default::default()));
        }
        let start = self.0;
        self.byte()?;
        let n = self.long()?;
        if n < 2 || n > self.0.len() / 3 {
            return Err("invalid gradient stop count".into());
        }
        for _ in 0..n {
            self.color()?;
        }
        self.signed()?;
        Ok((
            None,
            decoration::Bytes::of(raw, &start[..start.len() - self.0.len()]),
        ))
    }
    fn shadows(&mut self, raw: &[u8]) -> Result<(decoration::Bytes, f64)> {
        self.shadow_stack(raw, false)
    }
    fn shadow_stack(&mut self, raw: &[u8], exit: bool) -> Result<(decoration::Bytes, f64)> {
        let start = self.0;
        let mut largest = 0f64;
        for _ in 0..self.byte()? {
            for n in [
                self.signed()?,
                self.signed()?,
                self.number()?,
                self.signed()?,
            ] {
                largest = largest.max(n.abs());
            }
            let (_, gradient) = self.ink(raw)?;
            if exit {
                gradient.check_exit_stops(raw)?;
            }
            self.flag()?;
        }
        Ok((
            decoration::Bytes::of(raw, &start[..start.len() - self.0.len()]),
            largest,
        ))
    }
    pub(super) fn color(&mut self) -> Result<u32> {
        Ok(match self.byte()? {
            0 => {
                let [r, g, b] = self.array()?;
                u32::from_be_bytes([r, g, b, 255])
            }
            1 => u32::from_be_bytes(self.array()?),
            2 => match self.string()? {
                "black" => 0xff,
                "white" => 0xffffffff,
                "red" => 0xff0000ff,
                "blue" => 0xffff,
                "green" => 0x00ff00ff,
                "cyan" => 0x00ffffff,
                "magenta" => 0xff00ffff,
                "yellow" => 0xffff00ff,
                "orange" => 0xffa500ff,
                "purple" => 0x800080ff,
                "pink" => 0xffc0cbff,
                "gray" | "grey" => 0x808080ff,
                "navy" => 0x000080ff,
                "teal" => 0x008080ff,
                "transparent" => 0,
                // Palette-only names use Emerge.UI.Color's default shade (400).
                // The established renderer names above keep their own RGB values.
                "slate" => 0x90a1b9ff,
                "zinc" => 0x9f9fa9ff,
                "neutral" => 0xa1a1a1ff,
                "stone" => 0xa6a09bff,
                "amber" => 0xffb900ff,
                "lime" => 0x9ae600ff,
                "emerald" => 0x00d492ff,
                "sky" => 0x00bcffff,
                "indigo" => 0x7c86ffff,
                "violet" => 0xa684ffff,
                "fuchsia" => 0xed6affff,
                "rose" => 0xff637eff,
                "taupe" => 0xaba09cff,
                "mauve" => 0xa89ea9ff,
                "mist" => 0x9ca8abff,
                "olive" => 0xabab9cff,
                v => return Err(format!("unsupported named color {v}")),
            },
            v => return Err(format!("unsupported color {v}")),
        })
    }
}
fn ids(bytes: &[u8]) -> impl Iterator<Item = u64> + '_ {
    bytes
        .as_chunks::<8>()
        .0
        .iter()
        .copied()
        .map(u64::from_be_bytes)
}
pub(super) fn range(all: &[u8], part: &[u8]) -> Range<usize> {
    let start = part.as_ptr() as usize - all.as_ptr() as usize;
    start..start + part.len()
}
fn attrs(raw: &[u8], shape: Shape) -> Result<Attrs> {
    Ok(decode_attrs(raw, shape)?.0)
}
pub(super) mod regular;
pub(super) const ENTER_OFFSET_LIMIT: f64 = 65_536.;
// Leave a finite device-space envelope for any earlier width from this policy,
// including through reparenting or a later display scale change.
pub(super) const CHANGE_WIDTH_LIMIT: f64 = (1u128 << 64) as f64;
use motion::fields::Field;
pub(super) type AxisTiming = (std::time::Duration, regular::Curve);
// Padding is one policy, not four independently selectable scalar fields.
pub(super) const PADDING: usize = Field::ALL.len();
pub(super) type ChangeTiming = [Option<AxisTiming>; PADDING + 1];
pub(super) fn change_timing(data: &[u8]) -> Result<ChangeTiming> {
    let mut r = Reader(data);
    let n = r.count()?;
    if !(1..=7).contains(&n) {
        return Err("unsupported change policy: expected one to seven fields".into());
    }
    let mut axes = [None; PADDING + 1];
    for _ in 0..n {
        let axis = match r.string()? {
            "padding" if n == 1 => PADDING,
            name => Field::named(name).ok_or("unsupported change policy field")? as usize,
        };
        let d = std::time::Duration::try_from_secs_f64(r.number()? / 1000.)
            .map_err(|_| "invalid change duration")?;
        if d.is_zero() || std::time::Instant::now().checked_add(d).is_none() {
            return Err("invalid change duration".into());
        }
        if axes[axis]
            .replace((d, regular::Curve::read(&mut r)?))
            .is_some()
        {
            return Err("duplicate change axis".into());
        }
    }
    if !r.0.is_empty() {
        return Err("trailing change policy bytes".into());
    }
    Ok(axes)
}
impl MotionEffect {
    // Change policies reserve slot zero for timing or exact opacity.
    fn entrance_slot(self) -> usize {
        usize::from(matches!(
            self,
            Self::ChangeWidth | Self::ChangeHeight | Self::PaintSize(..) | Self::ChangeGroup(..)
        ))
    }
    fn handoff_mask(self) -> Option<u8> {
        match self {
            Self::ChangeWidth => Some(1),
            Self::ChangeHeight => Some(2),
            Self::ChangeGroup(m, None) => Some(m),
            _ => None,
        }
    }
}
impl Attrs {
    pub(in crate::tree) fn authored_padding(&self, raw: &[u8]) -> [f64; 4] {
        match self.decor.padding_at as usize {
            0 => [0.; 4],
            at => Reader(&raw[at..]).padding().expect("validated padding"),
        }
    }
    fn check_exit_file(&self, raw: &[u8], file: decoration::Bytes, fit: ImageFit) -> Result<()> {
        if self.backdrop.len != 0
            && (self.backdrop_fit != fit || self.backdrop.differs(raw, file, raw))
        {
            return Err("a background exit requires the same source and fit throughout".into());
        }
        Ok(())
    }
    fn bind_exit_file(&mut self, raw: &[u8], file: decoration::Bytes, fit: ImageFit) -> Result<()> {
        self.check_exit_file(raw, file, fit)?;
        // Preload the single funded backdrop without painting it over a color.
        self.backdrop_mix = if self.backdrop.len == 0 { 255 } else { 0 };
        self.backdrop = file;
        self.backdrop_fit = fit;
        self.secondary_policy_at |= Self::FILE_EXIT;
        Ok(())
    }
    pub(super) fn covers_change(&self, captured: u8, fields: u8) -> bool {
        if self.animation.has_exit() && fields & !(3 | Field::ALPHA) != 0 {
            return false;
        }
        let captured = captured & (3 | fields);
        fields & captured == fields && (fields == captured || !self.animation.has_exit())
    }
    pub(super) fn deferred_fields(&self) -> Option<u8> {
        // FOLLOW on a pair proves bounded paint and literal changed axes.
        match self.motion_effect {
            MotionEffect::ChangeGroup(..) if self.group_share_axis().is_some() => None,
            MotionEffect::PaintSize(i, _) if self.animation.follows() => Some(1 << i),
            MotionEffect::ChangeGroup(m, Some(_)) if self.animation.follows() => Some(m),
            MotionEffect::ChangeWidth if self.allows_deferred_width() => Some(1),
            effect if !self.animation.has_exit() && self.layout_scale.is_none() => {
                effect.handoff_mask()
            }
            _ => None,
        }
    }
    fn set_change_offsets(&mut self, mask: u8, paint: &[u32; 5]) {
        for field in Field::of(mask) {
            if let Some(slot) = field.raw_slot() {
                self.shape_at[slot] = paint[field as usize - 2];
            }
        }
    }
    pub(super) fn allows_deferred_width(&self) -> bool {
        self.motion_effect == MotionEffect::ChangeWidth
            && self.exit_axes() == 0
            && self.layout_scale.is_none()
    }
    pub(super) fn size_alpha_change(&self, axis: usize) -> bool {
        matches!(self.motion_effect, MotionEffect::ChangeGroup(mask, None) if mask == Field::ALPHA | (1 << axis))
    }
    pub(super) fn mixed_fill_axis(&self) -> Option<usize> {
        Subtree::mixed_axis(self.enter_geometry)
    }
    pub(super) fn has_fill_enter(&self) -> bool {
        self.motion_effect == MotionEffect::FillEnter
            || self.motion_effect == MotionEffect::ChangeWidth
                && self.shape_at[1] != 0
                && self.shape_at[2] == 1
    }
    fn change_enter(&self) -> bool {
        self.motion_effect.handoff_mask().is_some()
            && (self.enter_geometry != 0 || self.has_fill_enter())
    }
    pub(super) fn changes(&self) -> bool {
        matches!(
            self.motion_effect,
            MotionEffect::ChangeGroup(..) | MotionEffect::ChangePadding
        ) || self.changes_size()
    }
    pub(super) fn changes_size(&self) -> bool {
        if let MotionEffect::ChangeGroup(m, _) = self.motion_effect {
            return m & 3 != 0;
        }
        matches!(
            self.motion_effect,
            MotionEffect::ChangeWidth
                | MotionEffect::PaintSize(..)
                | MotionEffect::ReflowParent(_)
                | MotionEffect::ChangeHeight
                | MotionEffect::ShareWidth
                | MotionEffect::ShareHeight
                | MotionEffect::ContentWidth
                | MotionEffect::ContentHeight
        )
    }
}
pub(super) mod states;
fn decode_attrs(raw: &[u8], shape: Shape) -> Result<(Attrs, key_bindings::Offsets)> {
    decode_funded(raw, shape, None, &Default::default(), false)
}
impl Shape {
    fn reflow_card(self, axis: usize) -> bool {
        matches!(
            self,
            Self::WrappedRow | Self::Paragraph | Self::TextColumn | Self::Slider
        ) || self == Self::Column && axis == 0
    }
}
fn decode_funded(
    raw: &[u8],
    shape: Shape,
    quota: Option<&mut storage::Allowance>,
    catalog: &text::Catalog,
    live: bool,
) -> Result<(Attrs, key_bindings::Offsets)> {
    let mut states = states::States::default();
    let mut key_lists = key_bindings::Offsets::default();
    let mut r = Reader(raw);
    let mut a = Attrs {
        leaf: match shape {
            Shape::Slider => shapes::LeafRefs::Slider([0; 4]),
            Shape::Video => shapes::LeafRefs::Video { target: 0, hint: 0 },
            _ => shapes::LeafRefs::Empty,
        },
        ..Default::default()
    };
    let mut largest_px = [0f64; 2];
    let mut pixel_axes = [false; 2];
    let mut literal_fill = [false; 2];
    let mut literal_content_height = false;
    let mut paint_offsets = [0; 5];
    let mut still_pool = None;
    let (mut still_regular, mut still_enter) = (None, None);
    let mut regular = None;
    let mut exit_file = None;
    let mut exit_shadow_extent = 0.;
    let mut exit_length = 0.;
    let mut max_padding = 0f64;
    let mut max_border = 0f64;
    let mut exit_inset = 0f64;
    let mut declared_change = None;
    let mut entrance = None;
    let mut content_enter = None;
    let mut fill_enter_at = None;
    let (mut fade_enter, mut fade_return) = (None, None);
    let mut box_keys = None;
    let mut reflow_keys = None;
    let mut still_fill = false;
    let mut still_font_enter = None;
    let (mut layout_angle, mut paint_angle, mut paint_scale) = (false, false, false);
    for _ in 0..r.count()? {
        match r.byte()? {
            tag @ (1 | 2) => {
                let i = usize::from(tag - 1);
                pixel_axes[i] = r.0.first() == Some(&2);
                literal_fill[i] = matches!(r.0.first(), Some(0 | 3));
                if i == 1 {
                    literal_content_height = r.0.first() == Some(&1);
                }
                let axis = (matches!(shape, Shape::Image | Shape::El)
                    || (shape == Shape::Text && i == 0))
                    .then_some(&mut a.declared_axes[i]);
                let (len, largest, floor) = r.length(raw, axis)?;
                largest_px[i] = largest_px[i].max(largest);
                if i == 0 {
                    (a.sizing.width, a.line_floor) = (len, floor);
                } else {
                    (a.sizing.height, a.height_floor) = (len, floor);
                }
            }
            3 => {
                a.image_host_clip = true;
                a.decor.padding_at = (raw.len() - r.0.len()) as u32;
                a.sizing.padding = r.padding()?
            }
            tag @ (4 | 36) => a.sizing.spacing = r.spacing(tag)?,
            37 => {
                a.space_evenly = match r.byte()? {
                    0 => false,
                    1 => true,
                    v => return Err(format!("invalid space_evenly flag {v}")),
                }
            }
            tag @ (5 | 6) => a.align[usize::from(tag - 5)] = Some(r.alignment("alignment")?),
            tag @ (7 | 8) => a.scroll.enabled[usize::from(tag == 7)] = r.flag()?,
            tag @ (38 | 39) => {
                let p = scroll::Proposal::Pixels(r.signed()?);
                a.scroll.position[usize::from(tag - 38)].get_or_insert(p);
            }
            tag @ (85 | 86) => {
                a.scroll.position[usize::from(tag - 85)] = Some(match r.byte()? {
                    0 => {
                        let v = r.signed()?;
                        if !(0.0..=1.0).contains(&v) {
                            return Err("invalid scroll fraction".into());
                        }
                        scroll::Proposal::Fraction(v)
                    }
                    1 => scroll::Proposal::Target {
                        token: r.id()?,
                        id: r.id()?,
                    },
                    v => return Err(format!("invalid scroll position variant {v}")),
                });
            }
            89 => {
                let start = r.0;
                if a.scroll_policy.len != 0 {
                    return Err("duplicate scroll config".into());
                }
                scroll::Policy::default().read(&mut r, &mut 0)?;
                a.scroll_policy = decoration::Bytes::of(raw, &start[..start.len() - r.0.len()]);
            }
            75 => {
                key_lists.soft(raw, r.block()?)?;
                a.actions.set(75, true);
            }
            tag @ 68..=70 => {
                key_lists.decode(tag, raw, r.block()?)?;
                a.actions.set(tag, true);
            }
            tag @ 80..=83 if shape == Shape::Slider => {
                let shapes::LeafRefs::Slider(offsets) = &mut a.leaf else {
                    return Err("expected slider payload".into());
                };
                let slot = &mut offsets[usize::from(tag - 80)];
                if *slot != 0 {
                    return Err("duplicate slider parameter".into());
                }
                *slot = (raw.len() - r.0.len()) as u32;
                r.signed()?;
            }
            54 if matches!(shape, Shape::Image | Shape::Video) => {
                a.image_fit = r.image_fit(false)?
            }
            54 => return Err("image_fit/1 requires image/2, svg/2 or video/2".into()),
            56 if shape.editor() || shape == Shape::Slider => a.actions.set(56, r.flag()?),
            56 => {
                return Err(
                    "Event.on_change/1 requires Input.text/2, Input.multiline/2 or Input.slider/2"
                        .into(),
                );
            }
            87 => a.scroll.emit = r.flag()?,
            30 => a.text_align = Some(r.alignment("text alignment")?),
            12 => r.background(&mut a, raw, shape)?,
            tag @ (13..=15 | 17 | 31..=35 | 47..=52) => {
                if (31..=35).contains(&tag) {
                    paint_offsets[usize::from(tag - 31)] = (raw.len() - r.0.len()) as u32;
                }
                paint_angle |= tag == 33;
                paint_scale |= tag == 34;
                r.decorative(tag, raw, shape, &mut a, false)?;
            }
            tag @ (46 | 59 | 60) => states.record(tag, raw, &mut r)?,
            // These legacy flags have no geometry or strike consumer on main.
            // Preserve the validated declaration in the original wire block.
            28 | 29 => {
                r.flag()?;
            }
            84 if declared_change.is_none() && (still_enter.is_none() || still_fill) => {
                let offset = raw.len() - r.0.len();
                let times = change_timing(r.block()?)?;
                let mask = Field::ALL
                    .into_iter()
                    .filter(|&f| times[f as usize].is_some())
                    .fold(0, |m, f| m | f.bit());
                let effect = match mask {
                    0 if times[PADDING].is_some() => MotionEffect::ChangePadding,
                    1 => MotionEffect::ChangeWidth,
                    2 => MotionEffect::ChangeHeight,
                    m => MotionEffect::ChangeGroup(m, None),
                };
                declared_change = Some((offset, effect));
            }
            67 => {
                if a.animation.has_exit() {
                    return Err("expected one exit declaration".into());
                }
                let offset = (raw.len() - r.0.len()) as u32;
                let data = r.block()?;
                let regular::Exit {
                    axes,
                    inks,
                    geometry,
                    scale_upper,
                    length,
                    inset_at,
                    max_inset,
                    shadow_extent,
                    gradient,
                    file,
                } = regular::validate_exit(raw, data)?;
                exit_shadow_extent = shadow_extent;
                a.exit_geometry = geometry;
                a.exit_scale = scale_upper;
                if geometry.typography() && !(shape.layout_container() || shape.uses_glyphs()) {
                    return Err(
                        "a typography exit requires a layout container, text or text editor".into(),
                    );
                }
                exit_file = file;
                a.exit_inks = inks;
                if !shape.paints_box() {
                    for (active, field) in [
                        (inks.has(regular::Material::Shadows), "shadow"),
                        (inks.has(regular::Material::Border), "border color"),
                        (inks.has(regular::Material::Background), "background"),
                        (geometry.padding(), "padding"),
                        (geometry.border(), "border width"),
                        (geometry.radius(), "corner radius"),
                        (geometry.spacing(), "spacing"),
                    ] {
                        if active {
                            return Err(format!("a {field} exit requires a painted box"));
                        }
                    }
                }
                if live
                    && axes.is_none()
                    && shape == Shape::Column
                    && let Some(px) = regular::content_height(data, true)
                {
                    a.secondary_policy_at = offset | Attrs::CONTENT_EXIT | (2 << 30);
                    largest_px[1] = largest_px[1].max(px);
                }
                if !shape.layout_container() && axes.is_some_and(|axes| axes != 0) {
                    return Err("size-changing exit requires a layout container".into());
                }
                if let Some(axes) = axes {
                    a.secondary_policy_at = offset | (u32::from(axes) << 30);
                }
                a.decor.set_inset_exit(inset_at);
                exit_inset = max_inset;
                exit_length = length;
                if gradient {
                    a.secondary_policy_at |= Attrs::GRADIENT_EXIT;
                }
                a.animation.declare_exit();
            }
            65 if !a.animation.sampled() => {
                a.animation.set_offset(raw.len() - r.0.len());
                let data = r.block()?;
                match regular::Spec::decode(raw, data) {
                    Ok(s) => regular = Some(s),
                    Err(e) => {
                        if shape.reflow_card(0)
                            && let Some(keys) = regular::Spec::reflow_keys(data)
                            && shape.reflow_card(keys.0)
                        {
                            reflow_keys = Some(keys);
                        } else if !matches!(shape, Shape::El | Shape::Row | Shape::Column) {
                            return Err(e);
                        } else if let Some(keys) = regular::Spec::box_keys(data) {
                            box_keys = Some(keys);
                        } else if shape == Shape::El
                            && let Some((i, _)) = regular::Spec::mixed_fill(data, false)
                        {
                            fade_return = Some(i);
                        } else if live {
                            let (effect, mask, joint) =
                                regular::Spec::validate_pool(data, shape).map_err(|_| e)?;
                            a.motion_effect = effect;
                            a.shape_at[3] = mask;
                            a.shape_at[2] = joint;
                        } else {
                            if shape == Shape::El {
                                still_pool = regular::Spec::validate_pool(data, shape).ok();
                            }
                            still_regular =
                                Some(regular::StillLengths::read(data, shape).map_err(|_| e)?);
                        }
                    }
                }
            }
            66 if content_enter.is_none()
                && still_font_enter.is_none()
                && entrance.is_none()
                && still_enter.is_none()
                && fade_enter.is_none()
                && fill_enter_at.is_none() =>
            {
                let offset = raw.len() - r.0.len();
                let data = r.block()?;
                let (spec, reach) = match regular::Spec::decode(raw, data) {
                    Ok(s) => s,
                    Err(e) if shape == Shape::Column => {
                        let px = regular::content_height(data, false).ok_or(e)?;
                        content_enter = Some((offset, px));
                        continue;
                    }
                    Err(e) if shape == Shape::El => {
                        if let Some((i, scale)) = regular::Spec::mixed_fill(data, true) {
                            fade_enter = Some((i, offset, scale));
                        } else if live {
                            if !regular::Spec::fill_entrance(raw, data) {
                                return Err(e);
                            }
                            fill_enter_at = Some(offset);
                        } else {
                            still_fill = regular::Spec::fill_entrance(raw, data);
                            if declared_change.is_some() && !still_fill {
                                return Err(e);
                            }
                            still_enter =
                                Some(regular::StillLengths::read(data, shape).map_err(|_| e)?);
                        }
                        continue;
                    }
                    Err(e) => return Err(e),
                };
                if spec.indexed_scalar() {
                    return Err("inconsistent animation row stride".into());
                }
                if !live && reach.has(16) && reach.only(&[16, 49, 50]) && shape == Shape::El {
                    // Validate all metrics and timing without creating a transient clock
                    // or applying its first strike to the ordinary one-shot layout.
                    still_font_enter = Some(reach.metric_bound());
                    continue;
                }
                if !(shape.paints_box() && spec.supports_enter(&reach)
                    || shape == Shape::El
                        && (spec.bounded_pixel_axes(&reach).is_some()
                            || reach.only(&[78])
                            || reach.only(&[79])))
                {
                    return Err(
                        "unsupported enter animation: expected bounded pixel size, solid ink, translation or alpha"
                            .into(),
                    );
                }
                entrance = Some((offset, spec, reach));
            }
            79 => {
                layout_angle = true;
                a.set_layout_angle(r.signed()?);
            }
            tag @ (16 | 18..=20) => r.font_attr(tag, &mut a, catalog)?,
            77 => a.clip_nearby = r.flag()?,
            78 => {
                let s = f64::from_be_bytes(r.array()?);
                if !s.is_finite() || s <= 0. {
                    return Err("layout scale must be finite and positive".into());
                }
                a.layout_scale = Some(scale::Factor::from_positive(s));
            }
            tag @ (40..=45 | 57 | 58 | 61 | 71..=74 | 88) => a.actions.set(tag, r.flag()?),
            76 => a.autofocus = r.flag()?,
            tag => shape.decode_attr(tag, &mut r, raw, &mut a)?,
        }
    }
    if !r.0.is_empty() {
        return Err("trailing attribute bytes".into());
    }
    if let Some((file, fit)) = exit_file {
        a.check_exit_file(raw, file, fit)?;
    }
    if a.exit_inks.has(regular::Material::Svg) && (shape != Shape::Image || !a.svg_expected) {
        return Err("Svg.color/1 requires svg/2 in animations".into());
    }
    a.exit_inks.check_sources(&a, raw)?;
    // Retain the authored axes, before regular row zero can replace them.
    let basis = Transforms::basis(pixel_axes);
    let size_under_turn =
        a.exit_axes() != 0 && (layout_angle || regular.as_ref().is_some_and(|(_, r)| r.has(79)));
    if a.exit_geometry.layout_turn() || size_under_turn {
        if !basis.supports_turn(a.exit_axes()) {
            return Err("each layout rotation exit size key needs a literal pixel axis".into());
        }
        if (0..2).any(|i| a.exit_axes() & (1 << i) != 0 && largest_px[i] > ENTER_OFFSET_LIMIT) {
            return Err("layout rotation exit requires bounded pixel axes".into());
        }
    }
    let animated = |layout, paint| {
        regular
            .as_ref()
            .is_some_and(|(_, r)| r.has(layout) || r.has(paint))
            || entrance
                .as_ref()
                .is_some_and(|(_, _, r)| r.has(layout) || r.has(paint))
    };
    let animated_turn = animated(79, 33);
    let changes = |field: Field| {
        matches!(
            declared_change,
            Some((_, MotionEffect::ChangeGroup(mask, _))) if mask & field.bit() != 0
        )
    };
    let change_turn = changes(Field::Turn);
    let change_zoom = changes(Field::Zoom);
    let animated_zoom = animated(78, 34) || change_zoom;
    if content_enter.is_some() || a.content_exit() {
        if !literal_content_height
            || a.sizing.width != Length::Fill
            || layout_angle
            || a.layout_scale.is_some()
            || states.any()
            || a.animation.sampled()
            || declared_change.is_some()
            || entrance.is_some()
            || a.exit_axes() != 0 && !a.content_exit()
        {
            return Err(
                "a content height lifecycle requires a plain fill-width, content-height Column"
                    .into(),
            );
        }
        if let Some((at, px)) = content_enter {
            largest_px[1] = largest_px[1].max(px);
            if live {
                a.motion_effect = MotionEffect::Enter;
                a.enter_geometry = Subtree::ENTER_CONTENT;
                a.animation.set_offset(at);
            }
        }
    }
    // Size exits need literal pixel axes. A turn reads the frozen local
    // operands; otherwise the installed allocation supplies the extent.
    for (i, pixel) in pixel_axes.into_iter().enumerate() {
        if a.exit_axes() & (1 << i) != 0 && pixel {
            a.declared_axes[i] = DeclaredAxis::Pixel;
        }
    }
    if let Some((i, first, mask)) = reflow_keys {
        let policy = match declared_change.take() {
            Some((at, effect))
                if effect == [MotionEffect::ChangeHeight, MotionEffect::ChangeWidth][i] =>
            {
                Some(at)
            }
            None if a.sizing.axis(1 - i) == Length::Content => None,
            _ => return Err("a reflow table needs an independent cross policy".into()),
        };
        if entrance.is_some()
            || still_enter.is_some()
            || still_font_enter.is_some()
            || a.animation.has_exit()
            || states.any()
            || a.scroll.port()
            || layout_angle
            || a.layout_scale.is_some()
            || a.sizing.padding != [0.; 4]
            || a.decor.border != [0.; 4]
            || !matches!(a.sizing.axis(1 - i), Length::Content | Length::Px(_))
            || largest_px[1 - i] > CHANGE_WIDTH_LIMIT
        {
            return Err("a reflow change needs a plain pixel or content target".into());
        }
        if i == 0 {
            a.sizing.width = Length::Px(first);
            a.line_floor = None;
        } else {
            a.sizing.height = Length::Px(first);
            a.height_floor = None;
        }
        largest_px[i] = ENTER_OFFSET_LIMIT;
        largest_px[1 - i] = CHANGE_WIDTH_LIMIT;
        // The parent needs the driver's axis to validate its own change,
        // even when a detached render only lays out the first pixel key.
        if policy.is_none() {
            a.motion_effect = MotionEffect::ReflowDriver(i as u8);
        }
        if live {
            if let Some(at) = policy {
                a.motion_effect = MotionEffect::PaintSize((1 - i) as u8, PaintDemand::Reflow);
                a.shape_at[0] = at as u32;
            }
            a.shape_at[3] = mask;
        } else {
            a.animation = AnimationDecl::default();
        }
    }
    if let Some(([w, h], goal)) = box_keys {
        let mixed = matches!(goal, BoxGoal::Cross(_));
        if mixed && shape != Shape::El
            || shape == Shape::El && goal == BoxGoal::Content
            || entrance.is_some()
            || fade_enter.is_some()
            || fill_enter_at.is_some()
            || still_enter.is_some()
            || still_font_enter.is_some()
            || declared_change.is_some()
            || a.animation.has_exit()
            || states.any()
            || a.scroll.port()
            || layout_angle && !mixed
            || a.layout_scale.is_some()
            || a.sizing.padding != [0.; 4]
            || a.decor.border != [0.; 4]
        {
            return Err("paired dimension keys require an independent untransformed box".into());
        }
        a.sizing.width = Length::Px(w);
        a.sizing.height = Length::Px(h);
        a.declared_axes = [DeclaredAxis::Pixel; 2];
        a.line_floor = None;
        a.height_floor = None;
        largest_px[0] = largest_px[0].max(w);
        largest_px[1] = largest_px[1].max(h);
        if live {
            if let BoxGoal::Cross(i) = goal {
                let i = usize::from(i);
                a.motion_effect = [
                    MotionEffect::RowKeyframes(false),
                    MotionEffect::ColumnKeyframes(false),
                ][i];
                a.shape_at[2] = CROSS_LOOP;
                largest_px[1 - i] = largest_px[1 - i].max(ENTER_OFFSET_LIMIT);
                pixel_axes[i] = true;
            } else {
                a.motion_effect = MotionEffect::BoxKeys(goal);
            }
        } else {
            a.animation = AnimationDecl::default();
        }
    }
    if fade_enter.is_some() || fade_return.is_some() {
        let Some((axis, offset, scale)) =
            fade_enter.filter(|(i, _, _)| !a.animation.sampled() || Some(*i) == fade_return)
        else {
            return Err(
                "a fill/opacity handoff requires matching entrance and regular keys".into(),
            );
        };
        let change = declared_change.map(|(_, effect)| effect).filter(|effect| {
            matches!(*effect, MotionEffect::ChangeGroup(mask, None) if mask == Field::ALPHA | (1 << axis))
        });
        let pixel = pixel_axes[axis] && largest_px[axis] <= CHANGE_WIDTH_LIMIT;
        if !(a.sizing.axis(axis) == Length::Fill && declared_change.is_none()
            || pixel && fade_return.is_none() && (declared_change.is_none() || change.is_some()))
            || a.animation.has_exit()
            || states.any()
            || layout_angle
            || a.layout_scale.is_some()
            || a.scroll.port()
        {
            return Err("a fill/opacity handoff requires an independent fill cell".into());
        }
        largest_px[axis] = largest_px[axis].max(ENTER_OFFSET_LIMIT);
        if fade_return.is_some() {
            a.motion_effect = [
                MotionEffect::RowKeyframes(false),
                MotionEffect::ColumnKeyframes(false),
            ][axis];
            a.animation.0 |= AnimationDecl::FOLLOW;
            a.shape_at[a.motion_effect.entrance_slot()] = offset as u32;
            a.shape_at[2] = FILL_TO_PIXEL;
            a.shape_at[3] = 2;
        } else if let Some(effect) = change {
            // The change policy supplies its own timing and alpha operand.
            a.shape_at[effect.entrance_slot()] = offset as u32;
            a.shape_at[3] = 1;
        } else {
            a.animation.set_offset(offset);
            a.motion_effect = MotionEffect::Enter;
            a.shape_at[2] = PIXEL_TO_FILL;
            a.shape_at[3] = 1;
        }
        a.enter_geometry = Subtree::MIXED_FILL << axis;
        if scale {
            if paint_scale
                || pixel
                || fade_return.is_some()
                || !pixel_axes[1 - axis]
                || largest_px[1 - axis] > ENTER_OFFSET_LIMIT
            {
                return Err("a layout scale entrance requires an independent fill cell with pixel cross size".into());
            }
            a.enter_geometry |= Subtree::ENTER_SCALE;
        }
        if !live {
            if fade_return.is_some() {
                regular::Spec::from_attrs(&a, raw).apply(raw, 0., &mut a);
            }
            a.motion_effect = MotionEffect::None;
            a.animation = AnimationDecl::default();
            a.enter_geometry = 0;
        }
    }
    let ink_only = !states.any() || states.classify_ink(raw)?;
    states.lifecycle_ink = ink_only && regular.as_ref().is_none_or(|(s, _)| s.material.is_none());
    if shape != Shape::El && entrance.is_some() && declared_change.is_some() {
        return Err("container entrance cannot share a change policy".into());
    }
    // A one-shot has no change clock. Validate the authored dimension as
    // usual, but reserve the row cursor for the disjoint regular paint spec.
    let disjoint = declared_change.is_some() && a.animation.sampled();
    // FOLLOW lets a captured dimension entrance release to both clocks, even if a
    // later edit omits the entrance. No shared operand or material table.
    let successor_fields = declared_change
        .and_then(|(_, e)| e.handoff_mask())
        .filter(|mask| {
            Field::of(*mask & 3).all(|f| pixel_axes[f as usize])
                && (!states.any() || states.lifecycle_ink)
                && !layout_angle
                && a.layout_scale.is_none()
                && !a.scroll.tracked()
                && !a.animation.has_exit()
                && regular.as_ref().is_some_and(|(s, r)| s.supports_enter(r))
        });
    if let Some((at, effect)) = declared_change {
        if disjoint {
            let compatible = regular.as_ref().is_some_and(|(spec, r)| match effect {
                MotionEffect::ChangeGroup(mask, _) => {
                    !a.animation.has_exit()
                        && (spec.independent_paint(r)
                            || mask & 3 == 0 && r.only_paint_and_metrics())
                        && Field::of(mask).all(|f| !r.has(f.tag()))
                }
                MotionEffect::ChangeWidth | MotionEffect::ChangeHeight => {
                    let axis = usize::from(effect == MotionEffect::ChangeHeight);
                    (pixel_axes[axis] || literal_fill[axis])
                        && (r.only(&[35])
                            || pixel_axes[axis]
                                && !a.animation.has_exit()
                                && spec.independent_paint(r))
                }
                _ => false,
            });
            if !compatible
                || live && (a.layout_scale.is_some() || a.scroll.tracked())
                || entrance.as_ref().is_some_and(|(_, _, r)| {
                    successor_fields.is_none_or(|axes| !a.covers_change(r.entrance_fields(), axes))
                })
                || fill_enter_at.is_some()
                || still_enter.is_some()
                || still_font_enter.is_some()
                || a.exit_axes() != 0
            {
                return Err("unsupported composition of regular and change policies".into());
            }
        } else {
            a.animation.set_offset(at);
        }
        a.motion_effect = effect;
    }
    if let Some(extent) = still_font_enter {
        largest_px[0] = largest_px[0].max(extent);
    }
    if still_fill && a.changes() && (!a.allows_deferred_width() || !pixel_axes[0]) {
        return Err("fill entrance can defer only a literal width change".into());
    }
    if let Some(at) = fill_enter_at {
        if a.animation.sampled() {
            if !a.allows_deferred_width() || !pixel_axes[0] {
                return Err("fill entrance can defer only a literal width change".into());
            }
            a.shape_at[1] = at as u32;
            // Slot two distinguishes the variable-stride entrance from literal width rows.
            a.shape_at[2] = 1;
        } else {
            a.motion_effect = MotionEffect::FillEnter;
            a.animation.set_offset(at);
        }
        a.shape_at[3] = 1;
        if !(pixel_axes[0] || a.sizing.width == Length::Fill)
            || a.exit_axes() != 0
            || states.any()
            || layout_angle
            || a.layout_scale.is_some()
            || a.scroll.port()
        {
            return Err("fill entrance requires a plain width participant".into());
        }
        largest_px[0] = largest_px[0].max(CHANGE_WIDTH_LIMIT);
    }
    if let Some(axis) = a.motion_effect.keyframe_axis() {
        let omitted = (a.loop_axis() == Some(axis) || axis == 0 && a.shape_at[2] == PIXEL_TO_FILL)
            && a.sizing.axis(axis) == Length::Auto;
        if omitted {
            a.declared_axes[axis] = DeclaredAxis::SampledAuto;
        }
        if entrance.is_some()
            || a.exit_axes() != 0
            || states.any()
            || (layout_angle || a.layout_scale.is_some())
                && !(a.cross_keys() || a.shape_at[2] == PIXEL_TO_FILL && pixel_axes[1 - axis])
            || a.scroll.port()
            || !(pixel_axes[axis]
                || literal_fill[axis]
                || omitted
                || a.motion_effect.natural_key() && a.declared_axes[axis] == DeclaredAxis::Content)
        {
            return Err("regular fill keys require a plain main-axis participant".into());
        }
        largest_px[axis] = largest_px[axis].max(CHANGE_WIDTH_LIMIT);
        // Numeric cross tables already carry both first-row pixel keys.
        if !a.cross_keys() {
            if axis == 0 {
                (a.sizing.width, a.line_floor) = (Length::Fill, None);
            } else {
                (a.sizing.height, a.height_floor) = (Length::Fill, None);
            }
        }
    }
    if let MotionEffect::NaturalParent(i) = a.motion_effect {
        let axis = usize::from(i);
        if entrance.is_some()
            || declared_change.is_some()
            || states.any()
            || a.scroll.port()
            || layout_angle
            || a.layout_scale.is_some()
            || a.sizing.padding != [0.; 4]
            || a.decor.border != [0.; 4]
        {
            return Err("content parent requires an untransformed linear root".into());
        }
        largest_px[axis] = largest_px[axis].max(ENTER_OFFSET_LIMIT);
        a.declared_axes[axis] = DeclaredAxis::Content;
        if axis == 0 {
            (a.sizing.width, a.line_floor) = (Length::Content, None);
        } else {
            (a.sizing.height, a.height_floor) = (Length::Content, None);
        }
    }
    if let Some(axis) = a.motion_effect.viewport_axis() {
        if entrance.is_some()
            || states.any()
            || a.scroll.port()
            || layout_angle
            || a.layout_scale.is_some()
        {
            return Err("viewport length keys require a plain linear root".into());
        }
        largest_px[axis] = largest_px[axis].max(ENTER_OFFSET_LIMIT);
        // Live layout interpolates the incoming edge. StillLengths instead
        // installs the ordinary first declaration before detached layout.
        a.declared_axes[axis] = DeclaredAxis::Fill;
        if axis == 0 {
            (a.sizing.width, a.line_floor) = (Length::Fill, None);
        } else {
            (a.sizing.height, a.height_floor) = (Length::Fill, None);
        }
    }
    if shape == Shape::Slider {
        a.slider_params(raw)?;
        a.actions.slider();
        if a.actions.drag() {
            return Err("on_drag conflicts with slider".into());
        }
    }
    if shape.editor() {
        a.actions.editor();
        if a.actions.drag() {
            return Err("on_drag conflicts with text editing".into());
        }
    }
    if a.scroll.port() {
        match shape {
            Shape::Image => return Err("image and SVG scrollbars require a block container; scroll a surrounding block instead".into()),
            Shape::TextInput => return Err("single-line inputs reveal the caret automatically; use a multiline input for scrollbars".into()),
            Shape::Text | Shape::Empty => return Err("scrollbars require a block container".into()),
            _ => (),
        }
    }
    if a.actions.has(interaction::Actions::VIRTUAL)
        && (a
            .actions
            .has(interaction::Actions::CLICK | interaction::Actions::PRESS)
            || a.actions.drag())
    {
        return Err("virtual key conflicts with click, press or drag".into());
    }
    if a.actions.drag() && a.actions.has_competitor() {
        return Err("on_drag conflicts with activation or swipe".into());
    }
    if matches!(
        a.motion_effect,
        MotionEffect::ChangeHeight | MotionEffect::ChangeWidth
    ) && !disjoint
        && !a.animation.has_exit()
        && !states.any()
        && !layout_angle
        && a.layout_scale.is_none()
        && !a.scroll.port()
        && a.sizing.padding == [0.; 4]
        && a.decor.border == [0.; 4]
    {
        let i = usize::from(a.motion_effect == MotionEffect::ChangeHeight);
        let parent = shape == Shape::Row
            && pixel_axes[1 - i]
            && (pixel_axes[i] || i == 1 && literal_content_height);
        let withdrawn =
            shape.reflow_card(1 - i) && a.sizing.axis(1 - i) == Length::Fill && pixel_axes[i];
        if (parent || withdrawn) && largest_px[i] <= CHANGE_WIDTH_LIMIT {
            a.motion_effect = MotionEffect::ReflowParent(i as u8);
            largest_px[i] = CHANGE_WIDTH_LIMIT;
        }
    }
    if a.motion_effect == MotionEffect::ChangeHeight && !pixel_axes[1] && !literal_fill[1] {
        a.motion_effect = MotionEffect::ContentHeight;
        let plain_column = shape == Shape::Column && !a.animation.has_exit() && !disjoint;
        if shape != Shape::El && !plain_column
            || a.sizing.height != Length::Content
            || !literal_content_height
            || a.sizing.width != Length::Fill
            || states.any()
            || a.scroll.port()
            || layout_angle
            || a.layout_scale.is_some()
        {
            return Err(
                "unsupported height change: expected a fill-width content-height accordion".into(),
            );
        }
    } else if a.motion_effect == MotionEffect::ChangePadding {
        if !matches!(shape, Shape::El | Shape::Row | Shape::Column)
            || a.decor.padding_at == 0
            || !ink_only
            || a.animation.has_exit()
            || entrance.is_some()
            || layout_angle
            || a.layout_scale.is_some()
            || a.decor.border != [0.; 4]
            || !a
                .sizing
                .padding
                .iter()
                .all(|v| (0. ..=ENTER_OFFSET_LIMIT).contains(v))
        {
            return Err(
                "a padding change requires bounded insets on an unbordered El, Row or Column with only solid color or opacity overrides"
                    .into(),
            );
        }
        largest_px[0] = largest_px[0].max(ENTER_OFFSET_LIMIT);
    } else if let MotionEffect::ChangeGroup(mask, _) = a.motion_effect {
        let box_paint = shape.paints_box() && mask & 3 == 0 && !a.animation.has_exit();
        if !(shape == Shape::El || box_paint)
            || a.scroll.port()
            || layout_angle
            || states.any()
                && (!ink_only
                    || !states.paint_channels(
                        true,
                        !a.animation.has_exit(),
                        !a.animation.has_exit(),
                    ))
        {
            return Err("unsupported change policy owner".into());
        }
        a.set_change_offsets(mask, &paint_offsets);
        for f in Field::of(mask) {
            match f {
                Field::Width | Field::Height => {
                    let i = f as usize;
                    let shared = literal_fill[i]
                        && pixel_axes[1 - i]
                        && mask == 3
                        && !disjoint
                        && entrance.is_none()
                        && still_enter.is_none()
                        && still_font_enter.is_none()
                        && still_regular.is_none()
                        && !a.animation.has_exit()
                        && a.layout_scale.is_none();
                    if !(pixel_axes[i] || shared) || largest_px[i] > CHANGE_WIDTH_LIMIT {
                        return Err("unsupported change policy: group size requires a literal pixel dimension".into());
                    }
                    largest_px[i] = CHANGE_WIDTH_LIMIT;
                }
                _ => {
                    if paint_offsets[f as usize - 2] == 0 {
                        return Err("missing authored change target".into());
                    }
                    let v = f.target(&a, raw);
                    match f {
                        Field::X | Field::Y if v.abs() <= ENTER_OFFSET_LIMIT => {
                            largest_px[0] = largest_px[0].max(ENTER_OFFSET_LIMIT)
                        }
                        Field::Alpha if (0. ..=1.).contains(&v) => (),
                        Field::Turn => (),
                        Field::Zoom if v.abs() <= ENTER_OFFSET_LIMIT => (),
                        _ => return Err("unsupported change policy target range".into()),
                    }
                }
            }
        }
    } else if a.changes_size() && a.reflow_change().is_none() {
        let axis = usize::from(a.motion_effect == MotionEffect::ChangeHeight);
        let content = axis == 0
            && a.sizing.width == Length::Content
            && a.declared_axes[0] == DeclaredAxis::Content;
        let content_row = shape == Shape::Row
            && content
            && pixel_axes[1]
            && largest_px[1] <= CHANGE_WIDTH_LIMIT
            && !states.any()
            && !a.animation.has_exit()
            && a.layout_scale.is_none()
            && a.decor.border == [0.; 4]
            && a.sizing
                .padding
                .into_iter()
                .chain(a.sizing.spacing)
                .all(|n| n.abs() <= scale::LABEL_METRIC_LIMIT);
        if shape == Shape::Row && content && !content_row {
            return Err(
                "content width Row requires a bounded fixed height and plain layout".into(),
            );
        }
        let linear_cross = matches!((shape, axis), (Shape::Column, 0) | (Shape::Row, 1))
            && pixel_axes[axis]
            && a.sizing.axis(1 - axis) == Length::Fill
            && !a.animation.has_exit()
            && a.layout_scale.is_none()
            && !disjoint;
        if !(shape == Shape::El || content_row || linear_cross)
            || !(pixel_axes[axis] || content || literal_fill[axis])
            || (states.any()
                && (!ink_only
                    || !states.paint_channels(
                        !content,
                        pixel_axes[axis] && !a.animation.has_exit(),
                        pixel_axes[axis] && !a.animation.has_exit(),
                    )))
            || a.scroll.port()
            || layout_angle
        {
            let field = ["width", "height"][axis];
            return Err(format!(
                "unsupported dimension change: {shape:?} {field} needs a supported size and layout; check scrolling, layout rotation and interaction styles"
            ));
        }
        if content {
            a.motion_effect = MotionEffect::ContentWidth;
        } else if literal_fill[axis] {
            a.motion_effect = [MotionEffect::ShareWidth, MotionEffect::ShareHeight][axis];
            largest_px[axis] = CHANGE_WIDTH_LIMIT;
        } else {
            if largest_px[axis] > CHANGE_WIDTH_LIMIT {
                return Err("pixel dimension change exceeds source envelope".into());
            }
            largest_px[axis] = CHANGE_WIDTH_LIMIT;
        }
    }
    if disjoint {
        // Styles mask samples, not clocks. A paired material needs no
        // entrance handoff. Keep exits and shared allocation separate.
        if states.any()
            && (!ink_only
                || a.animation.has_exit()
                || matches!(
                    a.motion_effect,
                    MotionEffect::ShareWidth | MotionEffect::ShareHeight
                ))
        {
            return Err(
                "unsupported composition of paired animation and interaction styles".into(),
            );
        }
        a.motion_effect = MotionEffect::None;
    }
    // Only classify a size successor as handoff-capable when sampling it cannot
    // change the allocation kind seen by the writer during the entrance.
    let pixel_successor = regular
        .as_ref()
        .and_then(|(s, r)| s.bounded_pixel_axes(r))
        .is_some_and(|axes| {
            !layout_angle
                && !a.scroll.port()
                && (!a.animation.has_exit() || a.bounded_pixel_axes(axes))
                && (0..2).all(|i| axes & (1 << i) == 0 || pixel_axes[i])
        });
    let standalone_regular = entrance.is_none()
        && declared_change.is_none()
        && still_enter.is_none()
        && still_font_enter.is_none();
    if let Some((at, spec, reach)) = entrance {
        if let Some(axes) = spec.bounded_pixel_axes(&reach)
            && (layout_angle
                || a.animation.has_exit() && !a.bounded_pixel_axes(axes)
                || a.scroll.port()
                || (0..2).any(|i| axes & (1 << i) != 0 && !pixel_axes[i]))
        {
            return Err(
                "pixel entrance requires independent pixel axes and a bounded exit source".into(),
            );
        }
        a.enter_geometry = u32::from(reach.entrance_fields())
            | (u32::from(reach.ink_mask()) << Subtree::INK_SHIFT);
        if reach.has(78) || reach.has(79) {
            if pixel_axes != [true, true]
                || regular.is_some()
                || declared_change.is_some()
                || states.any()
                || a.animation.has_exit()
                || a.scroll.port()
                || paint_angle
                || paint_scale
                || layout_angle
                || a.layout_scale.is_some()
            {
                return Err("layout transform entrance requires an independent pixel El".into());
            }
            a.enter_geometry = if reach.has(78) {
                Subtree::ENTER_SCALE
            } else {
                Subtree::ENTER_TURN
            };
        }
        paint_angle |= reach.has(33);
        paint_scale |= reach.has(34);
        if states.any() && (a.animation.has_exit() || !states.lifecycle_ink) {
            return Err("unsupported enter animation with interaction overrides".into());
        }
        if a.changes() || regular.is_some() {
            let effect = declared_change.map_or(MotionEffect::None, |(_, effect)| effect);
            a.shape_at[effect.entrance_slot()] = at as u32;
        }
        if a.changes() {
            if !a
                .deferred_fields()
                .is_some_and(|axes| a.covers_change(reach.entrance_fields(), axes))
            {
                return Err("enter/change handoff requires matching captured fields".into());
            }
            regular = Some((spec, reach));
        } else if let Some((next, r)) = &regular {
            if !(next.supports_enter(r) || shape == Shape::El && pixel_successor) {
                return Err(
                    "unsupported enter handoff: expected paint or bounded literal pixel fields"
                        .into(),
                );
            }
        } else if still_regular.is_none() {
            a.motion_effect = MotionEffect::Enter;
            a.animation.set_offset(at);
            regular = Some((spec, reach));
        }
    }
    let sampled_padding = regular.as_ref().is_some_and(|(_, r)| r.has(3) || r.has(14));
    if let Some((spec, reach)) = regular {
        if spec.indexed_scalar() {
            a.animation.0 |= AnimationDecl::INDEXED;
        }
        let main_pixels = match shape {
            Shape::Slider => reach.only(&[1]) || reach.only(&[2]),
            Shape::Row => reach.only(&[1]),
            Shape::Column => reach.only(&[2]),
            _ => false,
        } && reach.max_px.into_iter().all(|v| v <= ENTER_OFFSET_LIMIT)
            && !a.scroll.port()
            && !layout_angle
            && a.layout_scale.is_none()
            && !states.any();
        if main_pixels {
            a.motion_effect = MotionEffect::MainPixels;
        }
        // A regular file is identical in every row. Bind it once at the
        // ordinary background site; only the other paint fields are sampled.
        let file_paint = reach.backdrop.is_some();
        if let Some((image, fit)) = reach.backdrop {
            if !shape.paints_box() || !reach.only(regular::PAINT_FIELDS) {
                return Err("image keyframes require an ordinary box paint policy".into());
            }
            a.backdrop = image;
            a.backdrop_fit = fit;
            a.background = None;
            a.decor.background_gradient = Default::default();
            // Identical file and fit alone have no sample-dependent output.
            if reach.only(&[12]) {
                let exit = a.animation.has_exit();
                a.animation = Default::default();
                if exit {
                    a.animation.declare_exit();
                }
            }
        }
        let transform = standalone_regular && reach.only(&[78, 79]);
        let box_paint = shape.paints_box() && spec.supports_enter(&reach);
        let metric_paint = spec.material.is_none()
            && reach.metrics()
            && reach.only_paint_and_metrics()
            && (shape.layout_container() || shape.editor())
            && (shape == Shape::El || reach.bounded_pose());
        let owner_ok = match spec.material {
            None if main_pixels || box_paint || transform || file_paint || metric_paint => true,
            Some(table) if table.has(regular::Material::Svg) => {
                if shape != Shape::Image || !a.svg_expected {
                    return Err("Svg.color/1 requires svg/2 in animations".into());
                }
                !reach.metrics() && !reach.has(1) && !reach.has(2)
            }
            Some(table) if !table.compound() => {
                shape.paints_box() || table.has(regular::Material::Font) && shape.uses_glyphs()
            }
            Some(_) if reach.has(1) || reach.has(2) => shape == Shape::El,
            _ if reach.typography() => shape.layout_container() || shape.uses_glyphs(),
            Some(_) if shape == Shape::Image => !reach.metrics(),
            Some(_) => {
                shape.layout_container()
                    || shape.paints_box()
                        && reach.bounded_pose()
                        && (!reach.metrics() || shape.editor())
                        && reach.only_paint_and_metrics()
            }
            None if reach.only(&[3, 4, 49, 50]) => matches!(
                shape,
                Shape::El | Shape::Row | Shape::Column | Shape::WrappedRow | Shape::WrappedColumn
            ),
            _ => shape == Shape::El,
        };
        let enter = a.motion_effect == MotionEffect::Enter || a.change_enter();
        if !enter
            && (!disjoint || successor_fields.is_some())
            && (box_paint || shape == Shape::El && pixel_successor)
        {
            a.animation.0 |= AnimationDecl::FOLLOW;
        }
        if transform
            && shape == Shape::El
            && pixel_axes == [true, true]
            && !a.animation.has_exit()
            && !states.any()
            && !a.scroll.port()
            && !paint_angle
            && !paint_scale
            && !layout_angle
            && a.layout_scale.is_none()
            && (reach.only(&[78]) || reach.only(&[79]))
        {
            a.motion_effect = MotionEffect::LayoutTransform(reach.has(78));
            a.animation.0 |= AnimationDecl::FOLLOW;
        }
        let styles_ok = ink_only
            && if file_paint || metric_paint || spec.material.is_some() {
                true
            } else if shape != Shape::El && box_paint && shape.layout_container() {
                !a.animation.has_exit()
            } else {
                states.paint_channels(
                    true,
                    !a.animation.has_exit()
                        && (enter
                            || box_paint
                            || reach.has(35)
                            || shape == Shape::El && spec.independent_paint(&reach)),
                    !a.animation.has_exit() && (shape == Shape::El || box_paint),
                )
            };
        if !owner_ok || states.any() && !styles_ok {
            return Err("unsupported regular animation owner or interaction overrides".into());
        }
        if let Some(table) = spec.material {
            if table.compound() && reach.has(12) {
                a.backdrop = Default::default();
            }
            let base: usize = table
                .kinds()
                .map(|kind| spec.material_span(raw, kind).len as usize)
                .sum();
            a.motion_effect = MotionEffect::Material {
                font: table.has(regular::Material::Font),
                alpha: reach.has(35),
                font_size: live && reach.has(16),
            };
            // Regular materials cannot follow a captured entrance.
            debug_assert!(a.enter_geometry == 0);
            a.shape_at[2] = if live {
                reach.max_material.saturating_sub(base) as u32
            } else {
                0
            };
            // Detached output has no track/writer: install the first *ordinary*
            // ink, not a solid byte range masquerading as a gradient.
            for kind in table.kinds() {
                let span = spec.material_span(raw, kind);
                let first = span.get(raw);
                let solid = if !live && kind != regular::Material::Shadows && first[0] != 3 {
                    Some(Reader(first).color()?)
                } else {
                    None
                };
                let span = if solid.is_some() {
                    decoration::Bytes::default()
                } else {
                    span
                };
                match kind {
                    regular::Material::Svg => {
                        a.svg_color = solid;
                        a.svg_gradient = span;
                    }
                    regular::Material::Background => {
                        a.background = solid;
                        a.backdrop = Default::default();
                        a.decor.background_gradient = span;
                    }
                    regular::Material::Border => {
                        a.decor.border_color = solid;
                        a.decor.border_gradient = span;
                    }
                    regular::Material::Font => {
                        a.color = solid;
                        a.font_gradient = span;
                    }
                    regular::Material::Shadows => {
                        a.decor.shadows = span;
                        a.decor.max_shadow = reach.shadow_extent;
                        largest_px[0] = largest_px[0].max(reach.shadow_extent * 4.);
                    }
                }
            }
        }
        if reach.has(13) || reach.has(14) || reach.has(15) {
            a.animation.0 |= AnimationDecl::BORDER;
            a.image_host_clip |= reach.has(13) || reach.has(14);
        }
        a.decor
            .set_sampled_padding(a.animation.has_exit() && reach.has(3));
        max_padding = reach.max_padding;
        max_border = reach.max_border;
        if let Some(range) = reach.scale_range {
            a.animation.0 |= AnimationDecl::SCALE;
            a.motion_scale_range = scale::animated_range(range);
        }
        if reach.wide_gap || reach.max_font > scale::LABEL_METRIC_LIMIT {
            a.animation.0 |= AnimationDecl::WIDE_GAP;
        }
        largest_px[0] = largest_px[0].max(reach.metric_bound());
        let size_track = reach.has(1) || reach.has(2);
        a.image_host_clip |= sampled_padding;
        largest_px[0] = largest_px[0]
            .max(reach.max_spacing)
            .max(reach.max_radius)
            .max(
                reach
                    .max_padding
                    .max(a.sizing.padding.into_iter().fold(0., f64::max))
                    + a.decor.border.into_iter().fold(reach.max_border, f64::max),
            );
        for (i, max) in reach.max_px.into_iter().enumerate() {
            largest_px[i] = largest_px[i].max(max);
            pixel_axes[i] |= reach.has((1 + i) as u8);
        }
        layout_angle |= reach.has(79);
        if reach.has(79) && pixel_axes != [true, true] {
            return Err("animated layout rotation requires fixed axes".into());
        }
        if reach.has(79) || (layout_angle && size_track) {
            largest_px[0] = largest_px[0].hypot(largest_px[1]);
        }
        paint_angle |= reach.has(33);
        paint_scale |= reach.has(34);
        if !enter
            && shape == Shape::El
            && let Some(axis) = spec.literal_pair(&reach)
        {
            a.motion_effect = if spec.loops() {
                MotionEffect::LiteralLoop(axis)
            } else {
                MotionEffect::LiteralPair(axis)
            };
        } else if !enter && reach.only(&[31, 32, 33, 34, 35]) {
            a.motion_effect = MotionEffect::PaintOnly(reach.has(35));
        } else if live && spec.material.is_none() && reach.has(16) {
            // Opacity must not displace sampled strike demand on the same clock.
            a.motion_effect = MotionEffect::FontMetrics {
                alpha: reach.has(35),
            };
        } else if !enter && spec.material.is_none() && reach.has(35) {
            a.motion_effect = MotionEffect::Alpha;
        }
        largest_px[0] = a
            .offset
            .into_iter()
            .map(f64::abs)
            .fold(largest_px[0].max(reach.largest_offset()), f64::max);
        // The regular owner and style checks above still apply. A sampled
        // width contributes to intrinsic demand, but it isn't an authored
        // rail width: Slider Flow imposes the actual travel on both slots.
        if standalone_regular
            && a.sizing.width == Length::Auto
            && reach.has(1)
            && spec.bounded_pixel_axes(&reach).is_some()
            && !layout_angle
            && a.layout_scale.is_none()
            && !a.scroll.port()
            && a.exit_axes() == 0
        {
            a.declared_axes[0] = DeclaredAxis::SampledAuto;
        }
        if !(enter || live && a.animation.follows()) {
            spec.apply(raw, 0., &mut a);
            if live && reach.has(78) {
                // The admitted domain is the unanimated baseline; the writer
                // validates the curve envelope independently of key zero.
                a.layout_scale = Some(scale::Factor::from_positive(1.));
            }
        }
    }
    if live && disjoint {
        let (at, change) = declared_change.unwrap();
        let demand = a.motion_effect.paint_demand();
        if !a.animation.sampled() {
            // Folding a constant file-only table leaves just the change clock.
            a.animation.set_offset(at);
            a.motion_effect = change;
        } else if let MotionEffect::ChangeGroup(mask, _) = change {
            // No exit can coexist here. Preserve the exact authored
            // scalar offsets and the largest intermediate material charge.
            a.secondary_policy_at = at as u32;
            a.set_change_offsets(mask, &paint_offsets);
            a.motion_effect = MotionEffect::ChangeGroup(mask, Some(demand));
        } else {
            a.shape_at[0] = at as u32;
            a.motion_effect =
                MotionEffect::PaintSize(u8::from(change == MotionEffect::ChangeHeight), demand);
        }
    }
    for (still, draw) in [(still_enter, false), (still_regular, true)] {
        if let Some(still) = still {
            if layout_angle && !(draw && matches!(still_pool, Some((_, _, PIXEL_TO_FILL))))
                || states.any()
                || matches!(shape, Shape::Row | Shape::Column)
                    && (a.scroll.port() || a.layout_scale.is_some())
            {
                return Err("unsupported one-shot symbolic length composition".into());
            }
            let imposed = matches!(
                still_pool,
                Some((
                    MotionEffect::RowKeyframes(false),
                    _,
                    PIXEL_TO_FILL | LOOP_FORWARD
                ))
            ) && draw
                && a.sizing.width == Length::Auto;
            still.prepare(&mut a, &mut largest_px, draw);
            if imposed {
                a.declared_axes[0] = DeclaredAxis::SampledAuto;
            }
        }
    }
    a.transforms = basis.with_owners(
        layout_angle,
        paint_angle || change_turn,
        paint_scale || change_zoom,
    );
    if a.exit_geometry.layout_scale()
        && (a.transforms.has(Transforms::PAINT_ZOOM) || a.exit_geometry.zoom())
        || a.exit_geometry.layout_turn()
            && (a.transforms.has(Transforms::PAINT_TURN) || a.exit_geometry.turn())
        || a.layout_conflicts_with(a.exit_geometry)
        || animated_turn && layout_angle && paint_angle
        || animated_zoom && a.layout_scale.is_some() && paint_scale
    {
        return Err("conflicting layout and paint transforms".into());
    }
    if a.exit_geometry.layout_scale() {
        a.check_scale_source()?;
    }
    if shape == Shape::Video {
        if !matches!(a.leaf, shapes::LeafRefs::Video { target: 1.., .. }) {
            return Err("video requires a nonempty target".into());
        }
        largest_px[0] = a
            .leaf
            .video_hint(raw)
            .into_iter()
            .fold(largest_px[0], f64::max);
    }
    if shape == Shape::Image {
        if a.leaf.image().len == 0 {
            return Err("image requires a source".into());
        }
        if !a.svg_expected && (a.svg_color.is_some() || a.svg_gradient.len != 0) {
            return Err("template color requires an SVG leaf".into());
        }
    }
    let pen_extent = |attrs: &Attrs| {
        attrs
            .font_spacing
            .into_iter()
            .flatten()
            .map(scale::pen_extent)
            .fold(0., f64::max)
    };
    if let Some((file, fit)) = exit_file {
        if live {
            a.bind_exit_file(raw, file, fit)?;
        } else {
            a.check_exit_file(raw, file, fit)?;
        }
    }
    // A shadow destination can extend beyond every currently painted edge.
    a.decor.max_shadow = a.decor.max_shadow.max(exit_shadow_extent);
    let inset_peer = match (a.exit_geometry.padding(), a.exit_geometry.border()) {
        (false, true) => a
            .authored_padding(raw)
            .into_iter()
            .fold(max_padding, f64::max),
        (true, false) => a.decor.border.into_iter().fold(max_border, f64::max),
        _ => 0.,
    };
    a.largest_length_px = largest_px[0]
        .max(largest_px[1])
        .max(pen_extent(&a))
        .max(exit_length)
        .max(exit_inset + inset_peer)
        .max(4. * exit_shadow_extent);
    if states.any() {
        let source = a.clone();
        for v in states.variants(&source, raw, shape, catalog) {
            let (v, fonts) = v?;
            a.exit_inks.check_sources(&v, raw)?;
            if !live && let Some((file, fit)) = exit_file {
                v.check_exit_file(raw, file, fit)?;
            }
            states.wide_metrics |= v.wide_label_metrics();
            states.fonts.merge(fonts);
            states.art |= v.backdrop != source.backdrop;
            states.bytes = states.bytes.max(v.material_bytes() as u32);
            states.material |= v.material();
            states.group |= v.opacity.is_some();
            states.rules |= v.has_rules();
            states.pose |= v.posed();
            if a.exit_geometry.padding() && !a.exit_geometry.border() {
                a.largest_length_px = a
                    .largest_length_px
                    .max(exit_inset + v.decor.border.into_iter().fold(0., f64::max));
            }
            a.largest_length_px = v
                .offset
                .into_iter()
                .chain(v.decor.radius)
                .chain(v.decor.border)
                .chain([v.decor.max_shadow])
                .chain(v.sizing.padding)
                .fold(a.largest_length_px.max(pen_extent(&v)), |m, v| {
                    m.max(v.abs())
                });
        }
        a.actions.styles(states.present());
        a.states = states::Handle::new(states, quota)?;
    }
    // Detached exports validate the same sites but never subscribe to an
    // exit-only file. Record its presence after checking ordinary styles.
    if !live && exit_file.is_some() {
        a.secondary_policy_at |= Attrs::FILE_EXIT;
    }
    // Layout reads padding plus the border inset; paint retains the border itself.
    if !sampled_padding {
        a.sizing.padding = std::array::from_fn(|i| a.sizing.padding[i] + a.decor.border[i]);
    }
    Ok((a, key_lists))
}
fn write_edges(out: &mut Vec<u8>, e: &Elements, edges: impl Iterator<Item = (Option<Slot>, Key)>) {
    let at = out.len();
    out.extend(0u16.to_be_bytes());
    let mut count = 0u16;
    for (slot, k) in edges {
        let m = &e.slots[k];
        if m.private() {
            continue;
        }
        if let Some(slot) = slot {
            out.push(slot as u8);
        }
        out.extend(m.id.to_be_bytes());
        count += 1;
    }
    out[at..at + 2].copy_from_slice(&count.to_be_bytes());
}
impl Tree {
    pub fn encode(&self) -> Vec<u8> {
        let mut header = MAGIC.to_vec();
        let mut table = HashMap::new();
        header.extend(0u64.to_be_bytes());
        header.extend(
            self.root
                .map_or(0, |k| self.elements.slots[k].id)
                .to_be_bytes(),
        );
        header.extend(0u32.to_be_bytes()); // public records written below
        let mut count = 0u32;
        header.extend(0u32.to_be_bytes());
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut stack: Vec<_> = self.root.into_iter().collect();
        while let Some(k) = stack.pop() {
            let e = &self.elements;
            let n = &e.slots[k];
            if n.private() {
                continue;
            }
            count += 1;
            out.extend(n.id.to_be_bytes());
            out.extend([n.shape as u8, 3]);
            let raw = e.raw(k);
            let next = table.len() as u32;
            let index = table.entry((n.shape as u8, raw)).or_insert_with(|| {
                header.push(n.shape as u8);
                e.media.write(&e.attrs[k], raw, &mut seen, &mut header);
                next
            });
            out.extend(index.to_be_bytes());

            let order = e.order(k);
            write_edges(&mut out, e, order.children().iter().map(|&k| (None, k)));
            write_edges(&mut out, e, order.nearby().map(|(slot, k)| (Some(slot), k)));
            stack.extend(order.keys.iter().rev())
        }
        header[21..25].copy_from_slice(&count.to_be_bytes());
        debug_assert!(header.len() + out.len() <= MAX_BYTES);
        header[25..29].copy_from_slice(&(table.len() as u32).to_be_bytes());
        header.extend(out);
        header
    }
}
