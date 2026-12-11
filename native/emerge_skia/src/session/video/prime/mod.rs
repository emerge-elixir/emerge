//! Renderer-local DMA-BUF snapshot import.
mod layout;
mod mailboxes;
#[cfg(any(test, feature = "opengl", feature = "drm"))]
mod staged;
#[cfg(any(test, feature = "opengl", feature = "drm"))]
pub(in crate::session) use staged::Port;
#[cfg(any(feature = "opengl", feature = "drm"))]
pub(in crate::session) use staged::Worker;
#[cfg(feature = "opengl")]
pub(in crate::session) use staged::egl;
