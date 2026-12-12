//! Headless Vulkan output. Render only when a holder credit is available;
//! pending edits coalesce in the normal retained pipeline while backpressured.
#[cfg(feature = "wayland")]
pub(in crate::session) mod credit_hint;
pub(in crate::session) mod device;
use super::*;
use rustler::Encoder;
use std::sync::atomic::AtomicUsize;
#[derive(rustler::NifMap, Clone)]
pub(super) struct Options {
    drm_node: Option<String>,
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
struct Token(Mutex<Option<(device::Export, crate::tree::storage::Grant, Credit)>>);
#[rustler::resource_impl]
impl Resource for Token {}
#[rustler::nif(schedule = "DirtyIo")]
fn headless_prime_release_backend_token(t: ResourceArc<Token>) -> Atom {
    drop(t.0.lock().unwrap_or_else(|e| e.into_inner()).take());
    atoms::ok()
}
impl Sink {
    pub fn new(s: &Start) -> Result<Self, String> {
        let opts = s.headless.prime.clone();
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
        let (mut device, report) = device::Device::new(self.opts.drm_node.as_deref(), self.size)?;
        device.timer = stats::gpu::VkTimer::primary(&owner.stats, &device.dev);
        drop(preflight);
        let mut first_grant = Some(quota.reserve_reader(device.bytes)?);
        let _ = owner.selected.set(Selected::Vk(report));
        let (tx, rx) = bounded(1);
        let wake = Wake::Channel(tx);
        let holders = Arc::new(AtomicUsize::new(0));
        let mut painter = crate::tree::GeometryPainter::default();
        let mut env = OwnedEnv::new();
        let result = tree_actor::run(owner, &wake, None, || {
            ready
                .send(Ok(wake.clone()))
                .map_err(|_| "PRIME startup cancelled")?;
            while !owner.lifecycle.stop.load(Ordering::Acquire) {
                let timer = device.timer.poll();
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
                        None => quota.reserve_reader(device.bytes)?,
                    };
                    let mut times = owner.stats.draw_times();
                    let export = times.time(
                        |t| &mut t.draw,
                        || device.draw(|canvas| painter.record(canvas, &b.scene)),
                    )?;
                    #[cfg(feature = "wayland")]
                    let export = export.with_credit_hint(self.opts.max_in_flight == 1);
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
                    owner.stats.exported(device.bytes);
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
        if device.quarantined() {
            owner
                .lifecycle
                .quarantine("unproven headless PRIME GPU completion");
        }
        result
    }
}
