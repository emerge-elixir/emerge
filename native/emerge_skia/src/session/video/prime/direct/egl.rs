//! Bind EGLImage siblings in the current drawing context. The GL names and
//! the producer lease stay alive through the last GPU read. No FBO read of
//! the producer and no intermediate RGB target in the normal draw.
use super::super::{layout::NV12, probe, va};
use super::{
    Acquired, Backend, Backing, Input, Owner, Picture, Reader, Source, Wake, probe_pixels,
};
use crate::session::egl::image::{Images, Plane};
use glutin::api::egl::display::Display;
use skia_safe::{
    AlphaType, ColorType, Data, FilterMode, Image, Rect, RuntimeEffect, SamplingOptions, gpu,
};
use std::os::fd::AsFd;
use std::path::Path;
use video_interop::AlphaMode;
#[derive(Copy, Clone)]
pub(super) struct Recipe {
    pub(super) modifier: u64,
    max: i32,
}
impl Recipe {
    pub(super) fn accepts(self, p: &Input) -> bool {
        self.modifier == p.modifier && p.width <= self.max && p.height <= self.max
    }
}
pub(super) struct Device {
    images: Images,
    max: i32,
    nv12: Option<RuntimeEffect>,
}
// glDeleteTextures requires the owning context. These names never cross the
// draw-thread boundary; only the picture is shared with the retained registry.
pub(super) struct Texture([u32; 2]);
impl Drop for Texture {
    fn drop(&mut self) {
        unsafe { gl::DeleteTextures(2, self.0.as_ptr()) }
    }
}
pub(super) fn retention_bytes((w, h): (u32, u32)) -> Result<usize, String> {
    // GL exposes no allocation-size query. Budget padded RGBA rows and tiles.
    (w as usize)
        .next_multiple_of(128)
        .checked_mul((h as usize).next_multiple_of(128))
        .and_then(|n| n.checked_mul(4))
        .and_then(|n| n.checked_add(256))
        .ok_or_else(|| "GPU retention too large".into())
}
fn nv12_picture(
    effect: &RuntimeEffect,
    y: Image,
    uv: Image,
    crop: Rect,
    left: bool,
    limited: bool,
    modifier: u64,
) -> Result<Picture, String> {
    let child = |im: Image, filter: FilterMode| {
        im.to_raw_shader(None, SamplingOptions::from(filter), None)
            .ok_or("cannot sample NV12 texture")
    };
    // Linear, centered input keeps the existing 2x2 chroma contract.
    let filter = if left || modifier != 0 {
        FilterMode::Linear
    } else {
        FilterMode::Nearest
    };
    let uniforms = [
        crop.left + 0.5,
        crop.top + 0.5,
        crop.right - 0.5,
        crop.bottom - 0.5,
        if limited { 16. / 255. } else { 0. },
        if limited { 255. / 219. } else { 1. },
        if limited { 255. / 224. } else { 1. },
        if left { 0.25 } else { 0. },
    ];
    let shader = effect
        .make_shader(
            Data::new_copy(uniforms.map(f32::to_ne_bytes).as_flattened()),
            &[
                child(y, FilterMode::Linear)?.into(),
                child(uv, filter)?.into(),
            ],
            None,
        )
        .ok_or("cannot construct NV12 video shader")?;
    Ok(Picture::planes(shader, crop))
}
impl Device {
    fn new(display: &Display) -> Result<Self, String> {
        let images = Images::new(display)?;
        let mut max = 0;
        unsafe { gl::GetIntegerv(gl::MAX_TEXTURE_SIZE, &mut max) };
        let nv12 = RuntimeEffect::make_for_shader(include_str!("nv12.sksl"), None).ok();
        Ok(Self { images, max, nv12 })
    }
    fn plane(&self, p: &Acquired, i: usize, id: &mut u32) -> Result<gpu::BackendTexture, String> {
        let (w, h, offset, pitch, format, internal) = match (p.chroma, i) {
            (Some(uv), 1) => (
                p.width / 2,
                p.height / 2,
                uv.offset,
                uv.pitch,
                u32::from_le_bytes(*b"GR88"),
                gl::RG8,
            ),
            (Some(_), _) => (
                p.width,
                p.height,
                p.offset,
                p.pitch,
                u32::from_le_bytes(*b"R8  "),
                gl::R8,
            ),
            _ => {
                // Opaque is a stream contract, not a promise about the bytes
                // in an alpha channel. Ask EGL for the layout-equivalent X view.
                let format = if p.alpha == AlphaMode::Opaque {
                    (p.fourcc & !255) | u32::from(b'X')
                } else {
                    p.fourcc
                };
                (p.width, p.height, p.offset, p.pitch, format, gl::RGBA8)
            }
        };
        self.images.texture(
            Plane {
                size: (w, h),
                format,
                internal,
                fd: p.fd.as_fd(),
                offset,
                pitch,
                modifier: p.modifier,
            },
            id,
        )
    }
    pub(super) fn bind(
        &self,
        ctx: &mut gpu::DirectContext,
        p: &Acquired,
        r: Recipe,
    ) -> Result<Source, String> {
        if !r.accepts(p) {
            return Err("unsupported EGL texture dimensions or modifier".into());
        }
        let mut names = Texture([0; 2]);
        let textures = (|| {
            let y = self.plane(p, 0, &mut names.0[0])?;
            let uv = p
                .chroma
                .map(|_| self.plane(p, 1, &mut names.0[1]))
                .transpose()?;
            Ok::<_, String>((y, uv))
        })();
        // External GL binds invalidate Ganesh's tracked active texture state,
        // including on failure after the first plane.
        ctx.reset(None);
        let (first, second) = textures?;
        let mut wrap = |texture: &gpu::BackendTexture, ty, alpha| -> Result<Image, String> {
            gpu::images::borrow_texture_from(
                ctx,
                texture,
                gpu::SurfaceOrigin::TopLeft,
                ty,
                alpha,
                None,
            )
            .ok_or_else(|| format!("cannot wrap EGL video texture {ty:?}"))
        };
        let c = &p.crop;
        let crop = Rect::from_xywh(c.x as f32, c.y as f32, c.width as f32, c.height as f32);
        let picture = if let (Some(uv), Some(ch)) = (second, p.chroma) {
            let effect = self.nv12.as_ref().ok_or("NV12 shader unavailable")?;
            let y = wrap(&first, ColorType::R8UNorm, AlphaType::Opaque)?;
            let uv = wrap(&uv, ColorType::R8G8UNorm, AlphaType::Opaque)?;
            nv12_picture(effect, y, uv, crop, ch.left, ch.limited, p.modifier)?
        } else {
            let alpha = match p.alpha {
                AlphaMode::Opaque => AlphaType::Opaque,
                AlphaMode::Premultiplied => AlphaType::Premul,
                AlphaMode::Straight => AlphaType::Unpremul,
            };
            Picture::image(wrap(&first, ColorType::RGBA8888, alpha)?, crop, None)
        };
        Ok(Source {
            picture,
            backing: Backing::Gl(names),
        })
    }
    fn qualify(
        &self,
        node: &Path,
        ctx: &mut gpu::DirectContext,
    ) -> Result<Vec<(u32, super::Recipe)>, String> {
        let recipe = |modifier| Recipe {
            modifier,
            max: self.max,
        };
        let mut failed = false;
        let mut sample = |p: Acquired| {
            if failed {
                return Err("EGL probe aborted".into());
            }
            let s = self.bind(ctx, &p, recipe(p.modifier))?;
            let result = probe_pixels(ctx, &s.picture, p.len);
            if !ctx.submit(gpu::SyncCpu::Yes) || ctx.abandoned() {
                std::mem::forget(s);
                failed = true;
                return Err("unproven EGL probe completion".into());
            }
            result
        };
        let linear = probe::probe(node, &mut sample);
        let tiled = va::qualify_path(node, &mut sample);
        // Only advertise a tiled AB24 recipe after sampling a real local
        // Vulkan export through this exact EGL display and Ganesh context.
        #[cfg(feature = "vulkan")]
        let packed = std::fs::metadata(node).ok().and_then(|meta| {
            use std::os::unix::fs::MetadataExt;
            let node = crate::vk_window::capabilities::DrmNodeId {
                major: libc::major(meta.rdev()),
                minor: libc::minor(meta.rdev()),
            };
            super::super::packed::probe(node, true, &mut sample).ok()
        });
        #[cfg(not(feature = "vulkan"))]
        let packed: Option<u64> = None;
        if failed {
            return Err("unproven EGL probe completion".into());
        }
        Ok(linear
            .into_iter()
            .map(|f| (f, super::Recipe::Gl(recipe(0))))
            .chain(tiled.ok().map(|m| (NV12, super::Recipe::Gl(recipe(m)))))
            .chain(packed.map(|m| (super::AB24, super::Recipe::Gl(recipe(m)))))
            .collect())
    }
}
impl Reader {
    pub fn gl(
        display: &Display,
        ctx: &mut gpu::DirectContext,
        owner: &Owner,
        wake: Option<Wake>,
    ) -> Result<Option<Self>, String> {
        let Ok(device) = display.device() else {
            return Ok(None);
        };
        let Some(node) = device.drm_render_device_node_path() else {
            return Ok(None);
        };
        let Ok(dev) = Device::new(display) else {
            return Ok(None);
        };
        let recipes = dev
            .qualify(node, ctx)
            .inspect_err(|e| owner.lifecycle.quarantine(e.clone()))?;
        Ok(Self::attach(
            owner,
            Backend::Gl(Box::new(dev)),
            recipes,
            wake,
        ))
    }
}

#[cfg(test)]
mod tests;
