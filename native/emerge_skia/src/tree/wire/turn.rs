//! First regular lane: one signed rotation per keyframe. The validated wire
//! rows have a fixed stride, so sampling doesn't build or copy a frame table.
use super::*;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub(in crate::tree) struct Turn {
    bytes: decoration::Bytes,
    frames: u16,
    layout: bool,
    curve: Curve,
    ms: f64,
    cycles: Option<u32>,
}
#[derive(Clone, Copy, Debug)]
enum Curve {
    Linear,
    In,
    Out,
    InOut,
}
const ROW: usize = 4 + 2 + 1 + 8;
impl Turn {
    pub(super) fn decode(raw: &[u8], data: &[u8]) -> Result<Self> {
        let mut r = Reader(data);
        let mut previous = None;
        for _ in 0..r.count()? {
            let mut k = Reader(r.block()?);
            if k.count()? != 1 {
                return Err("unsupported animation keyframe fields".into());
            }
            let tag = k.byte()?;
            if !matches!(tag, 33 | 79) {
                return Err("unsupported animation keyframe field".into());
            }
            if previous.replace(tag).is_some_and(|p| p != tag) {
                return Err("inconsistent rotation keyframes".into());
            }
            k.signed()?;
            if !k.0.is_empty() {
                return Err("trailing animation keyframe bytes".into());
            }
        }
        let spec = Self::read(raw, data)?;
        let total =
            Duration::try_from_secs_f64(spec.ms * f64::from(spec.cycles.unwrap_or(1)) / 1000.)
                .map_err(|_| "invalid animation duration")?;
        if total.is_zero() || spec.cycles == Some(0) || Instant::now().checked_add(total).is_none()
        {
            return Err("invalid animation duration or repeat".into());
        }
        Ok(spec)
    }
    pub fn from_block(b: &declaration::Block) -> Self {
        let data = Reader(&b.raw[b.attrs.turn_at as usize..]).block().unwrap();
        Self::read(&b.raw, data).expect("validated rotation spec")
    }
    fn read(raw: &[u8], data: &[u8]) -> Result<Self> {
        let mut r = Reader(data);
        let frames = r.count()? as u16;
        if frames < 2 {
            return Err("animation needs at least two keyframes".into());
        }
        let rows = r.take(usize::from(frames) * ROW)?;
        let field = rows[6];
        let ms = r.number()?;
        let curve = match r.string()? {
            "linear" => Curve::Linear,
            "ease_in" => Curve::In,
            "ease_out" => Curve::Out,
            "ease_in_out" => Curve::InOut,
            _ => return Err("invalid animation curve".into()),
        };
        let cycles = match r.byte()? {
            0 => Some(1),
            1 => None,
            2 => Some(r.long()? as u32),
            _ => return Err("invalid animation repeat".into()),
        };
        if !r.0.is_empty() {
            return Err("trailing animation bytes".into());
        }
        Ok(Self {
            bytes: decoration::Bytes::of(raw, data),
            frames,
            layout: field == 79,
            curve,
            ms,
            cycles,
        })
    }
    pub fn same(self, raw: &[u8], other: Self, next: &[u8]) -> bool {
        self.bytes.get(raw) == other.bytes.get(next)
    }
    pub fn layout(self) -> bool {
        self.layout
    }
    pub fn sample(self, raw: &[u8], elapsed: Duration) -> (motion::Sample, bool) {
        let elapsed = elapsed.as_secs_f64() * 1000.;
        let period = self.ms;
        let done = self
            .cycles
            .is_some_and(|n| elapsed >= period * f64::from(n));
        let pos = if done {
            1.
        } else {
            (elapsed % period) / period
        } * f64::from(self.frames - 1);
        let i = (pos as usize).min(usize::from(self.frames) - 2);
        let t = pos - i as f64;
        let u = match self.curve {
            Curve::Linear => t,
            Curve::In => t * t * t,
            Curve::Out => 1. - (1. - t).powi(3),
            Curve::InOut if t < 0.5 => 4. * t * t * t,
            Curve::InOut => 1. - (-2. * t + 2.).powi(3) / 2.,
        };
        let at = |i| {
            let n = self.bytes.start as usize + 2 + i * ROW + (ROW - 8);
            f64::from_be_bytes(raw[n..n + 8].try_into().unwrap())
        };
        let (a, b): (f64, f64) = (at(i), at(i + 1));
        let angle = if u == 1. {
            b
        } else if a.signum() == b.signum() {
            a + (b - a) * u
        } else {
            a * (1. - u) + b * u
        };
        let degrees = (angle % 360.) as f32;
        (
            if self.layout {
                motion::Sample::Layout(degrees)
            } else {
                motion::Sample::Paint(degrees)
            },
            done,
        )
    }
}
