//! Overlap fresh target allocation with the next publication in a burst.
//! Only the display thread spends credits. After the sole holder releases,
//! the startup slot can hold one *unpainted* target and its media grant again.
//! No scene, exported allocation or completion proof is reused.
use super::*;
use crate::tree::storage::{Grant, Quota};

const WINDOW: Duration = Duration::from_millis(2);
const MAX_BYTES: usize = 2 << 20;

#[derive(Default, Debug)]
struct Stats {
    prepared: usize,
    used: usize,
    failed: usize,
}

#[derive(Default)]
pub(super) struct Ahead {
    hits: u64,
    last: Option<Instant>,
    offer: Option<Instant>,
    expires: Option<Instant>,
    stats: Stats,
}

impl Ahead {
    pub fn drawn(&mut self, now: Instant, hits: u64, resident: bool) {
        if self.expires.take().is_some() {
            self.stats.used += 1;
        }
        let hit = resident && hits > self.hits;
        self.hits = hits;
        self.offer = (hit && self.last.is_some_and(|at| now < at + WINDOW)).then_some(now + WINDOW);
        self.last = hit.then_some(now);
    }

    // At most one attempt per qualifying draw. Never start a timer just
    // to wait for a credit; its return already wakes the display thread.
    fn take_offer(&mut self, holders: &AtomicUsize, now: Instant) -> Option<Instant> {
        if holders.load(Ordering::Acquire) != 0 {
            return None;
        }
        self.offer.take().filter(|until| now < *until)
    }

    pub fn idle(
        &mut self,
        holders: &AtomicUsize,
        quota: &Quota,
        device: &mut Producer,
        slot: &mut Option<Grant>,
    ) -> Option<Instant> {
        if let Some(until) = self.expires {
            if Instant::now() >= until {
                self.discard(device);
                *slot = None;
            }
        } else if self.offer.is_some() && slot.is_none() {
            let until = self.take_offer(holders, Instant::now())?;
            let bytes = device.bytes();
            if bytes > MAX_BYTES {
                return None;
            }
            let grant = quota.spare_reader(bytes)?;
            let result = match device {
                #[cfg(feature = "vulkan")]
                Producer::Vk(d) => d.prepare(),
                #[cfg(feature = "opengl")]
                Producer::Gl(d) => d.prepare(),
            };
            if result.is_err() {
                // No frame was requested. Leave the normal allocation and
                // error path intact for the next actual draw.
                self.stats.failed += 1;
                return None;
            }
            *slot = Some(grant);
            self.stats.prepared += 1;
            self.expires = Some(until);
        }
        self.expires
    }

    fn discard(&mut self, device: &mut Producer) {
        self.expires = None;
        match device {
            #[cfg(feature = "vulkan")]
            Producer::Vk(d) => d.discard(),
            #[cfg(feature = "opengl")]
            Producer::Gl(d) => d.discard(),
        }
    }

    pub fn finish(&mut self, device: &mut Producer) {
        if self.expires.is_some() {
            self.discard(device);
        }
        eprintln!("PRIME ahead {:?}", self.stats);
    }
}

// Use a synthetic offer so slow readbacks cannot time out the test.
#[cfg(all(test, feature = "wayland", feature = "vulkan"))]
pub(super) fn exercise(device: &mut Producer, quota: &Quota, consume: bool) -> Option<Grant> {
    let mut ahead = Ahead {
        offer: Some(Instant::now() + Duration::from_secs(60)),
        ..Ahead::default()
    };
    let holders = AtomicUsize::new(0);
    let before = quota.bytes().0;
    let mut slot = None;
    assert!(ahead.idle(&holders, quota, device, &mut slot).is_some());
    assert_eq!(quota.bytes().0, before + device.bytes());
    if !consume {
        ahead.expires = Some(Instant::now());
        assert!(ahead.idle(&holders, quota, device, &mut slot).is_none());
        assert!(slot.is_none());
        assert_eq!(quota.bytes().0, before);
    }
    slot
}

#[test]
fn only_recent_consecutive_hits_offer_one_target_after_release() {
    let mut a = Ahead::default();
    let now = Instant::now();
    let holders = AtomicUsize::new(0);
    a.drawn(now, 1, true);
    assert!(a.take_offer(&holders, now).is_none());
    a.drawn(now, 2, true);
    holders.store(1, Ordering::Release);
    assert!(a.take_offer(&holders, now).is_none());
    holders.store(0, Ordering::Release);
    assert_eq!(a.take_offer(&holders, now), Some(now + WINDOW));
    assert!(a.take_offer(&holders, now).is_none());
    a.drawn(now, 3, true);
    assert!(a.take_offer(&holders, now + WINDOW).is_none());
    a.drawn(now + WINDOW, 4, true);
    assert!(a.offer.is_none());
    a.drawn(now + WINDOW, 4, true); // miss with a resident anchor
    assert!(a.offer.is_none());
    a.drawn(now + WINDOW, 5, true);
    assert!(a.offer.is_none());
    a.drawn(now + WINDOW, 6, false); // hit that retired its anchor
    assert!(a.offer.is_none());
}
