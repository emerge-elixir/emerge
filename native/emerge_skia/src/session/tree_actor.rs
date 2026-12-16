//! Layout publishes only owned draw and hit data. The presentation gate never
//! prevents a coherent layout turn; an unclaimed drawing may be replaced.
use super::{presentation::*, *};
use crate::tree::Scene;
use std::thread;

#[derive(Clone)]
pub(super) struct Signal(Sender<()>, Receiver<()>);
impl Default for Signal {
    fn default() -> Self {
        let (tx, rx) = bounded(1);
        Self(tx, rx)
    }
}
impl Signal {
    pub fn notify(&self) {
        let _ = self.0.try_send(());
    }
    pub(super) fn wait(&self, deadline: Option<Instant>) {
        match deadline {
            Some(at) => {
                let _ = self.1.recv_deadline(at);
            }
            None => {
                let _ = self.1.recv();
            }
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct View {
    pub size: (u32, u32),
    pub scale: f32,
    pub generation: u64,
}
#[derive(Clone)]
pub(super) struct Bundle {
    pub media_only: bool,
    pub scene: Scene,
    pub slider_receipt_window: Duration,
    pub id: Id,
    pub revision: u64,
    pub started: Instant,
    // Stats-only provenance of this sealed scene, never consulted by the selector.
    pub accepted: Option<Instant>,
    pub queued: Option<Instant>,
    pub sample: Option<timing::Tick>,
    pub endpoints: crate::tree::Endpoints,
    pub route: Arc<admission::Route>,
    pub view: View,
}
pub(super) struct Completed {
    pub bundle: Bundle,
    pub target: Target,
}
pub(super) enum Target {
    Binary(rustler::OwnedBinary, Pixels),
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    Shm(Arc<smithay_client_toolkit::shm::slot::Buffer>, Arc<Vec<u8>>),
    #[cfg(all(
        target_os = "linux",
        feature = "wayland",
        any(feature = "vulkan", feature = "opengl")
    ))]
    Gpu(Arc<wayland::Lease>),
}
pub(super) struct Pipeline {
    pub view: Option<View>,
    generation: u64,
    pub commands: Latest<Bundle>,
    pub completed: Latest<Completed>,
    pub cadence: Cadence,
    pub clock: timing::Clock,
    pub submit_open: bool,
    video_in_flight: bool,
    last_drawn: u64,
    installed_serial: u64,
}
impl Pipeline {
    pub fn new(interval: Option<Duration>) -> Self {
        Self {
            view: None,
            generation: 0,
            commands: Latest::new(),
            completed: Latest::new(),
            cadence: Cadence::new(interval),
            clock: Default::default(),
            submit_open: true,
            video_in_flight: false,
            last_drawn: 0,
            installed_serial: 0,
        }
    }
    fn next_draw(&mut self, now: Instant) -> (Option<Frame<Bundle>>, Option<Instant>) {
        if self.submit_open && self.completed.pending() {
            return (None, None);
        }
        if self.commands.pending()
            && let Some(t) = self.cadence.due(now)
        {
            if t > now {
                return (None, Some(t));
            }
            self.cadence.start(now);
            let frame = self.commands.take().unwrap();
            self.last_drawn = frame.id.serial;
            return (Some(frame), None);
        }
        (None, None)
    }
}
pub(super) struct Compute {
    pub tree: Tree,
    pub assets: Option<images::Assets>,
    pub request: bool,
    pub route: Arc<admission::Route>,
    pub revision: u64,
}
impl Compute {
    pub fn new(signal: &Signal) -> Self {
        Self {
            tree: Tree::for_session(0),
            assets: None,
            request: false,
            route: admission::Route::initial(signal),
            revision: 0,
        }
    }
    fn drive_images(&mut self, signal: &Signal) -> Result<bool, String> {
        self.assets
            .as_mut()
            .map_or(Ok(false), |a| a.drive(&mut self.tree, signal))
    }
}
impl Owner {
    pub(super) fn draw(&self, p: &mut Pipeline) -> (Option<Frame<Bundle>>, Option<Instant>) {
        #[cfg(feature = "stage-probes")]
        if !self.probes.open(probes::Stage::Commands) {
            return (None, None);
        }
        if p.video_in_flight {
            return (None, None);
        }
        let (mut f, deadline) = p.next_draw(Instant::now());
        if let Some(f) = &mut f
            && (f.value.scene.has_video || self.videos.installed.load(Ordering::Acquire))
        {
            p.video_in_flight = true;
            if f.value.scene.has_video {
                f.value.scene.video = Some(self.videos.snapshot());
            }
        }
        (f, deadline)
    }
    pub(super) fn reused_pixels(
        &self,
        frame: &Frame<Bundle>,
        gray: bool,
    ) -> Result<Option<Arc<Vec<u8>>>, String> {
        let installed = lock(&self.front)?.clone();
        Ok(installed
            .filter(|i| {
                i.bundle.view.generation == frame.id.generation
                    && i.bundle.scene.same_drawing(&frame.value.scene)
            })
            .and_then(|i| match (gray, i.pixels) {
                (true, Pixels::Gray(p)) | (false, Pixels::Cpu(p)) => Some(p),
                _ => None,
            }))
    }
    pub(super) fn completed(&self, frame: Frame<Completed>) -> Result<(), String> {
        #[cfg(feature = "stage-probes")]
        let stamp = (frame.id.serial, frame.value.bundle.revision);
        let old = lock(&self.pipe)?.completed.offer(frame);
        drop(old);
        #[cfg(feature = "stage-probes")]
        self.probes.emit(probes::Stage::Ready, stamp.0, stamp.1);
        self.actor.notify();
        Ok(())
    }
    pub(super) fn geometry(&self, size: (u32, u32), scale: f32) -> Result<(), String> {
        self.set_view(Some((size, scale)))
    }
    #[cfg(all(target_os = "linux", any(feature = "wayland", feature = "drm")))]
    pub(super) fn invalidate_view(&self) -> Result<(), String> {
        self.set_view(None)
    }
    fn set_view(&self, view: Option<((u32, u32), f32)>) -> Result<(), String> {
        let mut pipe = lock(&self.pipe)?;
        pipe.video_in_flight = false;
        pipe.generation += 1;
        let generation = pipe.generation;
        self.admission.geometry(view);
        pipe.view = view.map(|(size, scale)| View {
            size,
            scale,
            generation,
        });
        let old = (
            pipe.commands.reset(generation),
            pipe.completed.reset(generation),
        );
        pipe.clock.reset(generation);
        pipe.commands.advance(2);
        pipe.cadence.advance(false);
        drop(pipe);
        drop(old);
        self.actor.notify();
        self.render.notify();
        Ok(())
    }
    pub(super) fn submitted(
        &self,
        id: Id,
        _revision: u64,
        at: Instant,
        cost: Duration,
    ) -> Result<(), String> {
        let retired = {
            let mut p = lock(&self.pipe)?;
            if p.generation == id.generation {
                p.installed_serial = id.serial;
                p.clock.progress(at, Some(cost));
                let opportunity = p.clock.opportunity();
                (
                    p.commands.advance(opportunity + 1),
                    p.completed.advance(opportunity),
                )
            } else {
                (None, None)
            }
        };
        drop(retired);
        #[cfg(feature = "stage-probes")]
        self.probes
            .emit(probes::Stage::Installed, id.serial, _revision);
        self.return_draw_credit(id)
    }
    fn return_draw_credit(&self, id: Id) -> Result<(), String> {
        {
            let mut p = lock(&self.pipe)?;
            if p.generation == id.generation {
                if p.last_drawn == id.serial {
                    p.video_in_flight = false;
                }
                let successor = p.last_drawn > id.serial;
                p.cadence.advance(successor);
            }
        }
        self.actor.notify();
        self.render.notify();
        Ok(())
    }
}
fn run_tree(owner: &Owner, wake: &Wake) -> Result<(), String> {
    let mut env = OwnedEnv::new();
    let mut generation = 0;
    let mut serial = 0;
    let mut c = Compute::new(&owner.admission.event);
    let mut sample = None;
    let mut deadline = None;
    let mut needs_pack = false;
    let mut visual_gate = 0;
    let mut visual_sample = false;
    let mut accepted = None;
    let mut scroll = Default::default();
    while !owner.lifecycle.stop.load(Ordering::Acquire) {
        owner.actor.wait(deadline.take());
        if owner.lifecycle.stop.load(Ordering::Acquire) {
            break;
        }
        let turn = owner.stats.now();
        let mut installed_publication = false;
        for edit in owner.admission.prefix() {
            env.run(|env| owner.admission.credit(env, owner.lifecycle.id));
            if let Some(at) = edit.at {
                owner.stats.edit(at, edit.times);
                accepted.get_or_insert(at);
            }
            owner.stats.measure(stats::Metric::Patch, || {
                edit.declaration
                    .install_with_display(&mut c.tree, Instant::now(), |k| {
                        owner
                            .front
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .as_ref()?
                            .bundle
                            .scene
                            .exit_frame
                            .width(k)
                    })
            });
            installed_publication = true;
            c.route = edit.route;
            c.revision = edit.revision;
            c.request = true;
        }
        if installed_publication {
            owner.admission.collected();
        }
        // A controller echo can only be accepted after dispatch posted the
        // corresponding input. Take the inbox after the accepted prefix.
        c.request |= owner.styles.collect(&mut c.tree, installed_publication);
        c.request |= owner.editors.collect(&mut c.tree);
        c.request |= owner.sliders.collect(&mut c.tree);
        c.request |= owner.scroll.collect(&mut c.tree, &mut scroll);
        if let Ok(setup) = owner.loader.1.try_recv() {
            setup.apply(owner, &mut c);
        }
        let started = Instant::now();
        let active = c.tree.motion_active();
        let (view, tick, wake_at, period, slider_receipt_window, installed) = {
            let mut p = lock(&owner.pipe)?;
            let due = p.cadence.due(started);
            let view = p.view;
            let (tick, wake_at) = p.clock.poll(view.is_some() && active, started, due);
            (
                view,
                tick,
                wake_at,
                p.clock.period(),
                p.clock.slider_receipt_window(),
                p.installed_serial,
            )
        };
        deadline = wake_at;
        if let Some(t) = tick {
            sample = Some(t);
            c.tree.sample_motion(t.sample_at);
            c.request = true;
        }
        c.request |= c.drive_images(&owner.actor)?;
        let (changed, next) = c.tree.sample_indicators(started);
        c.request |= changed;
        deadline = deadline.into_iter().chain(next).min();
        let Some(view) = view else { continue };
        if generation != view.generation {
            generation = view.generation;
            visual_gate = 0;
            // DRM and binary headless have no drawable until the first accepted edit.
            c.request |= owner.backend == "wayland" || serial != 0;
        }
        if !visual_sample && visual_gate <= installed {
            let (changed, next) = c.tree.sample_scroll(started, period);
            c.request |= changed;
            visual_sample = changed;
            if !changed {
                deadline = deadline.into_iter().chain(next).min();
            }
        }
        c.tree.reclaim_frames();
        if std::mem::take(&mut c.request) {
            #[cfg(feature = "stage-probes")]
            owner
                .probes
                .pause(probes::Stage::Layout, serial + 1, c.revision, owner);
            if let Err(e) = owner.stats.measure(stats::Metric::Layout, || {
                c.tree
                    .layout(view.size.0 as f32, view.size.1 as f32, view.scale)
            }) {
                needs_pack = false;
                if e == crate::tree::storage::BUSY {
                    // A larger aperture can need more backing while a reader
                    // pins the previous workspace. Don't publish partial hits
                    // or consume the provisioner's credit signal.
                    c.request = true;
                    let retry = Instant::now() + Duration::from_millis(50);
                    deadline = Some(deadline.map_or(retry, |d| d.min(retry)));
                    continue;
                }
                if active
                    && let Some(retry) = lock(&owner.pipe)?.clock.failed(sample, Instant::now())
                {
                    deadline = Some(deadline.map_or(retry, |d| d.min(retry)));
                }
                owner.frame_error(&mut env, e);
                continue;
            }
            needs_pack = true;
        }
        // A media wake borrows the current installed drawing, never a cached
        // predecessor of an edit already in flight. All paths use the ordinary
        // latest-frame selector and output cadence, without re-running layout.
        if !needs_pack && installed == serial && owner.videos.dirty.load(Ordering::Acquire) {
            if let Some(at) = lock(&owner.pipe)?
                .cadence
                .next_media(period)
                .filter(|at| *at > started)
            {
                deadline = Some(deadline.map_or(at, |d| d.min(at)));
                continue;
            }
            let front = lock(&owner.front)?.clone();
            if let Some(i) = front
                && i.bundle.id.generation == view.generation
                && i.bundle.revision == c.revision
                && i.bundle.scene.has_video
            {
                let mut b = i.bundle;
                serial += 1;
                b.id = Id { generation, serial };
                b.scene.video = None;
                b.media_only = true;
                b.accepted = None;
                b.queued = owner.stats.now();
                b.started = started;
                b.sample = None;
                let f = Frame {
                    id: b.id,
                    earliest: 0,
                    value: b,
                };
                drop(lock(&owner.pipe)?.commands.offer(f));
                owner.render.notify();
                wake.notify();
            }
        }
        if !needs_pack
            || !owner
                .stats
                .measure(stats::Metric::Refresh, || c.tree.collect_if_available())
        {
            continue;
        }
        if c.tree.waiting_for_pixels() {
            c.drive_images(&owner.actor)?;
            // A result may have arrived between the two calls to drive_images.
            if !c.tree.waiting_for_pixels() {
                c.request = true;
                owner.actor.notify();
            }
            continue;
        }
        let Some(scene) = c.tree.seal() else {
            continue;
        };
        needs_pack = false;
        serial += 1;
        if std::mem::take(&mut visual_sample) {
            visual_gate = serial;
        }
        let id = Id { generation, serial };
        let sample = sample.filter(|s| s.output_generation == generation);
        let queued = owner.stats.now();
        if let Some((start, end)) = turn.zip(queued) {
            owner.stats.constructed(&c.tree, &scene, start, end);
        }
        let bundle = Bundle {
            media_only: false,
            accepted: accepted.take(),
            slider_receipt_window,
            queued,
            id,
            scene,
            revision: c.revision,
            route: c.route.clone(),
            view,
            started,
            sample,
            endpoints: c.tree.motion_endpoints(),
        };
        let frame = Frame {
            id,
            earliest: bundle.sample.map_or(0, |s| s.opportunity_id),
            value: bundle,
        };
        let retired = lock(&owner.pipe)?.commands.offer(frame);
        if retired.as_ref().is_some_and(|old| old.id != id) {
            owner.stats.overwrite();
        }
        drop(retired);
        #[cfg(feature = "stage-probes")]
        owner
            .probes
            .emit(probes::Stage::Computed, serial, c.revision);
        owner.render.notify();
        wake.notify();
    }
    Ok(())
}
pub(super) enum Cpu {
    Binary(Channels),
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    Shm(smithay_client_toolkit::shm::Shm, Box<wayland::Slots>),
}
impl Cpu {
    fn available(&self, _size: (u32, u32)) -> bool {
        match self {
            Self::Binary(_) => true,
            #[cfg(all(target_os = "linux", feature = "wayland"))]
            Self::Shm(_, slots) => slots.available(_size).is_some(),
        }
    }
    pub(super) fn finish(
        &mut self,
        size: (u32, u32),
        pixels: Arc<Vec<u8>>,
        scene: &Scene,
    ) -> Result<Target, String> {
        match self {
            Self::Binary(channels) => channels.prepare(size, &pixels, scene).map(|data| {
                Target::Binary(
                    data,
                    if channels.gray_target() {
                        Pixels::Gray(pixels)
                    } else {
                        Pixels::Cpu(pixels)
                    },
                )
            }),
            #[cfg(all(target_os = "linux", feature = "wayland"))]
            Self::Shm(shm, slots) => {
                let i = slots.available(size).ok_or("writable shm slot lost")?;
                slots
                    .write(i, shm, size, &pixels)
                    .map(|buf| Target::Shm(buf, pixels))
            }
        }
    }
}
fn run_cpu(owner: &Owner, wake: &Wake, mut cpu: Cpu) -> Result<(), String> {
    #[cfg(feature = "bench-diagnostics")]
    let mut ports =
        std::env::var_os("EMERGE_BENCH_PORT").map(|_| crate::tree::PortCache::default());
    let mut env = OwnedEnv::new();
    loop {
        if owner.lifecycle.stop.load(Ordering::Acquire) {
            #[cfg(feature = "bench-diagnostics")]
            if let Some(cache) = &ports {
                cache.report();
            }
            return Ok(());
        }
        let (next, deadline) = {
            let mut p = lock(&owner.pipe)?;
            if p.view.is_some_and(|v| cpu.available(v.size)) {
                owner.draw(&mut p)
            } else {
                (None, None)
            }
        };
        let Some(frame) = next else {
            owner.render.wait(deadline);
            continue;
        };
        let mut times = owner.stats.draw_times();
        let gray = matches!(cpu, Cpu::Binary(c) if c.gray_target());
        let reused = owner.reused_pixels(&frame, gray)?;
        let reuse = reused.is_some();
        let scene = &frame.value.scene;
        let raster = match reused {
            Some(p) => Ok(p),
            None => times
                .time(
                    |t| &mut t.draw,
                    || {
                        if gray {
                            scene.rasterize_gray()
                        } else {
                            #[cfg(feature = "bench-diagnostics")]
                            if let Some(cache) = &mut ports {
                                return cache.raster(scene);
                            }
                            scene.rasterize()
                        }
                    },
                )
                .map(Arc::new),
        };
        let mut failed = |e| {
            lock(&owner.pipe)?
                .clock
                .failed(frame.value.sample, Instant::now());
            owner.frame_error(&mut env, e);
            owner.return_draw_credit(frame.id)
        };
        let pixels = match raster {
            Ok(pixels) => pixels,
            Err(e) => {
                failed(e)?;
                continue;
            }
        };
        #[cfg(feature = "stage-probes")]
        owner.probes.pause(
            probes::Stage::Drawing,
            frame.id.serial,
            frame.value.revision,
            owner,
        );
        let target = match cpu.finish(frame.value.view.size, pixels, scene) {
            // A failed policy pass or conversion is a failed draw. Never
            // install unconverted pixels or strand the pipeline credit.
            Err(e) if gray => {
                failed(e)?;
                continue;
            }
            result => result?,
        };
        owner.drawn(&frame.value, times, reuse);
        let image = frame.map(|bundle| Completed { bundle, target });
        owner.completed(image)?;
        wake.notify();
    }
}
// Device and native threads finish before lifecycle reports cleanup complete.
// The guard also wakes parked workers during unwinding or partial startup.
struct Shutdown<'a>(&'a Owner);
impl Drop for Shutdown<'_> {
    fn drop(&mut self) {
        self.0.admission.close();
        self.0.lifecycle.request_stop();
        self.0.actor.notify();
        self.0.render.notify();
    }
}
pub(super) fn run(
    owner: &Owner,
    wake: &Wake,
    cpu: Option<Cpu>,
    body: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let service = |run: &mut dyn FnMut() -> Result<(), String>| {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
            .unwrap_or_else(|_| Err("frame worker panicked".into()));
        if let Err(e) = result {
            owner.lifecycle.fail(e);
            owner.actor.notify();
            owner.render.notify();
            wake.notify();
        }
    };
    thread::scope(|scope| {
        let _shutdown = Shutdown(owner);
        thread::Builder::new()
            .name("emerge-provision".into())
            .spawn_scoped(scope, || service(&mut || owner.admission.serve(owner)))
            .map_err(|e| e.to_string())?;
        thread::Builder::new()
            .name("emerge-tree".into())
            .spawn_scoped(scope, || service(&mut || run_tree(owner, wake)))
            .map_err(|e| e.to_string())?;
        if let Some(cpu) = cpu {
            thread::Builder::new()
                .name("emerge-draw".into())
                .spawn_scoped(scope, move || {
                    let mut cpu = Some(cpu);
                    service(&mut || run_cpu(owner, wake, cpu.take().unwrap()))
                })
                .map_err(|e| e.to_string())?;
        }
        body()
    })
}
