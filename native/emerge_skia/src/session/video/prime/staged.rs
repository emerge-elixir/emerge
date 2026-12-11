//! Synchronous, renderer-local DMA-BUF ingestion. Only an owned, funded crop
//! crosses into the scene registry. Pending reads are coalesced per installed feed.
use crate::{session::frame::input::bitmap, tree::storage::Quota};
use crossbeam_channel::{Sender, bounded};
use skia_safe::Image;
#[cfg(any(feature = "opengl", feature = "drm"))]
use std::path::Path;
use std::thread::JoinHandle;
use video_interop::{Format, OwnedFrame};
#[cfg(feature = "opengl")]
#[path = "egl.rs"]
pub(in crate::session) mod egl;
#[cfg(feature = "opengl")]
#[path = "egl_reader.rs"]
mod egl_reader;
use super::{layout, mailboxes};
use crate::session::video::Refusal;
use crate::video_frames::Registry;
use mailboxes::Mailboxes;
use mailboxes::Skip as _;
use std::sync::{Arc, Mutex};
#[cfg(any(feature = "opengl", feature = "drm"))]
#[path = "probe.rs"]
mod probe;
#[cfg(all(feature = "drm", feature = "vulkan"))]
#[path = "vulkan.rs"]
mod vulkan;
use layout::{Acquired, Input};
type Reply = Result<Vec<u8>, String>;
struct Job {
    pixels: Acquired,
    reply: Sender<Result<Option<Vec<u8>>, String>>,
}
impl mailboxes::Skip for Job {
    fn skip(self) {
        let _ = self.reply.send(Ok(None));
    }
}
#[derive(Clone)]
pub(in crate::session) struct Port {
    mail: Arc<Mailboxes<Job>>,
    formats: Vec<u32>,
}
impl Port {
    pub fn names(&self) -> Vec<String> {
        self.formats
            .iter()
            .map(|f| layout::name(*f).into())
            .collect()
    }
    pub fn retire(&self, name: &str) {
        self.mail.retire(name)
    }
    fn enqueue(
        &self,
        registry: &Mutex<Registry>,
        target: &str,
        ticket: u64,
        job: Job,
    ) -> Result<(), Refusal> {
        let mut r = registry.lock().unwrap();
        if let Some(name) = r.claim_ready(target, ticket) {
            self.mail.submit(name.clone(), job)?;
        } else {
            job.skip();
        }
        Ok(())
    }
    pub fn import(
        &self,
        target: &str,
        ticket: u64,
        registry: &Mutex<Registry>,
        frame: OwnedFrame,
        format: Option<Format>,
        quota: &Quota,
    ) -> Result<Option<Image>, Refusal> {
        let pixels = Input::new(frame, format)?;
        if !self.formats.contains(&pixels.fourcc) {
            return Err("unsupported DMA-BUF format for this session".into());
        }
        let reserve = |n| {
            quota.reserve_reader(n).map_err(|e| {
                if e == crate::tree::storage::BUSY {
                    Refusal::Busy
                } else {
                    e.into()
                }
            })
        };
        let crop = pixels.crop.clone();
        let _source = reserve(pixels.source_size)?;
        let _scratch = if pixels.chroma.is_some() {
            let r = pixels.uv_crop();
            Some(reserve(r.width as usize * r.height as usize * 4)?)
        } else {
            None
        };
        let grant = reserve(pixels.len.checked_add(256).ok_or("video is too large")?)?;
        let (reply, rx) = bounded(1);
        // Wait on the submitting dirty I/O scheduler, never on the shared import worker.
        let pixels = pixels.acquire()?;
        self.enqueue(registry, target, ticket, Job { pixels, reply })?;
        let bytes = rx.recv().map_err(|_| "DMA-BUF reader stopped")??;
        bytes
            .map(|bytes| bitmap(crop.width, crop.height, bytes, grant))
            .transpose()
            .map_err(Into::into)
    }
}
/// Dropped *before* the presenter releases its native display/window/device.
/// Stop accepting work, finish any current client-memory read, then join.
pub(in crate::session) struct Worker {
    pub port: Port,
    thread: Option<JoinHandle<()>>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.port.mail.close();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
struct Lane {
    mail: Arc<Mailboxes<Job>>,
    ready: Sender<Vec<u32>>,
}
impl Drop for Lane {
    fn drop(&mut self) {
        self.mail.close()
    }
}
impl Lane {
    #[cfg(any(feature = "opengl", feature = "drm"))]
    fn run(self, node: &Path, read: impl Fn(Acquired) -> Reply) {
        let formats = probe::probe(node, &read);
        self.serve(formats, read)
    }
    fn serve(self, formats: Vec<u32>, read: impl Fn(Acquired) -> Reply) {
        if formats.is_empty() || self.ready.send(formats).is_err() {
            return;
        }
        while let Some(Job { pixels, reply }) = self.mail.next() {
            let _ = reply.send(read(pixels).map(Some));
        }
    }
}
impl Worker {
    fn start(run: impl FnOnce(Lane) + Send + 'static) -> Option<Self> {
        let mail = Arc::new(Mailboxes::default());
        let thread_mail = mail.clone();
        let (ready, start) = bounded(1);
        let thread = std::thread::Builder::new()
            .name("emerge-video-import".into())
            .spawn(move || {
                run(Lane {
                    mail: thread_mail,
                    ready,
                })
            })
            .ok()?;
        let mut worker = Self {
            port: Port {
                mail,
                formats: vec![],
            },
            thread: Some(thread),
        };
        worker.port.formats = start.recv().ok()?;
        Some(worker)
    }
}
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
