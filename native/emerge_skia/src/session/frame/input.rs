//! Validate the complete source plane before admission. Only the visible crop
//! is copied; the media grant travels with the last Skia reference to its bytes.
use super::*;
use crate::tree::storage::{Grant, Quota};
use skia_safe::{AlphaType, ColorType, Data, Image, ImageInfo, images};
rustler::atoms! { gray8, gray2, bw1, straight, one_is_white, one_is_black, unspecified }

struct Owned {
    bytes: Vec<u8>,
    _grant: Grant,
}
impl AsRef<[u8]> for Owned {
    fn as_ref(&self) -> &[u8] {
        &self.bytes
    }
}

#[derive(Clone, Copy)]
enum Alpha {
    Opaque,
    Straight,
    Premultiplied,
}
#[derive(Clone, Copy)]
enum Packing {
    Rgba { bgra: bool, alpha: Alpha },
    Rgb,
    Gray,
    Gray2,
    Bw1 { one_white: bool },
}
impl Packing {
    fn new(format: &Format) -> Result<Self, String> {
        let fmt = format.storage.pixel_format;
        let polarity = format
            .storage
            .bw1_polarity
            .filter(|p| *p != rustler::types::atom::nil());
        if polarity.is_some() && fmt != bw1() {
            return Err("polarity is only valid for BW1".into());
        }
        if fmt == rgba8888() || fmt == bgra8888() {
            let a = format.alpha_mode;
            let alpha = if a == opaque() {
                Alpha::Opaque
            } else if a == straight() {
                Alpha::Straight
            } else if a == premultiplied() {
                Alpha::Premultiplied
            } else {
                return Err("unknown video alpha mode".into());
            };
            Ok(Self::Rgba {
                bgra: fmt == bgra8888(),
                alpha,
            })
        } else if format.alpha_mode != opaque() {
            Err("non-RGBA video must be opaque".into())
        } else if fmt == rgb888() {
            Ok(Self::Rgb)
        } else if fmt == gray8() {
            Ok(Self::Gray)
        } else if fmt == gray2() {
            Ok(Self::Gray2)
        } else if fmt == bw1() {
            let one_white = polarity == Some(one_is_white());
            if !one_white && polarity != Some(one_is_black()) {
                return Err("invalid BW1 polarity".into());
            }
            Ok(Self::Bw1 { one_white })
        } else {
            Err("unsupported binary video pixel format".into())
        }
    }
    fn bits(self) -> usize {
        match self {
            Self::Rgba { .. } => 32,
            Self::Rgb => 24,
            Self::Gray => 8,
            Self::Gray2 => 2,
            Self::Bw1 { .. } => 1,
        }
    }
    fn copy(self, row: &[u8], x: std::ops::Range<usize>, out: &mut Vec<u8>) {
        let gray = |v| [v, v, v, 255];
        match self {
            Self::Rgba {
                bgra: false,
                alpha: Alpha::Premultiplied,
            } => out.extend_from_slice(&row[4 * x.start..4 * x.end]),
            Self::Rgba { bgra, alpha } => out.extend(
                row[4 * x.start..4 * x.end]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|&[r, g, b, a]| {
                        let (r, b) = if bgra { (b, r) } else { (r, b) };
                        match alpha {
                            Alpha::Opaque => [r, g, b, 255],
                            Alpha::Premultiplied => [r, g, b, a],
                            Alpha::Straight => {
                                let mul = |v: u8| ((v as u16 * a as u16 + 127) / 255) as u8;
                                [mul(r), mul(g), mul(b), a]
                            }
                        }
                    }),
            ),
            Self::Rgb => out.extend(
                row[3 * x.start..3 * x.end]
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .flat_map(|&[r, g, b]| [r, g, b, 255]),
            ),
            Self::Gray => out.extend(row[x].iter().flat_map(|&v| gray(v))),
            Self::Gray2 => {
                out.extend(x.flat_map(|i| gray(((row[i / 4] >> (6 - 2 * (i % 4))) & 3) * 85)))
            }
            Self::Bw1 { one_white } => out.extend(x.flat_map(|i| {
                gray(255 * u8::from((row[i / 8] & (128 >> (i % 8)) != 0) == one_white))
            })),
        }
    }
}
pub(in crate::session) struct Input<'a> {
    bytes: &'a [u8],
    row: usize,
    plane: &'a Plane,
    crop: &'a Rect,
    format: Packing,
    len: usize,
}
impl Frame<'_> {
    pub(in crate::session) fn input(&self) -> Result<Input<'_>, String> {
        if self.lease.is_some_and(|a| a != rustler::types::atom::nil()) {
            return Err("binary video must not have a lease".into());
        }
        let f = &self.format;
        let r = &self.visible_rect;
        if self.acquire_sync != implicit()
            || f.acquire_sync != implicit()
            || (f.width, f.height) != (self.coded_width, self.coded_height)
        {
            return Err("invalid binary video format or synchronization".into());
        }
        if f.pixel_aspect_ratio.0 == 0
            || f.pixel_aspect_ratio.0 != f.pixel_aspect_ratio.1
            || f.interlace_mode != progressive()
            || f.framerate.is_some_and(|(n, d)| n == 0 || d == 0)
        {
            return Err("expected progressive square-pixel video".into());
        }
        let c = &f.colorimetry;
        if ![unspecified(), bt709()].contains(&c.primaries)
            || ![unspecified(), iec61966_2_1()].contains(&c.transfer)
            || ![unspecified(), rgb()].contains(&c.matrix)
            || ![unspecified(), full()].contains(&c.range)
        {
            return Err("unsupported binary video color conversion".into());
        }
        if r.width == 0
            || r.height == 0
            || r.x.checked_add(r.width).is_none_or(|x| x > f.width)
            || r.y.checked_add(r.height).is_none_or(|y| y > f.height)
        {
            return Err("invalid video crop".into());
        }
        let [p] = self.storage.planes.as_slice() else {
            return Err("binary video requires one plane".into());
        };
        let format = Packing::new(f)?;
        let row = (f.width as usize)
            .checked_mul(format.bits())
            .ok_or("video stride overflow")?
            .div_ceil(8);
        let bytes = self.storage.data.as_slice();
        if p.stride < row
            || (f.height as usize - 1)
                .checked_mul(p.stride)
                .and_then(|n| n.checked_add(p.offset))
                .and_then(|n| n.checked_add(row))
                .is_none_or(|n| n > bytes.len())
        {
            return Err("invalid video stride or plane bounds".into());
        }
        let len = (r.width as usize)
            .checked_mul(r.height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or("video extent overflow")?;
        Ok(Input {
            bytes,
            row,
            plane: p,
            crop: r,
            format,
            len,
        })
    }
}
impl Input<'_> {
    pub(in crate::session) fn into_image(self, q: &Quota) -> Result<Image, String> {
        let charge = q.reserve_reader(self.len.checked_add(256).ok_or("video too large")?)?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(self.len)
            .map_err(|_| "cannot allocate video frame")?;
        let r = self.crop;
        let x = r.x as usize..(r.x + r.width) as usize;
        for y in r.y..r.y + r.height {
            let start = self.plane.offset + y as usize * self.plane.stride;
            self.format
                .copy(&self.bytes[start..start + self.row], x.clone(), &mut bytes);
        }
        bitmap(r.width, r.height, bytes, charge)
    }
}
pub(in crate::session) fn bitmap(
    w: u32,
    h: u32,
    bytes: Vec<u8>,
    charge: Grant,
) -> Result<Image, String> {
    let info = ImageInfo::new(
        (w as i32, h as i32),
        ColorType::RGBA8888,
        AlphaType::Premul,
        None,
    );
    images::raster_from_data(
        &info,
        Data::new_with_owner(Owned {
            bytes,
            _grant: charge,
        }),
        w as usize * 4,
    )
    .ok_or_else(|| "invalid video bitmap".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::storage::{BUSY, LIMIT, Storage};

    #[test]
    fn a_pinned_bitmap_keeps_its_media_credit_until_the_last_reader() {
        let q = Storage::with_limits(0, 0, 520).media;
        let crop = Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
        let plane = Plane {
            offset: 0,
            stride: 1,
        };
        let frame = || {
            Input {
                bytes: &[127],
                row: 1,
                plane: &plane,
                crop: &crop,
                format: Packing::Gray,
                len: 4,
            }
            .into_image(&q)
        };
        assert_eq!(q.reserve_reader(261).unwrap_err(), LIMIT);
        let installed = frame().unwrap();
        let pinned = installed.clone();
        drop(installed);
        let next = frame().unwrap();
        assert_eq!(frame().unwrap_err(), BUSY);
        assert_eq!(q.bytes(), (520, 520));
        drop(pinned);
        drop(frame().unwrap());
        drop(next);
        assert_eq!(q.bytes().0, 0);
    }
}
