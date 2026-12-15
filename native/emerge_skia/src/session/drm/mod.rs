//! The output worker owns the device from first-frame preparation through detach.
//! No legacy tree, renderer or window-system frame store participates.
use super::*;
use ::drm::control::framebuffer;
#[allow(dead_code)]
#[path = "../../backend/drm/core.rs"]
mod core;
#[path = "../../backend/drm/handoff.rs"]
mod handoff;
mod hotplug;
mod input;
mod pointer;
#[path = "../../backend/drm/session.rs"]
mod session;
use pointer::Pointer;
#[cfg(feature = "opengl")]
mod gl;
mod kms;
#[cfg(feature = "vulkan")]
#[path = "../../backend/drm/modifiers.rs"]
mod modifiers;
mod raster;
#[cfg(feature = "vulkan")]
mod vk;
pub(crate) use core::outputs;
use kms::Kms;
struct Scanout {
    fb: framebuffer::Handle,
    pixels: Pixels,
    fence: Option<std::os::fd::OwnedFd>,
}
#[cfg(any(feature = "opengl", feature = "vulkan"))]
mod gpu;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Api {
    Cpu,
    #[cfg(feature = "opengl")]
    Gl {
        upload: bool,
    },
    #[cfg(feature = "vulkan")]
    Vulkan,
}
impl Api {
    fn parse(kind: &str, present: &str) -> Result<Self, String> {
        match (kind, present) {
            ("raster", "cpu" | "auto") => Ok(Self::Cpu),
            ("auto", "cpu" | "auto") if !cfg!(feature = "opengl") => Ok(Self::Cpu),
            ("opengl" | "auto", "auto" | "cpu") | ("auto" | "raster", "gpu_upload") => {
                #[cfg(feature = "opengl")]
                {
                    Ok(Self::Gl {
                        upload: kind == "raster",
                    })
                }
                #[cfg(not(feature = "opengl"))]
                {
                    Err("OpenGL DRM rendering support is not available in this build".into())
                }
            }
            ("vulkan", "cpu" | "auto") => {
                #[cfg(feature = "vulkan")]
                {
                    Ok(Self::Vulkan)
                }
                #[cfg(not(feature = "vulkan"))]
                {
                    Err("Vulkan rendering support is not available in this build".into())
                }
            }
            _ => Err(format!(
                "unsupported DRM renderer/presentation: {kind}/{present}"
            )),
        }
    }
}
pub(super) struct Config {
    card: Option<String>,
    output: Option<String>,
    mode: Option<String>,
    size: (u32, u32),
    input_log: bool,
    monitor: Option<Duration>,
    #[cfg(feature = "opengl")]
    finish: bool,
    api: Api,
    #[cfg(feature = "opengl")]
    auto: bool,
    #[cfg(feature = "vulkan")]
    node: Option<String>,
}
impl Config {
    pub fn new(s: &Start) -> Result<Self, String> {
        let api = Api::parse(&s.rendering_api.kind, &s.rendering_api.raster_present)?;
        if let Some(power) = &s.drm_power {
            power.check()?
        }
        if s.drm_backlight.as_deref().is_some_and(|p| p != "auto") {
            return Err("explicit DRM backlight is unsupported".into());
        }
        if s.drm_custom_cursor {
            return Err("custom DRM cursors are not supported by the retained presenter".into());
        }
        if s.drm_mode.is_some() && s.drm_output.is_none() {
            return Err("select a connector for an exact DRM mode".into());
        }
        Ok(Self {
            card: s.drm_card.clone(),
            output: s.drm_output.clone(),
            mode: s.drm_mode.clone(),
            size: (s.width, s.height),
            input_log: s.input_log,
            monitor: s
                .drm_hotplug_interval_ms
                .map(|n| Duration::from_millis(n.max(1).into())),
            #[cfg(feature = "opengl")]
            finish: s.drm_force_gpu_finish,
            api,
            #[cfg(feature = "opengl")]
            auto: s.rendering_api.kind == "auto" && s.rendering_api.raster_present != "gpu_upload",
            #[cfg(feature = "vulkan")]
            node: s.vulkan_drm_node.clone(),
        })
    }
}
enum Device {
    Raster(raster::Raster),
    #[cfg(feature = "opengl")]
    Gl(Box<gl::Gl>),
    #[cfg(feature = "vulkan")]
    Vk(Box<vk::Vk>),
}
impl Device {
    fn new(kms: &Kms, c: &Config) -> Result<(Self, Selected), String> {
        match c.api {
            Api::Cpu => Ok((Self::Raster(raster::Raster::new(kms)?), Selected::Raster)),
            #[cfg(feature = "opengl")]
            Api::Gl { upload } => match gl::Gl::new(kms, upload, c.finish) {
                Ok(g) => Ok((
                    Self::Gl(Box::new(g)),
                    if upload {
                        Selected::Raster
                    } else {
                        Selected::Gl
                    },
                )),
                Err(e) if c.auto => raster::Raster::new(kms)
                    .map(|r| (Self::Raster(r), Selected::Raster))
                    .map_err(|r| format!("OpenGL: {e}; raster fallback: {r}")),
                Err(e) => Err(e),
            },
            #[cfg(feature = "vulkan")]
            Api::Vulkan => {
                let (v, report) = vk::Vk::new(
                    kms,
                    c.node
                        .as_deref()
                        .ok_or("Vulkan DRM selection requires an explicit node")?,
                )?;
                Ok((Self::Vk(Box::new(v)), Selected::Vk(report)))
            }
        }
    }
    fn draw(&mut self, b: &Bundle, p: &Pointer) -> Result<Scanout, String> {
        match self {
            Self::Raster(r) => r.draw(b, p),
            #[cfg(feature = "opengl")]
            Self::Gl(g) => g.draw(b, p),
            #[cfg(feature = "vulkan")]
            Self::Vk(v) => v.draw(b, p),
        }
    }
}
// Drop also protects the scanout owners on unwinding. Never free a buffer or
// release its reservation when a blocking disable cannot prove retirement.
struct Output<'a> {
    kms: Kms,
    device: Option<Device>,
    owner: &'a Owner,
}
impl Output<'_> {
    fn present(
        &mut self,
        frame: Scanout,
        monitor: &mut hotplug::Monitor,
    ) -> Result<Option<Pixels>, String> {
        let installed = match self.kms.present(&frame, &self.owner.lifecycle.stop) {
            Ok(ok) => ok,
            Err(e) => {
                monitor.failed_commit(e, self.kms.initialized(), || self.kms.available())?;
                return Ok(None);
            }
        };
        #[cfg(feature = "opengl")]
        if installed && let Some(Device::Gl(g)) = &mut self.device {
            g.installed();
        }
        Ok(installed.then_some(frame.pixels))
    }
    // Do not release a locked GL BO or recycle a submitted Vulkan image
    // until the replacing disable and any outstanding GPU work have finished.
    fn suspend(&mut self) -> Result<(), String> {
        self.kms.detach()?;
        #[cfg(feature = "vulkan")]
        if let Some(Device::Vk(v)) = &self.device {
            v.quiesce()?;
        }
        #[cfg(feature = "opengl")]
        if let Some(Device::Gl(g)) = &mut self.device {
            g.detached();
        }
        Ok(())
    }
    fn pin(&mut self, i: &Installed) -> Result<capture::Snapshot, String> {
        let snap = capture::Snapshot::from(i);
        #[cfg(any(feature = "opengl", feature = "vulkan"))]
        if matches!(i.pixels, Pixels::DrmTarget) {
            let rgba = match self.device.as_mut().unwrap() {
                #[cfg(feature = "opengl")]
                Device::Gl(g) => g.read()?,
                #[cfg(feature = "vulkan")]
                Device::Vk(v) => v.read()?,
                _ => return Err("no installed DRM device image".into()),
            };
            return Ok(snap.with_pixels(Pixels::Cpu(rgba)));
        }
        Ok(snap)
    }
}
impl Drop for Output<'_> {
    fn drop(&mut self) {
        #[cfg(feature = "opengl")]
        if let Some(Device::Gl(g)) = &mut self.device {
            g.stop_video(self.owner);
        }
        let detached = self.kms.detach();
        #[cfg(feature = "vulkan")]
        if let Some(Device::Vk(v)) = &self.device
            && let Err(e) = v.quiesce()
        {
            self.owner.lifecycle.quarantine_output(e);
            std::mem::forget(self.device.take());
            return;
        }
        if let Err(e) = detached {
            self.owner.lifecycle.quarantine_output(e);
            std::mem::forget(self.device.take())
        }
    }
}
pub(super) fn run(
    owner: &Owner,
    ready: &Ready,
    mut display: Display,
    c: Config,
) -> Result<(), String> {
    let card = session::open_output(
        c.card.as_deref(),
        c.output.as_deref(),
        c.mode.as_deref(),
        Some(c.size),
        false,
        Some(owner.lifecycle.clone()),
    )?;
    let kms = Kms::new(Arc::new(card))?;
    let size = kms.dimensions();
    if !valid_size(size) {
        return Err("unsupported DRM mode extent".into());
    }
    let period = core::mode_frame_interval(&kms.mode);
    let (device, selected) = Device::new(&kms, &c)?;
    let mut output = Output {
        kms,
        device: Some(device),
        owner,
    };
    // Independent of scanout ownership. Join before even a quarantined
    // display can be detached or retired.
    #[cfg(feature = "vulkan")]
    let _reader = {
        let reader = match output.device.as_mut().unwrap() {
            #[cfg(feature = "opengl")]
            Device::Gl(_) => None,
            #[cfg(feature = "vulkan")]
            Device::Vk(v) => {
                v.start_timer(&owner.stats);
                v.video.take()
            }
            Device::Raster(_) => None,
        };
        if let Some(r) = &reader {
            let _ = owner.videos.prime.set(r.port.clone());
        }
        reader
    };
    owner.geometry(size, 1.)?;
    lock(&owner.pipe)?.clock.report_period(Some(period));
    owner.stats.interval(Some(period));
    let _ = owner.selected.set(selected);
    let (tx, rx) = bounded(1);
    let mut input = None::<input::Input>;
    let hidden = crate::cursor::CursorState {
        pos: (0., 0.),
        visible: false,
    };
    let mut pointer = Pointer::new(hidden)?;
    let wake = Wake::Channel(tx.clone());
    #[cfg(feature = "opengl")]
    if let Some(Device::Gl(g)) = &mut output.device {
        g.start_services(owner, wake.clone())?;
    }
    let mut env = OwnedEnv::new();
    let mut monitor = hotplug::Monitor::new(c.monitor, Instant::now());
    tree_actor::run(owner, &wake, None, || {
        ready
            .send(Ok(wake.clone()))
            .map_err(|_| "startup cancelled")?;
        while !owner.lifecycle.stop.load(Ordering::Acquire) {
            match monitor.poll(Instant::now(), || output.kms.available())? {
                Some(hotplug::Change::Suspend) => {
                    suspend(owner, &mut output, &mut input, &mut display, &mut env)?
                }
                Some(hotplug::Change::Resume) => {
                    output.kms.refresh_handoff()?;
                    pointer.update(hidden);
                    owner.geometry(size, 1.)?;
                    lock(&owner.pipe)?.clock.report_period(Some(period));
                    owner.stats.interval(Some(period));
                }
                None => {}
            }
            display.controls_with(owner, &mut env, |i| output.pin(i));
            let service = match &mut output.device {
                #[cfg(feature = "vulkan")]
                Some(Device::Vk(v)) => v.poll_timer(),
                #[cfg(feature = "opengl")]
                Some(Device::Gl(g)) => g.service(owner)?,
                _ => None,
            };
            let control_deadline = display
                .report_due(owner)
                .into_iter()
                .chain(display.input_deadline(owner, &mut env))
                .chain(service)
                .min();
            if monitor.suspended() {
                // Stop and control requests still wake the worker during an indefinite absence.
                let until = monitor
                    .deadline()
                    .into_iter()
                    .chain(control_deadline)
                    .min()
                    .expect("suspended monitor is armed");
                let _ = rx.recv_deadline(until);
                continue;
            }
            for ev in input.iter().flat_map(|i| i.events.try_iter()).take(256) {
                let (e, at) = ev.parts();
                env.run(|env| display.dispatch(owner, env, e, at))?;
                env.clear();
            }
            let moved = input
                .as_ref()
                .is_some_and(|i| pointer.update(i.cursor.snapshot().state));
            let (f, deadline) = {
                let mut p = lock(&owner.pipe)?;
                owner.draw(&mut p)
            };
            if let Some(f) = f {
                let b = f.value;
                let mut t = owner.stats.draw_times();
                let frame = t.time(
                    |t| &mut t.draw,
                    || output.device.as_mut().unwrap().draw(&b, &pointer),
                )?;
                owner.drawn(&b, t, false);
                let at = Instant::now();
                if let Some(pixels) = output.present(frame, &mut monitor)? {
                    let committed = Instant::now();
                    if display.detached_route.is_some() {
                        focus(&mut display, owner, &mut env, true)?;
                    }
                    display.install(owner, &mut env, b, pixels, Some(at..committed))?;
                    if input.is_none() {
                        input = Some(input::Input::start(size, tx.clone(), c.input_log)?);
                    }
                } else if monitor.suspended() {
                    suspend(owner, &mut output, &mut input, &mut display, &mut env)?;
                }
                continue;
            }
            if moved && let Some(i) = display.installed.as_ref() {
                let frame = output.device.as_mut().unwrap().draw(&i.bundle, &pointer)?;
                if let Some(pixels) = output.present(frame, &mut monitor)? {
                    if let Some(i) = lock(&owner.front)?.as_mut() {
                        i.pixels = pixels.clone();
                    }
                    display.installed.as_mut().unwrap().pixels = pixels;
                } else if monitor.suspended() {
                    suspend(owner, &mut output, &mut input, &mut display, &mut env)?;
                }
                continue;
            }
            let deadline = deadline
                .into_iter()
                .chain(control_deadline)
                .chain(monitor.deadline())
                .min();
            match deadline {
                Some(d) => {
                    let _ = rx.recv_deadline(d);
                }
                None => {
                    let _ = rx.recv();
                }
            }
        }
        Ok(())
    })
}

fn focus(
    display: &mut Display,
    owner: &Owner,
    env: &mut OwnedEnv,
    focused: bool,
) -> Result<(), String> {
    env.run(|e| {
        display.dispatch(
            owner,
            e,
            crate::input::InputEvent::Focused { focused },
            Instant::now(),
        )
    })?;
    env.clear();
    Ok(())
}

fn suspend(
    owner: &Owner,
    output: &mut Output<'_>,
    input: &mut Option<input::Input>,
    display: &mut Display,
    env: &mut OwnedEnv,
) -> Result<(), String> {
    drop(input.take());
    owner.invalidate_view()?;
    owner.videos.hide();
    output.suspend()?;
    owner.stats.interval(None);
    if display.installed.is_some() {
        focus(display, owner, env, false)?;
        let old = display.installed.take().unwrap();
        display
            .input
            .set_target(owner, display.input.target, Some(&old.bundle));
        display.detached_route = Some(old.bundle.route.clone());
    }
    lock(&owner.front)?.take();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reported_raster_paths_match_drm_dispatch_independently_of_the_selected_gpu() {
        let paths = raster_present("drm", false);
        assert_eq!(raster_present("drm", true), paths);
        assert_eq!(Api::parse("raster", "cpu"), Ok(Api::Cpu));
        if Api::parse("raster", "gpu_upload").is_ok() {
            assert_eq!(paths, ["gpu_upload", "cpu"]);
        } else {
            assert_eq!(paths, ["cpu"]);
            assert_eq!(Api::parse("auto", "auto"), Ok(Api::Cpu));
        }
    }

    #[test]
    fn explicit_api_never_becomes_a_different_renderer() {
        assert_eq!(Api::parse("raster", "auto"), Ok(Api::Cpu));
        assert_eq!(Api::parse("raster", "cpu"), Ok(Api::Cpu));
        #[cfg(feature = "opengl")]
        {
            for kind in ["auto", "opengl"] {
                assert_eq!(Api::parse(kind, "auto"), Ok(Api::Gl { upload: false }));
            }
            assert_eq!(
                Api::parse("raster", "gpu_upload"),
                Ok(Api::Gl { upload: true })
            );
        }
        #[cfg(not(feature = "opengl"))]
        {
            assert_eq!(Api::parse("auto", "auto"), Ok(Api::Cpu));
            for (kind, present) in [("opengl", "auto"), ("raster", "gpu_upload")] {
                assert!(Api::parse(kind, present).unwrap_err().contains("OpenGL"));
            }
        }
        #[cfg(feature = "vulkan")]
        assert_eq!(Api::parse("vulkan", "auto"), Ok(Api::Vulkan));
        #[cfg(not(feature = "vulkan"))]
        assert!(Api::parse("vulkan", "auto").unwrap_err().contains("Vulkan"));
        assert!(Api::parse("vulkan", "gpu_upload").is_err());
        assert!(Api::parse("metal", "auto").is_err());
    }
    #[cfg(any(feature = "opengl", feature = "vulkan"))]
    pub(super) fn render_node() -> (Arc<core::Card>, String, Pointer) {
        let path = std::env::var("EMERGE_DRM_TEST_RENDER_NODE")
            .expect("set an explicit render node, not a KMS card");
        let card = core::open_card(Some(&path)).unwrap();
        assert_eq!(
            ::drm::node::DrmNode::from_file(&card.0).unwrap().ty(),
            ::drm::node::NodeType::Render
        );
        (
            Arc::new(card),
            path,
            Pointer::new(crate::cursor::CursorState {
                pos: (0., 0.),
                visible: false,
            })
            .unwrap(),
        )
    }
    #[cfg(any(feature = "opengl", feature = "vulkan"))]
    pub(super) fn check_bo<T: 'static>(bo: &gbm::BufferObject<T>, scene: &crate::tree::Scene) {
        let expected = scene.rasterize().unwrap();
        assert_ne!(expected[..4], expected[expected.len() - 4..]);
        bo.map(0, 0, 64, 32, |m| {
            for (row, want) in m
                .buffer()
                .chunks_exact(m.stride() as usize)
                .zip(expected.as_chunks::<{ 64 * 4 }>().0)
            {
                for (p, q) in row[..64 * 4]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(want.as_chunks::<4>().0)
                {
                    assert_eq!([p[2], p[1], p[0]], q[..3]);
                }
            }
        })
        .unwrap();
    }
}
