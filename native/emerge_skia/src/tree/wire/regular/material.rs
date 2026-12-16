//! Fixed-shape material rows. Interpolate directly into the scene's existing
//! material bank, not a mutable copy of a shared attribute definition.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::tree) enum Kind {
    Shadows,
    Svg,
    Background,
    Border,
    Font,
}
// Stack-only schema used at admission; no shadow cursor or stop list per mount.
#[derive(Default)]
pub(super) struct ShadowRows {
    stops: [usize; 8],
}
impl ShadowRows {
    pub(super) fn check(&mut self, data: &[u8]) -> Result<(usize, usize, f64)> {
        let mut r = Reader(data);
        let n = usize::from(r.byte()?);
        let mut extent = 0f64;
        let slots = self
            .stops
            .get_mut(..n)
            .ok_or("too many mixed shadow slots")?;
        for count in slots.iter_mut() {
            for v in [r.signed()?, r.signed()?, r.number()?, r.signed()?] {
                extent = extent.max(v.abs());
            }
            if r.0.first() == Some(&3) {
                r.byte()?;
                let colors = r.long()?;
                if !(2..=decoration::INLINE_STOPS).contains(&colors)
                    || (*count != 0 && *count != colors)
                {
                    return Err("inconsistent shadow gradient stops".into());
                }
                *count = colors;
                for _ in 0..colors {
                    stop(&mut r)?;
                }
                r.signed()?;
            } else {
                stop(&mut r)?;
            }
            r.flag()?;
        }
        if !r.0.is_empty() {
            return Err("trailing shadow bytes".into());
        }
        let size = 1 + slots
            .iter()
            .map(|n| 33 + if *n == 0 { 5 } else { 13 + 5 * n })
            .sum::<usize>();
        Ok((n, size.max(data.len()), extent))
    }
}
impl Kind {
    pub(super) fn variable(self, frames: usize, row: &[u8]) -> bool {
        frames <= 32 && (self != Self::Shadows || matches!(row.get(3), Some(0..=8)))
    }

    pub(super) fn of(row: &[u8]) -> Option<Self> {
        match row {
            [0, 1, 52, ..] => Some(Self::Shadows),
            [0, 1, 63, ..] => Some(Self::Svg),
            [0, 1, 12, 0, 3, ..] => Some(Self::Background),
            [0, 1, 15, 3, ..] => Some(Self::Border),
            [0, 1, 17, 3, ..] => Some(Self::Font),
            _ => None,
        }
    }
    // Recognize a solid first row only when a later row requires a gradient.
    // Ordinary solid paint (including multi-field tracks) keeps its scalar path.
    pub(super) fn table(mut r: Reader, frames: usize) -> Result<Option<Self>> {
        let first = r.block()?;
        if let Some(k) = Self::of(first) {
            return Ok(Some(k));
        }
        if frames <= 32
            && let Some(kind) = Self::field(first)
        {
            for _ in 1..frames {
                if Self::of(r.block()?) == Some(kind) {
                    return Ok(Some(kind));
                }
            }
        }
        Ok(None)
    }
    pub(super) fn field(row: &[u8]) -> Option<Self> {
        match row {
            [0, 1, 12, 0, ..] => Some(Self::Background),
            [0, 1, 15, ..] => Some(Self::Border),
            [0, 1, 17, ..] => Some(Self::Font),
            _ => Self::of(row),
        }
    }
    pub(super) fn payload(self, field: &[u8]) -> &[u8] {
        &field[usize::from(self == Self::Background)..]
    }
    // Uniform RGB or RGBA across the table makes both the field and the row
    // stride exact. No offset table or stop list per occurrence.
    pub(super) fn check(self, data: &[u8], mixed: bool) -> Result<(usize, u8, f64)> {
        let mut r = Reader(self.payload(data));
        if mixed && r.0.first() != Some(&3) {
            let tag = stop(&mut r)?;
            if !r.0.is_empty() {
                return Err("trailing animated material bytes".into());
            }
            return Ok((0, tag, 0.));
        }
        let n = match self {
            Self::Shadows => usize::from(r.byte()?),
            _ => {
                if r.byte()? != 3 {
                    return Err("animated SVG tint requires a gradient".into());
                }
                let n = r.long()?;
                if n > decoration::INLINE_STOPS {
                    return Err("animated SVG gradient exceeds 256 stops".into());
                }
                if n < 2 {
                    return Err("invalid gradient stop count".into());
                }
                n
            }
        };
        let mut format = None;
        let mut max = 0f64;
        for _ in 0..n {
            if self == Self::Shadows {
                for v in [r.signed()?, r.signed()?, r.number()?, r.signed()?] {
                    max = max.max(v.abs());
                }
            }
            if mixed {
                let tag = stop(&mut r)?;
                format = Some(format.unwrap_or(0).max(tag));
                continue;
            }
            let tag = r.byte()?;
            if tag > 1 || format.replace(tag).is_some_and(|s| s != tag) {
                return Err("animated material requires uniform RGB or RGBA colors".into());
            }
            r.take(3 + usize::from(tag))?;
            if self == Self::Shadows {
                r.flag()?;
            }
        }
        if self != Self::Shadows {
            r.signed()?;
        }
        if !r.0.is_empty() {
            return Err("trailing animated material bytes".into());
        }
        Ok((n, format.unwrap_or(0), max))
    }
}

fn stop(r: &mut Reader) -> Result<u8> {
    let tag = r.0.first().copied().ok_or("missing animation color")?;
    r.color()?;
    Ok(tag)
}

// A solid cursor supplies the same color for every stop of its counterpart.
// A gradient leaves the enclosing reader at its angle after its last stop.
struct Ink {
    count: usize,
    solid: Option<(u32, bool)>,
}
impl Ink {
    fn read(r: &mut Reader) -> Self {
        if r.0[0] == 3 {
            r.byte().unwrap();
            Self {
                count: r.long().unwrap(),
                solid: None,
            }
        } else {
            let rgb = r.0[0] == 0;
            Self {
                count: 0,
                solid: Some((r.color().unwrap(), rgb)),
            }
        }
    }
    fn next(&self, r: &mut Reader) -> (u32, bool) {
        self.solid.unwrap_or_else(|| {
            let rgb = r.0[0] == 0;
            (r.color().unwrap(), rgb)
        })
    }
    fn angle(&self, r: &mut Reader) -> Option<f64> {
        self.solid.is_none().then(|| r.signed().unwrap())
    }
}
fn lerp(x: f64, y: f64, u: f64) -> f64 {
    if x == y {
        x
    } else if (y - x).is_finite() {
        x + (y - x) * u
    } else {
        x * (1. - u) + y * u
    }
}
fn emit_ink(a: &mut Reader, b: &mut Reader, u: f64, gradient: bool, emit: &mut impl FnMut(&[u8])) {
    let (left, right) = (Ink::read(a), Ink::read(b));
    let n = left
        .count
        .max(right.count)
        .max(if gradient { 2 } else { 0 });
    if n != 0 {
        emit(&[3]);
        emit(&(n as u32).to_be_bytes());
    }
    for _ in 0..n.max(1) {
        let (x, rx) = left.next(a);
        let (y, ry) = right.next(b);
        let (x, y) = (x.to_be_bytes(), y.to_be_bytes());
        let rgb = rx && ry;
        let mut c = [u8::from(!rgb); 5];
        for i in 0..4 {
            c[i + 1] = lerp(f64::from(x[i]), f64::from(y[i]), u).round() as u8;
        }
        emit(&c[..if rgb { 4 } else { 5 }]);
    }
    if n != 0 {
        let angle = match (left.angle(a), right.angle(b)) {
            (Some(x), Some(y)) => lerp(x, y, u),
            (Some(v), _) | (_, Some(v)) => v,
            _ => 0.,
        };
        emit(&angle.to_be_bytes());
    }
}

pub(in crate::tree) struct Blend<'a> {
    pub(super) kind: Kind,
    pub(super) from: &'a [u8],
    pub(super) to: &'a [u8],
    pub(super) u: f64,
}
pub(super) fn check_exit_shadows(data: &[u8]) -> Result<()> {
    if !data.is_empty() {
        Reader(data).shadow_stack(data, true)?;
    }
    Ok(())
}

pub(super) fn exit_shadow_bytes(installed: &[u8], row: usize) -> Result<u32> {
    check_exit_shadows(installed)?;
    // Each endpoint pays for its own geometry, optional coverage and ink.
    // Even the shortest named stop (3 bytes) expands to at most 5. Two
    // endpoints cover both unmatched slots and paired gradient crossfades.
    let bound = |n: usize| (2 * n).min(255 * (35 + 13 + 5 * decoration::INLINE_STOPS));
    let key = bound(row);
    Ok((1 + key + key.max(bound(installed.len()))) as u32)
}

#[derive(Clone, Copy)]
struct Shadow<'a> {
    geometry: [f64; 4],
    ink: &'a [u8],
}
// Two sequential passes per endpoint keep ordinary declaration order within
// each paint phase. No slot array, rescanning for the nth match, or heap work.
fn phase(data: &[u8], inset: bool) -> impl Iterator<Item = Shadow<'_>> {
    let mut r = Reader(data);
    let n = if data.is_empty() {
        0
    } else {
        r.byte().unwrap()
    };
    (0..n).filter_map(move |_| {
        let geometry = std::array::from_fn(|_| r.signed().unwrap());
        let start = r.0;
        r.ink(data).unwrap();
        let ink = &start[..start.len() - r.0.len()];
        (r.flag().unwrap() == inset).then_some(Shadow { geometry, ink })
    })
}

impl Blend<'_> {
    pub(super) fn visit_exit_shadows(self, mut emit: impl FnMut(&[u8])) {
        // A zero count followed by records is private to the swatch bank.
        // An outer-to-inset change may need more than 255 simultaneous slots.
        emit(&[0]);
        for inset in [false, true] {
            let mut left = phase(self.from, inset);
            let mut right = phase(self.to, inset);
            loop {
                let (a, b, share) = match (left.next(), right.next()) {
                    (Some(a), Some(b)) => (a, b, 1.),
                    (Some(a), None) => (a, a, 1. - self.u),
                    (None, Some(b)) => (b, b, self.u),
                    (None, None) => break,
                };
                let coverage = (share * 255.).round() as u8;
                if coverage == 0 {
                    continue;
                }
                for (x, y) in a.geometry.into_iter().zip(b.geometry) {
                    let v = if self.u == 1. { y } else { lerp(x, y, self.u) };
                    emit(&v.to_be_bytes());
                }
                Blend {
                    kind: Kind::Shadows,
                    from: a.ink,
                    to: b.ink,
                    u: self.u,
                }
                .visit_exit(&mut emit);
                emit(&[u8::from(inset), coverage]);
            }
        }
    }
    // Freeze a sampled regular ramp within the canonical stop budget, even
    // when an exact endpoint uses longer named colors on the wire.
    pub(in crate::tree) fn visit_ramp(self, mut emit: impl FnMut(&[u8])) {
        let Self { from, to, u, .. } = self;
        let from = if u == 1. && to[0] == 3 { to } else { from };
        emit_ink(&mut Reader(from), &mut Reader(to), u, true, &mut emit);
    }
    pub(in crate::tree) fn visit_exit(self, mut emit: impl FnMut(&[u8])) {
        let Self { from, to, u, .. } = self;
        // A file has no ink payload. Keep its peer at full strength here;
        // the image command supplies the complementary premultiplied weights.
        let (from, to) = match (from, to) {
            ([], []) => return emit(&[1, 0, 0, 0, 0]),
            ([], ink) | (ink, []) => (ink, ink),
            pair => pair,
        };
        let stops = |ink: &[u8]| Ink::read(&mut Reader(ink)).count;
        let (a, b) = (stops(from), stops(to));
        // Keep solid endpoints solid, including their grayscale dither policy.
        let write = |x, y, t, out: &mut _| emit_ink(&mut Reader(x), &mut Reader(y), t, false, out);
        if u == 0. || from == to {
            write(from, from, 0., &mut emit);
        } else if u == 1. {
            write(to, to, 0., &mut emit);
        } else if a == b || a == 0 || b == 0 {
            write(from, to, u, &mut emit);
        } else {
            // Private swatch only. Canonicalizing named stops bounds the two
            // self-delimiting operands regardless of their wire encodings.
            emit(&[decoration::CROSSFADE, (u * 255.).round() as u8]);
            write(from, from, 0., &mut emit);
            write(to, to, 0., &mut emit);
        }
    }
    pub(in crate::tree) fn visit(self, mut emit: impl FnMut(&[u8])) {
        let Self { kind, from, to, u } = self;
        let gradient = kind != Kind::Shadows;
        let endpoint = if u == 1. {
            Some(to)
        } else if u == 0. || from == to {
            Some(from)
        } else {
            None
        };
        if let Some(bytes) = endpoint
            && (!gradient || bytes[0] == 3)
        {
            return emit(bytes);
        }
        if gradient {
            return self.visit_ramp(emit);
        }
        let (mut a, mut b) = (Reader(from), Reader(to));
        let count = a.byte().unwrap();
        b.byte().unwrap();
        emit(&[count]);
        for _ in 0..count {
            for _ in 0..4 {
                emit(&lerp(a.signed().unwrap(), b.signed().unwrap(), u).to_be_bytes());
            }
            emit_ink(&mut a, &mut b, u, false, &mut emit);
            emit(a.take(1).unwrap());
            b.byte().unwrap();
        }
    }
}
