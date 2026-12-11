use super::{Worker, egl_reader::Reader};
use glutin::{
    api::egl::{config::Config, display::Display},
    context::{ContextApi, ContextAttributesBuilder},
    display::{GetDisplayExtensions, GlDisplay},
};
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
impl Worker {
    pub fn egl(display: &Display, config: &Config) -> Option<Self> {
        if ![
            "EGL_EXT_image_dma_buf_import",
            "EGL_EXT_image_dma_buf_import_modifiers",
        ]
        .iter()
        .all(|ext| display.extensions().contains(ext))
        {
            return None;
        }
        let node = display
            .device()
            .ok()?
            .drm_render_device_node_path()?
            .to_owned();
        let attrs = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::Gles(None))
            .build(None);
        let ctx = unsafe { display.create_context(config, &attrs) }.ok()?;
        let display = display.clone();
        Self::start(move |lane| {
            use glutin::context::PossiblyCurrentGlContext;
            let Ok(ctx) = ctx.make_current_surfaceless() else {
                return;
            };
            if let Ok(reader) = Reader::new(&display) {
                lane.run(&node, |pixels| reader.read(pixels));
            }
            let _ = ctx.make_not_current();
        })
    }
}
