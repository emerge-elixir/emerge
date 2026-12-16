use super::*;
use std::{io::Write, os::unix::net::UnixStream};

#[cfg(all(feature = "wayland", feature = "vulkan"))]
impl Port {
    pub(in crate::session::prime_output) fn pause(&mut self) {
        self.account.backoff = 2;
    }
    pub(in crate::session::prime_output) fn assert_deferred(&self) {
        assert_eq!(self.account.stats.denied, 1);
        assert!(self.account.defer_store > 0);
        assert_eq!(self.cache.stats().stores, 1);
        assert!(self.cache.resident());
    }
    pub(in crate::session::prime_output) fn assert_refreshed(&self) {
        assert_eq!(self.account.stats.denied, 0);
        assert_eq!(self.account.defer_store, 0);
        assert!(self.cache.stats().stores > 1);
        assert!(self.cache.resident());
    }
    pub(in crate::session::prime_output) fn check_single(&self, limit: usize, gl: bool) {
        let stats = self.cache.stats();
        let charges = &self.account.stats;
        assert_eq!(charges.peak_charged, limit);
        assert_eq!(charges.failed, 0);
        if gl {
            assert_eq!(charges.denied, 0);
            assert_eq!(stats.hits, 127);
        } else if stats.stores > 1 || charges.denied > 0 {
            assert!(charges.denied > 0);
            // One direct refresh per denied renewal, not eight lost hits.
            assert!(stats.hits + charges.denied as u64 >= 126);
            assert!(stats.stores > 1);
        }
    }
    pub(in crate::session::prime_output) fn check_edits(&self, limit: usize) {
        self.report();
        let stats = self.cache.stats();
        let charges = &self.account.stats;
        assert_eq!(charges.failed, 0);
        assert!(charges.peak_charged <= limit);
        if limit < 327_680 {
            assert_eq!((stats.hits, stats.stores), (0, 0));
            assert_eq!(charges.denied == 0, limit == 0);
        } else {
            assert!(stats.hits > 0);
            if limit == 327_680 {
                // The scaled port no longer fits, even with private storage.
                assert!(charges.denied > 0);
            } else {
                assert_eq!(charges.trims, 1);
                assert!(stats.hits >= 20);
            }
        }
    }
}

#[test]
fn unproven_teardown_cannot_reissue_the_same_credits() {
    let mut pool = Pool::default();
    let i = pool.claim(None, SHARED - GRANULE).unwrap();
    let j = pool.claim(None, GRANULE).unwrap();
    assert_ne!(i, j);
    assert!(pool.claim(Some(i), 1).is_none());
    pool.0[i].released = Some(Completion::Unknown);
    let (read, mut write) = UnixStream::pair().unwrap();
    pool.0[j].released = Some(Completion::Pending(read.into()));
    assert!(pool.claim(None, 1).is_none());
    write.write_all(b"done").unwrap();
    assert_eq!(pool.claim(None, GRANULE), Some(j));
    assert!(pool.claim(None, usize::MAX).is_none());
    assert!(pool.claim(None, 1).is_none());
}

#[test]
fn renewal_keeps_both_charges_until_its_own_fence_signals() {
    let mut a = Account::default();
    a.limit = 3 * GRANULE;
    assert!(a.reserve(GRANULE));
    a.resident = GRANULE;
    a.finish(true, || Completion::Done);
    assert!(a.reserve(GRANULE));
    let (read, mut write) = UnixStream::pair().unwrap();
    a.finish(true, || {
        Completion::Pending(read.try_clone().unwrap().into())
    });
    assert_eq!(a.charged, 2 * GRANULE);
    assert!(!a.reserve(GRANULE));
    // A later hit is still pending. Don't let it postpone reclamation.
    let (next, _held) = UnixStream::pair().unwrap();
    a.finish(true, || {
        Completion::Pending(next.try_clone().unwrap().into())
    });
    write.write_all(b"done").unwrap();
    a.collect();
    assert_eq!(a.charged, GRANULE);
    assert!(!a.last.ready());
    a.finish(false, || Completion::Done);
    assert_eq!(a.charged, 0);
}

#[test]
fn denied_roll_keeps_the_anchor_but_not_a_miss_or_an_unfunded_replacement() {
    let mut a = Account::default();
    a.limit = GRANULE;
    assert!(a.reserve(GRANULE));
    a.resident = GRANULE;
    a.finish(true, || Completion::Done);
    let mut s = skia_safe::surfaces::raster_n32_premul((32, 32)).unwrap();
    let rect = IRect::from_wh(16, 16);
    assert!(matches!(
        a.capture(&mut s, rect, true, None),
        PortCapture::Keep
    ));
    assert_eq!((a.backoff, a.defer_store), (0, RETRY));
    assert!(matches!(
        a.capture(&mut s, rect, true, None),
        PortCapture::Keep
    ));
    assert!(matches!(
        a.capture(&mut s, rect, false, None),
        PortCapture::Discard
    ));
    a.defer_store = 1;
    // A transient denial needn't evict on the last suppressed draw.
    a.limit = 2 * GRANULE;
    assert!(matches!(
        a.capture(&mut s, rect, true, None),
        PortCapture::Keep
    ));
    a.limit = GRANULE;
    assert!(matches!(
        a.capture(&mut s, rect, true, None),
        PortCapture::Discard
    ));
    assert_eq!((a.stats.denied, a.stats.failed), (1, 0));
    let (read, mut write) = UnixStream::pair().unwrap();
    a.finish(false, || {
        Completion::Pending(read.try_clone().unwrap().into())
    });
    assert!(!a.reserve(GRANULE));
    write.write_all(b"done").unwrap();
    a.collect();
    assert_eq!(a.charged, 0);
}

#[test]
fn private_resize_retires_the_original_credit_before_another_claim() {
    let mut a = Account::default();
    a.limit = GRANULE;
    a.texture_target = true;
    assert!(a.reserve(GRANULE));
    a.resident = GRANULE;
    let mut target = skia_safe::surfaces::raster_n32_premul((32, 32)).unwrap();
    let old = target.new_surface_with_dimensions((16, 16)).unwrap();
    // Same rounded price but different dimensions: never relabel the old pixels.
    assert!(matches!(
        a.capture(&mut target, IRect::from_wh(17, 16), false, Some(old)),
        PortCapture::Discard
    ));
    let (read, mut write) = UnixStream::pair().unwrap();
    a.finish(false, || {
        Completion::Pending(read.try_clone().unwrap().into())
    });
    assert_eq!(a.charged, GRANULE);
    assert!(!a.reserve(GRANULE));
    write.write_all(b"done").unwrap();
    a.collect();
    assert_eq!(a.charged, 0);
    // A renderable surface alone isn't proof of a GPU texture.
    assert!(matches!(
        a.capture(&mut target, IRect::from_wh(17, 16), false, None),
        PortCapture::Discard
    ));
    assert_eq!((a.stats.failed, a.backoff), (1, 120));
    a.finish(false, || Completion::Done);
    assert_eq!(a.charged, 0);
}

#[test]
fn failed_capture_backs_off_without_retaining_a_non_texture() {
    let mut a = Account::default();
    a.limit = GRANULE;
    let mut s = skia_safe::surfaces::raster_n32_premul((32, 32)).unwrap();
    assert!(matches!(
        a.capture(&mut s, IRect::from_wh(16, 16), false, None),
        PortCapture::Discard
    ));
    assert_eq!(a.stats.failed, 1);
    assert_eq!(a.backoff, 120);
    assert_eq!(a.charged, GRANULE);
    a.finish(false, || Completion::Done);
    assert_eq!(a.charged, 0);
}
