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
