//! Import one DMA-BUF plane into a GL texture on the current EGL context.
use super::bindings;
use glutin::{
    api::egl::display::Display,
    display::{GetDisplayExtensions, GlDisplay},
};
use glutin_egl_sys::egl;
use skia_safe::gpu;
use std::{
    ffi::{CStr, CString, c_void},
    os::fd::{AsRawFd, BorrowedFd},
    ptr,
};
// EGL_EXT_image_dma_buf_import{,_modifiers} tokens not in glutin's bindings.
const DMA_BUF: u32 = 0x3270;
const FOURCC: i32 = 0x3271;
const FD: i32 = 0x3272;
const OFFSET: i32 = 0x3273;
const PITCH: i32 = 0x3274;
const MOD_LO: i32 = 0x3443;
const MOD_HI: i32 = 0x3444;
type BindImage = unsafe extern "system" fn(u32, *const c_void);
pub(in crate::session) struct Images {
    egl: egl::Egl,
    pub display: egl::types::EGLDisplay,
    bind: BindImage,
}
pub(in crate::session) struct Plane<'a> {
    pub size: (i32, i32),
    pub format: u32,
    pub internal: u32,
    pub fd: BorrowedFd<'a>,
    pub offset: i32,
    pub pitch: i32,
    pub modifier: u64,
}
impl Images {
    pub fn new(display: &Display) -> Result<Self, String> {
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
        Ok(Self {
            display: unsafe { egl.GetCurrentDisplay() },
            egl,
            bind: unsafe { std::mem::transmute::<*const c_void, BindImage>(bind) },
        })
    }
    pub fn texture(&self, p: Plane, id: &mut u32) -> Result<gpu::BackendTexture, String> {
        let (w, h) = p.size;
        let attrs = [
            egl::WIDTH as i32,
            w,
            egl::HEIGHT as i32,
            h,
            FOURCC,
            p.format as i32,
            FD,
            p.fd.as_raw_fd(),
            OFFSET,
            p.offset,
            PITCH,
            p.pitch,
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
                    "EGL rejected DMA-BUF plane: {:#x}",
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
                return Err(format!("cannot bind DMA-BUF plane: {err:#x}"));
            }
            Ok(gpu::backend_textures::make_gl(
                (w, h),
                gpu::Mipmapped::No,
                gpu::gl::TextureInfo {
                    target: gl::TEXTURE_2D,
                    id: *id,
                    format: p.internal,
                    protected: gpu::Protected::No,
                },
                "DMA-BUF",
            ))
        }
    }
}
