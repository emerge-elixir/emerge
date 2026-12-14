pub(super) mod image;
use glutin::{api::egl::display::Display, display::GlDisplay};
use std::{ffi::CString, sync::OnceLock};
pub(in crate::session) fn bindings(display: &Display) -> Result<(), String> {
    // gl crate entry points are process-global. Pin their provider and never
    // write them again, even if a DRM and a Wayland session start together.
    static GL: OnceLock<Result<libloading::Library, String>> = OnceLock::new();
    GL.get_or_init(|| {
        let lib = unsafe { libloading::Library::new("libEGL.so.1") }.map_err(|e| e.to_string())?;
        gl::load_with(|s| display.get_proc_address(&CString::new(s).unwrap()));
        Ok(lib)
    })
    .as_ref()
    .map(|_| ())
    .map_err(Clone::clone)
}

use crate::session::stats::{Collector, gpu::GlTimer};
use gbm::{AsRaw, Device};
use glutin::{
    api::egl::context::PossiblyCurrentContext,
    config::{ConfigTemplateBuilder, GlConfig},
    context::{ContextApi, ContextAttributesBuilder, PossiblyCurrentGlContext},
};
use raw_window_handle::GbmDisplayHandle;
use skia_safe::gpu;
use std::{
    fs::{File, OpenOptions},
    os::unix::fs::{FileTypeExt, MetadataExt},
    ptr::NonNull,
};

// Each headless renderer owns its GBM display. Retire Ganesh and the current
// context before terminating EGL; never let EGL cache a freed GBM pointer.
struct Private(Display);
impl Drop for Private {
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
    pub timer: GlTimer,
    pub ctx: gpu::DirectContext,
    _current: Current,
    _display: Private,
    _gbm: Device<File>,
}
fn err(e: impl std::fmt::Display) -> String {
    format!("headless OpenGL: {e}")
}
impl Gl {
    pub fn display(&self) -> &Display {
        &self._display.0
    }
    pub fn gbm(&self) -> &Device<File> {
        &self._gbm
    }
    pub fn open(path: &str, stats: &Collector) -> Result<Option<Self>, String> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|e| format!("failed to open headless OpenGL DRM node {path}: {e}"))?;
        let metadata = file.metadata().map_err(err)?;
        if !metadata.file_type().is_char_device() || libc::major(metadata.rdev()) != 226 {
            return Err(format!("not a DRM device: {path}"));
        }
        let gbm = Device::new(file).map_err(err)?;
        let handle = GbmDisplayHandle::new(
            NonNull::new(gbm.as_raw().cast_mut().cast()).ok_or("null GBM device")?,
        );
        // SAFETY: private GBM device outlives this display and its context.
        let display = match unsafe { Display::new(handle.into()) } {
            Ok(d) => Private(d),
            Err(e)
                if e.not_supported()
                    || matches!(e.error_kind(), glutin::error::ErrorKind::NotFound) =>
            {
                return Ok(None);
            }
            Err(e) => return Err(err(e)),
        };
        let d = &display.0;
        let template = ConfigTemplateBuilder::new().with_alpha_size(8).build();
        let Some(config) = unsafe { d.find_configs(template) }
            .map_err(err)?
            .min_by_key(GlConfig::num_samples)
        else {
            return Ok(None);
        };
        let attrs = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::Gles(None))
            .build(None);
        let current = Current(
            unsafe { d.create_context(&config, &attrs) }
                .map_err(err)?
                .make_current_surfaceless()
                .map_err(err)?,
        );
        bindings(d)?;
        let p = unsafe { gl::GetString(gl::RENDERER) };
        if p.is_null() {
            return Err(err("missing renderer identity"));
        }
        let name = unsafe { std::ffi::CStr::from_ptr(p.cast()) }
            .to_string_lossy()
            .to_ascii_lowercase();
        if [
            "llvmpipe",
            "softpipe",
            "swrast",
            "swiftshader",
            "software rasterizer",
        ]
        .iter()
        .any(|s| name.contains(s))
            || d.device()
                .map_err(err)?
                .extensions()
                .contains("EGL_MESA_device_software")
        {
            return Ok(None);
        }
        let device = d.device().map_err(err)?;
        if ![
            device.drm_render_device_node_path(),
            device.drm_device_node_path(),
        ]
        .into_iter()
        .flatten()
        .any(|node| node.metadata().is_ok_and(|m| m.rdev() == metadata.rdev()))
        {
            return Err(format!(
                "EGL device does not identify requested DRM node {path}"
            ));
        }
        let interface = gpu::gl::Interface::new_load_with(|s| {
            if s == "eglGetCurrentDisplay" {
                std::ptr::null()
            } else {
                d.get_proc_address(&CString::new(s).unwrap())
            }
        })
        .ok_or("invalid headless GL interface")?;
        let ctx = gpu::direct_contexts::make_gl(interface, None)
            .ok_or("cannot initialize headless OpenGL Ganesh")?;
        Ok(Some(Self {
            timer: GlTimer::new(stats, d),
            ctx,
            _current: current,
            _display: display,
            _gbm: gbm,
        }))
    }
}
