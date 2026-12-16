//! Only file descriptors leave the drawing thread. Every holder pins one
//! immutable allocation; the next frame is never drawn into a leased image.
use std::os::fd::{AsRawFd, OwnedFd};
use video_interop::{AcquireSync, Descriptor, Layer, Modifier, Object, Plane, SyncFile};
pub(in crate::session) const AB24: u32 = u32::from_le_bytes(*b"AB24");
pub(in crate::session) struct Export {
    pub descriptor: Descriptor,
    pub acquire: AcquireSync,
    #[cfg(any(feature = "wayland", all(feature = "drm", feature = "opengl")))]
    _single: Option<super::credit_hint::Single>,
    _memory: OwnedFd,
    _fence: Option<OwnedFd>,
}
impl Export {
    #[cfg(all(feature = "bench-diagnostics", feature = "opengl"))]
    pub(super) fn fence(&self) -> Option<&OwnedFd> {
        self._fence.as_ref()
    }
    pub(super) fn new(
        memory: OwnedFd,
        size: u64,
        offset: u64,
        pitch: u32,
        modifier: u64,
        fence: Option<OwnedFd>,
        single: bool,
    ) -> Self {
        #[cfg(not(any(feature = "wayland", all(feature = "drm", feature = "opengl"))))]
        let _ = single;
        Self {
            descriptor: Descriptor {
                version: 1,
                objects: vec![Object {
                    fd: memory.as_raw_fd(),
                    size,
                    modifier: Modifier::Explicit(modifier),
                }],
                layers: vec![Layer {
                    fourcc: AB24,
                    planes: vec![Plane {
                        object_index: 0,
                        offset,
                        pitch,
                    }],
                }],
            },
            acquire: fence.as_ref().map_or(AcquireSync::Implicit, |f| {
                AcquireSync::SyncFile(SyncFile {
                    acquire_fence_fd: f.as_raw_fd(),
                })
            }),
            #[cfg(any(feature = "wayland", all(feature = "drm", feature = "opengl")))]
            _single: if single {
                super::credit_hint::Single::register(&memory)
            } else {
                None
            },
            _memory: memory,
            _fence: fence,
        }
    }
}
