//! The binary headless output is a VideoInterop frame, not a signal that a
//! draw was scheduled. Message tags other than the default stay binaries.
use rustler::{Atom, Binary, Encoder, Env, OwnedBinary, Term};
rustler::atoms! { emerge_skia_frame, rgba8888, bgra8888, rgb888, gray8, gray2, bw1, one_is_white, one_is_black, bt709, iec61966_2_1, rgb, full, center, premultiplied, opaque, progressive, implicit }
#[derive(rustler::NifStruct)]
#[module = "VideoInterop.Rect"]
struct Rect {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}
#[derive(rustler::NifStruct)]
#[module = "VideoInterop.Binary.Plane"]
struct Plane {
    offset: usize,
    stride: usize,
}
#[derive(rustler::NifStruct)]
#[module = "VideoInterop.Binary"]
struct Storage<'a> {
    data: Binary<'a>,
    planes: Vec<Plane>,
}
#[derive(rustler::NifStruct)]
#[module = "VideoInterop.Binary.Format"]
struct StorageFormat {
    pixel_format: Atom,
    bw1_polarity: Option<Atom>,
}
#[derive(rustler::NifStruct)]
#[module = "VideoInterop.Colorimetry"]
struct Colorimetry {
    primaries: Atom,
    transfer: Atom,
    matrix: Atom,
    range: Atom,
    chroma_location: Atom,
}
#[derive(rustler::NifStruct)]
#[module = "VideoInterop.Format"]
struct Format {
    width: u32,
    height: u32,
    framerate: Option<(u32, u32)>,
    storage: StorageFormat,
    colorimetry: Colorimetry,
    pixel_aspect_ratio: (u32, u32),
    alpha_mode: Atom,
    interlace_mode: Atom,
    acquire_sync: Atom,
}
#[derive(rustler::NifStruct)]
#[module = "VideoInterop.Frame"]
pub(super) struct Frame<'a> {
    coded_width: u32,
    coded_height: u32,
    visible_rect: Rect,
    format: Format,
    storage: Storage<'a>,
    acquire_sync: Atom,
    lease: Option<Atom>,
}

use crate::gray::Gray;
// Exercise the original strided-source packing fixtures against the same codec.
#[cfg(test)]
#[path = "../backend/headless/output.rs"]
mod packed;

#[derive(Clone, Copy)]
pub(super) enum Channels {
    Rgba,
    Bgra,
    Rgb,
    Gray { format: Gray, dither: bool },
}
impl Channels {
    pub fn parse(format: &str, polarity: &str, dither: bool) -> Result<Self, String> {
        let one_black = match polarity {
            "one_is_black" => true,
            "one_is_white" => false,
            _ => return Err("invalid BW1 polarity".into()),
        };
        let format = match format {
            "rgba8888" => return Ok(Self::Rgba),
            "bgra8888" => return Ok(Self::Bgra),
            "rgb888" => return Ok(Self::Rgb),
            "gray8" => Gray::Gray8,
            "gray2" => Gray::Gray2,
            "bw1" => Gray::Bw1 { one_black },
            _ => return Err(format!("unsupported headless pixel format: {format}")),
        };
        Ok(Self::Gray { format, dither })
    }
    pub fn gray_target(self) -> bool {
        matches!(self, Self::Gray { format, .. } if format != Gray::Gray8)
    }
    pub fn prepare(
        self,
        (w, h): (u32, u32),
        pixels: &[u8],
        scene: &crate::tree::Scene,
    ) -> Result<OwnedBinary, String> {
        let (w, h) = (w as usize, h as usize);
        let stride = match self {
            Self::Gray { format, .. } => format.stride(w),
            Self::Rgb => w.checked_mul(3).ok_or("RGB stride overflow")?,
            _ => w.checked_mul(4).ok_or("RGBA stride overflow")?,
        };
        let len = stride.checked_mul(h).ok_or("frame dimensions overflow")?;
        let mut data = OwnedBinary::new(len).ok_or("could not allocate headless frame")?;
        let out = data.as_mut_slice();
        match self {
            Self::Gray { format, dither } => {
                let mask = if dither { scene.dither_policy()? } else { None };
                // Gray8 uses premultiplied RGBA; packed targets already contain
                // one gray byte per pixel, composited by Skia over white.
                let luma = |i: usize| {
                    if format == Gray::Gray8 {
                        let [r, g, b, _] = pixels.as_chunks::<4>().0[i];
                        ((u16::from(r) * 77 + u16::from(g) * 150 + u16::from(b) * 29) >> 8) as u8
                    } else {
                        pixels[i]
                    }
                };
                format.write(w, h, luma, mask.as_deref(), out)?;
            }
            Self::Rgba => out.copy_from_slice(pixels),
            Self::Bgra => {
                for (pixel, [r, g, b, a]) in out
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(pixels.as_chunks::<4>().0)
                {
                    *pixel = [*b, *g, *r, *a];
                }
            }
            Self::Rgb => rgb_bytes(pixels, out),
        }
        Ok(data)
    }
    pub fn message<'a>(
        self,
        env: Env<'a>,
        tag: &str,
        width: u32,
        height: u32,
        data: OwnedBinary,
    ) -> Term<'a> {
        let stride = data.len() / height as usize;
        let frame = Frame {
            coded_width: width,
            coded_height: height,
            visible_rect: Rect {
                x: 0,
                y: 0,
                width,
                height,
            },
            acquire_sync: implicit(),
            lease: None,
            storage: Storage {
                data: data.release(env),
                planes: vec![Plane { offset: 0, stride }],
            },
            format: Format {
                width,
                height,
                framerate: None,
                storage: StorageFormat {
                    pixel_format: match self {
                        Self::Rgba => rgba8888(),
                        Self::Bgra => bgra8888(),
                        Self::Rgb => rgb888(),
                        Self::Gray { format, .. } => match format {
                            Gray::Gray8 => gray8(),
                            Gray::Gray2 => gray2(),
                            Gray::Bw1 { .. } => bw1(),
                        },
                    },
                    bw1_polarity: match self {
                        Self::Gray {
                            format: Gray::Bw1 { one_black },
                            ..
                        } => Some(if one_black {
                            one_is_black()
                        } else {
                            one_is_white()
                        }),
                        _ => None,
                    },
                },
                colorimetry: Colorimetry {
                    primaries: bt709(),
                    transfer: iec61966_2_1(),
                    matrix: rgb(),
                    range: full(),
                    chroma_location: center(),
                },
                pixel_aspect_ratio: (1, 1),
                alpha_mode: if matches!(self, Self::Rgba | Self::Bgra) {
                    premultiplied()
                } else {
                    opaque()
                },
                interlace_mode: progressive(),
                acquire_sync: implicit(),
            },
        };
        if tag == "emerge_skia_frame" {
            (emerge_skia_frame(), frame).encode(env)
        } else {
            (tag, frame).encode(env)
        }
    }
}

pub(super) mod input;

pub(super) fn rgb_bytes(rgba: &[u8], out: &mut [u8]) {
    for (pixel, src) in out
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(rgba.as_chunks::<4>().0)
    {
        pixel.copy_from_slice(&src[..3]);
    }
}
