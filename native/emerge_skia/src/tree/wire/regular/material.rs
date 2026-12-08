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
impl Kind {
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
    pub(super) fn payload(self, field: &[u8]) -> &[u8] {
        &field[usize::from(self == Self::Background)..]
    }
    // Uniform RGB or RGBA across the table makes both the field and the row
    // stride exact. No offset table or stop list per occurrence.
    pub(super) fn check(self, data: &[u8], mixed: bool) -> Result<(usize, u8, f64)> {
        let mut r = Reader(self.payload(data));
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
                let tag = r.0.first().copied().ok_or("missing gradient stop")?;
                if tag == 2 && Reader(&r.0[1..]).string()? == "transparent" {
                    return Err("unsupported named animation stop".into());
                }
                r.color()?;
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

pub(in crate::tree) struct Blend<'a> {
    pub(super) kind: Kind,
    pub(super) from: &'a [u8],
    pub(super) to: &'a [u8],
    pub(super) u: f64,
}
impl Blend<'_> {
    pub(in crate::tree) fn visit(self, mut emit: impl FnMut(&[u8])) {
        let Self { kind, from, to, u } = self;
        if u == 1. {
            return emit(to);
        }
        if u == 0. || from == to {
            return emit(from);
        }
        let mut a = Reader(from);
        let mut b = Reader(to);
        let head = if kind != Kind::Shadows { 5 } else { 1 };
        emit(a.take(head).unwrap());
        b.take(head).unwrap();
        let scalar = |a: &mut Reader, b: &mut Reader| {
            let (x, y) = (a.signed().unwrap(), b.signed().unwrap());
            if x == y {
                x
            } else if (y - x).is_finite() {
                x + (y - x) * u
            } else {
                x * (1. - u) + y * u
            }
        };
        let tail = usize::from(kind != Kind::Shadows) * 8;
        while a.0.len() > tail {
            if kind == Kind::Shadows {
                for _ in 0..4 {
                    emit(&scalar(&mut a, &mut b).to_be_bytes());
                }
            }
            let rgb = a.0[0] == 0 && b.0[0] == 0;
            let x = a.color().unwrap().to_be_bytes();
            let y = b.color().unwrap().to_be_bytes();
            let mut color = [u8::from(!rgb); 5];
            for i in 0..4 {
                color[i + 1] =
                    (f64::from(x[i]) + (f64::from(y[i]) - f64::from(x[i])) * u).round() as u8;
            }
            emit(&color[..if rgb { 4 } else { 5 }]);
            if kind == Kind::Shadows {
                emit(a.take(1).unwrap());
                b.byte().unwrap();
            }
        }
        if kind != Kind::Shadows {
            emit(&scalar(&mut a, &mut b).to_be_bytes());
        }
    }
}
