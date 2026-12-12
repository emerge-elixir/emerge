#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FramePixelFormat {
    Rgba8888Premul,
    Bgra8888Premul,
    Gray8Opaque,
}

impl FramePixelFormat {
    fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Rgba8888Premul | Self::Bgra8888Premul => 4,
            Self::Gray8Opaque => 1,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct FrameSource<'a> {
    pub data: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub row_bytes: usize,
    pub format: FramePixelFormat,
}

// The legacy renderer can also supply strided color pixels. Only its source
// adapter lives here; quantization and binary layout use the same codec.
use crate::gray::Gray;
fn packed(bits: u8, one_black: bool) -> Result<Gray, String> {
    match bits {
        1 => Ok(Gray::Bw1 { one_black }),
        2 => Ok(Gray::Gray2),
        _ => Err(format!("unsupported packed grayscale bit depth: {bits}")),
    }
}

pub(super) fn packed_gray_output_len(width: u32, height: u32, bits: u8) -> Result<usize, String> {
    packed(bits, false)?
        .stride(width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| "grayscale output too large".into())
}

#[cfg(test)]
pub(super) fn policy_mask_len(width: u32, height: u32) -> Result<usize, String> {
    let pixels = usize::try_from(width)
        .ok()
        .and_then(|width| {
            usize::try_from(height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .ok_or_else(|| "grayscale policy dimensions are too large".to_string())?;
    pixels
        .checked_add(7)
        .map(|pixels| pixels / 8)
        .ok_or_else(|| "grayscale policy dimensions are too large".to_string())
}

#[cfg(test)]
fn set_policy_dither(mask: &mut [u8], pixel_index: usize, dither: bool) {
    let byte = pixel_index / 8;
    let bit = 7 - pixel_index % 8;
    if dither {
        mask[byte] |= 1 << bit;
    } else {
        mask[byte] &= !(1 << bit);
    }
}

pub(super) fn convert_packed_gray_into(
    source: FrameSource<'_>,
    bits: u8,
    bw1_polarity: &str,
    dither_policy: Option<&[u8]>,
    output: &mut [u8],
) -> Result<u32, String> {
    validate_source(source)?;
    if bits == 1 && !matches!(bw1_polarity, "one_is_black" | "one_is_white") {
        return Err("unsupported BW1 polarity".into());
    }
    let codec = packed(bits, bw1_polarity == "one_is_black")?;
    let w = source.width as usize;
    codec.write(
        w,
        source.height as usize,
        |i| luma_at(source, i % w, i / w),
        dither_policy,
        output,
    )?;
    Ok(codec.stride(w) as u32)
}
fn validate_source(source: FrameSource<'_>) -> Result<(), String> {
    let width =
        usize::try_from(source.width).map_err(|_| "frame width is too large".to_string())?;
    let height =
        usize::try_from(source.height).map_err(|_| "frame height is too large".to_string())?;
    let min_row_bytes = width
        .checked_mul(source.format.bytes_per_pixel())
        .ok_or_else(|| "frame row size overflow".to_string())?;
    if source.row_bytes < min_row_bytes {
        return Err(format!(
            "frame row stride is too short: expected at least {min_row_bytes}, got {}",
            source.row_bytes
        ));
    }
    let expected = source
        .row_bytes
        .checked_mul(height)
        .ok_or_else(|| "frame byte size overflow".to_string())?;
    if source.data.len() != expected {
        return Err(format!(
            "frame byte length mismatch: expected {expected}, got {}",
            source.data.len()
        ));
    }
    Ok(())
}

/// Returns a 4-byte pixel as `[r, g, b, a]` regardless of its stored byte order.
pub(super) fn rgba_at(format: FramePixelFormat, px: &[u8]) -> [u8; 4] {
    match format {
        FramePixelFormat::Bgra8888Premul => [px[2], px[1], px[0], px[3]],
        FramePixelFormat::Rgba8888Premul | FramePixelFormat::Gray8Opaque => {
            [px[0], px[1], px[2], px[3]]
        }
    }
}

fn luma_at(source: FrameSource<'_>, x: usize, y: usize) -> u8 {
    let row = y * source.row_bytes;
    match source.format {
        FramePixelFormat::Gray8Opaque => source.data[row + x],
        FramePixelFormat::Rgba8888Premul | FramePixelFormat::Bgra8888Premul => {
            let offset = row + x * 4;
            let [red, green, blue, alpha] =
                rgba_at(source.format, &source.data[offset..offset + 4]);
            let inverse_alpha = 255_u16 - u16::from(alpha);
            let red = (u16::from(red) + inverse_alpha).min(255);
            let green = (u16::from(green) + inverse_alpha).min(255);
            let blue = (u16::from(blue) + inverse_alpha).min(255);
            ((red * 54 + green * 183 + blue * 19 + 128) >> 8) as u8
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba_source<'a>(data: &'a [u8], width: u32, height: u32) -> FrameSource<'a> {
        FrameSource {
            data,
            width,
            height,
            row_bytes: width as usize * 4,
            format: FramePixelFormat::Rgba8888Premul,
        }
    }

    fn gray_source<'a>(data: &'a [u8], width: u32, height: u32) -> FrameSource<'a> {
        FrameSource {
            data,
            width,
            height,
            row_bytes: width as usize,
            format: FramePixelFormat::Gray8Opaque,
        }
    }

    fn all_dither_policy(width: u32, height: u32) -> Vec<u8> {
        let mut policy = vec![0; policy_mask_len(width, height).unwrap()];
        for pixel in 0..width as usize * height as usize {
            set_policy_dither(&mut policy, pixel, true);
        }
        policy
    }

    #[test]
    fn packs_each_bw1_row_independently_and_zeros_tail_bits() {
        let gray = [0, 255, 0, 255, 0, 255];
        let mut output = vec![0; packed_gray_output_len(3, 2, 1).unwrap()];
        let stride = convert_packed_gray_into(
            gray_source(&gray, 3, 2),
            1,
            "one_is_black",
            None,
            &mut output,
        )
        .unwrap();

        assert_eq!(stride, 1);
        assert_eq!(output, [0b1010_0000, 0b0100_0000]);
    }

    #[test]
    fn packs_width_nine_for_both_bw1_polarities() {
        let gray = [255; 9];
        let mut white = vec![0; packed_gray_output_len(9, 1, 1).unwrap()];
        convert_packed_gray_into(
            gray_source(&gray, 9, 1),
            1,
            "one_is_white",
            None,
            &mut white,
        )
        .unwrap();
        assert_eq!(white, [0xff, 0x80]);

        let mut black = vec![0; packed_gray_output_len(9, 1, 1).unwrap()];
        convert_packed_gray_into(
            gray_source(&gray, 9, 1),
            1,
            "one_is_black",
            None,
            &mut black,
        )
        .unwrap();
        assert_eq!(black, [0x00, 0x00]);
    }

    #[test]
    fn packs_gray2_rows_independently_in_canonical_order() {
        let gray = [0, 85, 170, 255, 170, 85];
        let mut output = vec![0; packed_gray_output_len(3, 2, 2).unwrap()];
        let stride = convert_packed_gray_into(
            gray_source(&gray, 3, 2),
            2,
            "one_is_black",
            None,
            &mut output,
        )
        .unwrap();

        assert_eq!(stride, 1);
        assert_eq!(output, [0b0001_1000, 0b1110_0100]);
    }

    #[test]
    fn gray2_uses_nearest_level_boundaries() {
        let gray = [0, 42, 43, 127, 128, 212, 213, 255];
        let mut output = vec![0; packed_gray_output_len(8, 1, 2).unwrap()];
        convert_packed_gray_into(
            gray_source(&gray, 8, 1),
            2,
            "one_is_black",
            None,
            &mut output,
        )
        .unwrap();

        assert_eq!(output, [0x05, 0xaf]);
    }

    #[test]
    fn composites_premultiplied_rgba_over_white() {
        assert_eq!(
            rgba_at(FramePixelFormat::Bgra8888Premul, &[1, 2, 3, 4]),
            [3, 2, 1, 4]
        );
        let rgba = [0, 0, 0, 0, 64, 64, 64, 128, 0, 0, 0, 255];
        let mut bw1 = vec![0; 1];
        convert_packed_gray_into(rgba_source(&rgba, 3, 1), 1, "one_is_white", None, &mut bw1)
            .unwrap();
        assert_eq!(bw1, [0b1100_0000]);

        let mut gray2 = vec![0; 1];
        convert_packed_gray_into(
            rgba_source(&rgba, 3, 1),
            2,
            "one_is_black",
            None,
            &mut gray2,
        )
        .unwrap();
        assert_eq!(gray2, [0b1110_0000]);
    }

    #[test]
    fn rejects_malformed_sources_outputs_policies_and_bit_depths() {
        let source = FrameSource {
            data: &[0, 0, 0],
            width: 1,
            height: 1,
            row_bytes: 4,
            format: FramePixelFormat::Rgba8888Premul,
        };
        assert!(convert_packed_gray_into(source, 2, "one_is_black", None, &mut [0]).is_err());

        let source = gray_source(&[0], 1, 1);
        assert!(convert_packed_gray_into(source, 2, "one_is_black", None, &mut []).is_err());
        assert!(convert_packed_gray_into(source, 4, "one_is_black", None, &mut [0]).is_err());
        assert!(convert_packed_gray_into(source, 1, "invalid", None, &mut [0]).is_err());
        assert!(convert_packed_gray_into(source, 2, "ignored", Some(&[]), &mut [0]).is_err());
    }

    #[test]
    fn atkinson_skips_protected_destinations_but_keeps_two_pixel_hops() {
        let gray = [120, 120, 120, 120];
        let mut policy = vec![0];
        set_policy_dither(&mut policy, 0, true);
        set_policy_dither(&mut policy, 2, true);
        set_policy_dither(&mut policy, 3, true);
        let mut output = vec![0; 1];
        convert_packed_gray_into(
            gray_source(&gray, 4, 1),
            1,
            "one_is_white",
            Some(&policy),
            &mut output,
        )
        .unwrap();
        assert_eq!(output[0], 0b0010_0000);
    }

    #[test]
    fn error_rows_handle_short_wide_and_non_aligned_frames() {
        for (w, h) in [
            (1, 5),
            (3, 5),
            (4, 5),
            (5, 5),
            (7, 5),
            (8, 5),
            (9, 5),
            (65537, 1),
            (65537, 2),
        ] {
            let gray = vec![120; (w * h) as usize];
            let mask = all_dither_policy(w, h);
            for (bits, pixels_per_byte) in [(1, 8), (2, 4)] {
                let size = packed_gray_output_len(w, h, bits).unwrap();
                let mut out = vec![0xff; size];
                let stride = convert_packed_gray_into(
                    gray_source(&gray, w, h),
                    bits,
                    "one_is_black",
                    Some(&mask),
                    &mut out,
                )
                .unwrap();
                assert_eq!(stride, w.div_ceil(pixels_per_byte));
                let unused = 8 * stride - w * u32::from(bits);
                for line in out.chunks_exact(stride as usize) {
                    assert_eq!(line.last().unwrap() & ((1 << unused) - 1), 0);
                }
            }
        }
    }

    #[test]
    fn gray2_atkinson_is_deterministic_and_changes_midtones() {
        let gray = [125; 16];
        let policy = all_dither_policy(8, 2);
        let render = || {
            let mut output = vec![0; packed_gray_output_len(8, 2, 2).unwrap()];
            convert_packed_gray_into(
                gray_source(&gray, 8, 2),
                2,
                "one_is_black",
                Some(&policy),
                &mut output,
            )
            .unwrap();
            output
        };
        let first = render();
        assert_eq!(first, render());
        assert_ne!(first, [0x55, 0x55, 0x55, 0x55]);
    }
}
