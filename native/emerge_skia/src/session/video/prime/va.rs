//! Startup-only VA producer: export an actual two-plane surface and check
//! sampled GPU pixels. No VA readback is used during playback.
mod abi;
mod probe;
use super::layout::{Acquired, Chroma, NV12};
#[cfg(all(feature = "wayland", feature = "vulkan"))]
use crate::vk_window::capabilities::DrmNodeId;
use abi::*;
use std::{
    fs::{File, OpenOptions},
    os::fd::AsRawFd,
    ptr,
};
use video_interop::Rect;
#[cfg(all(feature = "wayland", feature = "vulkan"))]
pub(super) fn qualify_node(
    node: DrmNodeId,
    read: impl FnOnce(Acquired) -> Result<Vec<u8>, String>,
) -> Result<u64, String> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!("/dev/dri/renderD{}", node.minor))
        .map_err(|e| e.to_string())?;
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    let m = file.metadata().map_err(|e| e.to_string())?;
    if !m.file_type().is_char_device()
        || (libc::major(m.rdev()), libc::minor(m.rdev())) != (node.major, node.minor)
    {
        return Err("wrong VA probe device".into());
    }
    Reader::open(file)
        .ok_or("cannot open VA probe device")?
        .probe(read)
}
#[cfg(feature = "opengl")]
pub(super) fn qualify_path(
    node: &std::path::Path,
    read: impl FnOnce(Acquired) -> Result<Vec<u8>, String>,
) -> Result<u64, String> {
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .open(node)
        .map_err(|e| e.to_string())?;
    Reader::open(f)
        .ok_or("cannot open VA probe device")?
        .probe(read)
}
struct Reader {
    api: Api,
    d: Display,
    _node: File,
}
struct Surface<'a>(&'a Reader, Id);
struct Bitmap<'a>(&'a Reader, Image);
struct Mapping<'a>(&'a Reader, Id, *mut u8);
fn check(op: &str, status: i32) -> Result<(), String> {
    if status == 0 {
        Ok(())
    } else {
        Err(format!("VA decoder import: {op} returned {status}"))
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        unsafe { (self.api.terminate)(self.d) };
    }
}
impl Drop for Surface<'_> {
    fn drop(&mut self) {
        unsafe { (self.0.api.destroy)(self.0.d, &mut self.1, 1) };
    }
}
impl Drop for Bitmap<'_> {
    fn drop(&mut self) {
        unsafe { (self.0.api.drop_image)(self.0.d, self.1.id) };
    }
}
impl Drop for Mapping<'_> {
    fn drop(&mut self) {
        unsafe { (self.0.api.unmap)(self.0.d, self.1) };
    }
}
impl Reader {
    fn open(node: File) -> Option<Self> {
        let api = Api::load()?;
        let d = unsafe { (api.drm)(node.as_raw_fd()) };
        if d.is_null() {
            return None;
        }
        let (mut major, mut minor) = (0, 0);
        check("initialize", unsafe {
            (api.init)(d, &mut major, &mut minor)
        })
        .ok()?;
        Some(Self {
            api,
            d,
            _node: node,
        })
    }
    fn surface(&self, w: u32, h: u32) -> Result<Surface<'_>, String> {
        let (p, n) = (ptr::null_mut(), 0);
        let mut id = 0;
        check("create surface", unsafe {
            (self.api.surfaces)(self.d, 1, w, h, &mut id, 1, p, n)
        })?;
        Ok(Surface(self, id))
    }
    fn image(&self, w: u32, h: u32, bound: usize) -> Result<Bitmap<'_>, String> {
        let mut im = Image::default();
        check("create linear image", unsafe {
            (self.api.image)(self.d, &mut Format::nv12(), w as i32, h as i32, &mut im)
        })?;
        let image = Bitmap(self, im);
        let im = &image.1;
        if im.format.fourcc != NV12
            || im.planes != 2
            || (u32::from(im.width), u32::from(im.height)) != (w, h)
            || im.size as usize > bound
            || (0..2).any(|i| {
                im.pitches[i] < w
                    || u64::from(im.offsets[i])
                        + u64::from(im.pitches[i]) * u64::from((h >> i) - 1)
                        + u64::from(w)
                        > im.size.into()
            })
        {
            return Err("invalid driver NV12 readback layout".into());
        }
        Ok(image)
    }
}
impl Bitmap<'_> {
    fn map(&self) -> Result<Mapping<'_>, String> {
        let mut p = ptr::null_mut();
        check("map image", unsafe {
            (self.0.api.map)(self.0.d, self.1.buf, &mut p)
        })?;
        let map = Mapping(self.0, self.1.buf, p.cast());
        if p.is_null() {
            return Err("empty VA image mapping".into());
        }
        Ok(map)
    }
}
