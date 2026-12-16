//! Session admission credits, not allocator or driver RSS. A draft and the
//! preceding declaration must each fit in half their account. Other revisions
//! may overlap them, but retry only when the *whole* failed reservation (not
//! just its last increment) can be made again after rollback.
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::*},
};
pub(crate) const BUSY: &str = "live storage is pinned";
pub(crate) const LIMIT: &str = "live transaction exceeds storage limit";
const MIB: usize = 1 << 20;
pub(crate) const DEFAULT_WORKSPACE_LIMIT: usize = 512 * MIB;
pub(crate) const MAX_WORKSPACE_LIMIT: usize = 1024 * MIB;
type Wake = Arc<dyn Fn() + Send + Sync + std::panic::RefUnwindSafe>;
struct Account {
    limit: usize,
    used: AtomicUsize,
    need: AtomicUsize,
    peak: AtomicUsize,
    wake: Wake,
}
/// Reserve bytes or job slots without ever publishing an over-limit count.
/// Return the previous count so the caller can record the exact peak.
pub(crate) fn try_claim(used: &AtomicUsize, n: usize, limit: usize) -> Result<usize, usize> {
    let mut old = used.load(Acquire);
    while let Some(new) = old.checked_add(n).filter(|&v| v <= limit) {
        match used.compare_exchange_weak(old, new, AcqRel, Acquire) {
            Ok(previous) => return Ok(previous),
            Err(actual) => old = actual,
        }
    }
    Err(old)
}

#[derive(Clone)]
pub(crate) struct Quota(Arc<Account>);
impl Quota {
    fn new(limit: usize, wake: Wake) -> Self {
        Self(Arc::new(Account {
            limit,
            used: 0.into(),
            need: 0.into(),
            peak: 0.into(),
            wake,
        }))
    }
    pub fn detached_inline() -> Self {
        Self::new(256 * MIB, Arc::new(|| {}))
    }
    pub fn single_limit(&self) -> usize {
        self.0.limit / 2
    }
    pub fn allowance(&self) -> Allowance {
        Allowance {
            quota: self.clone(),
            total: 0,
        }
    }
    pub fn reserve(&self, n: usize) -> Result<Grant, String> {
        self.allowance().reserve(n)
    }
    // An independent media reader must not overwrite the edit writer’s armed retry extent.
    pub fn reserve_reader(&self, n: usize) -> Result<Grant, String> {
        if n > self.single_limit() {
            return Err(LIMIT.into());
        }
        let old = self.claim(n).map_err(|_| BUSY)?;
        self.0.peak.fetch_max(old + n, Relaxed);
        Ok(Grant {
            quota: self.clone(),
            n,
        })
    }
    // Optional PRIME preparation must leave room for a maximum-sized
    // transaction and must never arm or replace the writer's retry.
    #[cfg(all(
        feature = "bench-diagnostics",
        target_os = "linux",
        any(feature = "opengl", feature = "vulkan")
    ))]
    pub(crate) fn spare_reader(&self, n: usize) -> Option<Grant> {
        if self.pressured() {
            return None;
        }
        let old = try_claim(&self.0.used, n, self.single_limit()).ok()?;
        self.0.peak.fetch_max(old + n, Relaxed);
        Some(Grant {
            quota: self.clone(),
            n,
        })
    }
    // Detached staging has no version writer or credit protocol.
    pub fn reserve_inline(&self, n: usize) -> Result<Grant, String> {
        self.take(n, n)
    }
    fn claim(&self, n: usize) -> Result<usize, usize> {
        try_claim(&self.0.used, n, self.0.limit)
    }
    fn take(&self, n: usize, total: usize) -> Result<Grant, String> {
        let a = &self.0;
        if total > a.limit {
            return Err(LIMIT.into());
        }
        let old = match self.claim(n) {
            Ok(s) => s,
            Err(_) => {
                a.need.store(total, Release);
                // Arm before rechecking: a release racing the failed claim cannot
                // be lost. The provisioner may also have optional pages to trim.
                self.claim(n).map_err(|_| {
                    (a.wake)();
                    BUSY
                })?
            }
        };
        a.peak.fetch_max(old + n, Relaxed);
        a.need.store(0, Release);
        Ok(Grant {
            quota: self.clone(),
            n,
        })
    }
    fn available(&self) -> bool {
        self.0.used.load(Acquire) <= self.0.limit - self.0.need.load(Acquire)
    }
    fn pressured(&self) -> bool {
        self.0.need.load(Acquire) != 0
    }
    #[cfg(any(test, feature = "stage-probes"))]
    pub fn bytes(&self) -> (usize, usize) {
        (self.0.used.load(Acquire), self.0.peak.load(Acquire))
    }
}
/// One writer. The transaction's peak promised extents follow it across
/// FEED and PROVE; individual live objects receive splits of these grants.
pub(crate) struct Allowance {
    quota: Quota,
    total: usize,
}
impl Allowance {
    pub fn reserve(&mut self, n: usize) -> Result<Grant, String> {
        let total = self.total.checked_add(n).ok_or(LIMIT)?;
        if total > self.quota.single_limit() {
            return Err(LIMIT.into());
        }
        let g = self.quota.take(n, total)?;
        self.total = total;
        Ok(g)
    }
}
pub(crate) struct Grant {
    quota: Quota,
    n: usize,
}
impl std::fmt::Debug for Grant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Grant").field(&self.n).finish()
    }
}
pub(in crate::tree) type Workspace = Arc<std::sync::Mutex<Grant>>;
impl Grant {
    pub fn bytes(&self) -> usize {
        self.n
    }
    // Grow the same frame-pinned workspace on a larger display. Check the
    // complete grant against the normal single-transaction limit.
    pub fn grow(&mut self, n: usize) -> Result<(), String> {
        let total = self.n.checked_add(n).ok_or(LIMIT)?;
        if total > self.quota.single_limit() {
            return Err(LIMIT.into());
        }
        // Layout is not the declaration writer: don't overwrite its armed
        // whole-transaction retry extent. Its credit still wakes on release.
        let old = self.quota.claim(n).map_err(|_| BUSY)?;
        self.quota.0.peak.fetch_max(old + n, Relaxed);
        self.n = total;
        Ok(())
    }
    pub fn split(&mut self, n: usize) -> Self {
        self.n = self.n.checked_sub(n).expect("provisioned extent");
        Self {
            quota: self.quota.clone(),
            n,
        }
    }
}
impl Drop for Grant {
    fn drop(&mut self) {
        let a = &self.quota.0;
        let old = a.used.fetch_sub(self.n, AcqRel);
        let limit = a.limit - a.need.load(Acquire);
        if old > limit && old - self.n <= limit {
            (a.wake)();
        }
    }
}
#[derive(Clone)]
pub(crate) struct Storage {
    pub document: Quota,
    pub workspace: Quota,
    pub media: Quota,
}
impl Storage {
    pub fn new(
        workspace_limit: usize,
        wake: impl Fn() + Send + Sync + std::panic::RefUnwindSafe + 'static,
    ) -> Result<Self, &'static str> {
        if !(1..=MAX_WORKSPACE_LIMIT).contains(&workspace_limit) {
            return Err("workspace_limit_bytes must be between 1 and 1073741824");
        }
        let wake: Wake = Arc::new(wake);
        Ok(Self {
            document: Quota::new(512 * MIB, wake.clone()),
            workspace: Quota::new(2 * workspace_limit, wake.clone()),
            media: Quota::new(256 * MIB, wake),
        })
    }
    #[cfg(test)]
    pub fn with_limits(document: usize, workspace: usize, media: usize) -> Self {
        let wake: Wake = Arc::new(|| {});
        Self {
            document: Quota::new(document, wake.clone()),
            workspace: Quota::new(workspace, wake.clone()),
            media: Quota::new(media, wake),
        }
    }
    pub fn available(&self) -> bool {
        self.document.available() && self.workspace.available() && self.media.available()
    }
    pub fn trim_pages(&self) -> bool {
        self.document.pressured() || self.media.pressured()
    }
}
impl Default for Storage {
    fn default() -> Self {
        Self::new(DEFAULT_WORKSPACE_LIMIT, || {}).expect("valid default workspace limit")
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn competing_claims_return_distinct_previous_counts_and_never_exceed_the_limit() {
        let count = AtomicUsize::new(0);
        let mut previous = std::thread::scope(|scope| {
            let workers = [(); 4].map(|_| {
                scope.spawn(|| {
                    std::iter::from_fn(|| try_claim(&count, 1, 32).ok()).collect::<Vec<_>>()
                })
            });
            workers
                .into_iter()
                .flat_map(|w| w.join().unwrap())
                .collect::<Vec<_>>()
        });
        previous.sort_unstable();
        assert_eq!(previous, (0..32).collect::<Vec<_>>());
        assert_eq!(try_claim(&count, 1, 32), Err(32));
        assert_eq!(try_claim(&count, usize::MAX, usize::MAX), Err(32));
        assert_eq!(count.load(Acquire), 32);
    }

    #[test]
    fn configured_workspace_limit_funds_two_grants_but_does_not_change_other_accounts() {
        let cap = MAX_WORKSPACE_LIMIT;
        let storage = Storage::new(cap, || {}).unwrap();
        let q = &storage.workspace;
        assert_eq!(storage.document.single_limit(), 256 * MIB);
        assert_eq!(storage.media.single_limit(), 128 * MIB);
        assert_eq!(q.reserve(cap + 1).unwrap_err(), LIMIT);
        let a = q.reserve(cap).unwrap();
        let _b = q.reserve(cap).unwrap();
        assert_eq!(q.reserve(1).unwrap_err(), BUSY);
        drop(a);
        assert!(q.available());
        assert!(q.reserve(cap).is_ok());
        assert!(Storage::new(cap + 1, || {}).is_err());
    }
    #[cfg(all(
        feature = "bench-diagnostics",
        target_os = "linux",
        any(feature = "opengl", feature = "vulkan")
    ))]
    #[test]
    fn spare_reader_leaves_a_transaction_and_honours_armed_retries() {
        let q = Quota::new(100, Arc::new(|| {}));
        let grant = q.spare_reader(50).unwrap();
        assert!(q.spare_reader(1).is_none());
        assert!(!q.pressured());
        let pin = q.reserve(50).unwrap();
        assert_eq!(q.reserve(25).unwrap_err(), BUSY);
        drop((pin, grant));
        assert!(q.available() && q.pressured());
        assert!(q.spare_reader(1).is_none());
        assert!(q.pressured());
        drop(q.reserve(25).unwrap());
        assert!(q.spare_reader(50).is_some());
        assert_eq!(q.bytes(), (0, 100));
    }
    #[test]
    fn display_growth_preserves_writer_pressure_and_workspace_limits() {
        let q = Quota::new(100, Arc::new(|| {}));
        let mut current = q.reserve(30).unwrap();
        let pin = q.reserve(50).unwrap();
        let another = q.reserve(10).unwrap();
        assert_eq!(q.reserve(25).unwrap_err(), BUSY);
        assert_eq!(current.grow(20).unwrap_err(), BUSY);
        current.grow(5).unwrap();
        assert!(!q.available()); // Don't disarm the writer's 25-byte retry.
        drop(pin);
        assert!(q.available());
        current.grow(15).unwrap();
        assert_eq!(current.grow(1).unwrap_err(), LIMIT);
        drop((current, another));
        assert_eq!(q.bytes().0, 0);
    }
    #[test]
    fn overlap_is_busy_until_the_whole_retry_fits() {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = calls.clone();
        let q = Quota::new(
            100,
            Arc::new(move || {
                c.fetch_add(1, Relaxed);
            }),
        );
        let _current = q.reserve(45).unwrap();
        let old = Arc::new(q.reserve(25).unwrap());
        let pin = old.clone();
        let mut draft = q.allowance();
        let wire = draft.reserve(20).unwrap();
        assert_eq!(draft.reserve(20).unwrap_err(), BUSY);
        let armed = calls.load(Relaxed);
        drop(wire);
        drop(old);
        assert!(!q.available());
        assert_eq!(calls.load(Relaxed), armed);
        drop(pin);
        assert!(q.available());
        assert_eq!(calls.load(Relaxed), armed + 1);
        let mut next = q.allowance();
        let _wire = next.reserve(20).unwrap();
        let _records = next.reserve(20).unwrap();
        assert_eq!(q.bytes(), (85, 90));
        assert_eq!(next.reserve(11).unwrap_err(), LIMIT);
    }
}
