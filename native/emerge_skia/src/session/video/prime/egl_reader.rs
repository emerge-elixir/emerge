use super::{egl::bindings, layout::Acquired};
use glutin::{api::egl::display::Display, display::GlDisplay};
use glutin_egl_sys::egl;
use std::{
    ffi::{CStr, CString, c_void},
    os::fd::AsRawFd,
    ptr,
};
use video_interop::Rect;
// EGL_EXT_image_dma_buf_import{,_modifiers} tokens not in glutin's bindings.
const DMA_BUF: u32 = 0x3270;
const FOURCC: i32 = 0x3271;
const FD: i32 = 0x3272;
const OFFSET: i32 = 0x3273;
const PITCH: i32 = 0x3274;
const MOD_LO: i32 = 0x3443;
const MOD_HI: i32 = 0x3444;
type BindImage = unsafe extern "system" fn(u32, *const c_void);
pub(super) struct Reader {
    egl: egl::Egl,
    display: egl::types::EGLDisplay,
    bind: BindImage,
}
impl Reader {
    pub fn new(display: &Display) -> Result<Self, String> {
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
    pub fn read(&self, p: Acquired) -> Result<Vec<u8>, String> {
        if let Some(uv) = p.chroma {
            let r = p.uv_crop();
            let chroma = self.plane(
                &p,
                (p.width / 2, p.height / 2),
                (uv.offset, uv.pitch),
                u32::from_le_bytes(*b"GR88"),
                &r,
            )?;
            let mut luma = self.plane(
                &p,
                (p.width, p.height),
                (p.offset, p.pitch),
                u32::from_le_bytes(*b"R8  "),
                &p.crop,
            )?;
            for (i, px) in luma.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let x = p.crop.x + i as u32 % p.crop.width;
                let y = p.crop.y + i as u32 / p.crop.width;
                let j = ((y / 2 - r.y) * r.width + x / 2 - r.x) as usize * 4;
                *px = uv.rgba(px[0], chroma[j], chroma[j + 1]);
            }
            return Ok(luma);
        }
        let mut bytes = self.plane(
            &p,
            (p.width, p.height),
            (p.offset, p.pitch),
            p.fourcc,
            &p.crop,
        )?;
        p.finish_rgb(&mut bytes, false);
        Ok(bytes)
    }
    fn plane(
        &self,
        p: &Acquired,
        (w, h): (i32, i32),
        (offset, pitch): (i32, i32),
        fourcc: u32,
        crop: &Rect,
    ) -> Result<Vec<u8>, String> {
        let len = crop.width as usize * crop.height as usize * 4;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(len)
            .map_err(|_| "cannot allocate video crop")?;
        bytes.resize(len, 0);
        let attrs = [
            egl::WIDTH as i32,
            w,
            egl::HEIGHT as i32,
            h,
            FOURCC,
            fourcc as i32,
            FD,
            p.fd.as_raw_fd(),
            OFFSET,
            offset,
            PITCH,
            pitch,
            MOD_LO,
            0,
            MOD_HI,
            0,
            egl::NONE as i32,
        ];
        // Private GLES context: no pixel pack buffer, default pack alignment 4.
        // This path never enqueues a shader reading producer storage. The only
        // access is a synchronous client-memory read of a complete framebuffer.
        unsafe {
            let image = self.egl.CreateImageKHR(
                self.display,
                egl::NO_CONTEXT,
                DMA_BUF,
                ptr::null_mut(),
                attrs.as_ptr(),
            );
            if image == egl::NO_IMAGE_KHR {
                return Err("selected EGL device rejected DMA-BUF import".into());
            }
            let (mut tex, mut fb) = (0, 0);
            gl::GenTextures(1, &mut tex);
            gl::BindTexture(gl::TEXTURE_2D, tex);
            (self.bind)(gl::TEXTURE_2D, image);
            gl::GenFramebuffers(1, &mut fb);
            gl::BindFramebuffer(gl::FRAMEBUFFER, fb);
            gl::FramebufferTexture2D(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                gl::TEXTURE_2D,
                tex,
                0,
            );
            let complete = gl::CheckFramebufferStatus(gl::FRAMEBUFFER) == gl::FRAMEBUFFER_COMPLETE
                && gl::GetError() == gl::NO_ERROR;
            if complete {
                gl::ReadPixels(
                    crop.x as i32,
                    crop.y as i32,
                    crop.width as i32,
                    crop.height as i32,
                    gl::RGBA,
                    gl::UNSIGNED_BYTE,
                    bytes.as_mut_ptr().cast(),
                );
            }
            gl::DeleteFramebuffers(1, &fb);
            gl::DeleteTextures(1, &tex);
            let destroyed = self.egl.DestroyImageKHR(self.display, image);
            let err = gl::GetError();
            if !complete || err != gl::NO_ERROR || destroyed == egl::FALSE {
                return Err("cannot read imported EGLImage".into());
            }
        }
        Ok(bytes)
    }
}
