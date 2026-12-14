//! Qualify a real producer allocation and its premultiplied channel order by
//! drawing its asymmetric crop on the selected consumer device.
use super::layout::{Acquired, Input};
use crate::{
    session::prime_output::{device::Device, export::AB24},
    vk_window::capabilities::DrmNodeId,
};

use video_interop::*;
pub(super) fn probe(
    node: DrmNodeId,
    read: impl FnOnce(Acquired) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    let (mut d, _) = Device::new(Some(&format!("/dev/dri/renderD{}", node.minor)), (4, 4))?;
    if d.dev.identity().render_node != Some(node) {
        return Err("PRIME import probe opened a different GPU".into());
    }
    let export = d.draw(false, |c| {
        c.clear(skia_safe::Color::BLUE);
        let mut p = skia_safe::Paint::default();
        p.set_blend_mode(skia_safe::BlendMode::Src)
            .set_color(skia_safe::Color::from_argb(128, 34, 118, 202));
        c.draw_rect(skia_safe::Rect::from_xywh(1., 2., 1., 1.), &p);
        Ok(())
    })?;
    let descriptor = FrameDescriptor {
        coded_width: 4,
        coded_height: 4,
        visible_rect: Rect {
            x: 1,
            y: 2,
            width: 2,
            height: 1,
        },
        acquire_sync: export.acquire.clone(),
        storage: Storage::DmaBuf(export.descriptor.clone()),
    };
    let fmt = Format {
        width: 4,
        height: 4,
        storage: StorageFormat::DmaBuf(DmaBufFormat {
            fourcc: AB24,
            modifier: ModifierPolicy::Explicit(0),
        }),
        framerate: None,
        alpha_mode: AlphaMode::Premultiplied,
        interlace_mode: InterlaceMode::Progressive,
        pixel_aspect_ratio: (1, 1),
        acquire_sync: AcquireSyncPolicy::SyncFile,
        colorimetry: Colorimetry::default(),
    };
    let p = Input::validate(
        descriptor.duplicate_cloexec().map_err(|e| e.to_string())?,
        Some(fmt),
        false,
    )?;
    let px = read(p.acquire()?)?;
    if px != [17, 59, 101, 128, 0, 0, 255, 255] {
        return Err(format!("Vulkan PRIME crop mismatch: {px:?}"));
    }
    Ok(())
}
