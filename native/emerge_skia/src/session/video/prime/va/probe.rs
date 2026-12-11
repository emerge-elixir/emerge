use super::*;
use std::os::fd::{FromRawFd, OwnedFd};
impl Reader {
    // Test a real producer export and a cropped GPU draw. VA availability
    // (or a linear synthetic frame) alone cannot establish this capability.
    pub(super) fn probe(
        &self,
        read: impl FnOnce(Acquired) -> Result<Vec<u8>, String>,
    ) -> Result<u64, String> {
        let (w, h) = (480, 272);
        // Exercise both planes away from the first tile, at decoder extent.
        let (x, row) = (346usize, 247u32);
        let source = self.surface(w, h)?;
        let im = self.image(w, h, 1 << 20)?;
        {
            let m = im.map()?;
            let bytes = unsafe { std::slice::from_raw_parts_mut(m.2, im.1.size as usize) };
            bytes.fill(128);
            for y in 0..h {
                let i = (im.1.offsets[0] + y * im.1.pitches[0]) as usize;
                bytes[i..i + w as usize].fill(16);
                if y == row {
                    bytes[i + x + 1] = 235;
                    let j = (im.1.offsets[1] + (y / 2) * im.1.pitches[1]) as usize;
                    bytes[j + x] = 240;
                    bytes[j + x + 1] = 16;
                    let j = j + im.1.pitches[1] as usize;
                    bytes[j + x] = 240;
                    bytes[j + x + 1] = 16;
                }
            }
        }
        check("probe put image", unsafe {
            (self.api.put)(self.d, source.1, im.1.id, 0, 0, w, h, 0, 0, w, h)
        })?;
        check("probe sync", unsafe { (self.api.sync)(self.d, source.1) })?;
        let mut d = Prime::default();
        check("probe export", unsafe {
            (self.api.export)(self.d, source.1, PRIME2, 9, &mut d)
        })?;
        let _fds: Vec<_> = d
            .objects
            .iter()
            .take(d.count as usize)
            .map(|o| unsafe { OwnedFd::from_raw_fd(o.fd) })
            .collect();
        if d.count != 1
            || d.objects[0].modifier == 0x00ff_ffff_ffff_ffff
            || d.fourcc != NV12
            || d.layers[0].object[..2] != [0, 0]
            || d.layers_count != 1
            || d.layers[0].format != NV12
            || d.layers[0].count != 2
            || d.w != w
            || d.h != h
        {
            return Err("unsupported VA export topology".into());
        }
        let p = super::super::layout::Input {
            fd: _fds[0].try_clone().map_err(|e| e.to_string())?,
            modifier: d.objects[0].modifier,
            width: w as i32,
            height: h as i32,
            pitch: d.layers[0].pitch[0] as i32,
            offset: d.layers[0].offset[0] as i32,
            fourcc: NV12,
            alpha: video_interop::AlphaMode::Opaque,
            chroma: Some(Chroma {
                pitch: d.layers[0].pitch[1] as i32,
                offset: d.layers[0].offset[1] as i32,
                left: true,
                limited: true,
            }),
            source_size: d.objects[0].size as usize,
            crop: Rect {
                x: x as u32,
                y: row,
                width: 4,
                height: 1,
            },
            len: 16,
            sync: video_interop::OwnedAcquireSync::Implicit,
        };
        let px = read(p.acquire()?)?;
        let c = Chroma {
            pitch: 0,
            offset: 0,
            left: true,
            limited: true,
        };
        if px.len() != 16
            || px
                .iter()
                .zip(
                    c.rgba(16, 240, 16)
                        .into_iter()
                        .chain(c.rgba(235, 184, 72))
                        .chain([0, 0, 0, 255, 0, 0, 0, 255]),
                )
                .any(|(a, b)| a.abs_diff(b) > 3)
        {
            return Err(format!("GPU NV12 sample mismatch: {px:?}"));
        }
        Ok(d.objects[0].modifier)
    }
}
