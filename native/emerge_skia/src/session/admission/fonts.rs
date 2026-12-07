//! The registration call returns after admission, not after display installation.
use super::*;
pub(super) struct FontLoad {
    name: String,
    weight: u32,
    italic: bool,
    bytes: Vec<u8>,
    _scratch: storage::Grant,
    pub(super) reply: Sender<Result<(), String>>,
}
impl Admission {
    pub(in crate::session) fn load_font(
        &self,
        env: Env,
        session: u64,
        name: &str,
        weight: u32,
        italic: bool,
        data: &[u8],
    ) -> Result<(), String> {
        if name.is_empty() || name.len() > 65535 || !(100..=900).contains(&weight) {
            return Err("invalid font registration".into());
        }
        if data.len() > crate::tree::MAX_FILE {
            return Err("font registration exceeds storage limit".into());
        }
        if self
            .state
            .compare_exchange(0, MAINTENANCE, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err("renderer busy or stopping during font registration".into());
        }
        let pending = (|| {
            if self.entries.is_full() {
                return Err("renderer busy during font registration".into());
            }
            let scratch = self.storage.media.reserve(data.len() + name.len() + 256)?;
            let (reply, rx) = bounded(1);
            self.jobs
                .0
                .try_send(Job::Font(FontLoad {
                    name: name.into(),
                    weight,
                    italic,
                    bytes: data.into(),
                    _scratch: scratch,
                    reply,
                }))
                .map_err(|_| "font writer unavailable")?;
            self.event.notify();
            Ok(rx)
        })();
        let rx = match pending {
            Ok(rx) => rx,
            Err(e) => {
                self.release(env, session);
                return Err(e);
            }
        };
        loop {
            match rx.recv_timeout(Duration::from_millis(100)) {
                Ok(outcome) => return outcome,
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                    return Err("font writer stopped".into());
                }
                Err(_) if self.state.load(Ordering::Acquire) & CLOSED != 0 => {
                    return Err("renderer is stopping".into());
                }
                _ => (),
            }
        }
    }
    pub(super) fn register(
        &self,
        job: &FontLoad,
        owner: &Owner,
        writer: &mut Publisher,
        route: &Arc<Route>,
    ) -> Result<(), String> {
        let mut catalog = writer.fonts().clone();
        catalog.register(
            &job.name,
            job.weight,
            job.italic,
            &job.bytes,
            &self.storage.media,
        )?;
        if catalog.same(writer.fonts()) {
            return Ok(());
        }
        let display = self.display.load(Ordering::Acquire);
        let h = f32::from_bits((display >> 32) as u32);
        if writer.has_root() {
            let d = writer.prepare_fonts(
                catalog.clone(),
                f32::from_bits(display as u32),
                h.is_finite().then_some(h),
            )?;
            return self.publish_maintenance(
                writer,
                owner,
                route,
                d,
                "display changed or renderer stopped during font registration",
            );
        }
        if self
            .state
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |state| {
                // An unseen startup face needs no aperture; a configure arriving
                // during preload must not make an otherwise valid startup fail.
                (state == MAINTENANCE || state == (MAINTENANCE | CANCEL))
                    .then_some(MAINTENANCE | COMMIT)
            })
            .is_err()
        {
            return Err("display changed or renderer stopped during font registration".into());
        }
        writer.set_fonts(catalog);
        Ok(())
    }
}
