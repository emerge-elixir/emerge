use super::{Bundle, Pixels, Scanout, core::Card, kms::Kms};
use drm::{
    buffer::{Buffer, DrmFourcc},
    control::{Device as _, dumbbuffer::DumbBuffer, framebuffer},
};
use std::sync::Arc;
struct DumbFramebuffer {
    card: Arc<Card>,
    buffer: DumbBuffer,
    fb: framebuffer::Handle,
}

impl DumbFramebuffer {
    fn new(card: Arc<Card>, dimensions: (u32, u32)) -> Result<Self, String> {
        let buffer = card
            .create_dumb_buffer(dimensions, DrmFourcc::Xrgb8888, 32)
            .map_err(|e| format!("creating DRM dumb buffer failed: {e}"))?;
        let fb = match card.add_framebuffer(&buffer, 24, 32) {
            Ok(fb) => fb,
            Err(error) => {
                let _ = card.destroy_dumb_buffer(buffer);
                return Err(format!("creating dumb framebuffer failed: {error}"));
            }
        };
        Ok(Self { card, buffer, fb })
    }
}

impl Drop for DumbFramebuffer {
    fn drop(&mut self) {
        let _ = self.card.destroy_framebuffer(self.fb);
        let _ = self.card.destroy_dumb_buffer(self.buffer);
    }
}

pub(super) struct Raster {
    slots: [DumbFramebuffer; 2],
    next: usize,
}
impl Raster {
    pub fn new(kms: &Kms) -> Result<Self, String> {
        let slot = || DumbFramebuffer::new(kms.card.clone(), kms.dimensions());
        Ok(Self {
            slots: [slot()?, slot()?],
            next: 0,
        })
    }
    pub fn draw(&mut self, b: &Bundle, p: &super::Pointer) -> Result<Scanout, String> {
        let slot = &mut self.slots[self.next];
        let mut pixels = b.scene.rasterize()?;
        p.rgba(&mut pixels, b.view.size)?;
        let (w, h) = b.view.size;
        let pitch = slot.buffer.pitch() as usize;
        let mut map = slot
            .card
            .map_dumb_buffer(&mut slot.buffer)
            .map_err(|e| e.to_string())?;
        let pixels = copy_xrgb(pixels, &mut map, pitch, w as usize, h as usize)?;
        self.next ^= 1;
        Ok(Scanout {
            fb: slot.fb,
            pixels,
            fence: None,
        })
    }
}
// Scanout discards alpha. Keep the original raster, not a second capture copy.
fn copy_xrgb(
    rgba: Vec<u8>,
    out: &mut [u8],
    pitch: usize,
    w: usize,
    h: usize,
) -> Result<Pixels, String> {
    let row = w.checked_mul(4).ok_or("invalid DRM width")?;
    if row == 0
        || pitch < row
        || row.checked_mul(h) != Some(rgba.len())
        || pitch.checked_mul(h).is_none_or(|n| n > out.len())
    {
        return Err("invalid DRM framebuffer pitch or extent".into());
    }
    for (src, dst) in rgba.chunks_exact(row).zip(out.chunks_exact_mut(pitch)) {
        for (p, q) in src
            .as_chunks::<4>()
            .0
            .iter()
            .zip(dst[..row].as_chunks_mut::<4>().0)
        {
            *q = u32::from_be_bytes([0, p[0], p[1], p[2]]).to_ne_bytes();
        }
    }
    Ok(Pixels::Cpu(Arc::new(rgba)))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pitch_padding_is_not_part_of_the_image() {
        let mut out = [17; 16];
        let rgba = vec![1, 2, 3, 255, 4, 5, 6, 0];
        let original = rgba.as_ptr();
        let pixels = copy_xrgb(rgba, &mut out, 8, 1, 2).unwrap();
        assert_eq!(out[..4], 0x010203u32.to_ne_bytes());
        assert_eq!(out[8..12], 0x040506u32.to_ne_bytes());
        assert_eq!(out[4..8], [17; 4]);
        assert!(copy_xrgb(vec![0; 8], &mut out, 3, 1, 2).is_err());

        let pinned = pixels.clone();
        drop(pixels);
        let next = copy_xrgb(vec![0; 8], &mut out, 8, 1, 2).unwrap();
        assert_eq!(next.cpu().unwrap().as_slice(), [0; 8]);
        let old = pinned.cpu().unwrap();
        assert_eq!(old.as_ptr(), original);
        assert_eq!(old.as_slice(), [1, 2, 3, 255, 4, 5, 6, 0]);
    }
}
