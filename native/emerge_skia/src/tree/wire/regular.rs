//! Regular keyframes share one clock. Look up rows by stride, a shared directory
//! for long variable rows, or a bitmap for single-length pools.
//! Field *order* is not part of the declaration contract.
use super::*;
mod compound;
mod material;
pub(in crate::tree) use compound::Code;
pub(in crate::tree) use compound::Materials;
pub(in crate::tree) use material::{Blend, Kind as Material};
use std::time::{Duration, Instant};

const LAYOUT_TURN: u8 = 79;
const PAINT_TURN: u8 = 33;
const ZOOM: u8 = 34;
const ALPHA: u8 = 35;
pub(super) const PAINT_FIELDS: &[u8] = &[12, 15, 17, 31, 32, PAINT_TURN, ZOOM, ALPHA];
const EXIT_INKS: [u8; 5] = [12, 15, 17, 52, 63];
const EXIT_GEOMETRY: [u8; 10] = [3, 4, 36, 13, 14, 16, 49, 50, 78, LAYOUT_TURN];
const FIELDS: usize = 29;
const RADIUS: u8 = 134;
const BORDER: u8 = 138;
// Internal scalar channels; these tags are never accepted from the wire.
const PAD: u8 = 128;
const GAP: u8 = 132;
fn index(tag: u8) -> Result<usize> {
    match tag {
        31..=35 => Ok((tag - 31) as usize),
        LAYOUT_TURN => Ok(5),
        78 => Ok(27),
        16 => Ok(28),
        52 => Ok(29),
        63 => Ok(30),
        1 | 2 => Ok(5 + tag as usize),
        13 => Ok(18),
        14 => Ok(22),
        15 => Ok(26),
        RADIUS..=141 => Ok(18 + usize::from(tag - RADIUS)),
        49 | 50 => Ok(16 + usize::from(tag - 49)),
        12 => Ok(14),
        17 => Ok(15),
        3 => Ok(8),
        4 | 36 => Ok(12),
        PAD..=133 => Ok(8 + usize::from(tag - PAD)),
        _ => Err("unsupported animation keyframe field".into()),
    }
}
#[derive(Clone, Copy, Debug)]
pub(in crate::tree) struct Spec {
    bytes: decoration::Bytes,
    frames: u16,
    pub(in crate::tree) fill_scalar: bool,
    pub(in crate::tree) material: Option<Materials>,
    stride: usize,
    curve: Curve,
    ms: f64,
    cycles: Option<u32>,
}
#[derive(Clone, Copy, Debug)]
pub(in crate::tree) enum Curve {
    Linear,
    In,
    Out,
    InOut,
}
impl Curve {
    pub(super) fn read(r: &mut Reader) -> Result<Self> {
        Ok(match r.string()? {
            "linear" => Curve::Linear,
            "ease_in" => Curve::In,
            "ease_out" => Curve::Out,
            "ease_in_out" => Curve::InOut,
            _ => return Err("invalid animation curve".into()),
        })
    }
    pub(in crate::tree) fn ease(self, t: f64) -> f64 {
        match self {
            Curve::Linear => t,
            Curve::In => t * t * t,
            Curve::Out => 1. - (1. - t).powi(3),
            Curve::InOut if t < 0.5 => 4. * t * t * t,
            Curve::InOut => 1. - (-2. * t + 2.).powi(3) / 2.,
        }
    }
}
#[derive(Default)]
pub(super) struct Reach {
    fields: u32,
    pub(super) backdrop: Option<(decoration::Bytes, ImageFit)>,
    file_destination: bool,
    exit_gradient: bool,
    pub max_font: f64,
    pub max_border: f64,
    inset_at: u32,
    max_inset: f64,
    pub max_radius: f64,
    pub scale_range: Option<[f64; 2]>,
    pub max_gap: f64,
    pub wide_gap: bool,
    pub max_padding: f64,
    pub max_spacing: f64,
    max_offset: f64,
    wide_zoom: bool,
    symbolic: bool,
    pub(super) max_px: [f64; 2],
    pub(super) shadow_extent: f64,
    pub(super) max_material: usize,
}
impl Reach {
    pub fn has(&self, tag: u8) -> bool {
        self.fields & (1 << index(tag).unwrap()) != 0
    }
    pub fn only(&self, tags: &[u8]) -> bool {
        self.fields != 0
            && self.fields
                & !tags
                    .iter()
                    .fold(0, |mask, &tag| mask | (1 << index(tag).unwrap()))
                == 0
    }
    pub fn metric_bound(&self) -> f64 {
        self.max_font.max(scale::pen_extent(self.max_gap))
    }
    pub fn typography(&self) -> bool {
        self.only(&[16, 17, 49, 50])
    }
    pub fn metrics(&self) -> bool {
        self.has(16) || self.has(49) || self.has(50)
    }
    pub fn bounded_pose(&self) -> bool {
        !self.wide_zoom && self.max_offset <= ENTER_OFFSET_LIMIT
    }
    pub fn only_paint_and_metrics(&self) -> bool {
        self.backdrop.is_none()
            && self.only(&[
                12, 15, 16, 17, 31, 32, PAINT_TURN, ZOOM, ALPHA, 49, 50, 52, 63,
            ])
    }
    pub fn entrance_fields(&self) -> u8 {
        Field::ALL
            .into_iter()
            .filter(|f| self.has(f.tag()))
            .fold(0, |mask, f| mask | f.bit())
    }
    pub(super) fn ink_mask(&self) -> u8 {
        [12, 17, 35, 15]
            .into_iter()
            .enumerate()
            .fold(0, |mask, (i, tag)| mask | (u8::from(self.has(tag)) << i))
    }
    fn size_key(&mut self, tag: u8, row: &mut Reader, allow_symbolic: bool) -> Result<()> {
        if let Some(px) = row.keyframe_px(allow_symbolic)? {
            let largest = &mut self.max_px[(tag - 1) as usize];
            *largest = largest.max(px);
        } else {
            self.symbolic = true;
        }
        Ok(())
    }
    fn metric_key(&mut self, tag: u8, row: &mut Reader) -> Result<()> {
        if tag == 16 {
            self.max_font = self.max_font.max(row.number()?);
        } else {
            let gap = row.signed()?;
            self.max_gap = self.max_gap.max(gap.abs());
            self.wide_gap |= !(0. ..=scale::LABEL_METRIC_LIMIT).contains(&gap);
        }
        Ok(())
    }
    fn paint_scalar(&mut self, tag: u8, value: f64) -> Result<()> {
        match tag {
            31 | 32 => self.max_offset = self.max_offset.max(value.abs()),
            ZOOM if !(value as f32).is_finite() => {
                return Err("paint scale exceeds device range".into());
            }
            ZOOM => self.wide_zoom |= value.abs() > ENTER_OFFSET_LIMIT,
            PAINT_TURN | ALPHA => (),
            _ => unreachable!(),
        }
        Ok(())
    }
    pub fn largest_offset(&self) -> f64 {
        self.max_offset
    }
}
// A file cannot collide with a packed u32 solid in the scalar row reader.
const FILE: f64 = -1.;
// Complementary share of the non-file paint, applied once at replay.
fn backdrop_mix(from_file: bool, to_file: bool, u: f64) -> u8 {
    let weight = match (from_file, to_file) {
        (true, true) => 0.,
        (true, false) => u,
        (false, true) => 1. - u,
        (false, false) => 1.,
    };
    (weight * 255.).round() as u8
}

// Validate every framed row, including those a detached export will not draw.
#[derive(PartialEq, Eq, Clone, Copy)]
enum Mode {
    Run,
    Exit,
    StillLengths,
}
fn rows(r: &mut Reader, mode: Mode, raw: &[u8]) -> Result<Reach> {
    let exit = mode == Mode::Exit;
    let mut reach = Reach::default();
    let mut schema = None;
    let mut box_format = None;
    let frames = r.count()?;
    if frames < 2 {
        return Err("animation needs at least two keyframes".into());
    }
    let mut stride = None;
    let table = if mode == Mode::Run {
        if let Some(table) = compound::detect(Reader(r.0), frames) {
            return compound::validate(r, frames, table);
        }
        Material::table(Reader(r.0), frames)?
    } else {
        None
    };
    let (mut stops, mut widest) = (0, 0);
    let mut shadows = material::ShadowRows::new();
    for i in 0..frames {
        let row = r.block()?;
        let material = if exit {
            // Exit ink is validated alongside its optional geometry and alpha.
            None
        } else if let Some(kind) = table {
            if Material::field(row) != Some(kind) {
                return Err("inconsistent material keyframes".into());
            }
            Some(kind)
        } else {
            Material::of(row)
        };
        // Exits read the captured policy, not the regular row directory.
        let first = *stride.get_or_insert(row.len());
        if exit
            && frames > 32
            && EXIT_GEOMETRY
                .into_iter()
                .chain(EXIT_INKS)
                .any(|tag| reach.has(tag))
            && i + 1 < frames
            && row.len() != first
        {
            return Err("inconsistent animation row stride".into());
        }
        if let Some(kind) = material {
            if mode != Mode::Run {
                return Err("unsupported exit keyframe field".into());
            }
            let slots = if kind == Material::Shadows {
                let (n, size, extent) = shadows.check(&row[3..])?;
                reach.max_material = reach.max_material.max(size);
                reach.shadow_extent = reach.shadow_extent.max(extent);
                n
            } else {
                let (n, format) = kind.check_ink(&row[3..])?;
                if n > 0 && stops > 0 && stops != n {
                    return Err("inconsistent material keyframes".into());
                }
                stops = stops.max(n);
                widest = widest.max(if format == 0 { 4 } else { 5 });
                reach.max_material = reach
                    .max_material
                    .max(kind.payload(&row[3..]).len())
                    .max(13 + stops.max(2) * widest);
                0
            };
            let signature = (kind, slots);
            if reach.fields != 0 || schema.replace(signature).is_some_and(|s| s != signature) {
                return Err("inconsistent material keyframes".into());
            }
            continue;
        }
        if schema.is_some() {
            return Err("inconsistent material keyframes".into());
        }
        let mut k = Reader(row);
        let mut fields = 0;
        let mut format = [None; 4];
        let mut inset = [0.; 4];
        let n = k.count()?;
        if !(1..=FIELDS).contains(&n) {
            return Err("unsupported animation keyframe fields".into());
        }
        for _ in 0..n {
            let tag = k.byte()?;
            if mode == Mode::StillLengths && !matches!(tag, 1 | 2) {
                return Err("unsupported symbolic keyframe composition".into());
            }
            if exit
                && !matches!(tag, 1 | 2 | 31 | 32 | PAINT_TURN | ZOOM | ALPHA)
                && !EXIT_GEOMETRY.contains(&tag)
                && !EXIT_INKS.contains(&tag)
            {
                return Err("unsupported exit keyframe field".into());
            }
            if matches!(tag, 52 | 63) && !exit || tag >= PAD {
                return Err("unsupported animation keyframe field".into());
            }
            let bit = 1 << index(tag)?;
            if fields & bit != 0 {
                return Err("duplicate animation keyframe field".into());
            }
            fields |= bit;
            match tag {
                12 if k.0.first() == Some(&2) => {
                    k.byte()?;
                    let src = k.artwork(raw, false)?;
                    let fit = k.image_fit(true)?;
                    reach.file_destination |= exit && i != 0;
                    if i == 0 || exit && reach.backdrop.is_none() {
                        reach.backdrop = Some((src, fit));
                    } else if !reach
                        .backdrop
                        .is_some_and(|(first, f)| f == fit && first.get(raw) == src.get(raw))
                    {
                        return Err(
                            "animated image background needs identical source and fit".into()
                        );
                    }
                    continue;
                }
                52 => {
                    let (_, extent) = k.shadow_stack(raw, true)?;
                    reach.shadow_extent = reach.shadow_extent.max(extent);
                    continue;
                }
                12 | 15 | 17 | 63 => {
                    if tag == 12 && (!exit && reach.backdrop.is_some() || k.byte()? != 0) {
                        return Err("expected a solid animated background".into());
                    }
                    if exit && k.0.first() == Some(&3) {
                        let (_, span) = k.ink(raw)?;
                        span.check_exit_stops(raw)?;
                        reach.exit_gradient = true;
                    } else {
                        k.color()?;
                    }
                    continue;
                }
                16 | 49 | 50 => {
                    reach.metric_key(tag, &mut k)?;
                    continue;
                }
                3 | 14 if exit => {
                    let start = decoration::Bytes::of(raw, k.0).start + 1;
                    let values = if tag == 3 { k.padding()? } else { k.quad()? };
                    // Both operands share a clock. Bound the actual sum on
                    // each edge, not unrelated maxima from different keys.
                    for (i, v) in values.into_iter().enumerate() {
                        inset[i] += v;
                        if reach.inset_at == 0 || inset[i] > reach.max_inset {
                            reach.max_inset = inset[i];
                            reach.inset_at = start + 8 * i as u32;
                        }
                    }
                    continue;
                }
                13 | 14 => {
                    if !exit {
                        format[2 + usize::from(tag - 13)] = k.0.first().copied();
                    }
                    let max = if tag == 13 {
                        &mut reach.max_radius
                    } else {
                        &mut reach.max_border
                    };
                    *max = k.quad()?.into_iter().fold(*max, f64::max);
                    continue;
                }
                3 => {
                    format[0] = k.0.first().copied();
                    reach.max_padding = k.padding()?.into_iter().fold(reach.max_padding, f64::max);
                    continue;
                }
                4 | 36 => {
                    if !exit {
                        format[1] = Some(tag);
                    }
                    for gap in k.spacing(tag)? {
                        reach.max_spacing = reach.max_spacing.max(gap.abs());
                    }
                    continue;
                }
                _ => (),
            }
            if matches!(tag, 1 | 2) {
                reach.size_key(tag, &mut k, mode != Mode::Run)?;
                continue;
            }
            let value = k.signed()?;
            match tag {
                31..=35 => reach.paint_scalar(tag, value)?,
                78 => {
                    if !(1. / 65536. ..=65536.).contains(&value) {
                        return Err("animated layout scale outside supported range".into());
                    }
                    let range = reach.scale_range.get_or_insert([value, value]);
                    range[0] = range[0].min(value);
                    range[1] = range[1].max(value);
                }
                _ => (),
            }
        }
        if box_format.replace(format).is_some_and(|old| old != format)
            || reach.fields != 0 && reach.fields != fields
        {
            return Err("inconsistent animation keyframes".into());
        }
        reach.fields = fields;
        if !k.0.is_empty() {
            return Err("trailing animation keyframe bytes".into());
        }
    }
    Ok(reach)
}
fn timing(r: &mut Reader, exit: bool) -> Result<(f64, Curve, Option<u32>)> {
    let ms = r.number()?;
    let curve = Curve::read(r)?;
    let repeat = r.byte()?;
    if exit && repeat != 0 {
        return Err("animate_exit repeat must be :once".into());
    }
    let cycles = match repeat {
        0 => Some(1),
        1 => None,
        2 => Some(r.long()? as u32),
        _ => return Err("invalid animation repeat".into()),
    };
    if !r.0.is_empty() {
        return Err("trailing animation bytes".into());
    }
    Ok((ms, curve, cycles))
}
fn check_duration(ms: f64, cycles: Option<u32>) -> Result<()> {
    let total = Duration::try_from_secs_f64(ms * f64::from(cycles.unwrap_or(1)) / 1000.)
        .map_err(|_| "invalid animation duration")?;
    if total.is_zero() || cycles == Some(0) || Instant::now().checked_add(total).is_none() {
        return Err("invalid animation duration or repeat".into());
    }
    Ok(())
}
// Exactly one length per row. The content endpoint comes from ordinary
// Column Reflow on entry and the installed local extent on removal.
pub(super) fn content_height(data: &[u8], exit: bool) -> Option<f64> {
    let mut r = Reader(data);
    if r.count().ok()? != 2 {
        return None;
    }
    let mut key = || {
        let mut row = Reader(r.block().ok()?);
        if row.count().ok()? != 1 || row.byte().ok()? != 2 {
            return None;
        }
        let length = row.animation_length(true).ok()?;
        row.0.is_empty().then_some(length)
    };
    let mut pair = [key()?, key()?];
    if exit {
        pair.reverse();
    }
    let [Length::Px(px), Length::Content] = pair else {
        return None;
    };
    let (ms, _, cycles) = timing(&mut r, true).ok()?;
    check_duration(ms, cycles).ok()?;
    (px <= ENTER_OFFSET_LIMIT).then_some(px)
}
// Geometry channels that sample the frozen declaration rather than the
// previous tick. Both spacing encodings have the same Reach bit.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::tree) struct ExitGeometry(u16);
impl ExitGeometry {
    const PADDING: u16 = 1;
    const SPACING: u16 = 2;
    const RADIUS: u16 = 4;
    const BORDER: u16 = 8;
    const TURN: u16 = 16;
    const ZOOM: u16 = 32;
    const FONT_SIZE: u16 = 64;
    const LETTER: u16 = 128;
    const WORD: u16 = 256;
    const SCALE: u16 = 512;
    const LAYOUT_TURN: u16 = 1024;

    fn of(reach: &Reach) -> Self {
        let flag = |tag, bit| if reach.has(tag) { bit } else { 0 };
        Self(
            flag(3, Self::PADDING)
                | flag(4, Self::SPACING)
                | flag(13, Self::RADIUS)
                | flag(14, Self::BORDER)
                | flag(PAINT_TURN, Self::TURN)
                | flag(ZOOM, Self::ZOOM)
                | flag(16, Self::FONT_SIZE)
                | flag(49, Self::LETTER)
                | flag(50, Self::WORD)
                | flag(78, Self::SCALE)
                | flag(LAYOUT_TURN, Self::LAYOUT_TURN),
        )
    }
    pub fn any(self) -> bool {
        self.0 != 0
    }
    pub fn padding(self) -> bool {
        self.0 & Self::PADDING != 0
    }
    pub fn spacing(self) -> bool {
        self.0 & Self::SPACING != 0
    }
    pub fn radius(self) -> bool {
        self.0 & Self::RADIUS != 0
    }
    pub fn border(self) -> bool {
        self.0 & Self::BORDER != 0
    }
    pub fn turn(self) -> bool {
        self.0 & Self::TURN != 0
    }
    pub fn zoom(self) -> bool {
        self.0 & Self::ZOOM != 0
    }
    pub fn pose(self) -> bool {
        self.turn() || self.zoom() || self.layout_turn()
    }
    pub fn font_size(self) -> bool {
        self.0 & Self::FONT_SIZE != 0
    }
    pub fn typography(self) -> bool {
        self.0 & (Self::FONT_SIZE | Self::LETTER | Self::WORD) != 0
    }
    pub fn layout_scale(self) -> bool {
        self.0 & Self::SCALE != 0
    }
    pub fn layout_turn(self) -> bool {
        self.0 & Self::LAYOUT_TURN != 0
    }
    pub fn fixed_metrics(self, a: &Attrs) -> scale::FixedMetrics {
        scale::FixedMetrics::new([
            !self.font_size() && a.font_size == scale::FontSize::Inherit,
            self.0 & Self::LETTER == 0 && a.font_spacing[0].is_none(),
            self.0 & Self::WORD == 0 && a.font_spacing[1].is_none(),
        ])
    }
}

pub(super) struct Exit {
    pub axes: Option<u8>,
    pub geometry: ExitGeometry,
    pub scale_upper: f32,
    pub length: f64,
    pub inset_at: u32,
    pub max_inset: f64,
    pub shadow_extent: f64,
    pub inks: Materials,
    pub gradient: bool,
    pub file: Option<(decoration::Bytes, ImageFit)>,
}
pub(super) fn validate_exit(raw: &[u8], data: &[u8]) -> Result<Exit> {
    let mut r = Reader(data);
    let reach = rows(&mut r, Mode::Exit, raw)?;
    let (ms, _, cycles) = timing(&mut r, true)?;
    check_duration(ms, cycles)?;
    let axes = u8::from(reach.has(1)) | (u8::from(reach.has(2)) << 1);
    if reach.wide_zoom {
        return Err("exit paint scale exceeds supported range".into());
    }
    let bounded = !reach.symbolic
        && reach.max_offset <= ENTER_OFFSET_LIMIT
        && reach.max_px.iter().all(|n| *n <= ENTER_OFFSET_LIMIT);
    if reach.has(LAYOUT_TURN) && axes != 0 && !bounded {
        return Err("layout rotation exit requires bounded pixel keys".into());
    }
    Ok(Exit {
        gradient: reach.exit_gradient,
        geometry: ExitGeometry::of(&reach),
        scale_upper: reach
            .scale_range
            .map_or(0., |r| scale::animated_range(r)[1]),
        length: reach
            .max_radius
            .max(reach.max_spacing)
            .max(reach.metric_bound()),
        max_inset: reach.max_inset,
        // A joint maximum is a sum, not a single readable operand.
        inset_at: if reach.has(3) && reach.has(14) {
            0
        } else {
            reach.inset_at
        },
        shadow_extent: reach.shadow_extent,
        axes: bounded.then_some(axes),
        inks: Materials::exit_inks(&reach),
        file: reach.backdrop.filter(|_| reach.file_destination),
    })
}
/// One-shot layout only needs the first row, but *every* endpoint and timing
/// field must validate. No fixed-stride Spec or live length track is built.
pub(super) struct StillLengths {
    first: [Option<Length>; 2],
    max: [f64; 2],
}
impl StillLengths {
    pub fn read(data: &[u8], owner: Shape) -> Result<Self> {
        let mut r = Reader(data);
        let reach = rows(&mut r, Mode::StillLengths, data)?;
        let (ms, _, cycles) = timing(&mut r, false)?;
        check_duration(ms, cycles)?;
        let mut r = Reader(data);
        let count = r.count()?;
        if matches!(owner, Shape::Row | Shape::Column) {
            let axis = usize::from(owner == Shape::Column);
            if count > 32
                || !reach.only(&[1 + axis as u8])
                || reach.max_px[axis] > ENTER_OFFSET_LIMIT
            {
                return Err("linear length keys require bounded main-axis rows".into());
            }
        }
        let mut k = Reader(r.block()?);
        let mut first = [None; 2];
        for _ in 0..k.count()? {
            let tag = k.byte()?;
            first[usize::from(tag - 1)] = Some(k.animation_length(true)?);
        }
        Ok(Self {
            first,
            max: reach.max_px,
        })
    }
    pub fn prepare(&self, a: &mut Attrs, largest: &mut [f64; 2], regular: bool) {
        for (i, first) in self.first.iter().enumerate() {
            largest[i] = largest[i].max(self.max[i]);
            if let Some(l) = *first
                && regular
            {
                a.declared_axes[i] = match l {
                    Length::Px(_) => DeclaredAxis::Pixel,
                    Length::Content => DeclaredAxis::Content,
                    _ => DeclaredAxis::Fill,
                };
                if i == 0 {
                    (a.sizing.width, a.line_floor) = (l, None);
                } else {
                    (a.sizing.height, a.height_floor) = (l, None);
                }
            }
        }
    }
}
impl Spec {
    // A joint pair has independent row order but exactly one key per axis.
    pub(super) fn box_keys(data: &[u8]) -> Option<([f64; 2], BoxGoal)> {
        let mut r = Reader(data);
        if r.count().ok()? != 2 {
            return None;
        }
        let mut dimensions = || {
            let mut row = Reader(r.block().ok()?);
            if row.count().ok()? != 2 {
                return None;
            }
            let mut values = [None; 2];
            for _ in 0..2 {
                let i = row.byte().ok()?.checked_sub(1)? as usize;
                *values.get_mut(i)? = Some(row.animation_length(true).ok()?);
            }
            row.0.is_empty().then_some([values[0]?, values[1]?])
        };
        let [Length::Px(w), Length::Px(h)] = dimensions()? else {
            return None;
        };
        if w.max(h) > ENTER_OFFSET_LIMIT {
            return None;
        }
        let goal = match dimensions()? {
            [Length::Fill, Length::Px(v)] if v <= ENTER_OFFSET_LIMIT => BoxGoal::Cross(0),
            [Length::Px(v), Length::Fill] if v <= ENTER_OFFSET_LIMIT => BoxGoal::Cross(1),
            [Length::Fill, Length::Fill] => BoxGoal::Fill,
            [Length::Content, Length::Content] => BoxGoal::Content,
            _ => return None,
        };
        let (ms, _, cycles) = timing(&mut r, false).ok()?;
        check_duration(ms, cycles).ok()?;
        let allowed = match goal {
            BoxGoal::Cross(_) => cycles.is_none(),
            BoxGoal::Content => cycles == Some(1),
            BoxGoal::Fill => true,
        };
        allowed.then_some(([w, h], goal))
    }
    pub fn cross_end(self, raw: &[u8]) -> f64 {
        let mut row = Reader(&self.row(raw, 1)[2..]);
        for _ in 0..2 {
            row.byte().unwrap();
            if let Length::Px(value) = row.animation_length(true).unwrap() {
                return value;
            }
        }
        unreachable!("validated numeric cross key")
    }
    // In a mixed two-row handoff, the allocation solver reads the
    // length while ordinary sampling reads opacity or layout scale. Field order is
    // immaterial; both belong to the same table and installed clock.
    pub(super) fn mixed_fill(data: &[u8], entering: bool) -> Option<(usize, bool)> {
        let mut r = Reader(data);
        if r.count().ok()? != 2 {
            return None;
        }
        let mut axis = None;
        let mut scale = None;
        for pixel in [entering, !entering] {
            let mut row = Reader(r.block().ok()?);
            if row.count().ok()? != 2 {
                return None;
            }
            let mut ink = false;
            let mut size = false;
            for _ in 0..2 {
                match row.byte().ok()? {
                    tag @ (ALPHA | 78) if !ink => {
                        let layout = tag == 78;
                        if scale.replace(layout).is_some_and(|prior| prior != layout) {
                            return None;
                        }
                        let value = row.signed().ok()?;
                        if layout {
                            if !entering || !(1. / 65536. ..=65536.).contains(&value) {
                                return None;
                            }
                        } else if !(0. ..=1.).contains(&value) {
                            return None;
                        }
                        ink = true;
                    }
                    tag @ (1 | 2) if !size => {
                        let i = usize::from(tag - 1);
                        if axis.replace(i).is_some_and(|old| old != i) {
                            return None;
                        }
                        let length = row.animation_length(true).ok()?;
                        if !matches!((length, pixel), (Length::Fill, false))
                            && !matches!((length,pixel),(Length::Px(v),true) if v<=ENTER_OFFSET_LIMIT)
                        {
                            return None;
                        }
                        size = true;
                    }
                    _ => return None,
                }
            }
            if !row.0.is_empty() {
                return None;
            }
        }
        let (ms, _, cycles) = timing(&mut r, false).ok()?;
        check_duration(ms, cycles).ok()?;
        axis.zip(scale).filter(|_| cycles == Some(1))
    }
    // Each single-length row costs eight framing/tag bytes, plus one f64
    // for px or weighted fill. The prefix popcount locates any segment in
    // constant time, including after missed cycles. No per-owner row index.
    fn pool_offset(mask: u32, i: usize) -> usize {
        8 * (i + (mask & ((1u32 << i) - 1)).count_ones() as usize)
    }
    pub(super) fn reflow_keys(data: &[u8]) -> Option<(usize, f64, u32)> {
        let (effect, mask, _) = Self::validate_pool(data, Shape::El).ok()?;
        let i = effect.keyframe_axis()?;
        let mut r = Reader(data);
        let count = r.count().ok()?;
        let mut first = None;
        for index in 0..count {
            match Reader(&r.block().ok()?[3..]).animation_length(true).ok()? {
                Length::Px(v) if index % 2 == 0 && v <= ENTER_OFFSET_LIMIT => {
                    first.get_or_insert(v);
                }
                Length::Fill if index % 2 == 1 => (),
                _ => return None,
            }
        }
        Some((i, first?, mask))
    }
    pub fn validate_pool(data: &[u8], shape: Shape) -> Result<(MotionEffect, u32, u32)> {
        let mut r = Reader(data);
        let n = r.count()?;
        if !(2..=32).contains(&n) {
            return Err("expected 2 to 32 allocation keyframes".into());
        }
        let mut weighted = false;
        let mut natural = false;
        let mut mask = 0;
        let mut joint = n == 2;
        let mut simple = matches!(n, 2 | 3);
        let mut pixel_start = false;
        let mut reverse = n == 2;
        let mut next = |i| -> Result<u8> {
            let row = r.block()?;
            let mut r = Reader(row);
            if r.count()? != 1 {
                return Err("expected one dimension keyframe".into());
            }
            let axis = r.byte()?;
            if !matches!(axis, 1 | 2) {
                return Err("expected width or height keyframe".into());
            }
            let l = r.animation_length(true)?;
            if !r.0.is_empty()
                || !matches!(l,Length::Px(v) if v<=CHANGE_WIDTH_LIMIT)
                    && l.weight().is_none()
                    && l != Length::Content
            {
                return Err("expected bounded pixel, content or fill length".into());
            }
            if shape != Shape::El
                && !(matches!((shape, axis), (Shape::Row, 1) | (Shape::Column, 2))
                    && (l == Length::Fill
                        || n == 2 && (l == Length::Content || l.weight().is_some())
                        || matches!(l,Length::Px(v) if v<=ENTER_OFFSET_LIMIT)))
            {
                return Err("viewport keys require bounded main-axis pixels or fill".into());
            }
            weighted |= shape != Shape::El && l != Length::Fill && l.weight().is_some();
            reverse &= if i == 0 {
                l.weight().is_some()
            } else {
                matches!(l, Length::Px(_))
            };
            if i == 0 {
                pixel_start = matches!(l, Length::Px(_));
            }
            simple &= if i == 1 {
                l == Length::Fill
            } else {
                matches!(l, Length::Px(_))
            };
            joint &= l.weight().is_some() || (i == 0 && pixel_start);
            natural |= l == Length::Content;
            if row.len() == 12 {
                mask |= 1u32 << i;
            }
            Ok(axis)
        };
        let axis = next(0)?;
        for i in 1..n {
            if next(i)? != axis {
                return Err("inconsistent dimension keyframes".into());
            }
        }
        let (ms, _, cycles) = timing(&mut r, false)?;
        check_duration(ms, cycles)?;
        if weighted && (!joint || pixel_start) {
            return Err("weighted parents need two fill keys".into());
        }
        if shape != Shape::El && natural {
            if cycles != Some(1) || !matches!(mask, 1 | 2) {
                return Err("content parent requires a once-only interval".into());
            }
            return Ok((MotionEffect::NaturalParent(axis - 1), mask, 0));
        }
        Ok((
            if shape == Shape::Row {
                MotionEffect::ViewportWidth
            } else if shape == Shape::Column {
                MotionEffect::ViewportHeight
            } else if axis == 1 {
                MotionEffect::RowKeyframes(natural)
            } else {
                MotionEffect::ColumnKeyframes(natural)
            },
            mask,
            match cycles {
                _ if weighted => WEIGHTED_PARENT,
                None if n == 2 && simple => LOOP_FORWARD,
                None if joint && pixel_start => WEIGHTED_LOOP,
                Some(1) if simple && n == 3 => FILL_TURN,
                Some(1) if simple => PIXEL_TO_FILL,
                Some(1) if joint && pixel_start => PIXEL_TO_WEIGHT,
                Some(1) if reverse => FILL_TO_PIXEL,
                Some(n) if joint && n > 1 && !pixel_start => RESTART_FILL,
                Some(_) if joint => 1,
                _ => 0,
            },
        ))
    }

    pub(super) fn decode(raw: &[u8], data: &[u8]) -> Result<(Self, Reach)> {
        let mut r = Reader(data);
        let reach = rows(&mut r, Mode::Run, raw)?;
        let spec = Self::read(raw, data)?;
        if reach.has(16) && !reach.only_paint_and_metrics() && spec.material.is_none() {
            return Err("font size keyframes require a metric table".into());
        }
        check_duration(spec.ms, spec.cycles)?;
        Ok((spec, reach))
    }
    pub(super) fn indexed_scalar(self) -> bool {
        self.material.is_none() && self.stride == 0 && self.frames > 32
    }
    pub(super) fn literal_pair(self, r: &Reach) -> Option<u8> {
        (self.frames == 2 && (self.cycles == Some(1) || self.cycles.is_none()))
            .then(|| {
                (0..2u8).find(|&axis| {
                    r.only(&[axis + 1]) && r.max_px[usize::from(axis)] <= ENTER_OFFSET_LIMIT
                })
            })
            .flatten()
    }
    pub(super) fn supports_enter(self, reach: &Reach) -> bool {
        self.material.is_none()
            && reach.backdrop.is_none()
            && reach.only(PAINT_FIELDS)
            && reach.bounded_pose()
    }
    pub(super) fn bounded_pixel_axes(self, r: &Reach) -> Option<u8> {
        let axes = u8::from(r.has(1)) | u8::from(r.has(2)) << 1;
        (axes != 0
            && self.material.is_none()
            && r.backdrop.is_none()
            && r.only(&[1, 2, 12, 15, 17, 31, 32, 33, 34, ALPHA])
            && r.max_px.iter().all(|v| *v <= ENTER_OFFSET_LIMIT)
            && r.bounded_pose())
        .then_some(axes)
    }
    // Hold the installed extent of animated axes when removing the clock.
    pub fn cut_axes(self, raw: &[u8]) -> u8 {
        if self.material.is_some_and(|t| !t.compound()) {
            return 0;
        }
        self.fields(raw, 0).fold(0, |axes, (tag, _)| match tag {
            1 => axes | 1,
            2 => axes | 2,
            _ => axes,
        })
    }
    pub fn sizes_axis(self, raw: &[u8], axis: usize) -> bool {
        self.cut_axes(raw) & (1 << axis) != 0
    }
    // Only the two-key, width-only finite entrance has a symbolic live slot.
    pub fn fill_entrance(raw: &[u8], data: &[u8]) -> bool {
        let Ok((MotionEffect::RowKeyframes(false), 1, _)) = Self::validate_pool(data, Shape::El)
        else {
            return false;
        };
        let Ok(s) = Self::read_rows(raw, data, Some(1), false) else {
            return false;
        };
        s.frames == 2
            && s.cycles == Some(1)
            && matches!(s.pool_lengths(raw,1,0.),[Length::Px(v),Length::Fill] if v<=ENTER_OFFSET_LIMIT)
    }
    pub fn from_exit(a: &Attrs, raw: &[u8], swatches: bool) -> Self {
        let data = Reader(&raw[a.exit_offset()..]).block().unwrap();
        let mut spec = Self::read_rows(raw, data, None, false).expect("validated exit");
        // The installed source can turn even a solid table into a material
        // table. Leave geometry and opacity on the same scalar clock.
        spec.material = swatches.then_some(a.exit_inks);
        spec
    }
    pub fn final_operand(self, raw: &[u8], field: Field) -> f64 {
        self.fields(raw, usize::from(self.frames) - 1)
            .find(|(tag, _)| *tag == field.tag())
            .expect("validated captured entrance field")
            .1
    }
    pub fn bind_fill_axis(captured: &declaration::Block, a: &mut Attrs) {
        let i = captured.attrs.mixed_fill_axis().unwrap();
        a.motion_effect = [
            MotionEffect::RowKeyframes(false),
            MotionEffect::ColumnKeyframes(false),
        ][i];
    }
    pub fn apply_enter(self, captured: &declaration::Block, pos: f64, a: &mut Attrs) {
        // The later declaration already contains regular row zero. An
        // opposite-space transform must not leak into the captured pose.
        if let MotionEffect::LayoutTransform(_) = a.motion_effect {
            a.rotation = Rotation::default();
            a.layout_scale = None;
            a.pose = Pose::default();
        } else if captured.attrs.enter_geometry & Subtree::ENTER_LAYOUT != 0
            && a.animation.follows()
        {
            a.pose = Pose::default();
        }
        if self.fill_scalar {
            Self::bind_fill_axis(captured, a);
        }
        if captured.attrs.content_enter() {
            a.motion_effect = MotionEffect::OpeningHeight;
            self.open_height(&captured.raw, pos, 0., a);
        } else if captured.attrs.has_fill_enter() {
            // Bind the captured allocation table; fitting installs its pixel width.
            a.motion_effect = MotionEffect::RowKeyframes(false);
            a.sizing.width = Length::Fill;
            a.line_floor = None;
        } else {
            self.apply(&captured.raw, pos, a);
        }
    }
    pub fn from_enter(a: &Attrs, raw: &[u8]) -> Self {
        if a.animation.follows() || a.change_enter() {
            let offset = a.shape_at[a.motion_effect.entrance_slot()] as usize;
            let data = Reader(&raw[offset..]).block().unwrap();
            Self::read_rows(
                raw,
                data,
                (a.has_fill_enter() || a.mixed_fill_axis().is_some()).then_some(1),
                false,
            )
            .expect("validated paired entrance")
        } else {
            Self::from_attrs(a, raw)
        }
    }
    // Typography can reflow inside the changed box, but cannot determine
    // its literal pixel target. The two clocks share only the sampled pose.
    pub(super) fn pairs_with_change(self, r: &Reach) -> bool {
        self.material.is_some_and(|t| !t.compound())
            || r.only_paint_and_metrics()
            || r.backdrop.is_some() && r.only(PAINT_FIELDS)
    }
    // On introduction of a second clock the old declaration may not carry
    // a paired effect. Inspect its validated regular row, not its current pose.
    pub(super) fn had_compatible_clock(a: &Attrs, raw: &[u8]) -> bool {
        a.motion_effect.paired_paint()
            || a.motion_effect.material() && Self::from_attrs(a, raw).cut_axes(raw) == 0
            || matches!(
                a.motion_effect,
                MotionEffect::PaintOnly(_) | MotionEffect::FontMetrics { .. }
            )
            || matches!(a.motion_effect, MotionEffect::None | MotionEffect::Alpha)
                && Self::from_attrs(a, raw)
                    .fields(raw, 0)
                    .all(|(tag, _)| PAINT_FIELDS.contains(&tag) || matches!(tag, 49 | 50))
    }
    pub fn from_attrs(a: &Attrs, raw: &[u8]) -> Self {
        let data = Reader(&raw[a.animation.offset()..]).block().unwrap();
        let mut spec = Self::read_rows(
            raw,
            data,
            (a.motion_effect.length_table() || a.mixed_fill_axis().is_some())
                .then_some(a.shape_at[3]),
            a.motion_effect.material() || a.animation.indexed(),
        )
        .expect("validated regular spec");
        if matches!(a.motion_effect, MotionEffect::BoxKeys(_)) || a.cross_keys() {
            spec.fill_scalar = false;
        }
        spec
    }
    fn read(raw: &[u8], data: &[u8]) -> Result<Self> {
        Self::read_rows(raw, data, None, true)
    }
    fn read_rows(raw: &[u8], data: &[u8], pool: Option<u32>, inspect_rows: bool) -> Result<Self> {
        let mut r = Reader(data);
        let frames = r.count()? as u16;
        if frames < 2 {
            return Err("animation needs at least two keyframes".into());
        }
        let last = usize::from(frames) - 1;
        let mut fill_scalar = false;
        let (material, stride) = if let Some(mask) = pool {
            if frames == 2 {
                fill_scalar = Reader(r.block()?).count()? == 2;
            } else {
                r.take(Self::pool_offset(mask, last))?;
            }
            (None, 0)
        } else {
            let compound = if inspect_rows {
                compound::detect(Reader(r.0), usize::from(frames))
            } else {
                None
            };
            let kind = if inspect_rows && compound.is_none() {
                Material::table(Reader(r.0), usize::from(frames))?
            } else {
                None
            };
            let row = r.block()?;
            let stride = 4 + row.len();
            let stride = if inspect_rows || frames <= 32 {
                // Walk the framing at admission. Fixed-width tracks still
                // jump directly to their endpoints on reconstruction.
                let mut same = true;
                for _ in 1..last {
                    same &= 4 + r.block()?.len() == stride;
                }
                if same { stride } else { 0 }
            } else {
                r.take((last - 1) * stride)?;
                stride
            };
            (compound.or_else(|| kind.map(Into::into)), stride)
        };
        r.block()?;
        let (ms, curve, cycles) = timing(&mut r, false)?;
        Ok(Self {
            bytes: decoration::Bytes::of(raw, data),
            frames,
            fill_scalar,
            material,
            stride,
            curve,
            ms,
            cycles,
        })
    }
    pub fn identical(self, raw: &[u8], other: Self, next: &[u8]) -> bool {
        self.bytes.get(raw) == other.bytes.get(next)
    }
    pub fn same(self, raw: &[u8], other: Self, next: &[u8]) -> bool {
        let (a, b) = (self.bytes.get(raw), other.bytes.get(next));
        if a == b {
            return true;
        }
        if self.material.is_some() || other.material.is_some() {
            return false;
        }
        if self.frames != other.frames || self.stride != other.stride {
            return false;
        }
        // Compare validated rows in one pass. A variable stride cannot locate
        // the timing suffix, and seeking each row from zero would be quadratic.
        let (mut a, mut b) = (Reader(&a[2..]), Reader(&b[2..]));
        let values = |spec: Self, row: &[u8]| {
            let mut values = [None; FIELDS];
            for (tag, x) in spec.row_fields(row) {
                values[index(tag).unwrap()] = Some(x);
            }
            values
        };
        (0..self.frames)
            .all(|_| values(self, a.block().unwrap()) == values(other, b.block().unwrap()))
            && a.0 == b.0
    }
    pub(in crate::tree) fn first_scale(self, raw: &[u8]) -> f32 {
        let (78, value) = self.fields(raw, 0).next().unwrap() else {
            unreachable!("qualified layout scale key")
        };
        value as f32
    }
    pub fn pool_lengths(self, raw: &[u8], mask: u32, pos: f64) -> [Length; 2] {
        let i = self.segment_index(pos);
        let off = self.bytes.start as usize + 2 + Self::pool_offset(mask, i);
        let mut r = Reader(&raw[off..]);
        std::array::from_fn(|_| {
            let data = r.block().unwrap();
            let prefix = if matches!(data[2], ALPHA | 78) { 9 } else { 0 };
            Reader(&data[3 + prefix..]).animation_length(true).unwrap()
        })
    }
    pub fn pool_sample_since(self, pos: f64, ends: [f32; 2], anchor: f64) -> f32 {
        let pos = self.segment_phase(pos);
        let [a, b] = ends.map(f64::from);
        let u = if anchor == 0. {
            self.curve.ease(pos)
        } else if pos >= 1. {
            1.
        } else if pos <= anchor {
            0.
        } else {
            let t = pos.max(anchor);
            let p = anchor;
            let linear = (t - p) / (1. - p);
            // Factored remaining eased interval; no cancellation near completion.
            match self.curve {
                Curve::Linear => linear,
                Curve::In => linear * (t * t + t * p + p * p) / (1. + p + p * p),
                Curve::Out => 1. - ((1. - t) / (1. - p)).powi(3),
                Curve::InOut if p >= 0.5 => 1. - ((1. - t) / (1. - p)).powi(3),
                Curve::InOut if t >= 0.5 => 1. - 4. * (1. - t).powi(3) / (1. - 4. * p.powi(3)),
                Curve::InOut => 4. * (t - p) * (t * t + t * p + p * p) / (1. - 4. * p.powi(3)),
            }
            .clamp(0., 1.)
        };
        (a + (b - a) * u) as f32
    }
    pub(super) fn loops(self) -> bool {
        self.cycles.is_none()
    }
    pub fn loop_cycle(self, elapsed: Duration) -> Option<u64> {
        self.cycles
            .is_none()
            .then(|| (elapsed.as_secs_f64() * 1000. / self.ms) as u64)
    }
    pub fn cycle_offset(self, cycle: u32) -> Duration {
        Duration::from_secs_f64(self.ms * f64::from(cycle) / 1000.)
    }
    pub fn eased(self, pos: f64) -> f64 {
        self.segment(pos).1
    }
    pub fn position(self, elapsed: Duration) -> (f64, bool, u32) {
        let elapsed = elapsed.as_secs_f64() * 1000.;
        let done = self
            .cycles
            .is_some_and(|n| elapsed >= self.ms * f64::from(n));
        let phase = if done {
            1.
        } else {
            (elapsed % self.ms) / self.ms
        };
        let cycle = match self.cycles {
            Some(n) if n > 1 => ((elapsed / self.ms) as u32).min(n - 1),
            _ => 0,
        };
        (phase * f64::from(self.frames - 1), done, cycle)
    }
    fn row(self, raw: &[u8], i: usize) -> &[u8] {
        let at = self.bytes.start as usize + 2 + i * self.stride;
        let mut r = Reader(&raw[at..]);
        if self.stride == 0 {
            for _ in 0..i {
                r.block().unwrap();
            }
        }
        r.block().unwrap()
    }
    fn fields(self, raw: &[u8], i: usize) -> impl Iterator<Item = (u8, f64)> + '_ {
        self.row_fields(self.row(raw, i))
    }
    fn row_fields(self, row: &[u8]) -> impl Iterator<Item = (u8, f64)> + '_ {
        let mut data = &row[2..];
        if self.fill_scalar {
            data = if matches!(data[0], ALPHA | 78) {
                &data[..9]
            } else {
                &data[data.len() - 9..]
            };
        }
        std::iter::from_fn(move || {
            while let Some((&tag, rest)) = data.split_first()
                && self.material.is_some_and(|t| {
                    t.compound() && Material::for_tag(tag).is_some_and(|k| t.has(k))
                })
            {
                let mut r = Reader(rest);
                compound::sample(tag, &mut r);
                data = r.0;
            }
            let (&tag, rest) = data.split_first()?;
            let skip = usize::from(matches!(tag, 1 | 2)); // validated pixel discriminator
            let ink = matches!(tag, 12 | 15 | 17);
            let mut packed = None;
            if let [12, 2, _, hi, lo, ..] = data {
                // The source and fit were checked at admission. Only the
                // constant-size header is read on a pulse.
                packed = Some(FILE);
                data = &data[6 + usize::from(u16::from_be_bytes([*hi, *lo]))..];
            } else if ink {
                let mut r = Reader(&rest[usize::from(tag == 12)..]);
                packed = Some(f64::from(r.color().unwrap()));
                data = r.0;
            }
            let (base, n, uniform, prefix) = match tag {
                13 | 14 => (if tag == 13 { RADIUS } else { BORDER }, 4, rest[0] == 0, 1),
                3 => (PAD, 4, rest[0] == 0, 1),
                4 | 36 => (GAP, 2, tag == 4, 0),
                _ => (tag, 1, false, skip),
            };
            let values = if ink {
                &[][..]
            } else {
                let (values, tail) = rest[prefix..].split_at(if uniform { 8 } else { 8 * n });
                data = tail;
                values
            };
            Some((0..n).map(move |i| {
                let j = if uniform { 0 } else { 8 * i };
                (
                    base + i as u8,
                    packed.unwrap_or_else(|| {
                        f64::from_be_bytes(values[j..j + 8].try_into().unwrap())
                    }),
                )
            }))
        })
        .flatten()
    }
    pub fn segment_index(self, pos: f64) -> usize {
        (pos as usize).min(usize::from(self.frames) - 2)
    }
    pub fn segment_phase(self, pos: f64) -> f64 {
        pos - self.segment_index(pos) as f64
    }
    pub fn once_pair(self) -> bool {
        self.once() && self.frames == 2
    }
    pub fn once(self) -> bool {
        self.cycles == Some(1)
    }
    pub fn remaining_seconds(self, pos: f64) -> f64 {
        self.ms / 1000. * (1. - pos / f64::from(self.frames - 1))
    }
    fn segment(self, pos: f64) -> (usize, f64) {
        let i = self.segment_index(pos);
        let t = pos - i as f64;
        let u = self.curve.ease(t);
        (i, u)
    }
    fn payload(self, raw: &[u8], i: usize, k: Material) -> &[u8] {
        let row = self.row(raw, i);
        if self.material.unwrap().compound() {
            compound::payload(Reader(row), k)
        } else {
            k.payload(&row[3..])
        }
    }
    pub(super) fn material_span(self, raw: &[u8], k: Material) -> decoration::Bytes {
        decoration::Bytes::of(raw, self.payload(raw, 0, k))
    }
    pub fn blend(self, raw: &[u8], pos: f64, kind: Material) -> Blend<'_> {
        let (i, u) = self.segment(pos);
        Blend {
            kind,
            from: self.payload(raw, i, kind),
            to: self.payload(raw, i + 1, kind),
            u,
        }
    }
    pub fn exit_ink_bytes(
        policy: &declaration::Block,
        installed: &Attrs,
        raw: &[u8],
    ) -> Result<([u16; 4], u32)> {
        let a = &policy.attrs;
        let shadows = a.exit_inks.has(Material::Shadows);
        let row = if a.gradient_exit() || shadows {
            Self::max_exit_row(policy)
        } else {
            0
        };
        let shadow_bytes = if shadows {
            material::exit_shadow_bytes(installed.decor.shadows.get(raw), row)?
        } else {
            0
        };
        let stops = if a.gradient_exit() {
            // Count, tag and gradient header/angle use at least 16 bytes.
            // Even a named stop has a tag and a two-byte string length.
            ((row - 16) / 3).clamp(2, decoration::INLINE_STOPS)
        } else {
            0
        };
        let bound = |kind: Material| -> Result<u16> {
            if !a.exit_inks.has(kind) {
                return Ok(0);
            }
            let source = kind.source_span(installed).check_exit_stops(raw)?;
            // Canonical RGBA solid, one lifted gradient, or two weighted ramps.
            let bytes = match (stops, source) {
                (0, 0) => 5,
                (0, n) => 13 + 5 * n,
                _ => 2 + 2 * 13 + 5 * (stops + stops.max(source)),
            };
            // An untinted start also carries the coverage of the first tint.
            let original = kind == Material::Svg
                && installed.svg_color.is_none()
                && installed.svg_gradient.len == 0;
            Ok((bytes + 2 * usize::from(original)) as u16)
        };
        Ok((
            [
                bound(Material::Background)?,
                bound(Material::Border)?,
                bound(Material::Font)?,
                bound(Material::Svg)?,
            ],
            shadow_bytes,
        ))
    }
    // Bound each canonical ramp by the number of stops that fit its
    // framed row. Only short tables may require walking row headers.
    fn max_exit_row(policy: &declaration::Block) -> usize {
        let raw = &policy.raw;
        let spec = Self::from_exit(&policy.attrs, raw, true);
        let last = usize::from(spec.frames) - 1;
        if spec.stride == 0 {
            let mut rows = Reader(&spec.bytes.get(raw)[2..]);
            (0..=last)
                .map(|_| rows.block().unwrap().len())
                .max()
                .unwrap()
        } else {
            (spec.stride - 4).max(spec.row(raw, last).len())
        }
    }
    pub fn visit_exit_ink(
        self,
        policy: &[u8],
        pos: f64,
        kind: Material,
        (installed, raw): (&Attrs, &[u8]),
        mut emit: impl FnMut(&[u8]),
    ) {
        let mut blend = self.blend(policy, pos, kind);
        if kind == Material::Shadows {
            if self.segment_index(pos) == 0 {
                blend.from = installed.decor.shadows.get(raw);
            }
            return blend.visit_exit_shadows(emit);
        }
        let solid;
        if self.segment_index(pos) == 0 {
            let span = kind.source_span(installed);
            blend.from = if kind == Material::Background && installed.shows_backdrop() {
                &[]
            } else if span.len == 0 {
                let color = match kind {
                    Material::Svg if installed.svg_color.is_none() => {
                        emit(&[decoration::TINT_COVERAGE, (blend.u * 255.).round() as u8]);
                        blend.from = blend.to;
                        return blend.visit_exit(emit);
                    }
                    Material::Svg => installed.svg_color,
                    Material::Background => installed.background,
                    Material::Border => installed.decor.border_color,
                    Material::Font => Some(installed.color.unwrap_or(0xff)),
                    _ => unreachable!("validated exit ink"),
                };
                let [r, g, b, a] = color.unwrap_or(0).to_be_bytes();
                solid = [1, r, g, b, a];
                &solid
            } else {
                span.get(raw)
            };
        }
        blend.visit_exit(emit);
    }
    pub fn apply(self, raw: &[u8], pos: f64, a: &mut Attrs) -> bool {
        self.apply_selected(raw, pos, a, None, 0)
    }
    pub fn open_height(self, raw: &[u8], pos: f64, content: f64, a: &mut Attrs) {
        let (_, start) = self.fields(raw, 0).next().unwrap();
        a.sizing.height = Length::Px(start + (content - start) * self.eased(pos));
    }
    pub fn apply_exit(
        self,
        source: &declaration::Block,
        pos: f64,
        a: &mut Attrs,
        from: motion::exit::Pose,
        installed: Option<&declaration::Record>,
    ) -> bool {
        if source.attrs.content_exit() {
            let (_, end) = self.fields(&source.raw, 1).next().unwrap();
            let start = from.length(1);
            let height = Length::Px(start + (end - start) * self.eased(pos));
            return std::mem::replace(&mut a.sizing.height, height) != height;
        }
        if self.material.is_some_and(|t| t.has(Material::Background)) && a.backdrop.len != 0 {
            let pair = self.blend(&source.raw, pos, Material::Background);
            let file = if self.segment_index(pos) == 0 {
                from.starts_on_file()
            } else {
                pair.from.is_empty()
            };
            a.backdrop_mix = backdrop_mix(file, pair.to.is_empty(), pair.u);
        }
        self.apply_selected(&source.raw, pos, a, Some((from, installed)), 0)
    }
    pub fn apply_selected(
        self,
        raw: &[u8],
        pos: f64,
        a: &mut Attrs,
        from: Option<(motion::exit::Pose, Option<&declaration::Record>)>,
        masked: u8,
    ) -> bool {
        // Advance the clock behind a solid override without dirtying covered
        // gradients. Revealing one reads the current phase directly into the scene.
        let material_dirty = self.material.is_some_and(|table| table.visible(masked));
        if self.material.is_some_and(|t| !t.compound()) {
            return material_dirty;
        }
        let (i, u) = self.segment(pos);
        let mut start = [0.; FIELDS];
        let root = from.and_then(|(_, root)| root);
        let frozen = root.map(|r| r.block.styled(r.frozen_style));
        let mut installed_padding = None;
        for (tag, x) in self.fields(raw, i) {
            start[index(tag).unwrap()] = if let Some((p, _)) = from.filter(|_| i == 0) {
                let frozen = frozen.unwrap_or(a);
                match tag {
                    1 | 2 if p.local_box() => {
                        let Length::Px(px) = frozen.sizing.axis(usize::from(tag - 1)) else {
                            unreachable!("validated local exit axis")
                        };
                        px
                    }
                    1 | 2 => p.length(usize::from(tag - 1)),
                    RADIUS..=137 => frozen.decor.radius[usize::from(tag - RADIUS)],
                    BORDER..=141 => frozen.decor.border[usize::from(tag - BORDER)],
                    GAP..=133 => frozen.sizing.spacing[usize::from(tag - GAP)],
                    PAD..=131 => installed_padding.get_or_insert_with(|| {
                        frozen.authored_padding(&root.expect("installed padding source").block.raw)
                    })[usize::from(tag - PAD)],
                    12 => p.background().map_or(FILE, f64::from),
                    16 => frozen.font_size.local().expect("installed size"),
                    49 | 50 => {
                        frozen.font_spacing[usize::from(tag - 49)].expect("installed spacing")
                    }
                    31 | 32 => p.offset()[(tag - 31) as usize],
                    PAINT_TURN => frozen.pose.angle(),
                    ZOOM => f64::from(frozen.pose.zoom),
                    78 => frozen.layout_scale.map_or(1., scale::Factor::value),
                    LAYOUT_TURN => frozen.pose.layout_angle(),
                    35 => p.alpha(),
                    _ => x,
                }
            } else {
                x
            };
        }
        let mut changed = false;
        let mut pad = None;
        let mut border = false;
        let before = (a.offset, a.rotation, a.pose, a.opacity);
        for (tag, y) in self.fields(raw, i + 1) {
            let x = start[index(tag).unwrap()];
            let ink = match tag {
                12 => states::BACKGROUND,
                17 => states::FONT,
                ALPHA => states::OPACITY,
                15 => states::BORDER,
                _ => 0,
            };
            if masked & ink != 0 {
                continue;
            }
            if tag == 12 && (x == FILE || y == FILE) {
                if from.is_none() {
                    continue; // Regular file rows are identical and bound statically.
                }
                let mix = backdrop_mix(x == FILE, y == FILE, u);
                let color = (mix != 0).then_some(if x == FILE { y } else { x } as u32);
                changed |= std::mem::replace(&mut a.backdrop_mix, mix) != mix;
                changed |= std::mem::replace(&mut a.background, color) != color;
                continue;
            }
            if matches!(tag, 12 | 15 | 17) {
                let a0 = (x as u32).to_be_bytes();
                let b = (y as u32).to_be_bytes();
                let color = Some(u32::from_be_bytes(std::array::from_fn(|i| {
                    (f64::from(a0[i]) + (f64::from(b[i]) - f64::from(a0[i])) * u).round() as u8
                })));
                let (v, g) = if tag == 12 {
                    if a.backdrop.len != 0 && (from.is_some() || a.file_exit()) {
                        changed |= std::mem::replace(&mut a.backdrop_mix, 255) != 255;
                    } else if !self.material.is_some_and(|t| t.compound()) {
                        changed |= a.backdrop.len != 0;
                        a.backdrop = Default::default();
                    }
                    (&mut a.background, &mut a.decor.background_gradient)
                } else if tag == 15 {
                    (&mut a.decor.border_color, &mut a.decor.border_gradient)
                } else {
                    (&mut a.color, &mut a.font_gradient)
                };
                changed |= *v != color || g.len != 0;
                *v = color;
                *g = Default::default();
                continue;
            }
            let value = interpolate(x, y, u);
            match tag {
                1 | 2 => {
                    let (axis, floor) = if tag == 1 {
                        (&mut a.sizing.width, &mut a.line_floor)
                    } else {
                        (&mut a.sizing.height, &mut a.height_floor)
                    };
                    // A plain pixel length has no intrinsic fill floor, even
                    // when the underlying declaration was a bounded fill.
                    changed |= *axis != Length::Px(value) || floor.is_some();
                    *axis = Length::Px(value);
                    *floor = None;
                }
                PAD..=131 => {
                    let i = usize::from(tag - PAD);
                    pad.get_or_insert([0.; 4])[i] = value;
                }
                RADIUS..=137 => {
                    let v = &mut a.decor.radius[usize::from(tag - RADIUS)];
                    changed |= *v != value;
                    *v = value;
                }
                BORDER..=141 => {
                    let v = &mut a.decor.border[usize::from(tag - BORDER)];
                    changed |= *v != value;
                    *v = value;
                    border = true;
                }
                GAP..=133 => {
                    let i = usize::from(tag - GAP);
                    changed |= a.sizing.spacing[i] != value;
                    a.sizing.spacing[i] = value;
                }
                16 => {
                    let size = if i == 0
                        && u < 1.
                        && let Some(scale::FontSize::FromDefault { remaining, .. }) =
                            frozen.map(|a| a.font_size)
                    {
                        scale::FontSize::FromDefault {
                            px: value,
                            remaining: (f64::from(remaining) * (1. - u)) as f32,
                        }
                    } else {
                        scale::FontSize::Px(value)
                    };
                    changed |= a.font_size != size;
                    a.font_size = size;
                }
                31 | 32 => a.offset[(tag - 31) as usize] = value,
                49 | 50 => {
                    let gap = &mut a.font_spacing[usize::from(tag - 49)];
                    changed |= *gap != Some(value);
                    *gap = Some(value);
                }
                PAINT_TURN => {
                    a.pose.set_angle(value);
                }
                78 => {
                    let next = Some(scale::Factor::from_positive(value));
                    changed |= a.layout_scale != next;
                    a.layout_scale = next;
                }
                LAYOUT_TURN => a.set_layout_angle(value),
                ZOOM => a.pose.zoom = value as f32,
                ALPHA => a.opacity = decoration::opacity(value),
                _ => unreachable!(),
            }
        }
        // Layout consumes the sum, independent of wire order. Never derive
        // authored padding by subtracting a rounded previous border sample.
        if let Some(pad) =
            pad.or_else(|| border.then(|| a.authored_padding(root.map_or(raw, |r| &r.block.raw))))
        {
            let inset = std::array::from_fn(|i| pad[i] + a.decor.border[i]);
            changed |= a.sizing.padding != inset;
            a.sizing.padding = inset;
        }
        if let Some(frozen) = frozen {
            a.image_host_clip =
                frozen.image_host_clip || a.clips_media() || pad.is_some_and(|p| p != [0.; 4]);
        }
        material_dirty || changed || before != (a.offset, a.rotation, a.pose, a.opacity)
    }

    // At removal only, recover a regular padding sample before the border was
    // added. This uses the same segment, easing and arithmetic as playback.
    pub fn padding_sample(self, raw: &[u8], pos: f64) -> [f64; 4] {
        let (i, u) = self.segment(pos);
        let row = |index| {
            self.fields(raw, index)
                .filter(|(tag, _)| matches!(*tag, PAD..=131))
                .fold([0.; 4], |mut pad, (tag, v)| {
                    pad[usize::from(tag - PAD)] = v;
                    pad
                })
        };
        let (a, b) = (row(i), row(i + 1));
        std::array::from_fn(|j| interpolate(a[j], b[j], u))
    }
}

fn interpolate(x: f64, y: f64, u: f64) -> f64 {
    if u == 1. {
        y
    } else if x.signum() == y.signum() {
        x + (y - x) * u
    } else {
        x * (1. - u) + y * u
    }
}
