//! The draw owner polls a fixed bank. No driver calls under the collector lock,
//! no readback workers and no reason to grant another frame opportunity.
use super::*;
#[cfg(all(
    target_os = "linux",
    feature = "opengl",
    any(feature = "wayland", feature = "drm")
))]
mod gl;
#[cfg(all(
    target_os = "linux",
    feature = "vulkan",
    any(feature = "wayland", feature = "drm")
))]
mod vk;
#[cfg(all(
    target_os = "linux",
    feature = "opengl",
    any(feature = "wayland", feature = "drm")
))]
pub(in crate::session) use gl::GlTimer;
#[cfg(all(
    target_os = "linux",
    feature = "vulkan",
    any(feature = "wayland", feature = "drm")
))]
pub(in crate::session) use vk::VkTimer;

const SLOTS: usize = 8;
const POLL: Duration = Duration::from_millis(2);
const MAX_PENDING: Duration = Duration::from_secs(2);
trait Queries {
    fn begin(&mut self, i: usize) -> bool;
    fn end(&mut self, i: usize) -> bool;
    fn read(&mut self, i: usize) -> Result<Option<Duration>, ()>;
    fn disjoint(&self) -> bool {
        false
    }
}
struct Bank<Q> {
    device: Q,
    stats: Collector,
    slots: [Option<(u64, Instant)>; SLOTS],
    failed: bool,
}
#[derive(Clone, Copy)]
enum ResultKind {
    Measured(Duration),
    Disjoint,
    Failed,
}
impl<Q> Bank<Q> {
    fn finish(&mut self, i: usize, outcome: ResultKind) {
        let Some((epoch, _)) = self.slots[i].take() else {
            return;
        };
        self.stats.update(|w| {
            let gpu = if epoch == w.epoch {
                &mut w.counts.gpu
            } else if epoch.wrapping_add(1) == w.epoch
                && let Some(r) = &mut w.draining
            {
                &mut r.counts.gpu
            } else {
                w.counts.gpu.stale_epoch_samples += 1;
                return;
            };
            gpu.pending_samples -= 1;
            match outcome {
                ResultKind::Measured(d) => gpu.render_elapsed.add(d),
                ResultKind::Disjoint => gpu.disjoint_discarded_samples += 1,
                ResultKind::Failed => gpu.failed_samples += 1,
            }
        });
    }
    fn clear(&mut self, outcome: ResultKind) {
        for i in 0..SLOTS {
            self.finish(i, outcome);
        }
    }
    fn fail(&mut self) {
        self.failed = true;
        self.stats.update(|w| w.counts.gpu.available = false);
        self.clear(ResultKind::Failed);
    }
}
impl<Q> Drop for Bank<Q> {
    fn drop(&mut self) {
        self.clear(ResultKind::Failed);
    }
}
struct Timer<Q>(Option<Box<Bank<Q>>>);
impl<Q: Queries> Timer<Q> {
    fn new(stats: &Collector, init: impl FnOnce() -> Option<Q>) -> Self {
        Self(stats.0.as_ref().and_then(|_| init()).map(|device| {
            stats.update(|w| w.counts.gpu.available = true);
            Box::new(Bank {
                device,
                stats: stats.clone(),
                slots: [None; SLOTS],
                failed: false,
            })
        }))
    }
    fn measure<T>(&mut self, work: impl FnOnce(bool) -> T) -> T {
        let Some(b) = self.0.as_mut().filter(|b| !b.failed) else {
            return work(false);
        };
        let Some(i) = b.slots.iter().position(Option::is_none) else {
            b.stats
                .update(|w| w.counts.gpu.pool_saturated_sample_skips += 1);
            return work(false);
        };
        b.slots[i] = b.stats.update(|w| {
            w.counts.gpu.pending_samples += 1;
            (w.epoch, Instant::now())
        });
        if !b.device.begin(i) {
            b.fail();
            return work(false);
        }
        let result = work(true);
        if !b.device.end(i) {
            b.fail();
        }
        result
    }
    fn poll(&mut self) -> Option<Instant> {
        let b = self.0.as_mut()?;
        if b.slots.iter().all(Option::is_none) {
            return None;
        }
        let now = Instant::now();
        let mut next = None;
        for i in 0..SLOTS {
            let Some((_, start)) = b.slots[i] else {
                continue;
            };
            let value = b.device.read(i);
            if b.device.disjoint() {
                b.clear(ResultKind::Disjoint);
                return None;
            }
            match value {
                Ok(Some(d)) => b.finish(i, ResultKind::Measured(d)),
                Ok(None) if now.duration_since(start) < MAX_PENDING => {
                    next = Some(now + POLL);
                }
                _ => {
                    b.fail();
                    return None;
                }
            }
        }
        next
    }
}
#[cfg(test)]
mod tests;
