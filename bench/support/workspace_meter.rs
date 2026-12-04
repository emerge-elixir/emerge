//! Disposable Linux/glibc NIF probe; NOT linked by any Cargo target. Bracket
//! `Capacity::provision` on its writer thread. Measure only Rust's System
//! allocator, not RSS, and keep the original calloc, realloc and alignment.
#[cfg(not(all(target_os = "linux", target_env = "gnu", target_pointer_width = "64")))]
compile_error!("the workspace meter requires 64-bit Linux/glibc");

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ffi::c_void;

unsafe extern "C" {
    fn malloc_usable_size(p: *mut c_void) -> usize;
}

#[derive(Clone, Copy, Debug, Default)]
struct Bytes {
    requested: i64,
    usable: i64,
    peak_usable: i64,
}
thread_local! { static LIVE: Cell<Option<Bytes>> = const { Cell::new(None) }; }

struct Meter;
#[global_allocator]
static ALLOC: Meter = Meter;

fn account(old: (usize, usize), new: (usize, usize)) {
    LIVE.with(|state| {
        if let Some(mut b) = state.get() {
            b.requested += new.0 as i64 - old.0 as i64;
            b.usable += new.1 as i64 - old.1 as i64;
            b.peak_usable = b.peak_usable.max(b.usable);
            state.set(Some(b));
        }
    });
}
// All non-null pointers here are still live and came from glibc via System.
unsafe fn usable(p: *mut u8) -> usize {
    unsafe { malloc_usable_size(p.cast()) }
}
unsafe fn added(p: *mut u8, size: usize) -> *mut u8 {
    if !p.is_null() && LIVE.get().is_some() {
        account((0, 0), (size, unsafe { usable(p) }));
    }
    p
}
unsafe impl GlobalAlloc for Meter {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe { added(System.alloc(l), l.size()) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        unsafe { added(System.alloc_zeroed(l), l.size()) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if LIVE.get().is_some() {
            account((l.size(), unsafe { usable(p) }), (0, 0));
        }
        unsafe { System.dealloc(p, l) };
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let old = LIVE.get().map(|_| (l.size(), unsafe { usable(p) }));
        let q = unsafe { System.realloc(p, l, n) };
        if let Some(old) = old
            && !q.is_null()
        {
            account(old, (n, unsafe { usable(q) }));
        }
        q
    }
}

#[must_use]
pub(crate) struct Probe;
impl Drop for Probe {
    fn drop(&mut self) {
        LIVE.set(None);
    }
}
pub(crate) fn start() -> Probe {
    assert!(LIVE.replace(Some(Bytes::default())).is_none());
    Probe
}
// Cumulative net bytes, including allocations replaced/freed by a later call.
// A moving realloc may have additional internal overlap not visible to Rust.
pub(crate) fn mark(stage: &str) {
    let Some(b) = LIVE.take() else { return };
    eprintln!("workspace {stage}: {b:?}");
    LIVE.set(Some(b));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_live_capacity_not_allocation_traffic() {
        let _probe = start();
        let mut v = Vec::<u32>::with_capacity(257);
        v.resize(257, 3);
        v.reserve_exact(1);
        std::hint::black_box(&v);
        let b = LIVE.get().unwrap();
        assert_eq!(b.requested, (4 * v.capacity()) as i64);
        assert!(b.usable >= b.requested);
        drop(v);
        let b = LIVE.get().unwrap();
        assert_eq!((b.requested, b.usable), (0, 0));
        assert!(b.peak_usable >= 4 * 258);
        mark("after drop");
    }
}
