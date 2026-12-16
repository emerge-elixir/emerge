//! Headless GPU output. Render only when a holder credit is available;
//! pending edits coalesce in the normal retained pipeline while backpressured.
#[cfg(all(feature = "bench-diagnostics", feature = "opengl"))]
mod ahead;
#[cfg(any(feature = "wayland", all(feature = "drm", feature = "opengl")))]
pub(in crate::session) mod credit_hint;
#[cfg(feature = "vulkan")]
pub(in crate::session) mod device;
pub(in crate::session) mod export;
#[cfg(feature = "opengl")]
mod gl;
#[cfg(feature = "bench-diagnostics")]
mod residency;
#[cfg(all(
    test,
    feature = "bench-diagnostics",
    feature = "wayland",
    feature = "vulkan"
))]
pub(in crate::session) mod scroll_test;
use super::*;
use rustler::Encoder;
use std::sync::atomic::AtomicUsize;

#[derive(Clone)]
struct Modifiers(Vec<u64>);
impl<'a> rustler::Decoder<'a> for Modifiers {
    fn decode(term: rustler::Term<'a>) -> rustler::NifResult<Self> {
        if !(1..=64).contains(&term.list_length()?) {
            return Err(rustler::Error::BadArg);
        }
        term.decode().map(Self)
    }
}
impl Encoder for Modifiers {
    fn encode<'a>(&self, env: rustler::Env<'a>) -> rustler::Term<'a> {
        self.0.encode(env)
    }
}
#[derive(rustler::NifMap, Clone)]
pub(super) struct Options {
    drm_node: Option<String>,
    modifiers: Modifiers,
    #[cfg(feature = "opengl")]
    force_implicit_sync: bool,
    max_in_flight: usize,
    on_backpressure: String,
}
pub(super) struct Sink {
    opts: Options,
    output: LocalPid,
    tag: String,
    size: (u32, u32),
}
struct Credit {
    count: Arc<AtomicUsize>,
    wake: Wake,
}
impl Drop for Credit {
    fn drop(&mut self) {
        self.count.fetch_sub(1, Ordering::AcqRel);
        self.wake.notify()
    }
}
struct Token(Mutex<Option<(export::Export, crate::tree::storage::Grant, Credit)>>);
#[rustler::resource_impl]
impl Resource for Token {}
#[rustler::nif(schedule = "DirtyIo")]
fn headless_prime_release_backend_token(t: ResourceArc<Token>) -> Atom {
    drop(t.0.lock().unwrap_or_else(|e| e.into_inner()).take());
    atoms::ok()
}
impl Sink {
    pub fn new(s: &Start) -> Result<Self, String> {
        let mut opts = s.headless.prime.clone();
        if let Some(pin) = &s.vulkan_drm_node {
            if s.rendering_api.kind != "vulkan" {
                return Err("PRIME renderer.device requires the Vulkan rendering API".into());
            }
            if let Some(export) = &opts.drm_node
                && export != pin
            {
                let physical = |path: &str| -> Result<std::path::PathBuf, String> {
                    use std::os::unix::fs::MetadataExt;
                    let dev = std::fs::metadata(path)
                        .map_err(|e| format!("PRIME device {path}: {e}"))?
                        .rdev();
                    std::fs::canonicalize(format!(
                        "/sys/dev/char/{}:{}/device",
                        libc::major(dev),
                        libc::minor(dev)
                    ))
                    .map_err(|e| format!("PRIME device {path}: {e}"))
                };
                if physical(export)? != physical(pin)? {
                    return Err(
                        "PRIME export and renderer devices must identify the same GPU".into(),
                    );
                }
            }
            opts.drm_node.get_or_insert_with(|| pin.clone());
        }
        if opts.max_in_flight == 0 || opts.on_backpressure != "drop_new" {
            return Err("invalid PRIME credit policy".into());
        }
        Ok(Self {
            opts,
            output: s.headless.target.ok_or("missing PRIME relay")?,
            tag: s.headless.frame_message.clone(),
            size: (s.width, s.height),
        })
    }
    pub fn run(self, owner: &Owner, ready: &Ready, mut display: Display) -> Result<(), String> {
        let quota = owner.admission.media_quota();
        let preflight = quota.reserve_reader(self.size.0 as usize * self.size.1 as usize * 4)?;
        let (mut device, selected) = Producer::new(owner, &self.opts, self.size)?;
        let bytes = device.bytes();
        drop(preflight);
        let mut first_grant = Some(quota.reserve_reader(bytes)?);
        let _ = owner.selected.set(selected);
        let (tx, rx) = bounded(1);
        let wake = Wake::Channel(tx);
        let holders = Arc::new(AtomicUsize::new(0));
        let mut painter = crate::tree::GeometryPainter::default();
        #[cfg(feature = "bench-diagnostics")]
        let mut layer = crate::tree::LayerCache::prime();
        #[cfg(feature = "bench-diagnostics")]
        let mut port = std::env::var_os("EMERGE_BENCH_PORT").map(|arm| {
            let limit = std::env::var("EMERGE_BENCH_PORT_BYTES")
                .map_or(usize::MAX, |v| v.parse().unwrap_or(0));
            let mut port = residency::Port::new(&device, self.size, limit);
            port.select_arm(arm.to_str());
            port
        });
        #[cfg(all(feature = "bench-diagnostics", feature = "opengl"))]
        let mut ahead = ahead::Ahead::default();
        let mut env = OwnedEnv::new();
        let result = tree_actor::run(owner, &wake, None, || {
            ready
                .send(Ok(wake.clone()))
                .map_err(|_| "PRIME startup cancelled")?;
            while !owner.lifecycle.stop.load(Ordering::Acquire) {
                let timer = device.poll();
                display.controls(owner, &mut env);
                let control = display
                    .report_due(owner)
                    .into_iter()
                    .chain(display.input_deadline(owner, &mut env))
                    .chain(timer)
                    .min();
                let (frame, deadline) = if holders.load(Ordering::Acquire) < self.opts.max_in_flight
                {
                    let mut p = lock(&owner.pipe)?;
                    owner.draw(&mut p)
                } else {
                    (None, None)
                };
                if let Some(frame) = frame {
                    let b = frame.value;
                    let grant = match first_grant.take() {
                        Some(g) => g,
                        None => quota.reserve_reader(bytes)?,
                    };
                    let mut times = owner.stats.draw_times();
                    let export = times.time(
                        |t| &mut t.draw,
                        || {
                            let single = self.opts.max_in_flight == 1;
                            #[cfg(feature = "bench-diagnostics")]
                            if let Some(cache) = &mut port {
                                return cache.draw(&mut device, single, &mut painter, &b.scene);
                            }
                            device.draw(single, |surface| {
                                let canvas = surface.canvas();
                                #[cfg(feature = "bench-diagnostics")]
                                if let Some(cache) = &mut layer {
                                    return painter.record_probe(canvas, &b.scene, cache);
                                }
                                painter.record(canvas, &b.scene)
                            })
                        },
                    )?;
                    owner.drawn(&b, times, false);
                    holders.fetch_add(1, Ordering::AcqRel);
                    let credit = Credit {
                        count: holders.clone(),
                        wake: wake.clone(),
                    };
                    let desc = export.descriptor.clone();
                    let sync = export.acquire.clone();
                    let token = ResourceArc::new(Token(Mutex::new(Some((export, grant, credit)))));
                    let at = Instant::now();
                    #[cfg(all(feature = "bench-diagnostics", feature = "opengl"))]
                    if self.opts.max_in_flight == 1
                        && matches!(device, Producer::Gl(_))
                        && let Some(cache) = &port
                    {
                        ahead.drawn(at, cache.cache.stats().hits, cache.can_prepare());
                    }
                    let mut reg = owner.videos.membership(&b, display.installed.as_ref());
                    env.send_and_clear(&self.output, |e| {
                        (
                            &self.tag,
                            vec![
                                ("width", self.size.0.encode(e)),
                                ("height", self.size.1.encode(e)),
                                ("sequence", b.id.serial.encode(e)),
                                ("descriptor", desc.encode(e)),
                                ("acquire_sync", sync.encode(e)),
                                ("backend_token", token.encode(e)),
                            ],
                        )
                    })
                    .map_err(|_| "PRIME relay is gone")?;
                    owner.stats.exported(bytes);
                    if let Some(r) = &mut reg {
                        owner.videos.install(r, b.scene.video.as_deref())
                    }
                    drop(reg);
                    display.install(
                        owner,
                        &mut env,
                        b,
                        Pixels::Exported,
                        Some(at..Instant::now()),
                    )?;
                    continue;
                }
                #[cfg(all(feature = "bench-diagnostics", feature = "opengl"))]
                let deadline = deadline
                    .into_iter()
                    .chain(
                        device
                            .gl_mut()
                            .and_then(|gl| ahead.idle(&holders, quota, gl, &mut first_grant)),
                    )
                    .min();
                match deadline.into_iter().chain(control).min() {
                    Some(d) => {
                        let _ = rx.recv_deadline(d);
                    }
                    None => {
                        let _ = rx.recv();
                    }
                }
            }
            Ok(())
        });
        #[cfg(feature = "bench-diagnostics")]
        if let Some(cache) = layer.take() {
            cache.report();
        }
        #[cfg(feature = "bench-diagnostics")]
        if let Some(cache) = port.take() {
            #[cfg(feature = "opengl")]
            if let Some(gl) = device.gl_mut() {
                ahead.finish(gl);
            }
            cache.report();
        }
        if device.quarantined() {
            owner
                .lifecycle
                .quarantine("unproven headless PRIME GPU completion");
        }
        result
    }
}

enum Producer {
    #[cfg(feature = "vulkan")]
    Vk(Box<device::Device>),
    #[cfg(feature = "opengl")]
    Gl(Box<gl::Producer>),
}
impl Producer {
    fn new(owner: &Owner, opts: &Options, size: (u32, u32)) -> Result<(Self, Selected), String> {
        let api = owner.api.as_str();
        let path = match opts.drm_node.as_deref() {
            Some(p) => p.to_owned(),
            None => crate::dri::automatic()?.ok_or("no accessible headless PRIME device")?,
        };
        #[cfg(feature = "vulkan")]
        if matches!(api, "auto" | "vulkan")
            && let Some((mut d, report)) = device::Device::probe(
                Some(&path),
                size,
                api == "auto",
                Some(owner.admission.media_quota()),
                |m| opts.modifiers.0.contains(&m),
            )?
        {
            d.timer = stats::gpu::VkTimer::primary(&owner.stats, &d.dev);
            return Ok((Self::Vk(Box::new(d)), Selected::Vk(report)));
        }
        #[cfg(feature = "opengl")]
        if matches!(api, "auto" | "opengl") {
            if !opts.modifiers.0.contains(&0) {
                return Err("no compatible OpenGL PRIME AB24 modifier".into());
            }
            let gl = gl::Producer::new(&owner.stats, &path, size, opts.force_implicit_sync)?;
            return Ok((Self::Gl(Box::new(gl)), Selected::Gl));
        }
        Err(format!("no available headless {api} PRIME producer"))
    }
    fn bytes(&self) -> usize {
        match self {
            #[cfg(feature = "vulkan")]
            Self::Vk(d) => d.bytes,
            #[cfg(feature = "opengl")]
            Self::Gl(d) => d.bytes,
        }
    }
    fn poll(&mut self) -> Option<Instant> {
        match self {
            #[cfg(feature = "vulkan")]
            Self::Vk(d) => d.timer.poll(),
            #[cfg(feature = "opengl")]
            Self::Gl(d) => d.gl.timer.poll(),
        }
    }
    fn draw(
        &mut self,
        single: bool,
        paint: impl FnOnce(&mut skia_safe::Surface) -> Result<(), String>,
    ) -> Result<export::Export, String> {
        match self {
            #[cfg(feature = "vulkan")]
            Self::Vk(d) => d.draw(single, paint),
            #[cfg(feature = "opengl")]
            Self::Gl(d) => d.draw(single, paint),
        }
    }
    fn quarantined(&self) -> bool {
        match self {
            #[cfg(feature = "vulkan")]
            Self::Vk(d) => d.quarantined(),
            #[cfg(feature = "opengl")]
            Self::Gl(_) => false,
        }
    }
}
