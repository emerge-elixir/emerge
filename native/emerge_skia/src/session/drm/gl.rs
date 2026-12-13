//! EGL renders into GBM back buffers; a locked BO is not reusable until the
//! replacing KMS commit returns. Raster-upload uses this same presentation path.
use super::{
    Bundle, Kms, Scanout,
    core::{Card, duplicate_card},
    gpu::CanvasTarget,
};
use crate::session::stats::gpu::GlTimer;
use drm::control::{Device as _, FbCmd2Flags, framebuffer};
use gbm::{AsRaw, BufferObject, BufferObjectFlags, Device, Format, Modifier};
use glutin::{
    api::egl::{context::PossiblyCurrentContext, display::Display, surface::Surface as Drawable},
    config::{ConfigTemplateBuilder, GlConfig},
    context::{
        ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentGlContext,
    },
    display::GlDisplay,
    prelude::GlSurface,
    surface::{SurfaceAttributesBuilder, SwapInterval, WindowSurface},
};
use raw_window_handle::{GbmDisplayHandle, GbmWindowHandle};
use skia_safe::{
    Color, ColorType, Surface,
    gpu::{self, SurfaceOrigin},
};
use std::{ffi::CString, ptr::NonNull, sync::Arc};
struct Fb(Arc<Card>, framebuffer::Handle);
impl Drop for Fb {
    fn drop(&mut self) {
        let _ = self.0.destroy_framebuffer(self.1);
    }
}
// EGL display identity includes the native GBM device pointer. Terminate our
// private display before freeing that device (including on failed startup),
// otherwise a later allocation at the same address can reuse a stale EGLDisplay.
struct PrivateDisplay(Display);
impl Drop for PrivateDisplay {
    fn drop(&mut self) {
        unsafe { self.0.clone().terminate() }
    }
}
struct Current(PossiblyCurrentContext);
impl Drop for Current {
    fn drop(&mut self) {
        let _ = self.0.make_not_current_in_place();
    }
}
pub(super) struct Gl {
    timer: Option<GlTimer>,
    video: Option<crate::session::video::prime::direct::Reader>,
    surface: Surface,
    finish: bool,
    canvas: Option<CanvasTarget>,
    ctx: gpu::DirectContext,
    front: Option<BufferObject<Fb>>,
    pending: Option<BufferObject<Fb>>,
    egl: Current,
    drawable: Drawable<WindowSurface>,
    _display: PrivateDisplay,
    window: gbm::Surface<Fb>,
    _device: Device<Card>,
    card: Arc<Card>,
}
fn err(e: impl std::fmt::Display) -> String {
    format!("DRM EGL/GBM: {e}")
}
impl Gl {
    pub fn start_services(
        &mut self,
        owner: &super::Owner,
        wake: super::Wake,
    ) -> Result<(), String> {
        if self.canvas.is_some() {
            self.timer = Some(GlTimer::new(&owner.stats, &self._display.0));
            self.video = crate::session::video::prime::direct::Reader::gl(
                &self._display.0,
                &mut self.ctx,
                owner,
                Some(wake),
            )?;
        }
        Ok(())
    }
    pub fn service(&mut self, owner: &super::Owner) -> Result<Option<std::time::Instant>, String> {
        let media = match &mut self.video {
            Some(r) => r.service(&mut self.ctx, owner)?,
            None => None,
        };
        Ok(media
            .into_iter()
            .chain(self.timer.as_mut().and_then(GlTimer::poll))
            .min())
    }
    pub fn stop_video(&mut self, owner: &super::Owner) {
        if let Some(mut r) = self.video.take() {
            r.stop(&mut self.ctx, owner)
        }
    }
    pub fn new(kms: &Kms, upload: bool, finish: bool) -> Result<Self, String> {
        Self::allocate(kms.card.clone(), kms.dimensions(), upload, finish)
    }
    fn allocate(
        card: Arc<Card>,
        (w, h): (u32, u32),
        upload: bool,
        finish: bool,
    ) -> Result<Self, String> {
        let gbm = Device::new(duplicate_card(&card)?).map_err(err)?;
        let window = gbm
            .create_surface(
                w,
                h,
                Format::Xrgb8888,
                BufferObjectFlags::SCANOUT | BufferObjectFlags::RENDERING,
            )
            .map_err(err)?;
        // The owning GBM surface and device are dropped after the EGL objects.
        let dh = GbmDisplayHandle::new(
            NonNull::new(gbm.as_raw().cast_mut().cast()).ok_or("null GBM device")?,
        )
        .into();
        let wh = GbmWindowHandle::new(
            NonNull::new(window.as_raw().cast_mut().cast()).ok_or("null GBM surface")?,
        )
        .into();
        let private = PrivateDisplay(unsafe { Display::new(dh) }.map_err(err)?);
        let display = &private.0;
        let template = ConfigTemplateBuilder::new()
            .with_alpha_size(0)
            .compatible_with_native_window(wh)
            .build();
        let config = unsafe { display.find_configs(template) }
            .map_err(err)?
            .filter(|c| c.native_visual() == Format::Xrgb8888 as u32)
            .min_by_key(GlConfig::num_samples)
            .ok_or("no XRGB8888 EGL window config")?;
        let attrs = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::Gles(None))
            .build(Some(wh));
        let context = unsafe { display.create_context(&config, &attrs) }.map_err(err)?;
        let attrs = SurfaceAttributesBuilder::<WindowSurface>::new().build(
            wh,
            w.try_into().map_err(err)?,
            h.try_into().map_err(err)?,
        );
        let drawable = unsafe { display.create_window_surface(&config, &attrs) }.map_err(err)?;
        let egl = Current(context.make_current(&drawable).map_err(err)?);
        let _ = drawable.set_swap_interval(&egl.0, SwapInterval::DontWait);
        let interface = gpu::gl::Interface::new_load_with(|s| {
            if s == "eglGetCurrentDisplay" {
                std::ptr::null()
            } else {
                display.get_proc_address(&CString::new(s).unwrap())
            }
        })
        .ok_or("invalid GBM GL interface")?;
        let mut ctx = gpu::direct_contexts::make_gl(interface, None)
            .ok_or("cannot initialize DRM GL Ganesh")?;
        let fb = gpu::gl::FramebufferInfo {
            fboid: 0,
            format: gpu::gl::Format::RGBA8.into(),
            ..Default::default()
        };
        let target = gpu::backend_render_targets::make_gl(
            (w as i32, h as i32),
            config.num_samples() as usize,
            config.stencil_size() as usize,
            fb,
        );
        let surface = gpu::surfaces::wrap_backend_render_target(
            &mut ctx,
            &target,
            SurfaceOrigin::BottomLeft,
            ColorType::RGBA8888,
            None,
            None,
        )
        .ok_or("cannot wrap DRM EGL framebuffer")?;
        let canvas = (!upload)
            .then(|| CanvasTarget::new(&mut ctx, (w, h)))
            .transpose()?;
        Ok(Self {
            video: None,
            timer: None,
            surface,
            finish,
            ctx,
            canvas,
            drawable,
            egl,
            front: None,
            pending: None,
            window,
            _display: private,
            _device: gbm,
            card,
        })
    }
    pub fn draw(&mut self, b: &Bundle, p: &super::Pointer) -> Result<Scanout, String> {
        let (mut bo, pixels) = self.swap(&b.scene, p)?;
        let fb = if let Some(fb) = bo.userdata() {
            fb.1
        } else {
            let m = bo.modifier();
            let flags = if m == Modifier::Invalid {
                FbCmd2Flags::empty()
            } else {
                FbCmd2Flags::MODIFIERS
            };
            let fb = self
                .card
                .add_planar_framebuffer(&bo, flags)
                .or_else(|e| {
                    if matches!(m, Modifier::Invalid | Modifier::Linear) {
                        self.card.add_framebuffer(&bo, 24, 32)
                    } else {
                        Err(e)
                    }
                })
                .map_err(err)?;
            bo.set_userdata(Fb(self.card.clone(), fb));
            fb
        };
        self.pending = Some(bo);
        Ok(Scanout {
            fb,
            pixels,
            fence: None,
        })
    }
    fn swap(
        &mut self,
        scene: &crate::tree::Scene,
        p: &super::Pointer,
    ) -> Result<(BufferObject<Fb>, super::Pixels), String> {
        self.surface.canvas().clear(Color::TRANSPARENT);
        let pixels = if let Some(c) = &mut self.canvas {
            c.draw(scene, p, &mut self.surface)?;
            super::Pixels::DrmTarget
        } else {
            let mut rgba = scene.rasterize()?;
            let (w, h) = (self.surface.width() as u32, self.surface.height() as u32);
            p.rgba(&mut rgba, (w, h))?;
            let info = skia_safe::ImageInfo::new(
                (w as i32, h as i32),
                ColorType::RGBA8888,
                skia_safe::AlphaType::Premul,
                None,
            );
            let image = skia_safe::images::raster_from_data(
                &info,
                skia_safe::Data::new_copy(&rgba),
                w as usize * 4,
            )
            .ok_or("invalid raster upload")?;
            self.surface.canvas().draw_image(image, (0, 0), None);
            super::Pixels::Cpu(Arc::new(rgba))
        };
        let sync = if self.finish {
            gpu::SyncCpu::Yes
        } else {
            gpu::SyncCpu::No
        };
        if let Some(timer) = &mut self.timer {
            let flushed = timer.flush(|| self.ctx.flush_surface(&mut self.surface));
            let submitted = self.ctx.submit(sync);
            flushed.map_err(err)?;
            if !submitted {
                return Err("DRM GL submit failed".into());
            }
        } else {
            self.ctx
                .flush_and_submit_surface(&mut self.surface, sync)
                .map_err(err)?;
        }
        self.drawable.swap_buffers(&self.egl.0).map_err(err)?;
        // Exactly once per successful swap. FB metadata is attached to the BO, not
        // recreated every time GBM returns the same front buffer.
        let bo = unsafe { self.window.lock_front_buffer() }.map_err(err)?;

        Ok((bo, pixels))
    }
    pub fn read(&mut self) -> Result<Arc<Vec<u8>>, String> {
        self.canvas.as_mut().ok_or("no GL frame to capture")?.read()
    }
    pub fn detached(&mut self) {
        self.pending = None;
        self.front = None;
    }
    pub fn installed(&mut self) {
        self.front = self.pending.take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires explicit GBM render node; no master, lease or modeset"]
    fn render_node_gl_buffers_match_retained_scenes() {
        let (card, node, pointer) = super::super::tests::render_node();
        for upload in [false, true] {
            let mut g = Gl::allocate(card.clone(), (64, 32), upload, false).unwrap();
            let stats = crate::session::stats::Collector::new(true, false, None);
            if !upload {
                g.timer = Some(GlTimer::new(&stats, &g._display.0));
            }
            let fixture = (!upload).then(|| {
                crate::session::video::prime::direct::Reader::check_gl(
                    &g._display.0,
                    &mut g.ctx,
                    &node,
                )
            });
            for (reads, rgb) in [[53, 79, 201], [97, 59, 17], [99, 101, 103]]
                .into_iter()
                .enumerate()
            {
                let scene = crate::tree::drm_scene(rgb, fixture.as_ref().map(|f| &f.0));
                let mut draw = scene.clone();
                if let Some((_, pose, _)) = &fixture {
                    draw.video = Some(pose.clone());
                }
                let (bo, pixels) = g.swap(&draw, &pointer).unwrap();
                super::super::tests::check_bo(&bo, &scene);
                if upload {
                    assert!(g.canvas.is_none());
                    assert_eq!(pixels.cpu().unwrap().as_slice(), scene.rasterize().unwrap());
                } else {
                    assert!(matches!(pixels, crate::session::Pixels::DrmTarget));
                    assert_eq!(g.canvas.as_ref().unwrap().reads, reads);
                    assert_eq!(*g.read().unwrap(), scene.rasterize().unwrap());
                    assert_eq!(g.canvas.as_ref().unwrap().reads, reads + 1);
                }
                g.pending = Some(bo);
                if rgb[0] == 97 {
                    // A rejected replacement can leave both the old front and
                    // pending back locked. Resume must have a drawable BO.
                    assert!(g.front.is_some());
                    g.detached();
                    assert!(g.front.is_none() && g.pending.is_none());
                } else {
                    g.installed();
                }
                while let Some(next) = g.timer.as_mut().and_then(GlTimer::poll) {
                    std::thread::sleep(next.saturating_duration_since(std::time::Instant::now()));
                }
            }
            if !upload {
                stats.check_device_timer(3);
                g.canvas.as_mut().unwrap().check_text_phase();
            }
        }
    }
}
