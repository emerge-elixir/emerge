//! Draw into a fresh linear GBM allocation. The EGLImage sibling is the
//! render target, not a copy of the framebuffer. No GPU objects cross threads.
use super::export::{AB24, Export};
use crate::session::egl::{
    Gl,
    image::{Images, Plane},
};
use crate::session::stats::Collector;
use gbm::{BufferObjectFlags as Flags, Format, Modifier};
use glutin::display::{GetDisplayExtensions, GlDisplay};
use skia_safe::{Color, ColorType, Surface, gpu};
use std::{
    ffi::CString,
    os::fd::{AsFd, AsRawFd, OwnedFd},
};
use video_interop::{dmabuf_allocation_size, egl::NativeFenceFunctions};
struct Texture(u32);
impl Drop for Texture {
    fn drop(&mut self) {
        unsafe { gl::DeleteTextures(1, &self.0) }
    }
}
struct Target {
    surface: Surface,
    _texture: Texture,
    memory: OwnedFd,
    offset: u64,
    pitch: u32,
    bytes: usize,
}
impl Target {
    fn new(gl: &mut Gl, images: &Images, (w, h): (u32, u32)) -> Result<Self, String> {
        let bo = gl
            .gbm()
            .create_buffer_object_with_modifiers2::<()>(
                w,
                h,
                Format::Abgr8888,
                std::iter::once(Modifier::Linear),
                Flags::RENDERING,
            )
            .map_err(|e| format!("cannot allocate linear GL PRIME target: {e}"))?;
        if bo.modifier() != Modifier::Linear || bo.plane_count() != 1 {
            return Err("GL PRIME requires a linear single-plane allocation".into());
        }
        let memory = bo.fd().map_err(|e| e.to_string())?;
        let size = dmabuf_allocation_size(memory.as_raw_fd()).map_err(|e| e.to_string())?;
        let bytes = usize::try_from(size).map_err(|_| "GL PRIME allocation too large")?;
        let offset = u64::from(bo.offset(0));
        let pitch = bo.stride_for_plane(0);
        if pitch < w * 4 || size < offset + u64::from(h - 1) * u64::from(pitch) + u64::from(w * 4) {
            return Err("short GL PRIME allocation".into());
        }
        let mut texture = Texture(0);
        let backend = images.texture(
            Plane {
                size: (w as i32, h as i32),
                format: AB24,
                internal: gl::RGBA8,
                fd: memory.as_fd(),
                offset: offset.try_into().map_err(|_| "invalid EGL plane offset")?,
                pitch: pitch.try_into().map_err(|_| "invalid EGL plane pitch")?,
                modifier: 0,
            },
            &mut texture.0,
        );
        gl.ctx.reset(None);
        let surface = gpu::surfaces::wrap_backend_texture(
            &mut gl.ctx,
            &backend?,
            gpu::SurfaceOrigin::TopLeft,
            None,
            ColorType::RGBA8888,
            None,
            None,
        )
        .ok_or("cannot wrap GL PRIME target")?;
        Ok(Self {
            surface,
            _texture: texture,
            memory,
            offset,
            pitch,
            bytes,
        })
    }
}
pub(super) struct Producer {
    first: Option<Target>,
    images: Images,
    sync: Option<NativeFenceFunctions>,
    pub gl: Gl,
    size: (u32, u32),
    pub bytes: usize,
}
impl Producer {
    pub fn new(
        stats: &Collector,
        path: &str,
        size: (u32, u32),
        force_implicit: bool,
    ) -> Result<Self, String> {
        let mut gl =
            Gl::open(path, stats)?.ok_or("no available hardware headless OpenGL PRIME renderer")?;
        let display = gl.display();
        let images = Images::new(display)?;
        let ext = display
            .extensions()
            .iter()
            .copied()
            .collect::<Vec<_>>()
            .join(" ");
        // SAFETY: all entry points belong to this current, private display.
        let functions = unsafe {
            NativeFenceFunctions::load_with(|s| display.get_proc_address(&CString::new(s).unwrap()))
        };
        let sync = functions
            .select_producer(&ext)
            .filter(|_| gl::Flush::is_loaded() && !force_implicit);
        if sync.is_none() && !gl::Finish::is_loaded() {
            return Err("cannot prove GL PRIME completion".into());
        }
        let first = Target::new(&mut gl, &images, size)?;
        let bytes = first.bytes;
        Ok(Self {
            gl,
            images,
            sync,
            first: Some(first),
            size,
            bytes,
        })
    }
    #[cfg(feature = "bench-diagnostics")]
    pub(super) fn prepare(&mut self) -> Result<(), String> {
        assert!(self.first.is_none());
        let target = Target::new(&mut self.gl, &self.images, self.size)?;
        if target.bytes != self.bytes {
            return Err("GL PRIME allocation size changed".into());
        }
        self.first = Some(target);
        Ok(())
    }
    #[cfg(feature = "bench-diagnostics")]
    pub(super) fn discard(&mut self) {
        self.first = None;
    }
    fn fence(&self) -> Result<Option<OwnedFd>, String> {
        // SAFETY: the display and context remain current through submission
        // and teardown. No implicit frame escapes without completion proof.
        unsafe {
            if let Some(sync) = &self.sync {
                let handle = sync
                    .create_export_fence(self.images.display.cast_mut())
                    .map_err(|e| format!("GL PRIME fence: {e:?}"))?;
                gl::Flush();
                let fd = sync.duplicate_fence(&handle);
                sync.destroy(handle)
                    .map_err(|_| "cannot destroy GL PRIME fence")?;
                fd.map(Some)
                    .map_err(|e| format!("GL PRIME sync-file: {e:?}"))
            } else {
                gl::Finish();
                if gl::GetError() != gl::NO_ERROR {
                    return Err("GL PRIME completion failed".into());
                }
                Ok(None)
            }
        }
    }
    pub fn draw(
        &mut self,
        single: bool,
        paint: impl FnOnce(&mut Surface) -> Result<(), String>,
    ) -> Result<Export, String> {
        let mut t = match self.first.take() {
            Some(t) => t,
            None => Target::new(&mut self.gl, &self.images, self.size)?,
        };
        if t.bytes != self.bytes {
            return Err("GL PRIME allocation size changed".into());
        }
        t.surface.canvas().clear(Color::TRANSPARENT);
        paint(&mut t.surface)?;
        let ctx = &mut self.gl.ctx;
        self.gl
            .timer
            .flush(|| ctx.flush_surface(&mut t.surface))
            .map_err(|e| format!("GL PRIME flush: {e:?}"))?;
        if !ctx.submit(gpu::SyncCpu::No) || ctx.abandoned() {
            return Err("GL PRIME submission failed".into());
        }
        let fence = self.fence()?;
        // GL retains submitted storage after the texture name is deleted;
        // the exported FD independently pins it until the last lease ends.
        Ok(Export::new(
            t.memory,
            t.bytes as u64,
            t.offset,
            t.pitch,
            0,
            fence,
            single,
        ))
    }
}
