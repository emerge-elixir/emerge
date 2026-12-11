//! Bind EGLImage siblings in the current drawing context. The GL names and
//! the producer lease stay alive through the last GPU read. No FBO read of
//! the producer and no intermediate RGB target in the normal draw.
use super::super::{egl::bindings, layout::NV12, probe, va};
use super::{
    Acquired, Backend, Backing, Input, Owner, Picture, Reader, Source, Wake, probe_pixels,
};
use glutin::{
    api::egl::display::Display,
    display::{GetDisplayExtensions, GlDisplay},
};
use glutin_egl_sys::egl;
use skia_safe::{
    AlphaType, ColorType, Data, FilterMode, Image, Rect, RuntimeEffect, SamplingOptions, gpu,
};
use std::{
    ffi::{CStr, CString, c_void},
    os::fd::AsRawFd,
    path::Path,
    ptr,
};
use video_interop::AlphaMode;
// EGL_EXT_image_dma_buf_import{,_modifiers} tokens not in glutin's bindings.
const DMA_BUF: u32 = 0x3270;
const FOURCC: i32 = 0x3271;
const FD: i32 = 0x3272;
const OFFSET: i32 = 0x3273;
const PITCH: i32 = 0x3274;
const MOD_LO: i32 = 0x3443;
const MOD_HI: i32 = 0x3444;
type BindImage = unsafe extern "system" fn(u32, *const c_void);
#[derive(Copy, Clone)]
pub(super) struct Recipe {
    modifier: u64,
    max: i32,
}
impl Recipe {
    pub(super) fn accepts(self, p: &Input) -> bool {
        self.modifier == p.modifier && p.width <= self.max && p.height <= self.max
    }
}
pub(super) struct Device {
    egl: egl::Egl,
    display: egl::types::EGLDisplay,
    bind: BindImage,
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
        if ![
            "EGL_EXT_image_dma_buf_import",
            "EGL_EXT_image_dma_buf_import_modifiers",
        ]
        .iter()
        .all(|e| display.extensions().contains(e))
        {
            return Err("no EGL DMA-BUF modifier support".into());
        }
        bindings(display)?;
        let proc = |s: &str| display.get_proc_address(&CString::new(s).unwrap());
        let egl = egl::Egl::load_with(proc);
        let bind = proc("glEGLImageTargetTexture2DOES");
        let ext = unsafe { gl::GetString(gl::EXTENSIONS) };
        if ext.is_null()
            || !unsafe { CStr::from_ptr(ext.cast()) }
                .to_bytes()
                .split(|b| *b == b' ')
                .any(|e| e == b"GL_OES_EGL_image")
            || bind.is_null()
            || !egl.CreateImageKHR.is_loaded()
            || !egl.DestroyImageKHR.is_loaded()
            || !egl.GetCurrentDisplay.is_loaded()
        {
            return Err("no EGLImage texture import".into());
        }
        let mut max = 0;
        unsafe { gl::GetIntegerv(gl::MAX_TEXTURE_SIZE, &mut max) };
        let nv12 = RuntimeEffect::make_for_shader(include_str!("nv12.sksl"), None).ok();
        Ok(Self {
            display: unsafe { egl.GetCurrentDisplay() },
            egl,
            bind: unsafe { std::mem::transmute::<*const c_void, BindImage>(bind) },
            max,
            nv12,
        })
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
        let attrs = [
            egl::WIDTH as i32,
            w,
            egl::HEIGHT as i32,
            h,
            FOURCC,
            format as i32,
            FD,
            p.fd.as_raw_fd(),
            OFFSET,
            offset,
            PITCH,
            pitch,
            MOD_LO,
            p.modifier as i32,
            MOD_HI,
            (p.modifier >> 32) as i32,
            egl::NONE as i32,
        ];
        // SAFETY: this EGL display and its current GL context are live on this
        // thread. EGL borrows the FD; the bound GL sibling keeps the storage
        // alive after eglDestroyImageKHR, not the other way around.
        unsafe {
            let image = self.egl.CreateImageKHR(
                self.display,
                egl::NO_CONTEXT,
                DMA_BUF,
                ptr::null_mut(),
                attrs.as_ptr(),
            );
            if image == egl::NO_IMAGE_KHR {
                return Err(format!(
                    "EGL rejected DMA-BUF plane {i}: {:#x}",
                    self.egl.GetError()
                ));
            }
            gl::GenTextures(1, id);
            gl::BindTexture(gl::TEXTURE_2D, *id);
            (self.bind)(gl::TEXTURE_2D, image);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE as i32);
            gl::BindTexture(gl::TEXTURE_2D, 0);
            let ok = self.egl.DestroyImageKHR(self.display, image);
            let err = gl::GetError();
            if ok == egl::FALSE || err != gl::NO_ERROR || *id == 0 {
                return Err(format!("cannot bind DMA-BUF plane {i}: {err:#x}"));
            }
            Ok(gpu::backend_textures::make_gl(
                (w, h),
                gpu::Mipmapped::No,
                gpu::gl::TextureInfo {
                    target: gl::TEXTURE_2D,
                    id: *id,
                    format: internal,
                    protected: gpu::Protected::No,
                },
                "video DMA-BUF",
            ))
        }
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
        if failed {
            return Err("unproven EGL probe completion".into());
        }
        Ok(linear
            .into_iter()
            .map(|f| (f, super::Recipe::Gl(recipe(0))))
            .chain(tiled.ok().map(|m| (NV12, super::Recipe::Gl(recipe(m)))))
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
