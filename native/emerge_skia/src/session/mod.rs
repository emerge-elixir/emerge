//! Independent tree, drawing and publication wakes. An accepted edit is not an
//! installation: input and capture only see the bundle the backend handed off.
mod admission;
mod presentation;
#[cfg(all(target_os = "linux", feature = "video-interop-support"))]
mod prime_lease;
#[cfg(all(
    target_os = "linux",
    feature = "vulkan",
    any(feature = "wayland", feature = "drm")
))]
mod prime_output;
#[cfg(feature = "stage-probes")]
mod probes;
mod timing;
mod tree_actor;
use tree_actor::{Bundle, Completed, Cpu, Pipeline, Signal, Target};
mod capture;
mod control;
mod dispatch;
#[cfg(all(target_os = "linux", feature = "drm"))]
pub(crate) mod drm;
mod frame;
mod images;
mod mailbox;
mod scroll;
mod stats;
pub(crate) use stats::TreeStats;
mod video;
#[cfg(all(target_os = "linux", feature = "wayland"))]
mod wayland;
use crate::{
    atoms, binary, input,
    lifecycle::{Lifecycle, Status},
    lock, submitted,
    tree::Tree,
};
use crossbeam_channel::{Receiver, Sender, bounded};
use dispatch::Dispatcher;
use frame::Channels;
use rustler::{
    Atom, Binary, Env, LocalPid, Monitor, NifResult, OwnedEnv, Resource, ResourceArc, Term,
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
rustler::atoms! {skipped_font,emerge_skia_config,emerge_skia_log,emerge_skia_route_changes,emerge_skia_retire_routes,emerge_skia_routed,error,info}

#[derive(rustler::NifMap)]
struct Output {
    #[cfg(all(
        target_os = "linux",
        feature = "vulkan",
        any(feature = "wayland", feature = "drm")
    ))]
    prime: prime_output::Options,
    mode: String,
    target: Option<LocalPid>,
    frame_message: String,
    pixel_format: String,
    bw1_polarity: String,
    dither: bool,
}
#[derive(rustler::NifMap)]
struct Api {
    kind: String,
    raster_present: String,
}
#[derive(rustler::NifMap)]
struct Start {
    #[cfg(all(target_os = "linux", feature = "drm"))]
    input_log: bool,
    #[cfg(all(target_os = "linux", feature = "drm"))]
    drm_custom_cursor: bool,
    #[cfg(all(target_os = "linux", feature = "drm"))]
    drm_hotplug_interval_ms: Option<u32>,
    #[cfg(all(target_os = "linux", feature = "drm", feature = "opengl"))]
    drm_force_gpu_finish: bool,
    backend: String,
    #[cfg(all(target_os = "linux", feature = "drm"))]
    drm_card: Option<String>,
    #[cfg(all(target_os = "linux", feature = "drm"))]
    drm_output: Option<String>,
    #[cfg(all(target_os = "linux", feature = "drm"))]
    drm_mode: Option<String>,
    #[cfg(all(target_os = "linux", feature = "drm", feature = "vulkan"))]
    vulkan_drm_node: Option<String>,
    #[cfg(all(target_os = "linux", feature = "drm"))]
    drm_power: Option<DrmPower>,
    #[cfg(all(target_os = "linux", feature = "drm"))]
    drm_backlight: Option<String>,
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    title: String,
    rendering_api: Api,
    headless: Output,
    width: u32,
    height: u32,
    owner: Option<LocalPid>,
    target_fps: Option<u32>,
    stats_enabled: bool,
    renderer_stats_log: bool,
    tree_headroom_percent: u16,
    warn_and_skip: bool,
    scroll_line_pixels: f32,
}
#[derive(Clone)]
enum Pixels {
    #[cfg(all(
        target_os = "linux",
        feature = "vulkan",
        any(feature = "wayland", feature = "drm")
    ))]
    Exported,
    #[cfg(all(
        target_os = "linux",
        feature = "drm",
        any(feature = "opengl", feature = "vulkan")
    ))]
    DrmTarget,
    Cpu(Arc<Vec<u8>>),
    Gray(Arc<Vec<u8>>),
    #[cfg(all(
        target_os = "linux",
        feature = "wayland",
        any(feature = "vulkan", feature = "opengl")
    ))]
    Gpu(Arc<wayland::Lease>),
}
impl Pixels {
    fn cpu(&self) -> Option<&Arc<Vec<u8>>> {
        match self {
            Self::Cpu(p) => Some(p),
            Self::Gray(_) => None,
            #[cfg(all(
                target_os = "linux",
                feature = "vulkan",
                any(feature = "wayland", feature = "drm")
            ))]
            Self::Exported => None,
            #[cfg(all(
                target_os = "linux",
                feature = "drm",
                any(feature = "opengl", feature = "vulkan")
            ))]
            Self::DrmTarget => None,
            #[cfg(all(
                target_os = "linux",
                feature = "wayland",
                any(feature = "vulkan", feature = "opengl")
            ))]
            Self::Gpu(_) => None,
        }
    }
}
#[derive(Clone)]
struct Installed {
    bundle: Bundle,
    pixels: Pixels,
}
struct Display {
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    toplevel: Option<wayland::Toplevel>,
    installed: Option<Installed>,
    // Preserve only the relay retirement obligation while KMS has no scanout.
    #[cfg(all(target_os = "linux", feature = "drm"))]
    detached_route: Option<Arc<admission::Route>>,
    input: Dispatcher,
    next_report: Option<Instant>,
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    callback: Option<stats::Callback>,
}
impl Display {
    fn title(&self, _title: String) -> Result<(), String> {
        #[cfg(all(target_os = "linux", feature = "wayland"))]
        if let Some(top) = &self.toplevel {
            top.set_title(_title);
            return Ok(());
        }
        Err("invalid headless control".into())
    }
    fn install(
        &mut self,
        owner: &Owner,
        env: &mut OwnedEnv,
        mut bundle: Bundle,
        pixels: Pixels,
        handoff: Option<std::ops::Range<Instant>>,
    ) -> Result<(), String> {
        debug_assert!(self.installed.as_ref().is_none_or(
            |i| i.bundle.revision <= bundle.revision && i.bundle.id.serial < bundle.id.serial
        ));
        if let Some(span) = handoff {
            owner.handed_off(&bundle, &span);
            #[cfg(all(target_os = "linux", feature = "wayland"))]
            stats::Callback::handed(&mut self.callback, bundle.id, span.end, &owner.stats);
        }
        let id = bundle.id;
        let revision = bundle.revision;
        let now = Instant::now();
        let cost = now.saturating_duration_since(bundle.started);
        if owner.backend != "headless"
            && let Some(mut reg) = owner.videos.membership(&bundle, self.installed.as_ref())
        {
            owner
                .videos
                .install(&mut reg, bundle.scene.video.as_deref());
            bundle.scene.video =
                (owner.backend == "drm" && bundle.scene.has_video).then(|| reg.pinned());
        } else {
            bundle.scene.video = None;
        }
        let media_only = bundle.media_only;
        let installed = Installed { bundle, pixels };
        let old = lock(&owner.front)?.replace(installed.clone());
        let previous = self.installed.replace(installed);
        let new = &self.installed.as_ref().unwrap().bundle;
        if !media_only {
            // Publish the placed fill width before its endpoint can wake a pending change.
            new.scene.size_frame.observe(now);
            if new.endpoints.observe(now) {
                owner.admission.event.notify();
            }
            env.run(|e| {
                self.input
                    .after_draw(owner, e, new, previous.as_ref().map(|i| &i.bundle))
            });
            let predecessor = previous.as_ref().map(|i| i.bundle.route.as_ref());
            #[cfg(all(target_os = "linux", feature = "drm"))]
            let detached = self.detached_route.take();
            #[cfg(all(target_os = "linux", feature = "drm"))]
            let predecessor = predecessor.or(detached.as_deref());
            new.route.installed_after(predecessor, owner.lifecycle.id);
        }
        env.clear();
        drop(previous);
        drop(old);
        owner.submitted(id, revision, now, cost)
    }
    fn input_deadline(&mut self, owner: &Owner, env: &mut OwnedEnv) -> Option<Instant> {
        let f = &self.installed.as_ref()?.bundle;
        if !self.input.has_timer() {
            return None;
        }
        let deadline = env.run(|e| self.input.tick(owner, e, f, Instant::now()));
        env.clear();
        deadline
    }
    fn dispatch(
        &mut self,
        owner: &Owner,
        env: Env,
        event: input::InputEvent,
        at: Instant,
    ) -> Result<(), &'static str> {
        owner.stats.measure(stats::Metric::Event, || {
            self.input.dispatch(
                owner,
                env,
                self.installed.as_ref().map(|i| &i.bundle),
                event,
                at,
            )
        })
    }
}
struct BinarySink {
    output: LocalPid,
    message: String,
    channels: Channels,
}
struct Owner {
    videos: video::Inbox,
    warn_and_skip: bool,
    warnings: std::sync::atomic::AtomicU32,
    #[cfg(feature = "stage-probes")]
    probes: probes::Probes,
    lifecycle: Arc<Lifecycle>,
    admission: admission::Admission,
    scroll: scroll::Inbox,
    styles: crate::tree::interaction::styles::Inbox,
    editors: crate::tree::editor::Inbox,
    sliders: crate::tree::slider::Inbox,
    loader: (
        Sender<crate::raster_assets::Loader>,
        Receiver<crate::raster_assets::Loader>,
    ),
    configured_assets: std::sync::atomic::AtomicBool,
    capturing: std::sync::atomic::AtomicBool,
    pipe: Mutex<Pipeline>,
    actor: Signal,
    render: Signal,
    front: Mutex<Option<Installed>>,
    log: Mutex<Option<LocalPid>>,
    controls: (
        Mutex<Option<Sender<mailbox::Envelope>>>,
        Receiver<mailbox::Envelope>,
    ),
    revision: AtomicU64,
    backend: &'static str,
    line_pixels: f32,
    api: String,
    stats: stats::Collector,
    selected: std::sync::OnceLock<Selected>,
    #[cfg(all(
        target_os = "linux",
        feature = "wayland",
        any(feature = "opengl", feature = "vulkan")
    ))]
    readbacks: std::sync::OnceLock<Sender<capture::Readback>>,
}
impl Owner {
    fn opportunity(&self, open: bool) -> bool {
        #[cfg(feature = "stage-probes")]
        {
            open && self.probes.open(probes::Stage::Opportunity)
        }
        #[cfg(not(feature = "stage-probes"))]
        {
            open
        }
    }
    fn frame_error(&self, env: &mut OwnedEnv, why: String) {
        let log = self.log.lock().ok().and_then(|l| *l);
        if let Some(pid) = log {
            let backend = self.backend;
            let _ = env.send_and_clear(&pid, |_| (emerge_skia_log(), error(), backend, why));
        }
    }
}
#[derive(Default)]
enum Selected {
    #[default]
    Raster,
    #[cfg(all(
        target_os = "linux",
        any(feature = "drm", feature = "wayland"),
        feature = "opengl"
    ))]
    Gl,
    #[cfg(all(
        target_os = "linux",
        any(feature = "drm", feature = "wayland"),
        feature = "vulkan"
    ))]
    Vk(DeviceReport),
}
#[derive(Clone, rustler::NifMap)]
struct DeviceReport {
    physical_device_name: String,
    driver_name: Option<String>,
    driver_id: Option<String>,
    software: bool,
    drm_node: Option<DrmReport>,
}
#[derive(Clone, rustler::NifMap)]
struct DrmReport {
    path: String,
    match_field: String,
    major: u32,
    minor: u32,
}
impl Selected {
    fn name(&self) -> &'static str {
        match self {
            Self::Raster => "raster",
            #[cfg(all(
                target_os = "linux",
                any(feature = "drm", feature = "wayland"),
                feature = "opengl"
            ))]
            Self::Gl => "opengl",
            #[cfg(all(
                target_os = "linux",
                any(feature = "drm", feature = "wayland"),
                feature = "vulkan"
            ))]
            Self::Vk(_) => "vulkan",
        }
    }
    fn device(&self) -> Option<DeviceReport> {
        match self {
            #[cfg(all(
                target_os = "linux",
                any(feature = "drm", feature = "wayland"),
                feature = "vulkan"
            ))]
            Self::Vk(d) => Some(d.clone()),
            _ => None,
        }
    }
}
#[derive(Clone)]
enum Wake {
    Channel(Sender<()>),
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    Window(wayland::Ping),
}
impl Wake {
    fn notify(&self) {
        match self {
            Self::Channel(tx) => {
                let _ = tx.try_send(());
            }
            #[cfg(all(target_os = "linux", feature = "wayland"))]
            Self::Window(w) => w.ping(),
        }
    }
}
struct Session {
    owner: Arc<Owner>,
    wake: Wake,
}
impl Session {
    fn running(&self) -> bool {
        self.owner.lifecycle.running.load(Ordering::Acquire)
    }
    fn request_stop(&self) {
        self.owner.admission.close();
        if self.owner.lifecycle.begin_cleanup() {
            self.owner.actor.notify();
            self.owner.render.notify();
            self.wake.notify();
        }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.request_stop()
    }
}
#[rustler::resource_impl]
impl Resource for Session {
    fn down(&self, _: Env, _: LocalPid, _: Monitor) {
        self.request_stop()
    }
}
fn interval(fps: Option<u32>) -> Result<Option<Duration>, String> {
    match fps {
        Some(0) => Err("target_fps must be a positive integer or nil".into()),
        // A frame-rate ceiling rounds up. Even u32::MAX has a nonzero period.
        _ => Ok(fps.map(|value| Duration::from_nanos(1_000_000_000u64.div_ceil(value.into())))),
    }
}
fn run_binary(
    owner: &Owner,
    rx: Receiver<()>,
    sink: BinarySink,
    mut display: Display,
) -> Result<(), String> {
    let mut env = OwnedEnv::new();
    let mut claim = None;
    let wait = |deadline| match deadline {
        Some(at) => !matches!(
            rx.recv_deadline(at),
            Err(crossbeam_channel::RecvTimeoutError::Disconnected)
        ),
        None => rx.recv().is_ok(),
    };
    while !owner.lifecycle.stop.load(Ordering::Acquire) {
        display.controls(owner, &mut env);
        let deadline = display
            .report_due(owner)
            .into_iter()
            .chain(display.input_deadline(owner, &mut env))
            .min();
        {
            let mut p = lock(&owner.pipe)?;
            p.submit_open = owner.opportunity(claim.is_none());
            if p.submit_open
                && let Some(f) = p.completed.take()
            {
                #[cfg(feature = "stage-probes")]
                owner
                    .probes
                    .emit(probes::Stage::Claimed, f.id.serial, f.value.bundle.revision);
                p.submit_open = false;
                claim = Some(f);
            }
        }
        owner.render.notify();
        #[cfg(feature = "stage-probes")]
        if !owner.probes.open(probes::Stage::Claimed) {
            if !wait(deadline) {
                break;
            }
            continue;
        }
        if let Some(frame) = claim.take() {
            #[cfg(feature = "stage-probes")]
            if owner.probes.reject(frame.id, frame.value.bundle.revision) {
                let loser = lock(&owner.pipe)?.completed.retry(frame);
                drop(loser);
                continue;
            }
            let Completed { bundle, target } = frame.value;
            let (data, pixels) = match target {
                Target::Binary(b, r) => (b, r),
                #[cfg(all(target_os = "linux", feature = "wayland"))]
                _ => return Err("unexpected headless target".into()),
            };
            let (w, h) = bundle.view.size;
            // The binary has already been converted. Only the final small message
            // and installation are ordered against the receiver's next click.
            let started = Instant::now();
            let mut video = owner.videos.membership(&bundle, display.installed.as_ref());
            env.send_and_clear(&sink.output, |e| {
                sink.channels.message(e, &sink.message, w, h, data)
            })
            .map_err(|_| "headless output target is gone")?;
            if let Some(reg) = &mut video {
                owner.videos.install(reg, bundle.scene.video.as_deref());
            }
            drop(video);
            display.install(
                owner,
                &mut env,
                bundle,
                pixels,
                Some(started..Instant::now()),
            )?;
        } else if !wait(deadline) {
            break;
        }
    }
    Ok(())
}
// The layout/raster boundary uses f32 device extents. Never advertise a
// buffer whose integer stride or height differs after that conversion.
fn valid_size((w, h): (u32, u32)) -> bool {
    w != 0
        && h != 0
        && u64::from(w) * u64::from(h) <= 64 * 1024 * 1024
        && w as f32 as u32 == w
        && h as f32 as u32 == h
}
fn start(
    caller: LocalPid,
    opts: Start,
    workspace_limit: usize,
) -> Result<ResourceArc<Session>, String> {
    if opts.tree_headroom_percent > 1000 {
        return Err("tree_headroom_percent exceeds 1000".into());
    }
    if !valid_size((opts.width, opts.height)) {
        return Err("invalid raster output size".into());
    }
    if !opts.scroll_line_pixels.is_finite() || opts.scroll_line_pixels <= 0. {
        return Err("scroll_line_pixels must be finite and positive".into());
    }
    let admission = admission::Admission::new(
        opts.tree_headroom_percent,
        workspace_limit,
        (matches!(opts.backend.as_str(), "wayland" | "drm") || opts.headless.mode == "prime")
            && opts.rendering_api.kind != "raster",
    )?;
    let driver = Driver::select(&opts)?;
    // Interrupt a compositor that accepts a connection but never answers the
    // registry roundtrip. A startup deadline must not strand a worker thread.
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    let interrupt = match &driver {
        Driver::Wayland { conn, .. } => Some(wayland::startup_socket(conn)?),
        _ => None,
    };
    let headless = opts.backend == "headless";
    let limit = interval(opts.target_fps)?;
    let owner = Arc::new(Owner {
        videos: Default::default(),
        warn_and_skip: opts.warn_and_skip,
        warnings: Default::default(),
        #[cfg(feature = "stage-probes")]
        probes: Default::default(),
        lifecycle: Default::default(),
        admission,
        scroll: Default::default(),
        styles: Default::default(),
        editors: Default::default(),
        sliders: Default::default(),
        loader: bounded(1),
        configured_assets: Default::default(),
        capturing: Default::default(),
        pipe: Mutex::new(Pipeline::new(limit)),
        actor: Signal::default(),
        render: Signal::default(),
        revision: AtomicU64::new(0),
        backend: match opts.backend.as_str() {
            "drm" => "drm",
            "wayland" => "wayland",
            _ => "headless",
        },
        line_pixels: opts.scroll_line_pixels,
        api: opts.rendering_api.kind,
        stats: stats::Collector::new(
            opts.stats_enabled,
            opts.renderer_stats_log,
            headless.then_some(limit).flatten(),
        ),
        selected: Default::default(),
        #[cfg(all(
            target_os = "linux",
            feature = "wayland",
            any(feature = "opengl", feature = "vulkan")
        ))]
        readbacks: Default::default(),
        controls: {
            let (tx, rx) = bounded(32);
            (Mutex::new(Some(tx)), rx)
        },
        front: Default::default(),
        log: Mutex::new(Some(caller)),
    });
    let display = Display {
        #[cfg(all(target_os = "linux", feature = "wayland"))]
        toplevel: None,
        installed: None,
        #[cfg(all(target_os = "linux", feature = "drm"))]
        detached_route: None,
        input: Default::default(),
        next_report: Display::next_report(opts.renderer_stats_log),
        #[cfg(all(target_os = "linux", feature = "wayland"))]
        callback: None,
    };
    if headless {
        lock(&owner.pipe)?
            .clock
            .report_period(Some(limit.unwrap_or(timing::HEADLESS_PERIOD)));
        owner.geometry((opts.width, opts.height), 1.)?;
    }
    let (ready, rx) = bounded(1);
    let worker = owner.clone();
    std::thread::Builder::new()
        .name(format!("emerge-{}", opts.backend))
        .spawn(move || {
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                driver.run(&worker, &ready, display)
            }))
            .unwrap_or_else(|_| Err("renderer worker panicked".into()));
            if let Err(e) = run {
                let _ = ready.try_send(Err(e.clone()));
                worker.lifecycle.fail(e);
            }
            worker.lifecycle.request_stop();
            worker
                .front
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .take();
            worker
                .controls
                .0
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .take();
            let mut env = OwnedEnv::new();
            for c in worker.controls.1.try_iter() {
                c.stopped(&mut env);
            }
            let mut p = worker.pipe.lock().unwrap_or_else(|p| p.into_inner());
            p.commands.reset(0);
            p.completed.reset(0);
            drop(p);
            let _ = worker.loader.1.try_recv();
            worker.videos.hide();
            worker.lifecycle.complete(Ok(()));
        })
        .map_err(|e| e.to_string())?;
    let wake = rx.recv_timeout(Duration::from_secs(5)).map_err(|_| {
        owner.lifecycle.request_stop();
        #[cfg(all(target_os = "linux", feature = "wayland"))]
        if let Some(socket) = interrupt {
            let _ = socket.shutdown(std::net::Shutdown::Both);
        }
        "renderer startup did not complete"
    })??;
    let session = ResourceArc::new(Session { owner, wake });
    if let Some(pid) = opts.owner
        && session.monitor(None, &pid).is_none()
    {
        return Err("renderer owner is not alive".into());
    }
    Ok(session)
}
type Ready = Sender<Result<Wake, String>>;
enum Driver {
    #[cfg(all(
        target_os = "linux",
        feature = "vulkan",
        any(feature = "wayland", feature = "drm")
    ))]
    Prime(prime_output::Sink),
    Binary(BinarySink),
    #[cfg(all(target_os = "linux", feature = "drm"))]
    Drm(drm::Config),
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    Wayland {
        conn: wayland_client::Connection,
        title: String,
        size: (u32, u32),
        api: wayland::Requested,
    },
}
impl Driver {
    fn select(s: &Start) -> Result<Self, String> {
        if s.headless.dither
            && !(s.backend == "headless"
                && s.headless.mode == "binary"
                && s.rendering_api.kind == "raster"
                && matches!(s.headless.pixel_format.as_str(), "bw1" | "gray2"))
        {
            return Err(
                "headless dithering requires binary BW1 or Gray2 output with rendering_api :raster"
                    .into(),
            );
        }
        if s.backend == "headless" && s.headless.mode == "prime" {
            #[cfg(all(
                target_os = "linux",
                feature = "vulkan",
                any(feature = "wayland", feature = "drm")
            ))]
            if s.rendering_api.kind == "vulkan" {
                return prime_output::Sink::new(s).map(Self::Prime);
            }
            return Err(format!(
                "retained headless PRIME output requires a compiled Vulkan producer; requested {}",
                s.rendering_api.kind
            ));
        }
        if s.backend == "drm" {
            #[cfg(all(target_os = "linux", feature = "drm"))]
            {
                return drm::Config::new(s).map(Self::Drm);
            }
            #[cfg(not(all(target_os = "linux", feature = "drm")))]
            return Err(
                "DRM backend is not compiled; add :drm to config :emerge, compiled_backends: [...]"
                    .into(),
            );
        }
        if !matches!(s.rendering_api.raster_present.as_str(), "cpu" | "auto") {
            return Err("GPU presentation is not supported in this build".into());
        }
        match s.backend.as_str() {
            "headless"
                if s.headless.mode == "binary"
                    && matches!(s.rendering_api.kind.as_str(), "auto" | "raster") =>
            {
                Ok(Self::Binary(BinarySink {
                    output: s.headless.target.ok_or("missing headless target")?,
                    message: s.headless.frame_message.clone(),
                    channels: Channels::parse(
                        &s.headless.pixel_format,
                        &s.headless.bw1_polarity,
                        s.headless.dither,
                    )?,
                }))
            }
            #[cfg(all(target_os = "linux", feature = "wayland"))]
            "wayland" => Ok(Self::Wayland {
                api: wayland::Requested::parse(
                    &s.rendering_api.kind,
                    &s.rendering_api.raster_present,
                )?,
                conn: wayland_client::Connection::connect_to_env()
                    .map_err(|e| format!("Wayland: {e}"))?,
                title: s.title.clone(),
                size: (s.width, s.height),
            }),
            #[cfg(not(all(target_os = "linux", feature = "wayland")))]
            "wayland" => Err("Wayland backend is not compiled; add :wayland to config :emerge, compiled_backends: [...]".into()),
            _ => Err("unsupported output: expected binary headless raster".into()),
        }
    }
    fn run(self, owner: &Arc<Owner>, ready: &Ready, display: Display) -> Result<(), String> {
        match self {
            #[cfg(all(target_os = "linux", feature = "drm"))]
            Self::Drm(c) => drm::run(owner, ready, display, c),
            #[cfg(all(
                target_os = "linux",
                feature = "vulkan",
                any(feature = "wayland", feature = "drm")
            ))]
            Self::Prime(sink) => sink.run(owner, ready, display),
            Self::Binary(sink) => {
                let (tx, rx) = bounded(1);
                let wake = Wake::Channel(tx);
                tree_actor::run(owner, &wake, Some(Cpu::Binary(sink.channels)), || {
                    ready
                        .send(Ok(wake.clone()))
                        .map_err(|_| "startup cancelled")?;
                    run_binary(owner, rx, sink, display)
                })
            }
            #[cfg(all(target_os = "linux", feature = "wayland"))]
            Self::Wayland {
                conn,
                title,
                size,
                api,
            } => wayland::run(owner, ready, conn, title, size, api, display),
        }
    }
}
#[rustler::nif(schedule = "DirtyIo")]
fn renderer_assets_nif(
    env: Env,
    r: ResourceArc<Session>,
    opts: crate::raster_assets::Settings,
    id: u64,
) -> NifResult<Atom> {
    if !r.running() {
        return submitted(Err("renderer is stopping".into()));
    }
    if r.owner.configured_assets.swap(true, Ordering::AcqRel) {
        return submitted(Err("changing the asset root requires a new renderer".into()));
    }
    let owner = r.owner.clone();
    let pid = env.pid();
    let job = control::job(&control::ASSETS, "emerge-asset-setup", move || {
        let result = crate::raster_assets::Loader::new(opts).and_then(|loader| {
            if owner.lifecycle.stop.load(Ordering::Acquire) {
                return Err("renderer is stopping".into());
            }
            owner
                .loader
                .0
                .try_send(loader)
                .map_err(|_| "asset setup unavailable")?;
            owner.actor.notify();
            Ok(atoms::ok())
        });
        if result.is_err() {
            owner.configured_assets.store(false, Ordering::Release);
        }
        let _ =
            OwnedEnv::new().send_and_clear(&pid, |_| (control::emerge_skia_reply(), id, result));
    });
    if job.is_err() {
        r.owner.configured_assets.store(false, Ordering::Release);
    }
    job
}
#[rustler::nif]
fn content_accordion_change_nif() -> bool {
    true
}
#[rustler::nif]
fn content_label_change_nif() -> bool {
    true
}
#[rustler::nif]
fn pixel_width_change_nif() -> bool {
    true
}
#[rustler::nif]
fn exit_translations_nif() -> bool {
    true
}
#[rustler::nif]
fn animation_extensions_nif() -> u64 {
    // Bit 40: lift solid colors across regular gradient rows.
    // Bit 41: up to eight separately interpolated mixed shadow colors.
    // Bit 42: invariant file backdrop, optionally beside paint X/Y/alpha.
    // Bit 43: bounded variable-width solid paint rows.
    // Bit 44: independent paint-only peers in ordinary length pools.
    // Bit 45: finite literal pixel goal beside one finite pixel-to-fill track.
    // Bit 46: fixed pairs with a fill source and one or two literal goals.
    // Bit 47: a literal pixel loop beside one finite pixel-to-fill track.
    // Bit 48: finite and looping pixel-to-fill leaves in the same fixed pair.
    // Bit 49: a slider-imposed rail width takes precedence over regular pixel keys.
    // Bit 50: regular opacity and a change to one literal dimension.
    // Bit 51: an ordinary fill allocation can supply the disjoint size target.
    // Bit 52: px to natural main extent of one independent looping pixel child.
    // Bit 53: a natural linear endpoint blends the distribution of two ordinary fills.
    // Bit 54: finite root content endpoint above a looping fill and passive fill.
    // Bit 55: the finite/looping sibling pair can use an independently offered fill pool.
    // Bit 56: a unary natural main extent reads its fill loop at a real cross offer.
    // Bit 57: competing direct fill loops beneath one natural parent.
    // Bit 58: a finite sibling group forecasts one foreign fill loop.
    // Bit 59: a viewport fill/fill El can host a content-height accordion.
    // Bit 60: Row paint entrance and flat text-row paint dismissal.
    // Bit 61: bounded nested Row dismissal with displayed descendant styles.
    // Bit 62: fixed scale-and-turn label cards in wrapped rows.
    // Bit 63: subtree paint exits, independent of widget shape.
    u64::MAX
}
#[rustler::nif]
fn enter_translations_nif() -> bool {
    true
}
#[rustler::nif]
fn regular_materials_nif() -> bool {
    true
}
#[rustler::nif]
fn regular_pixel_sizes_nif() -> bool {
    true
}
#[rustler::nif]
fn regular_transforms_nif() -> bool {
    true
}
#[rustler::nif]
fn regular_turns_nif() -> bool {
    true
}
#[rustler::nif]
fn font_spacing_nif() -> bool {
    true
}
#[rustler::nif(name = "registered_fonts_nif")]
fn registered_fonts() -> bool {
    true
}
#[rustler::nif(name = "skips_features?")]
fn skips_features(r: ResourceArc<Session>) -> bool {
    r.owner.warn_and_skip
}
#[rustler::nif]
fn claim_feature_warnings(r: ResourceArc<Session>, mask: u32) -> u32 {
    mask & !r.owner.warnings.fetch_or(mask, Ordering::Relaxed)
}

#[rustler::nif(schedule = "DirtyIo")]
fn load_font_nif(
    env: Env,
    r: ResourceArc<Session>,
    name: &str,
    weight: u32,
    italic: bool,
    data: Binary,
) -> NifResult<Atom> {
    submitted(r.owner.admission.load_font(
        env,
        r.owner.lifecycle.id,
        name,
        weight,
        italic,
        data.as_slice(),
    ))
}
#[rustler::nif]
fn is_running(r: ResourceArc<Session>) -> bool {
    r.running()
}
#[rustler::nif]
fn renderer_status(r: ResourceArc<Session>) -> Result<Status, String> {
    r.owner.lifecycle.status()
}
#[derive(rustler::NifMap)]
#[cfg_attr(not(all(target_os = "linux", feature = "drm")), allow(dead_code))]
struct DrmPower {
    display_on: bool,
    brightness: Option<f64>,
    wake_on_touch: Atom,
}
#[cfg(all(target_os = "linux", feature = "drm"))]
impl DrmPower {
    pub fn check(&self) -> Result<(), String> {
        if self.display_on
            && self.brightness.is_none()
            && self.wake_on_touch == rustler::types::atom::nil()
        {
            Ok(())
        } else {
            Err(
                "DRM power, brightness and touch wake are not supported by the retained presenter"
                    .into(),
            )
        }
    }
}
#[derive(rustler::NifMap)]
struct Control {
    drm_power: Option<DrmPower>,
    title: Option<String>,
    input_mask: u32,
    target_fps: Option<u32>,
}
#[derive(rustler::NifMap)]
struct ConfigStatus {
    session_id: u64,
    desired_revision: u64,
    pending_revision: Option<u64>,
    applied_revision: Option<u64>,
    failed_revision: Option<u64>,
    error: Option<String>,
}
#[rustler::nif]
fn config_status(r: ResourceArc<Session>) -> ConfigStatus {
    let rev = r.owner.revision.load(Ordering::Acquire);
    ConfigStatus {
        session_id: r.owner.lifecycle.id,
        desired_revision: rev,
        pending_revision: None,
        applied_revision: (rev != 0).then_some(rev),
        failed_revision: None,
        error: None,
    }
}
#[derive(Clone, Debug, rustler::NifMap)]
struct RenderingApi {
    requested: String,
    selected: String,
}
#[derive(rustler::NifMap)]
struct Capabilities {
    binary_video: bool,
    animation_families: (u8, u64),
    gpu: bool,
    renderer_cache: bool,
    screenshot: bool,
    raster_present: Vec<String>,
    prime_video: bool,
    prime_video_formats: Vec<String>,
    direct_gpu_video_formats: Vec<String>,
}
#[derive(rustler::NifMap)]
struct RendererInfo {
    backend: String,
    rendering_api: RenderingApi,
    capabilities: Capabilities,
    vulkan_device: Option<DeviceReport>,
}
#[rustler::nif]
fn renderer_info(r: ResourceArc<Session>) -> Result<RendererInfo, String> {
    let selected = r.owner.selected.get().unwrap_or(&Selected::Raster);
    let gpu = !matches!(selected, Selected::Raster);
    let prime_video_formats = r.owner.videos.formats();
    Ok(RendererInfo {
        backend: r.owner.backend.into(),
        rendering_api: RenderingApi {
            requested: r.owner.api.clone(),
            selected: selected.name().into(),
        },
        capabilities: Capabilities {
            binary_video: true,
            animation_families: (1, 134217727), // bits 24–26: lifecycle, typography, compound material tables
            gpu,
            renderer_cache: false,
            screenshot: !(r.owner.backend == "headless" && gpu),
            raster_present: if r.owner.backend == "drm" {
                if cfg!(feature = "opengl") {
                    vec!["gpu_upload".into(), "cpu".into()]
                } else {
                    vec!["cpu".into()]
                }
            } else if gpu {
                vec![]
            } else {
                vec!["cpu".into()]
            },
            prime_video: !prime_video_formats.is_empty(),
            prime_video_formats,
            direct_gpu_video_formats: r.owner.videos.direct_formats(),
        },
        vulkan_device: selected.device(),
    })
}
