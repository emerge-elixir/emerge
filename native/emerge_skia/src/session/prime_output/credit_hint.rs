//! A local one-credit producer cannot issue a replacement until this holder
//! retires. This hint only shortens the GPU retention deadline. It grants no
//! admission, ownership or synchronization authority. External producers and
//! cross-process transports need not supply any hint to make progress.
use std::{
    collections::HashSet,
    os::fd::OwnedFd,
    sync::{Mutex, OnceLock},
};
type Id = (u64, u64);
static LIVE: OnceLock<Mutex<HashSet<Id>>> = OnceLock::new();
fn id(fd: &OwnedFd) -> Option<Id> {
    let s = rustix::fs::fstat(fd).ok()?;
    Some((s.st_dev, s.st_ino))
}
pub(super) struct Single(Id);
impl Single {
    pub fn register(fd: &OwnedFd) -> Option<Self> {
        let key = id(fd)?;
        LIVE.get_or_init(Default::default)
            .lock()
            .unwrap()
            .insert(key)
            .then(|| Self(key))
    }
}
impl Drop for Single {
    fn drop(&mut self) {
        LIVE.get().unwrap().lock().unwrap().remove(&self.0);
    }
}
pub(in crate::session) fn single(fd: &OwnedFd) -> bool {
    LIVE.get().is_some_and(|m| {
        let ids = m.lock().unwrap();
        !ids.is_empty() && id(fd).is_some_and(|i| ids.contains(&i))
    })
}
#[cfg(test)]
#[test]
fn hint_tracks_duplicate_fds_only_while_export_is_live() {
    use rustix::fs::{MemfdFlags, memfd_create};
    let a = memfd_create(c"a", MemfdFlags::CLOEXEC).unwrap();
    let b = a.try_clone().unwrap();
    let c = memfd_create(c"c", MemfdFlags::CLOEXEC).unwrap();
    let hint = Single::register(&a).unwrap();
    assert!(Single::register(&b).is_none());
    assert!(single(&b));
    assert!(!single(&c));
    drop(hint);
    assert!(!single(&b));
}
