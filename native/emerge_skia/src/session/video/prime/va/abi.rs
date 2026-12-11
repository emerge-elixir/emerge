//! libva.so.2 public VAImage / VADRMPRIMESurfaceDescriptor ABI. Load it
//! only for the optional decoder reader, not when loading a Vulkan NIF.
use libloading::Library;
use std::ffi::c_void;
pub(super) type Display = *mut c_void;
pub(super) type Id = u32;
pub(super) const PRIME2: u32 = 0x40000000;
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub(super) struct Object {
    pub fd: i32,
    pub size: u32,
    pub modifier: u64,
}
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub(super) struct Layer {
    pub format: u32,
    pub count: u32,
    pub object: [u32; 4],
    pub offset: [u32; 4],
    pub pitch: [u32; 4],
}
#[derive(Default)]
#[repr(C)]
pub(super) struct Prime {
    pub fourcc: u32,
    pub w: u32,
    pub h: u32,
    pub count: u32,
    pub objects: [Object; 4],
    pub layers_count: u32,
    pub layers: [Layer; 4],
}
#[derive(Default)]
#[repr(C)]
pub(super) struct Format {
    pub fourcc: u32,
    fields: [u32; 11],
}
impl Format {
    pub fn nv12() -> Self {
        Self {
            fourcc: super::NV12,
            ..Default::default()
        }
    }
}
#[derive(Default)]
#[repr(C)]
pub(super) struct Image {
    pub id: Id,
    pub format: Format,
    pub buf: Id,
    pub width: u16,
    pub height: u16,
    pub size: u32,
    pub planes: u32,
    pub pitches: [u32; 3],
    pub offsets: [u32; 3],
    palette: i32,
    entry: i32,
    order: [u8; 4],
    reserved: [u32; 4],
}
#[repr(C)]
pub(super) union Value {
    pub _i: i32,
    pub _p: *mut c_void,
}
#[repr(C)]
pub(super) struct Attr {
    pub ty: i32,
    pub flags: u32,
    pub kind: i32,
    pub val: Value,
}
// Symbols have the lifetime of the two libraries kept in Api. No VA handle
// or function pointer is shared across the worker thread boundary.
macro_rules! api {
    ($($field:ident: $name:literal($($arg:ty),*)),* $(,)?) => {
        pub(super) struct Api {
            pub drm: unsafe extern "C" fn(i32) -> Display,
            $(pub $field: unsafe extern "C" fn(Display, $($arg),*) -> i32,)*
            _drm: Library,
            _va: Library,
        }
        impl Api {
            pub fn load() -> Option<Self> {
                unsafe {
                    let va = Library::new("libva.so.2").ok()?;
                    let drm = Library::new("libva-drm.so.2").ok()?;
                    Some(Self {
                        drm: *drm.get(b"vaGetDisplayDRM\0").ok()?,
                        $($field: *va.get(concat!($name, "\0").as_bytes()).ok()?,)*
                        _drm: drm,
                        _va: va,
                    })
                }
            }
        }
    }
}
api! {
    init: "vaInitialize"(*mut i32, *mut i32),
    terminate: "vaTerminate"(),
    surfaces: "vaCreateSurfaces"(u32, u32, u32, *mut Id, u32, *mut Attr, u32),
    destroy: "vaDestroySurfaces"(*mut Id, i32),
    image: "vaCreateImage"(*mut Format, i32, i32, *mut Image),
    drop_image: "vaDestroyImage"(Id),
    put: "vaPutImage"(Id, Id, i32, i32, u32, u32, i32, i32, u32, u32),
    map: "vaMapBuffer"(Id, *mut *mut c_void),
    unmap: "vaUnmapBuffer"(Id),
    sync: "vaSyncSurface"(Id),
    export: "vaExportSurfaceHandle"(Id, u32, u32, *mut Prime),
}
