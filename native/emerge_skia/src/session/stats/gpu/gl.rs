//! EGL query names and entry points belong to the current drawing context.
use super::*;
use glutin::{api::egl::display::Display as Egl, display::GlDisplay};
use std::ffi::{CStr, CString, c_void};
const DISJOINT: u32 = 0x8fbb;
struct Gl {
    ids: [u32; SLOTS],
    gles: bool,
    begin: unsafe extern "system" fn(u32, u32),
    end: unsafe extern "system" fn(u32),
    available: unsafe extern "system" fn(u32, u32, *mut u32),
    result: unsafe extern "system" fn(u32, u32, *mut u64),
    delete: unsafe extern "system" fn(i32, *const u32),
    active: bool,
}
impl Gl {
    fn new(display: &Egl) -> Option<Self> {
        crate::session::video::prime::egl::bindings(display).ok()?;
        // GLES exposes EXT queries (including a global disjoint flag); the
        // desktop fallback needs core timer queries, not just occlusion queries.
        let string = |id| {
            let ptr = unsafe { ::gl::GetString(id) };
            if ptr.is_null() {
                return None;
            }
            Some(unsafe { CStr::from_ptr(ptr.cast()) }.to_bytes())
        };
        let version = string(::gl::VERSION)?;
        let gles = version.starts_with(b"OpenGL ES");
        if gles {
            if !string(::gl::EXTENSIONS)?
                .split(|&c| c == b' ')
                .any(|e| e == b"GL_EXT_disjoint_timer_query")
            {
                return None;
            }
        } else {
            let mut numbers = version
                .split(|c| !c.is_ascii_digit())
                .map(|n| std::str::from_utf8(n).ok()?.parse::<u32>().ok());
            if (numbers.next()??, numbers.next()??) < (3, 3) {
                return None;
            }
        }
        // SAFETY: resolve the exact core/EXT signatures only on an advertising
        // context. The caller drops this object before releasing that context.
        macro_rules! proc {
            ($name:literal,$ty:ty) => {{
                let name = if gles { concat!($name, "EXT") } else { $name };
                let ptr = display.get_proc_address(&CString::new(name).ok()?);
                if ptr.is_null() {
                    return None;
                }
                unsafe { std::mem::transmute::<*const c_void, $ty>(ptr) }
            }};
        }
        let get = proc!(
            "glGetQueryiv",
            unsafe extern "system" fn(u32, u32, *mut i32)
        );
        let mut bits = 0;
        unsafe { get(::gl::TIME_ELAPSED, ::gl::QUERY_COUNTER_BITS, &mut bits) };
        if bits <= 0 {
            return None;
        }
        let gen_ids = proc!("glGenQueries", unsafe extern "system" fn(i32, *mut u32));
        let mut q = Self {
            ids: [0; SLOTS],
            gles,
            active: false,
            begin: proc!("glBeginQuery", unsafe extern "system" fn(u32, u32)),
            end: proc!("glEndQuery", unsafe extern "system" fn(u32)),
            available: proc!(
                "glGetQueryObjectuiv",
                unsafe extern "system" fn(u32, u32, *mut u32)
            ),
            result: proc!(
                "glGetQueryObjectui64v",
                unsafe extern "system" fn(u32, u32, *mut u64)
            ),
            delete: proc!(
                "glDeleteQueries",
                unsafe extern "system" fn(i32, *const u32)
            ),
        };
        unsafe { gen_ids(SLOTS as i32, q.ids.as_mut_ptr()) };
        q.disjoint();
        (!q.ids.contains(&0)).then_some(q)
    }
}
impl Queries for Gl {
    fn begin(&mut self, i: usize) -> bool {
        unsafe { (self.begin)(::gl::TIME_ELAPSED, self.ids[i]) };
        self.active = true;
        true
    }
    fn end(&mut self, _: usize) -> bool {
        unsafe { (self.end)(::gl::TIME_ELAPSED) };
        self.active = false;
        true
    }
    fn disjoint(&self) -> bool {
        let mut value = 0;
        if self.gles {
            unsafe { ::gl::GetIntegerv(DISJOINT, &mut value) }
        }
        value != 0
    }
    fn read(&mut self, i: usize) -> Result<Option<Duration>, ()> {
        let mut ready = 0;
        unsafe { (self.available)(self.ids[i], ::gl::QUERY_RESULT_AVAILABLE, &mut ready) };
        if ready == 0 {
            return Ok(None);
        }
        let mut ns = 0;
        unsafe { (self.result)(self.ids[i], ::gl::QUERY_RESULT, &mut ns) };
        Ok(Some(Duration::from_nanos(ns)))
    }
}
impl Drop for Gl {
    fn drop(&mut self) {
        if self.active {
            self.end(0);
        }
        unsafe { (self.delete)(SLOTS as i32, self.ids.as_ptr()) }
    }
}
pub(in crate::session) struct GlTimer(Timer<Gl>);
impl GlTimer {
    pub(in crate::session) fn new(stats: &Collector, display: &Egl) -> Self {
        Self(Timer::new(stats, || Gl::new(display)))
    }
    pub(in crate::session) fn poll(&mut self) -> Option<Instant> {
        self.0.poll()
    }
    pub(in crate::session) fn flush<T>(&mut self, work: impl FnOnce() -> T) -> T {
        self.0.measure(|_| work())
    }
}
