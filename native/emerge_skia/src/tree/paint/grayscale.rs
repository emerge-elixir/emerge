//! Policy uses the same sealed geometry twice. Nonmembers draw black, not
//! nothing: they must still occlude earlier coverage in normal paint order.
use super::*;
use skia_safe::{BlendMode, color_filters};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Pass {
    Color,
    Dither { faded: bool },
    Protect,
}
#[derive(Clone, Copy)]
pub(super) enum Ink {
    Picture,
    Protected,
    Fill { gradient: bool },
}
impl Pass {
    pub fn fill(self, materials: &Materials, brush: Brush) -> Paint {
        self.paint(
            materials.paint(brush),
            Ink::Fill {
                gradient: !matches!(brush, Brush::Solid(_)),
            },
        )
    }
    pub fn paint(self, mut paint: Paint, ink: Ink) -> Paint {
        let white = match self {
            Self::Color => return paint,
            Self::Protect => matches!(ink, Ink::Protected),
            Self::Dither { faded } => match ink {
                Ink::Protected => false,
                Ink::Picture => true,
                Ink::Fill { gradient } => gradient || faded || paint.alpha() < 255,
            },
        };
        let color = if white { Color::WHITE } else { Color::BLACK };
        // SrcIn retains sampled alpha (including gradient stops, bitmap holes
        // and composited SVG tints). It must also apply to draw_image paint.
        if matches!(ink, Ink::Picture) || paint.shader().is_some() {
            paint.set_color_filter(color_filters::blend(color, BlendMode::SrcIn));
        } else {
            paint.set_color(color.with_a(paint.alpha()));
        }
        paint
    }
}

fn buffer(n: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(n)
        .map_err(|_| "cannot allocate grayscale buffer")?;
    bytes.resize(n, 0);
    Ok(bytes)
}
impl Scene {
    fn gray_size(&self) -> Result<(usize, usize), String> {
        let w = self.viewport.width.ceil() as usize;
        let h = self.viewport.height.ceil() as usize;
        w.checked_mul(h)
            .filter(|n| (1..=64 * 1024 * 1024).contains(n))
            .ok_or("invalid grayscale dimensions")?;
        Ok((w, h))
    }
    fn gray_pass(&self, size: (usize, usize), pixels: &mut [u8], pass: Pass) -> Result<(), String> {
        let (w, h) = size;
        let info = ImageInfo::new(
            (w as i32, h as i32),
            ColorType::Gray8,
            AlphaType::Opaque,
            None,
        );
        let mut target =
            surfaces::wrap_pixels(&info, pixels, w, None).ok_or("invalid grayscale surface")?;
        let mut replay =
            recording::Replay::root(self.hits.tables()).values(self.exit_frame.values.as_deref());
        replay.pass = pass;
        if pass == Pass::Color {
            target.canvas().clear(Color::WHITE);
            replay = replay.video(self.video.as_deref());
        } else {
            target.canvas().clear(Color::BLACK);
        }
        raster_replay(target.canvas(), &self.drawing, replay, self.fonts.as_ref())
    }
    pub fn rasterize_gray(&self) -> Result<Vec<u8>, String> {
        let size = self.gray_size()?;
        let mut pixels = buffer(size.0 * size.1)?;
        self.gray_pass(size, &mut pixels, Pass::Color)?;
        Ok(pixels)
    }
    // A packed draw uses the same bounded draw slot as RGBA. For N pixels,
    // even counting a one-byte-per-row output for width 1, the new gray
    // source + output + plane + mask fit in the 4N RGBA source allowance.
    // The error rows (<= N + 4 bytes) start only after the plane is dropped.
    pub fn dither_policy(&self) -> Result<Option<Vec<u8>>, String> {
        let size = self.gray_size()?;
        let mut plane = buffer(size.0 * size.1)?;
        let mut mask = buffer(plane.len().div_ceil(8))?;
        for pass in [Pass::Dither { faded: false }, Pass::Protect] {
            // Text-only scenes need neither a protection pass nor error rows.
            if pass == Pass::Protect && mask.iter().all(|&byte| byte == 0) {
                return Ok(None);
            }
            self.gray_pass(size, &mut plane, pass)?;
            // Continuous pixel offsets, unlike the byte-aligned transport rows.
            for (byte, chunk) in mask.iter_mut().zip(plane.chunks(8)) {
                let coverage = chunk
                    .iter()
                    .enumerate()
                    .fold(0, |bits, (i, &v)| bits | (u8::from(v != 0) << (7 - i)));
                if pass == Pass::Protect {
                    *byte &= !coverage;
                } else {
                    *byte = coverage;
                }
            }
        }
        Ok(Some(mask))
    }
}

#[cfg(test)]
impl Scene {
    pub(in crate::tree) fn policy_planes(&self) -> [Vec<u8>; 2] {
        let size = self.gray_size().unwrap();
        [Pass::Dither { faded: false }, Pass::Protect].map(|pass| {
            let mut plane = vec![0; size.0 * size.1];
            self.gray_pass(size, &mut plane, pass).unwrap();
            plane
        })
    }
}
