//! Tiny, independent producer allocation on the named device. Check actual
//! import, crop, both channel orders and plane/color interpretation before
//! advertising a format; export support or a modifier query alone isn't proof.
use super::layout::{Acquired, FORMATS, Input, NV12};
use std::{
    fs::{File, OpenOptions},
    os::fd::AsRawFd,
    path::Path,
};
use video_interop::*;
pub(super) fn probe(
    node: &Path,
    mut read: impl FnMut(Acquired) -> Result<Vec<u8>, String>,
) -> Vec<u32> {
    let Some(dev) = OpenOptions::new()
        .read(true)
        .write(true)
        .open(node)
        .ok()
        .and_then(|f| gbm::Device::new(f).ok())
    else {
        return vec![];
    };
    FORMATS
        .iter()
        .filter_map(|&(f, _)| {
            let (frame, fmt, expected) = fixture(&dev, f)?;
            let input = Input::new(frame, Some(fmt)).ok()?;
            let pixels = read(input.acquire().ok()?).ok()?;
            (pixels == expected).then_some(f)
        })
        .collect()
}
pub(super) fn fixture(
    dev: &gbm::Device<File>,
    fourcc: u32,
) -> Option<(OwnedFrame, Format, Vec<u8>)> {
    let yuv = fourcc == NV12;
    let alpha = if fourcc.to_le_bytes()[0] == b'A' {
        128
    } else {
        255
    };
    let layout = if yuv {
        gbm::Format::Abgr8888
    } else {
        gbm::Format::try_from(fourcc).ok()?
    };
    // DMA-BUF carries bytes, not a fourcc. For the shared-object NV12 probe
    // write Y and interleaved CbCr at separate aligned offsets in one linear BO.
    let h = if yuv { 128 } else { 4 };
    let mut bo: gbm::BufferObject<()> = dev
        .create_buffer_object_with_modifiers2(
            4,
            h,
            layout,
            [gbm::Modifier::Linear].into_iter(),
            gbm::BufferObjectFlags::RENDERING,
        )
        .ok()?;
    if bo.modifier() != gbm::Modifier::Linear || bo.plane_count() != 1 {
        return None;
    }
    let pitch = bo.stride();
    let offset = u64::from(bo.offset(0));
    bo.map_mut(0, 0, 4, h, |m| {
        let s = m.stride() as usize;
        let b = m.buffer_mut();
        if yuv {
            b[s * 2 + 1..s * 2 + 3].copy_from_slice(&[63, 235]);
            b[s * 65..s * 65 + 4].copy_from_slice(&[102, 240, 128, 128])
        } else {
            b[s * 2 + 4..s * 2 + 12].copy_from_slice(&[17, 59, 101, alpha, 1, 7, 9, 255])
        }
    })
    .ok()?;
    let fd = bo.fd().ok()?;
    let size = dmabuf_allocation_size(fd.as_raw_fd()).ok()?;
    let plane = |offset| Plane {
        object_index: 0,
        offset,
        pitch,
    };
    let planes = if yuv {
        vec![plane(offset), plane(offset + 64 * u64::from(pitch))]
    } else {
        vec![plane(offset)]
    };
    let descriptor = FrameDescriptor {
        coded_width: 4,
        coded_height: 4,
        visible_rect: Rect {
            x: 1,
            y: 2,
            width: 2,
            height: 1,
        },
        storage: Storage::DmaBuf(Descriptor {
            version: 1,
            objects: vec![Object {
                fd: fd.as_raw_fd(),
                size,
                modifier: Modifier::linear(),
            }],
            layers: vec![Layer { fourcc, planes }],
        }),
        acquire_sync: AcquireSync::Implicit,
    };
    let colorimetry = if yuv {
        Colorimetry {
            primaries: Primaries::Bt709,
            transfer: Transfer::Bt709,
            matrix: Matrix::Bt709,
            range: ColorRange::Limited,
            chroma_location: ChromaLocation::Center,
        }
    } else {
        Colorimetry::default()
    };
    Some((
        descriptor.duplicate_cloexec().ok()?,
        Format {
            width: 4,
            height: 4,
            storage: StorageFormat::DmaBuf(DmaBufFormat {
                fourcc,
                modifier: ModifierPolicy::Explicit(0),
            }),
            framerate: None,
            alpha_mode: if alpha == 128 {
                AlphaMode::Premultiplied
            } else {
                AlphaMode::Opaque
            },
            interlace_mode: InterlaceMode::Progressive,
            pixel_aspect_ratio: (1, 1),
            acquire_sync: AcquireSyncPolicy::PerFrame,
            colorimetry,
        },
        if yuv {
            vec![255, 2, 0, 255, 255, 255, 255, 255]
        } else if fourcc.to_le_bytes()[1] == b'B' {
            vec![17, 59, 101, alpha, 1, 7, 9, 255]
        } else {
            vec![101, 59, 17, alpha, 9, 7, 1, 255]
        },
    ))
}
