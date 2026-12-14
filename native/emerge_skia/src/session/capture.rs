use super::*;
#[derive(rustler::NifMap)]
struct Capture<'a> {
    pixel_format: &'a str,
    scale: f64,
    region_x: Option<u32>,
    region_y: Option<u32>,
    region_width: Option<u32>,
    region_height: Option<u32>,
    background: &'a str,
    png_compression: &'a str,
    timeout_ms: u32,
}
pub(super) type Rect = (u32, u32, u32, u32);
#[derive(Clone, Copy, PartialEq, Eq)]
struct Region(Option<Rect>);
impl Region {
    fn bounds(self, (width, height): (u32, u32)) -> Result<Rect, String> {
        let (x, y, w, h) = self.0.unwrap_or((0, 0, width, height));
        if w == 0
            || h == 0
            || x.checked_add(w).is_none_or(|v| v > width)
            || y.checked_add(h).is_none_or(|v| v > height)
        {
            Err("invalid screenshot region".into())
        } else {
            Ok((x, y, w, h))
        }
    }
}
type Rgba = (u32, u32, Vec<u8>);
impl Capture<'_> {
    fn region(&self) -> Result<Region, String> {
        if self.scale != 1.
            || self.background != "transparent"
            || self.png_compression != "default"
            || !matches!(self.pixel_format, "rgba8888" | "rgb888")
        {
            return Err("unsupported screenshot options".into());
        }
        match (
            self.region_x,
            self.region_y,
            self.region_width,
            self.region_height,
        ) {
            (None, None, None, None) => Ok(Region(None)),
            (Some(x), Some(y), Some(w), Some(h)) => Ok(Region(Some((x, y, w, h)))),
            _ => Err("invalid screenshot region".into()),
        }
    }
}
/// Capture pins only pixels and their dimensions. Keeping a whole installed
/// bundle here would consume an unrelated command/hit slot and route epoch
/// until slow PNG encoding or device readback finishes.
pub(super) struct Snapshot {
    pixels: Pixels,
    size: (u32, u32),
    #[cfg(feature = "stage-probes")]
    stamp: (u64, u64),
}
#[cfg(all(
    target_os = "linux",
    feature = "drm",
    any(feature = "opengl", feature = "vulkan")
))]
impl Snapshot {
    pub fn with_pixels(mut self, pixels: Pixels) -> Self {
        self.pixels = pixels;
        self
    }
}
impl From<&Installed> for Snapshot {
    fn from(i: &Installed) -> Self {
        Self {
            pixels: i.pixels.clone(),
            size: i.bundle.view.size,
            #[cfg(feature = "stage-probes")]
            stamp: (i.bundle.id.serial, i.bundle.revision),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Request {
    region: Region,
    rgb: bool,
    png: bool,
}
impl Request {
    fn encode(&self, (w, h, mut rgba): Rgba) -> Result<Vec<u8>, String> {
        if self.png {
            crate::services::png(w, h, &mut rgba)
        } else if self.rgb {
            let mut rgb = vec![0; w as usize * h as usize * 3];
            frame::rgb_bytes(&rgba, &mut rgb);
            Ok(rgb)
        } else {
            Ok(rgba)
        }
    }
}
#[cfg(all(
    target_os = "linux",
    feature = "wayland",
    any(feature = "opengl", feature = "vulkan")
))]
pub(super) struct Readback {
    target: Arc<wayland::Lease>,
    deadline: Instant,
    region: Region,
    reply: Sender<Result<Rgba, String>>,
}
#[cfg(all(
    target_os = "linux",
    feature = "wayland",
    any(feature = "opengl", feature = "vulkan")
))]
impl Readback {
    pub(super) fn read(
        self,
        read: impl FnOnce(&Arc<wayland::Lease>, Rect) -> Result<Vec<u8>, String>,
    ) {
        if Instant::now() > self.deadline {
            return;
        }
        let pixels = (|| {
            let rect = self.region.bounds(self.target.size)?;
            Ok((rect.2, rect.3, read(&self.target, rect)?))
        })();
        let _ = self.reply.try_send(pixels);
    }
}
fn capture(r: &Session, opts: Request, deadline: Instant) -> Result<Vec<u8>, String> {
    let region = opts.region;
    let (pin, pinned) = bounded(1);
    loop {
        if !r.running() {
            return Err("renderer is stopped".into());
        }
        if Instant::now() >= deadline {
            return Err("screenshot timed out".into());
        }
        if r.enqueue(mailbox::Envelope::pin(pin.clone())).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    drop(pin);
    let installed = pinned.recv_deadline(deadline).map_err(|e| match e {
        crossbeam_channel::RecvTimeoutError::Disconnected => "renderer is stopped",
        crossbeam_channel::RecvTimeoutError::Timeout => "screenshot timed out",
    })??;
    #[cfg(feature = "stage-probes")]
    r.owner.probes.pause(
        probes::Stage::Pinned,
        installed.stamp.0,
        installed.stamp.1,
        &r.owner,
    );
    if !r.running() {
        return Err("renderer is stopped".into());
    }
    if Instant::now() > deadline {
        return Err("screenshot timed out".into());
    }
    #[cfg(all(
        target_os = "linux",
        feature = "wayland",
        any(feature = "opengl", feature = "vulkan")
    ))]
    if let Some(requests) = r.owner.readbacks.get() {
        let Pixels::Gpu(target) = installed.pixels else {
            return Err("no installed GPU target".into());
        };
        let (tx, rx) = bounded(1);
        requests
            .send_deadline(
                Readback {
                    target,
                    deadline,
                    region,
                    reply: tx,
                },
                deadline,
            )
            .map_err(|_| "GPU capture is unavailable or timed out")?;
        r.wake.notify();
        let pixels = rx
            .recv_deadline(deadline)
            .map_err(|_| "GPU capture is unavailable or timed out")??;
        return opts.encode(pixels);
    }
    let size = installed.size;
    let (x, y, w, h) = region.bounds(size)?;
    let mut rgba = vec![0; w as usize * h as usize * 4];
    if let Pixels::Gray(gray) = &installed.pixels {
        for (dy, row) in rgba.chunks_exact_mut(w as usize * 4).enumerate() {
            let off = (dy + y as usize) * size.0 as usize + x as usize;
            for (dst, &v) in row
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(&gray[off..off + w as usize])
            {
                *dst = [v, v, v, 255];
            }
        }
        return opts.encode((w, h, rgba));
    }
    let pixels = installed.pixels.cpu().ok_or("no installed CPU pixels")?;
    for (dy, row) in rgba.chunks_exact_mut(w as usize * 4).enumerate() {
        let off = ((dy + y as usize) * size.0 as usize + x as usize) * 4;
        row.copy_from_slice(&pixels[off..off + row.len()]);
    }
    opts.encode((w, h, rgba))
}

// A burst owns one native job per renderer, not one thread or target per
// caller. Only metadata waits here; each batch pins through the dispatcher.
// None means idle. Some(empty) still owns the worker until its last drain;
// checking for work and relinquishing ownership must be atomic.
const WAITERS: usize = 32;
#[derive(Default)]
pub(super) struct Queue(Mutex<Option<Vec<Call>>>);
struct Call {
    pid: LocalPid,
    id: u64,
    opts: Request,
    deadline: Instant,
}
impl Queue {
    fn next(&self) -> Option<Vec<Call>> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let waiting = state.as_mut()?;
        if waiting.is_empty() {
            *state = None;
            return None;
        }
        // Take all matching readers already pending, in arrival order. New
        // requests cannot join a pin that may predate their installation.
        let first = waiting[0].opts;
        Some(waiting.extract_if(.., |c| c.opts == first).collect())
    }
}

fn serve(r: ResourceArc<Session>) {
    while let Some(calls) = r.owner.captures.next() {
        // A shorter waiter must not cancel the shared read. Its BEAM timer
        // remains independent, including while a device job is in progress.
        let deadline = calls.iter().map(|c| c.deadline).max().unwrap();
        let result = capture(&r, calls[0].opts, deadline);
        OwnedEnv::new().run(|env| {
            use rustler::Encoder;
            let reply = result.map(|pixels| binary(env, &pixels)).encode(env);
            for call in calls {
                let value = if Instant::now() > call.deadline {
                    (error(), "screenshot timed out").encode(env)
                } else {
                    reply
                };
                let _ = env.send(&call.pid, (control::emerge_skia_reply(), call.id, value));
            }
        });
    }
}

#[rustler::nif(schedule = "DirtyIo")]
fn renderer_capture_nif(
    env: Env,
    r: ResourceArc<Session>,
    opts: Capture,
    png: bool,
    id: u64,
) -> NifResult<Atom> {
    let region = opts
        .region()
        .map_err(|e| rustler::Error::Term(Box::new(e)))?;
    if !r.running() {
        return Err(rustler::Error::Term(Box::new("renderer is stopping")));
    }
    if r.owner.prime {
        return Err(rustler::Error::Term(Box::new(
            "screenshot capture is not supported for headless PRIME output",
        )));
    }
    let call = Call {
        pid: env.pid(),
        id,
        deadline: Instant::now() + Duration::from_millis(opts.timeout_ms.into()),
        opts: Request {
            region,
            rgb: opts.pixel_format == "rgb888",
            png,
        },
    };
    let busy = || rustler::Error::Term(Box::new(control::busy()));
    let mut state = r.owner.captures.0.try_lock().map_err(|_| busy())?;
    if let Some(waiting) = state.as_mut() {
        if waiting.len() >= WAITERS {
            return Err(busy());
        }
        waiting.push(call);
        drop(state);
        #[cfg(feature = "stage-probes")]
        r.owner
            .probes
            .hold(env, probes::Stage::CaptureQueued, id, 0);
    } else {
        let session = r.clone();
        control::job(&control::CAPTURES, "emerge-capture", move || serve(session))?;
        *state = Some(vec![call]);
    }
    Ok(atoms::ok())
}
