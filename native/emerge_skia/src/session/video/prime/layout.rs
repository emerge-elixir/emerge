use crate::session::prime_output::export::AB24;
use std::os::fd::{AsRawFd, OwnedFd};
use video_interop::*;
pub(super) const NV12: u32 = u32::from_le_bytes(*b"NV12");
pub(super) const FORMATS: [(u32, &str); 5] = [
    (AB24, "ABGR8888"),
    (u32::from_le_bytes(*b"AR24"), "ARGB8888"),
    (u32::from_le_bytes(*b"XB24"), "XBGR8888"),
    (u32::from_le_bytes(*b"XR24"), "XRGB8888"),
    (NV12, "NV12"),
];
#[cfg(any(test, all(feature = "drm", feature = "vulkan")))]
pub(super) fn name(f: u32) -> &'static str {
    FORMATS.iter().find(|x| x.0 == f).unwrap().1
}
#[derive(Clone, Copy)]
pub(super) struct Chroma {
    pub offset: i32,
    pub pitch: i32,
    pub limited: bool,
    #[cfg(any(feature = "opengl", all(feature = "wayland", feature = "vulkan")))]
    pub left: bool,
}
/// A descriptor whose acquire dependency has completed. Only these enter a device mailbox.
pub(super) struct Acquired(Input);
impl std::ops::Deref for Acquired {
    type Target = Input;
    fn deref(&self) -> &Input {
        &self.0
    }
}
pub(super) struct Input {
    pub fd: OwnedFd,
    #[cfg(any(feature = "opengl", all(feature = "wayland", feature = "vulkan")))]
    pub modifier: u64,
    pub width: i32,
    pub height: i32,
    pub pitch: i32,
    pub offset: i32,
    pub fourcc: u32,
    pub alpha: AlphaMode,
    pub chroma: Option<Chroma>,
    pub source_size: usize,
    pub crop: Rect,
    pub len: usize,
    pub sync: OwnedAcquireSync,
}
impl Input {
    #[cfg(any(test, feature = "opengl", feature = "drm"))]
    pub fn new(f: OwnedFrame, format: Option<Format>) -> Result<Self, String> {
        Self::validate(f, format, false)
    }
    pub fn validate(f: OwnedFrame, format: Option<Format>, direct: bool) -> Result<Self, String> {
        let fmt = format.ok_or("active import requires a video stream format")?;
        fmt.validate().map_err(|e| e.to_string())?;
        let StorageFormat::DmaBuf(sf) = fmt.storage else {
            return Err("not a DMA-BUF stream format".into());
        };
        let OwnedStorage::DmaBuf(d) = f.storage else {
            return Err("not a DMA-BUF descriptor".into());
        };
        let [obj]: [_; 1] = d
            .objects
            .try_into()
            .map_err(|_| "expected one DMA-BUF object")?;
        let [layer] = d.layers.as_slice() else {
            return Err("expected one video layer".into());
        };
        let fourcc = layer.fourcc;
        let (p, uv) = match (fourcc, layer.planes.as_slice()) {
            (NV12, [y, uv]) => (y, Some(uv)),
            (f, [p]) if f != NV12 => (p, None),
            _ => return Err("invalid DMA-BUF plane topology".into()),
        };
        let Modifier::Explicit(modifier) = obj.modifier else {
            return Err("DMA-BUF requires an explicit modifier".into());
        };
        if !FORMATS.iter().any(|x| x.0 == fourcc)
            || sf.fourcc != fourcc
            // Nonlinear layouts require a matching qualified GPU recipe.
            // Staged imports must never address tiled memory as CPU rows.
            || (modifier != 0 && !(direct && matches!(fourcc, NV12 | AB24)))
            || !(sf.modifier == ModifierPolicy::PerBuffer
                || sf.modifier == ModifierPolicy::Explicit(modifier))
        {
            return Err("unsupported DMA-BUF format or modifier for the selected reader".into());
        }
        if (fmt.width, fmt.height) != (f.coded_width, f.coded_height)
            || fmt.pixel_aspect_ratio.0 != fmt.pixel_aspect_ratio.1
            || fmt.interlace_mode != InterlaceMode::Progressive
            || (fourcc.to_le_bytes()[0] == b'X' && fmt.alpha_mode != AlphaMode::Opaque)
        {
            return Err("incompatible video stream geometry or alpha".into());
        }
        if !matches!(
            (fmt.acquire_sync, &f.acquire_sync),
            (AcquireSyncPolicy::PerFrame, _)
                | (AcquireSyncPolicy::Implicit, OwnedAcquireSync::Implicit)
                | (AcquireSyncPolicy::SyncFile, OwnedAcquireSync::SyncFile(_))
        ) {
            return Err("DMA-BUF fence does not match stream policy".into());
        }
        let c = fmt.colorimetry;
        let chroma = if let Some(uv) = uv {
            if fmt.width % 2 != 0
                || fmt.height % 2 != 0
                || fmt.alpha_mode != AlphaMode::Opaque
                || c.primaries != Primaries::Bt709
                || c.transfer != Transfer::Bt709
                || c.matrix != Matrix::Bt709
                || !matches!(c.range, ColorRange::Limited | ColorRange::Full)
                || !(c.chroma_location == ChromaLocation::Center
                    || direct && c.chroma_location == ChromaLocation::Left)
            {
                return Err(
                    "NV12 requires even coded dimensions and supported explicit BT.709 colorimetry"
                        .into(),
                );
            }
            let end = plane_end(p, fmt.width, fmt.height, 1, obj.size)?;
            plane_end(uv, fmt.width, fmt.height / 2, 2, obj.size)?;
            if uv.offset < end {
                return Err("overlapping NV12 planes".into());
            }
            Some(Chroma {
                offset: uv.offset.try_into().map_err(|_| "UV offset too large")?,
                pitch: uv.pitch.try_into().map_err(|_| "UV pitch too large")?,
                #[cfg(any(feature = "opengl", all(feature = "wayland", feature = "vulkan")))]
                left: c.chroma_location == ChromaLocation::Left,
                limited: c.range == ColorRange::Limited,
            })
        } else {
            plane_end(
                p,
                fmt.width.checked_mul(4).ok_or("row too large")?,
                fmt.height,
                4,
                obj.size,
            )?;
            if !matches!(c.primaries, Primaries::Bt709 | Primaries::Unspecified)
                || !matches!(c.transfer, Transfer::Iec61966_2_1 | Transfer::Unspecified)
                || !matches!(c.range, ColorRange::Full | ColorRange::Unspecified)
                || !matches!(c.matrix, Matrix::Rgb | Matrix::Unspecified)
            {
                return Err("unsupported packed color conversion".into());
            }
            None
        };
        f.visible_rect
            .validate(fmt.width, fmt.height)
            .map_err(|e| e.to_string())?;
        if dmabuf_allocation_size(obj.fd.as_raw_fd()).map_err(|e| e.to_string())? != obj.size {
            return Err("DMA-BUF allocation size mismatch".into());
        }
        let int = |v: u64| i32::try_from(v).map_err(|_| "DMA-BUF geometry exceeds i32");
        let crop = f.visible_rect;
        Ok(Self {
            fd: obj.fd,
            #[cfg(any(feature = "opengl", all(feature = "wayland", feature = "vulkan")))]
            modifier,
            width: int(fmt.width.into())?,
            height: int(fmt.height.into())?,
            pitch: int(p.pitch.into())?,
            offset: int(p.offset)?,
            fourcc,
            alpha: fmt.alpha_mode,
            chroma,
            source_size: obj.size.try_into().map_err(|_| "DMA-BUF too large")?,
            len: (crop.width as usize)
                .checked_mul(crop.height as usize)
                .and_then(|v| v.checked_mul(4))
                .ok_or("crop too large")?,
            crop,
            sync: f.acquire_sync,
        })
    }
    pub fn acquire(self) -> Result<Acquired, String> {
        if let OwnedAcquireSync::SyncFile(fd) = &self.sync {
            // Poll alone also succeeds for ordinary files. Require a *successful*
            // Linux sync_file, not just a readable descriptor or errored fence.
            poll_read(fd)?;
            #[repr(C)]
            #[derive(Default)]
            struct Info {
                name: [u8; 32],
                status: i32,
                flags: u32,
                count: u32,
                pad: u32,
                details: u64,
            }
            let mut info = Info::default();
            if unsafe {
                libc::ioctl(
                    fd.as_raw_fd(),
                    libc::_IOWR::<Info>(b'>' as u32, 4),
                    &mut info,
                )
            } != 0
                || info.status != 1
            {
                return Err("invalid or failed sync_file".into());
            }
        }
        poll_read(&self.fd)?;
        Ok(Acquired(self))
    }
}
/// Linux dma-buf POLLIN waits for the exclusive writer. A failed or
/// unsignalled dependency must not tie up the ingest lane indefinitely.
pub(super) fn poll_read(fd: &OwnedFd) -> Result<(), String> {
    let mut p = libc::pollfd {
        fd: fd.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    if unsafe { libc::poll(&mut p, 1, 100) } != 1 || p.revents != libc::POLLIN {
        return Err("video acquire fence failed or timed out".into());
    }
    Ok(())
}
fn plane_end(p: &Plane, row: u32, h: u32, align: u32, size: u64) -> Result<u64, String> {
    let end = p
        .offset
        .checked_add(u64::from(h - 1) * u64::from(p.pitch))
        .and_then(|e| e.checked_add(row.into()))
        .ok_or("plane extent overflow")?;
    if p.object_index != 0
        || p.pitch < row
        || !p.pitch.is_multiple_of(align)
        || !p.offset.is_multiple_of(align.into())
        || end > size
    {
        return Err("invalid DMA-BUF plane bounds".into());
    }
    Ok(end)
}
pub(super) fn bt709_to_srgb(v: f32) -> u8 {
    let l = if v < 0.081 {
        v / 4.5
    } else {
        ((v + 0.099) / 1.099).powf(1. / 0.45)
    };
    let s = if l < 0.0031308 {
        12.92 * l
    } else {
        1.055 * l.powf(1. / 2.4) - 0.055
    };
    (s * 255.).round() as u8
}
impl Chroma {
    pub fn rgba(self, y: u8, u: u8, v: u8) -> [u8; 4] {
        // BT.709 non-constant luminance, full or studio swing. Convert to
        // sRGB-encoded output (same primaries); one chroma sample per 2x2 cell.
        let (y, scale) = if self.limited {
            ((f32::from(y) - 16.) / 219., 224.)
        } else {
            (f32::from(y) / 255., 255.)
        };
        let cb = (f32::from(u) - 128.) / scale;
        let cr = (f32::from(v) - 128.) / scale;
        let srgb = |x: f32| {
            use std::sync::OnceLock;
            static LUT: OnceLock<[u8; 4096]> = OnceLock::new();
            let lut = LUT.get_or_init(|| {
                std::array::from_fn(|i| {
                    let v = i as f32 / 4095.;
                    bt709_to_srgb(v)
                })
            });
            lut[(x.clamp(0., 1.) * 4095.).round() as usize]
        };
        [
            srgb(y + 1.5748 * cr),
            srgb(y - 0.187324 * cb - 0.468124 * cr),
            srgb(y + 1.8556 * cb),
            255,
        ]
    }
}
impl Input {
    #[cfg(all(
        feature = "vulkan",
        any(
            feature = "drm",
            all(test, feature = "wayland", feature = "bench-diagnostics")
        )
    ))]
    pub fn finish_rgb(&self, bytes: &mut [u8], bgra: bool) {
        if !bgra && self.alpha == AlphaMode::Premultiplied {
            return;
        }
        for px in bytes.as_chunks_mut::<4>().0 {
            if bgra {
                px.swap(0, 2)
            }
            match self.alpha {
                AlphaMode::Opaque => px[3] = 255,
                AlphaMode::Straight => {
                    let a = u16::from(px[3]);
                    for v in &mut px[..3] {
                        *v = ((u16::from(*v) * a + 127) / 255) as u8
                    }
                }
                AlphaMode::Premultiplied => (),
            }
        }
    }
    #[cfg(any(test, all(feature = "drm", feature = "vulkan")))]
    pub fn uv_crop(&self) -> Rect {
        let r = &self.crop;
        Rect {
            x: r.x / 2,
            y: r.y / 2,
            width: (r.x + r.width).div_ceil(2) - r.x / 2,
            height: (r.y + r.height).div_ceil(2) - r.y / 2,
        }
    }
}
