//! A bounded variable row uses its existing field and row framing. No payload
//! offsets or copies are kept on passive mounts or accumulated across frames.
use super::*;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(in crate::tree) struct Materials(u8);
const COMPOUND: u8 = 128;
impl Materials {
    pub(super) fn exit_inks(reach: &Reach) -> Self {
        EXIT_INKS
            .into_iter()
            .filter(|&tag| reach.has(tag))
            .fold(Self::default(), |mask, tag| {
                let kind = Material::for_tag(tag).unwrap();
                Self(COMPOUND | mask.0 | Self::from(kind).0)
            })
    }
    pub fn check_sources(self, a: &Attrs, raw: &[u8]) -> Result<()> {
        if self.0 == 0 {
            return Ok(());
        }
        for kind in self.kinds() {
            let span = kind.source_span(a);
            if kind == Material::Shadows {
                material::check_exit_shadows(span.get(raw))?;
            } else {
                span.check_exit_stops(raw)?;
            }
        }
        Ok(())
    }
    pub fn compound(self) -> bool {
        self.0 & COMPOUND != 0
    }
    pub fn has(self, k: Material) -> bool {
        self.0 & (1 << k as u8) != 0
    }
    pub(super) fn visible(self, masked: u8) -> bool {
        masked == 0
            || self.kinds().any(|kind| match kind {
                Material::Background => masked & states::BACKGROUND == 0,
                Material::Font => masked & states::FONT == 0,
                Material::Border => masked & states::BORDER == 0,
                Material::Svg | Material::Shadows => true,
            })
    }
    pub fn kinds(self) -> impl Iterator<Item = Material> {
        [
            Material::Background,
            Material::Border,
            Material::Font,
            Material::Svg,
            Material::Shadows,
        ]
        .into_iter()
        .filter(move |&k| self.has(k))
    }
}
impl From<Material> for Materials {
    fn from(k: Material) -> Self {
        Self(1 << k as u8)
    }
}
impl Material {
    pub(super) fn for_tag(tag: u8) -> Option<Self> {
        Some(match tag {
            12 => Self::Background,
            15 => Self::Border,
            17 => Self::Font,
            52 => Self::Shadows,
            63 => Self::Svg,
            _ => return None,
        })
    }
    pub(in crate::tree) fn source_span(self, a: &Attrs) -> decoration::Bytes {
        match self {
            Self::Background => a.decor.background_gradient,
            Self::Border => a.decor.border_gradient,
            Self::Font => a.font_gradient,
            Self::Svg => a.svg_gradient,
            Self::Shadows => a.decor.shadows,
        }
    }
    pub(in crate::tree) fn span(self, a: &mut Attrs) -> &mut decoration::Bytes {
        match self {
            Self::Background => &mut a.decor.background_gradient,
            Self::Border => &mut a.decor.border_gradient,
            Self::Font => &mut a.font_gradient,
            Self::Svg => &mut a.svg_gradient,
            Self::Shadows => &mut a.decor.shadows,
        }
    }
}
// Returns just one validated field, without interpreting a following tag as data.
fn take<'a>(tag: u8, r: &mut Reader<'a>) -> Result<&'a [u8]> {
    let data = r.0;
    match tag {
        1 | 2 => {
            r.take(9)?;
        }
        12 | 15 | 17 | 63 => {
            if tag == 12 && r.byte()? != 0 {
                return Err("expected animated background ink".into());
            }
            r.ink(data)?;
        }
        52 => {
            r.shadows(data)?;
        }
        3 => {
            r.padding()?;
        }
        13 | 14 => {
            r.quad()?;
        }
        4 | 36 => {
            r.spacing(tag)?;
        }
        16 | 31..=35 | 49 | 50 => {
            r.take(8)?;
        }
        _ => return Err("unsupported compound material field".into()),
    }
    Ok(&data[..data.len() - r.0.len()])
}
// Scalar paint tables keep their original decoder. Look ahead for a gradient
// only among compatible ink, box and paint fields.
pub(super) fn detect(mut r: Reader, frames: usize) -> Option<Materials> {
    let mut mask = 0;
    for _ in 0..frames {
        let mut row = Reader(r.block().ok()?);
        let n = row.count().ok()?;
        if !(2..=19).contains(&n) {
            return None;
        }
        for _ in 0..n {
            let tag = row.byte().ok()?;
            if !matches!(tag, 1..=4 | 12..=17 | 31..=36 | 49 | 50 | 52 | 63) {
                return None;
            }
            let data = take(tag, &mut row).ok()?;
            if let Some(k) = Material::for_tag(tag)
                && (matches!(k, Material::Shadows | Material::Svg)
                    || k.payload(data).first() == Some(&3))
            {
                mask |= 1 << k as u8;
            }
        }
    }
    (mask != 0).then_some(Materials(mask | COMPOUND))
}
pub(super) fn validate(r: &mut Reader, frames: usize, table: Materials) -> Result<Reach> {
    let mut reach = Reach::default();
    let mut shadows = material::ShadowRows::new();
    let mut counts = [None; 5];
    let mut bytes = [0; 5];
    let mut box_form = None;
    for _ in 0..frames {
        let mut row = Reader(r.block()?);
        let n = row.count()?;
        let mut fields = 0;
        let mut form = [None; 4];
        for _ in 0..n {
            let tag = row.byte()?;
            let data = take(tag, &mut row)?;
            let bit = 1 << index(tag)?;
            if fields & bit != 0 {
                return Err("duplicate animation keyframe field".into());
            }
            fields |= bit;
            if let Some(k) = Material::for_tag(tag) {
                if !table.has(k) {
                    continue;
                }
                let i = k as usize;
                let size = if k == Material::Shadows {
                    let (n, size, extent) = shadows.check(data)?;
                    if counts[i].replace(n).is_some_and(|p| p != n) {
                        return Err("inconsistent shadow count".into());
                    }
                    reach.shadow_extent = extent.max(reach.shadow_extent);
                    size
                } else {
                    let (n, _) = k.check_ink(data)?;
                    if n != 0 && counts[i].replace(n).is_some_and(|p| p != n) {
                        return Err("inconsistent gradient stop count".into());
                    }
                    k.payload(data).len().max(13 + 5 * n.max(2))
                };
                bytes[i] = size.max(bytes[i]);
            } else {
                let mut v = Reader(data);
                match tag {
                    1 | 2 => reach.size_key(tag, &mut v, false)?,
                    16 | 49 | 50 => reach.metric_key(tag, &mut v)?,
                    31..=35 => reach.paint_scalar(tag, v.signed()?)?,
                    3 => {
                        form[0] = Some(data[0]);
                        reach.max_padding =
                            v.padding()?.into_iter().fold(reach.max_padding, f64::max);
                    }
                    4 | 36 => {
                        form[1] = Some(tag);
                        for gap in v.spacing(tag)? {
                            reach.max_spacing = reach.max_spacing.max(gap.abs());
                        }
                    }
                    13 | 14 => {
                        form[2 + usize::from(tag - 13)] = Some(data[0]);
                        let max = if tag == 13 {
                            &mut reach.max_radius
                        } else {
                            &mut reach.max_border
                        };
                        *max = v.quad()?.into_iter().fold(*max, f64::max);
                    }
                    _ => unreachable!(),
                }
            }
        }
        if !row.0.is_empty()
            || reach.fields != 0 && reach.fields != fields
            || box_form.replace(form).is_some_and(|old| old != form)
        {
            return Err("inconsistent compound material rows".into());
        }
        reach.fields = fields;
    }
    reach.max_material = bytes.into_iter().sum();
    Ok(reach)
}
// Unlike regular compound tables, validated exits may include layout
// transforms and one independently bound file.
pub(super) fn sample<'a>(tag: u8, r: &mut Reader<'a>) -> &'a [u8] {
    match (tag, r.0) {
        (78 | LAYOUT_TURN, _) => r.take(8).unwrap(),
        (12, [2, _, hi, lo, ..]) => r
            .take(5 + usize::from(u16::from_be_bytes([*hi, *lo])))
            .unwrap(),
        _ => take(tag, r).unwrap(),
    }
}
pub(super) fn payload(mut r: Reader<'_>, k: Material) -> &[u8] {
    for _ in 0..r.count().unwrap() {
        let tag = r.byte().unwrap();
        let field = sample(tag, &mut r);
        if Material::for_tag(tag) == Some(k) {
            // File pixels live at the background site, not in the swatch.
            if k == Material::Background && field[0] == 2 {
                return &[];
            }
            return k.payload(field);
        }
    }
    unreachable!("validated compound field")
}

// The accepted bytes stay intact (including their original field order).
// Share immutable program metadata across occurrences and pinned versions;
// only a variable-length table needs a directory of row starts.
#[derive(Debug)]
pub(in crate::tree) enum Code {
    Plain(declaration::Raw),
    Table(Box<Table>),
}
#[derive(Debug)]
pub(in crate::tree) struct Table {
    raw: declaration::Raw,
    spec: Spec,
    offsets: Box<[u32]>,
}
impl std::ops::Deref for Code {
    type Target = declaration::Raw;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Plain(raw) => raw,
            Self::Table(t) => &t.raw,
        }
    }
}
impl Code {
    fn program(a: &Attrs, raw: &[u8]) -> Option<Spec> {
        (a.motion_effect.material() || a.animation.indexed())
            .then(|| Spec::from_attrs(a, raw))
            .filter(|s| s.stride == 0 || s.material.is_some_and(Materials::compound))
    }
    pub fn credit(a: &Attrs, raw: &[u8]) -> usize {
        Self::program(a, raw).map_or(0, Self::extra)
    }
    fn extra(s: Spec) -> usize {
        size_of::<Table>()
            + 32
            + if s.stride == 0 {
                32 + usize::from(s.frames) * 4
            } else {
                0
            }
    }
    pub fn retained_bytes(&self) -> usize {
        self.len()
            + match self {
                Self::Plain(_) => 0,
                Self::Table(t) => Self::extra(t.spec),
            }
    }
    pub fn new(a: &Attrs, raw: declaration::Raw) -> Self {
        let Some(spec) = Self::program(a, &raw) else {
            return Self::Plain(raw);
        };
        let offsets = if spec.stride == 0 {
            let mut rows = Reader(&raw[spec.bytes.start as usize + 2..]);
            (0..spec.frames)
                .map(|_| {
                    let offset = (raw.len() - rows.0.len()) as u32;
                    rows.block().unwrap();
                    offset
                })
                .collect()
        } else {
            Box::default()
        };
        Self::Table(Box::new(Table { spec, raw, offsets }))
    }
    pub fn window(&self, s: Option<Spec>, pos: f64) -> Option<(Spec, f64)> {
        if let Self::Table(t) = self
            && s.is_none_or(|s| s.bytes == t.spec.bytes)
        {
            let mut spec = t.spec;
            if t.offsets.is_empty() {
                return Some((spec, pos));
            }
            let i = spec.segment_index(pos);
            let left = t.offsets[i];
            spec.bytes.start = left - 2;
            spec.stride = (t.offsets[i + 1] - left) as usize;
            spec.frames = 2;
            Some((spec, pos - i as f64))
        } else {
            s.map(|s| (s, pos))
        }
    }
}
