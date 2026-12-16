//! Producers never take a device or tree lock. An activation ticket prevents
//! a slow conversion from winning after replacement, hiding or remount.
use super::*;
use crate::video_frames::{Pose, Registry};
use rustler::{Decoder, Encoder};
#[cfg(feature = "video-interop-support")]
mod borrowed;
#[cfg(all(
    target_os = "linux",
    any(feature = "opengl", feature = "vulkan"),
    any(feature = "wayland", feature = "drm")
))]
pub(in crate::session) mod prime;
use std::sync::{MutexGuard, atomic::AtomicBool};
rustler::atoms! {caller_owned,transferred,released,video_reader_busy,storage,planes,struct_tag="__struct__",descriptor="Elixir.VideoInterop.DMABuf.Descriptor"}

#[derive(Debug, PartialEq)]
pub(super) enum Refusal {
    Busy,
    Failed(String),
}
impl From<String> for Refusal {
    fn from(s: String) -> Self {
        Self::Failed(s)
    }
}
impl From<&str> for Refusal {
    fn from(s: &str) -> Self {
        Self::Failed(s.into())
    }
}
impl Encoder for Refusal {
    fn encode<'a>(&self, env: Env<'a>) -> Term<'a> {
        match self {
            Self::Busy => video_reader_busy().encode(env),
            Self::Failed(s) => s.encode(env),
        }
    }
}
#[derive(Default)]
pub(super) struct Inbox {
    #[cfg(all(
        target_os = "linux",
        any(
            all(feature = "wayland", feature = "vulkan"),
            all(feature = "opengl", any(feature = "wayland", feature = "drm"))
        )
    ))]
    direct: std::sync::OnceLock<Arc<prime::direct::Port>>,
    registry: Mutex<Registry>,
    #[cfg(all(
        target_os = "linux",
        any(feature = "opengl", feature = "vulkan"),
        any(feature = "wayland", feature = "drm"),
        any(test, all(feature = "drm", feature = "vulkan"))
    ))]
    pub prime: std::sync::OnceLock<prime::Port>,
    pub dirty: AtomicBool,
    pub installed: AtomicBool,
}
impl Inbox {
    pub fn abgr8888_modifiers(&self, formats: &[String]) -> Vec<u64> {
        #[cfg(all(
            target_os = "linux",
            any(
                all(feature = "wayland", feature = "vulkan"),
                all(feature = "opengl", any(feature = "wayland", feature = "drm"))
            )
        ))]
        if let Some(port) = self.direct.get() {
            return port.abgr8888_modifiers();
        }
        if formats.iter().any(|f| f == "ABGR8888") {
            vec![0]
        } else {
            vec![]
        }
    }
    pub fn direct_formats(&self) -> Vec<String> {
        #[cfg(all(
            target_os = "linux",
            any(
                all(feature = "wayland", feature = "vulkan"),
                all(feature = "opengl", any(feature = "wayland", feature = "drm"))
            )
        ))]
        if let Some(p) = self.direct.get() {
            return p.names();
        }
        vec![]
    }
    pub fn formats(&self) -> Vec<String> {
        #[cfg(all(
            target_os = "linux",
            any(
                all(feature = "wayland", feature = "vulkan"),
                all(feature = "opengl", any(feature = "wayland", feature = "drm"))
            )
        ))]
        if let Some(p) = self.direct.get() {
            return p.names();
        }
        #[cfg(all(
            target_os = "linux",
            any(feature = "opengl", feature = "vulkan"),
            any(feature = "wayland", feature = "drm"),
            any(test, all(feature = "drm", feature = "vulkan"))
        ))]
        if let Some(port) = self.prime.get() {
            return port.names();
        }
        vec![]
    }
    pub fn snapshot(&self) -> Arc<Pose> {
        let r = self.registry.lock().unwrap_or_else(|e| e.into_inner());
        self.dirty.store(false, Ordering::Release);
        r.snapshot()
    }
    pub fn membership(
        &self,
        b: &Bundle,
        old: Option<&Installed>,
    ) -> Option<MutexGuard<'_, Registry>> {
        if !b.scene.has_video && !old.is_some_and(|i| i.bundle.scene.has_video) {
            return None;
        }
        let r = self.registry.lock().unwrap_or_else(|e| e.into_inner());
        self.installed.store(b.scene.has_video, Ordering::Release);
        Some(r)
    }
    pub fn install(&self, r: &mut Registry, pose: Option<&Pose>) {
        r.install(pose, |_name| {
            #[cfg(all(
                target_os = "linux",
                any(
                    all(feature = "wayland", feature = "vulkan"),
                    all(feature = "opengl", any(feature = "wayland", feature = "drm"))
                )
            ))]
            if let Some(p) = self.direct.get() {
                p.retire(_name)
            }
            #[cfg(all(
                target_os = "linux",
                any(feature = "opengl", feature = "vulkan"),
                any(feature = "wayland", feature = "drm"),
                any(test, all(feature = "drm", feature = "vulkan"))
            ))]
            if let Some(p) = self.prime.get() {
                p.retire(_name)
            }
        })
    }
    pub fn hide(&self) {
        self.install(
            &mut self.registry.lock().unwrap_or_else(|e| e.into_inner()),
            None,
        );
        self.installed.store(false, Ordering::Release);
        self.dirty.store(false, Ordering::Release);
    }
}
fn target_name<'a>(s: &Session, target: &'a Binary) -> Result<&'a str, String> {
    let target = std::str::from_utf8(target.as_slice())
        .ok()
        .filter(|s| !s.is_empty() && s.len() <= u16::MAX as usize)
        .ok_or("invalid video target")?;
    if !s.running() {
        return Err("renderer is stopped".into());
    }
    Ok(target)
}
pub(super) enum Outcome {
    Published,
    #[cfg(all(
        target_os = "linux",
        any(
            all(feature = "wayland", feature = "vulkan"),
            all(feature = "opengl", any(feature = "wayland", feature = "drm"))
        )
    ))]
    Direct,
    Hidden,
    Stale,
}
impl Outcome {
    fn receipt(self) -> Atom {
        match self {
            Self::Published => transferred(),
            #[cfg(all(
                target_os = "linux",
                any(
                    all(feature = "wayland", feature = "vulkan"),
                    all(feature = "opengl", any(feature = "wayland", feature = "drm"))
                )
            ))]
            Self::Direct => transferred(),
            _ => released(),
        }
    }
}
fn publish(
    s: &Session,
    target: &str,
    ticket: u64,
    image: skia_safe::Image,
    release: impl FnOnce() -> Result<(), String>,
) -> Result<Outcome, Refusal> {
    let reg = &s.owner.videos;
    let mut r = lock(&reg.registry)?;
    if !s.running() {
        return Err("renderer is stopped".into());
    }
    release()?;
    if r.replace(target, ticket, image) {
        if !reg.dirty.swap(true, Ordering::AcqRel) {
            s.owner.actor.notify()
        }
        Ok(Outcome::Published)
    } else {
        Ok(Outcome::Stale)
    }
}
#[rustler::nif(schedule = "DirtyCpu")]
fn binary_video_frame_submit(
    s: ResourceArc<Session>,
    target: Binary,
    frame: Term,
) -> Result<Atom, (Atom, Refusal)> {
    let mut copy = None;
    let result = (|| {
        let target = target_name(&s, &target)?;
        let reg = &s.owner.videos;
        let storage = frame
            .map_get(storage())
            .map_err(|_| "missing video storage")?;
        let planes = storage
            .map_get(planes())
            .map_err(|_| "missing video planes")?;
        let (_, tail) = planes
            .list_get_cell()
            .map_err(|_| "binary video needs one plane")?;
        if !tail.is_empty_list() {
            return Err("binary video needs one plane".into());
        }
        let f = frame::Frame::decode(frame).map_err(|_| "invalid binary VideoInterop.Frame")?;
        let input = f.input()?;
        let Some(ticket) = lock(&reg.registry)?.ticket(target) else {
            return Ok(Outcome::Hidden);
        };
        let at = s.owner.stats.now();
        let image = input.into_image(s.owner.admission.media_quota())?;
        copy = at.map(|t| t.elapsed());
        publish(&s, target, ticket, image, || Ok(()))
    })();
    s.owner.stats.video(false, result.as_ref(), copy);
    result
        .map(Outcome::receipt)
        .map_err(|e| (caller_owned(), e))
}
#[rustler::nif(schedule = "DirtyIo")]
fn borrowed_video_frame_submit(
    s: ResourceArc<Session>,
    target: Binary,
    frame: Term,
) -> Result<Atom, (Atom, Refusal)> {
    #[allow(unused_mut)]
    let mut copy = None;
    let result = (|| {
        let target = target_name(&s, &target)?;
        #[cfg(not(feature = "video-interop-support"))]
        let _ = (frame, target);
        #[cfg(not(feature = "video-interop-support"))]
        return Err(
            "unsupported video frame storage; this build accepts VideoInterop.Binary only".into(),
        );
        #[cfg(feature = "video-interop-support")]
        {
            let reg = &s.owner.videos;
            let ty = frame
                .map_get(storage())
                .and_then(|s| s.map_get(struct_tag()))
                .and_then(Atom::decode)
                .map_err(|_| "missing video descriptor")?;
            if ty != descriptor() {
                return Err("expected a DMA-BUF descriptor".into());
            }
            let f = video_interop::Frame::decode(frame)
                .map_err(|_| "invalid borrowed VideoInterop.Frame")?;
            if !matches!(f.storage, video_interop::Storage::DmaBuf(_)) {
                return Err("invalid video storage".into());
            }
            let ticket = lock(&reg.registry)?.ticket(target);
            let (lease, fmt, owned) = borrowed::prepare(f)?;
            if let Some(ticket) = ticket {
                #[cfg(all(
                    target_os = "linux",
                    any(
                        all(feature = "wayland", feature = "vulkan"),
                        all(feature = "opengl", any(feature = "wayland", feature = "drm"))
                    )
                ))]
                if let Some(port) = reg.direct.get() {
                    let at = s.owner.stats.now();
                    if port.import(
                        &s.owner,
                        target,
                        ticket,
                        owned,
                        fmt,
                        borrowed::Holder::new(&lease),
                    )? {
                        copy = at.map(|t| t.elapsed());
                        return Ok(Outcome::Direct);
                    }
                    borrowed::release(frame.get_env(), lease)?;
                    return Ok(Outcome::Stale);
                }
                #[cfg(all(
                    target_os = "linux",
                    any(feature = "opengl", feature = "vulkan"),
                    any(feature = "wayland", feature = "drm"),
                    any(test, all(feature = "drm", feature = "vulkan"))
                ))]
                if let Some(port) = reg.prime.get() {
                    let at = s.owner.stats.now();
                    let Some(im) = port.import(
                        target,
                        ticket,
                        &reg.registry,
                        owned,
                        fmt,
                        s.owner.admission.media_quota(),
                    )?
                    else {
                        borrowed::release(frame.get_env(), lease)?;
                        return Ok(Outcome::Stale);
                    };
                    copy = at.map(|t| t.elapsed());
                    return publish(&s, target, ticket, im, || {
                        borrowed::release(frame.get_env(), lease)
                    });
                }
                let _ = (ticket, fmt, owned);
                return Err("DMA-BUF import unavailable on this renderer".into());
            }
            drop(owned);
            borrowed::release(frame.get_env(), lease)?;
            Ok(Outcome::Hidden)
        }
    })();
    s.owner.stats.video(true, result.as_ref(), copy);
    result
        .map(Outcome::receipt)
        .map_err(|e| (caller_owned(), e))
}
