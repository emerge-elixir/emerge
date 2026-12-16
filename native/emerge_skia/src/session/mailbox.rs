//! The output dispatcher alone applies controls, interprets headless input and
//! installs handoffs. No NIF borrows mutable display state or waits on it.
use super::*;
use rustler::Encoder;

#[derive(Clone, Copy, rustler::NifUnitEnum)]
enum Op {
    Mask,
    InputTarget,
    LogTarget,
    FrameRate,
    Configure,
    Stats,
}
enum Command {
    Input(input::InputEvent, Instant),
    Mask(u32),
    InputTarget(Option<LocalPid>),
    LogTarget(Option<LocalPid>),
    FrameRate(Option<Duration>),
    Configure(Control, LocalPid),
    Stats(stats::StatsCommandNif),
    Pin(Sender<Result<capture::Snapshot, String>>),
}
pub(super) struct Envelope {
    reply: Option<(LocalPid, u64)>,
    cmd: Command,
}
impl Envelope {
    pub fn pin(to: Sender<Result<capture::Snapshot, String>>) -> Self {
        Self {
            reply: None,
            cmd: Command::Pin(to),
        }
    }
    fn apply(
        self,
        s: &mut Display,
        owner: &Owner,
        env: &mut OwnedEnv,
        pin: &mut impl FnMut(&Installed) -> Result<capture::Snapshot, String>,
    ) {
        let Some((pid, id)) = self.reply else {
            if let Command::Pin(to) = self.cmd {
                let _ = to.try_send(
                    s.installed
                        .as_ref()
                        .ok_or_else(|| "no presented frame is available yet".to_string())
                        .and_then(pin),
                );
            }
            return;
        };
        let _ = env.send_and_clear(&pid, |e| {
            let result = match self.cmd {
                Command::Input(event, at) => s
                    .dispatch(owner, e, event, at)
                    .map_or_else(|why| (error(), why).encode(e), |()| atoms::ok().encode(e)),
                Command::Mask(mask) => {
                    s.input.observer.set_mask(mask);
                    atoms::ok().encode(e)
                }
                Command::InputTarget(target) => {
                    s.input
                        .set_target(owner, target, s.installed.as_ref().map(|i| &i.bundle));
                    atoms::ok().encode(e)
                }
                Command::LogTarget(target) => {
                    *owner.log.lock().unwrap_or_else(|p| p.into_inner()) = target;
                    atoms::ok().encode(e)
                }
                Command::FrameRate(limit) => s
                    .frame_rate(owner, limit)
                    .map(|_| atoms::ok())
                    .map_or_else(|why| (error(), why).encode(e), |ok| ok.encode(e)),
                Command::Configure(c, observer) => s.configure(owner, c, e, observer).encode(e),
                Command::Stats(cmd) => stats::snapshot(owner, cmd).encode(e),
                Command::Pin(_) => unreachable!(),
            };
            (control::emerge_skia_reply(), id, result)
        });
    }
    pub fn stopped(self, env: &mut OwnedEnv) {
        if let Some((pid, id)) = self.reply {
            let _ = env.send_and_clear(&pid, |_| {
                (
                    control::emerge_skia_reply(),
                    id,
                    (error(), "renderer is stopped"),
                )
            });
        }
    }
}
impl Display {
    pub fn controls(&mut self, owner: &Owner, env: &mut OwnedEnv) {
        self.controls_with(owner, env, |i| Ok(capture::Snapshot::from(i)))
    }
    pub fn controls_with(
        &mut self,
        owner: &Owner,
        env: &mut OwnedEnv,
        mut pin: impl FnMut(&Installed) -> Result<capture::Snapshot, String>,
    ) {
        for command in owner.controls.1.try_iter().take(32) {
            command.apply(self, owner, env, &mut pin);
        }
    }
    fn frame_rate(&self, owner: &Owner, limit: Option<Duration>) -> Result<(), String> {
        if owner.backend == "drm" && limit.is_some() {
            return Err("DRM frame-rate controls are unsupported".into());
        }
        let mut p = lock(&owner.pipe)?;
        p.cadence.set(limit);
        // Headless predicts from its own cadence. A window retains the actual
        // output refresh period; the clock also considers the next capped draw.
        let headless = owner.backend == "headless";
        if headless {
            p.clock
                .report_period(Some(limit.unwrap_or(super::timing::HEADLESS_PERIOD)));
        }
        drop(p);
        if headless {
            owner.stats.interval(limit);
        }
        owner.actor.notify();
        owner.render.notify();
        Ok(())
    }
    fn configure(
        &mut self,
        owner: &Owner,
        c: Control,
        e: Env,
        observer: LocalPid,
    ) -> Result<(u64, u64), String> {
        if c.drm_power.is_some() && owner.backend != "drm" {
            return Err("DRM power controls require a DRM owner".into());
        }
        #[cfg(all(target_os = "linux", feature = "drm"))]
        if let Some(power) = c.drm_power {
            power.check()?
        }
        let limit = interval(c.target_fps)?;
        if let Some(title) = c.title {
            self.title(title)?;
        }
        self.frame_rate(owner, limit)?;
        self.input.observer.set_mask(c.input_mask);
        let token = (
            owner.lifecycle.id,
            owner.revision.fetch_add(1, Ordering::AcqRel) + 1,
        );
        let _ = e.send(&observer, (emerge_skia_config(), token, atoms::ok()));
        Ok(token)
    }
}
impl Session {
    pub fn enqueue(&self, msg: Envelope) -> NifResult<Atom> {
        if !self.running() {
            return Err(rustler::Error::Term(Box::new("renderer is stopping")));
        }
        self.owner
            .controls
            .0
            .try_lock()
            .map_err(|_| rustler::Error::Term(Box::new(control::busy())))?
            .as_ref()
            .ok_or_else(|| rustler::Error::Term(Box::new("renderer is stopped")))?
            .try_send(msg)
            .map_err(|_| rustler::Error::Term(Box::new(control::busy())))?;
        self.wake.notify();
        Ok(atoms::ok())
    }
}
// Raw input has its own bounded entry: fixed tuples, at most four
// modifiers and 64 KiB of text. Only decode, try the mailbox and wake
// the headless actor. Dispatch and the acknowledgement stay on the owner.
// Other controls include detached stats locks and unbounded config strings.
#[rustler::nif]
fn renderer_input_nif(
    env: Env,
    renderer: ResourceArc<Session>,
    payload: Term,
    id: u64,
) -> NifResult<Atom> {
    if renderer.owner.controls.1.is_full() {
        return Err(rustler::Error::Term(Box::new(control::busy())));
    }
    if renderer.owner.backend != "headless" {
        return Err(rustler::Error::Term(Box::new(
            "send_input is only available for binary headless output",
        )));
    }
    let event = dispatch::decode(payload)
        .map_err(|_| rustler::Error::Term(Box::new("invalid or unsupported raw input")))?;
    renderer.enqueue(Envelope {
        reply: Some((env.pid(), id)),
        cmd: Command::Input(event, Instant::now()),
    })
}

#[rustler::nif(schedule = "DirtyCpu")]
fn renderer_control_nif(
    env: Env,
    resource: Term,
    op: Op,
    payload: Term,
    observer: LocalPid,
    id: u64,
) -> NifResult<Atom> {
    if matches!(op, Op::Stats)
        && let Ok(r) = resource.decode::<ResourceArc<crate::TreeResource>>()
    {
        let cmd = payload.decode()?;
        let result = lock(&r.detached).map(|mut t| t.stats.snapshot(cmd));
        let _ = env.send(&env.pid(), (control::emerge_skia_reply(), id, result));
        return Ok(atoms::ok());
    }
    let r: ResourceArc<Session> = resource.decode()?;
    if r.owner.controls.1.is_full() {
        return Err(rustler::Error::Term(Box::new(control::busy())));
    }
    let mask = |n: u32| {
        if n > input::INPUT_MASK_ALL {
            Err(rustler::Error::Term(Box::new("invalid input mask")))
        } else {
            Ok(n)
        }
    };
    let cmd = match op {
        Op::Mask => Command::Mask(mask(payload.decode()?)?),
        Op::InputTarget => Command::InputTarget(payload.decode()?),
        Op::LogTarget => Command::LogTarget(payload.decode()?),
        Op::FrameRate => Command::FrameRate(
            interval(payload.decode()?).map_err(|e| rustler::Error::Term(Box::new(e)))?,
        ),
        Op::Configure => {
            let c: Control = payload.decode()?;
            mask(c.input_mask)?;
            Command::Configure(c, observer)
        }
        Op::Stats => Command::Stats(payload.decode()?),
    };
    r.enqueue(Envelope {
        reply: Some((env.pid(), id)),
        cmd,
    })
}
