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
    tiled: bool,
    read: impl FnOnce(Acquired) -> Result<Vec<u8>, String>,
) -> Result<u64, String> {
    // A tiny image can appear correct even when the consumer mistakes its
    // storage for linear rows. Sample across a tile boundary at an odd size.
    let size = (257, 129);
    let (mut d, _) = Device::probe(
        Some(&format!("/dev/dri/renderD{}", node.minor)),
        size,
        false,
        None,
        |m| (m != 0) == tiled,
    )?
    .ok_or("no compatible Vulkan PRIME producer")?;
    if d.dev.identity().render_node != Some(node) {
        return Err("PRIME import probe opened a different GPU".into());
    }
    let export = d.draw(false, |surface| {
        let c = surface.canvas();
        c.clear(skia_safe::Color::BLUE);
        let mut p = skia_safe::Paint::default();
        p.set_blend_mode(skia_safe::BlendMode::Src)
            .set_color(skia_safe::Color::from_argb(128, 34, 118, 202));
        c.draw_rect(skia_safe::Rect::from_xywh(127., 65., 1., 1.), &p);
        Ok(())
    })?;
    let crop = Rect {
        x: 127,
        y: 65,
        width: 2,
        height: 1,
    };
    let image = acquire(&export, size, crop)?;
    let modifier = image.modifier;
    let px = read(image)?;
    if px != [17, 59, 101, 128, 0, 0, 255, 255] {
        return Err(format!("Vulkan PRIME crop mismatch: {px:?}"));
    }
    Ok(modifier)
}

pub(super) fn acquire(
    export: &crate::session::prime_output::export::Export,
    (width, height): (u32, u32),
    visible_rect: Rect,
) -> Result<Acquired, String> {
    let Modifier::Explicit(modifier) = export.descriptor.objects[0].modifier else {
        return Err("PRIME export missing modifier".into());
    };
    let descriptor = FrameDescriptor {
        coded_width: width,
        coded_height: height,
        visible_rect,
        acquire_sync: export.acquire.clone(),
        storage: Storage::DmaBuf(export.descriptor.clone()),
    };
    let fmt = Format {
        width,
        height,
        storage: StorageFormat::DmaBuf(DmaBufFormat {
            fourcc: AB24,
            modifier: ModifierPolicy::Explicit(modifier),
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
        true,
    )?;
    p.acquire()
}
