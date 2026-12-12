use super::*;
use StatsCommandNif::{Peek, Reset, Take};
struct Fake {
    ready: bool,
    disjoint: bool,
}
impl Queries for Fake {
    fn begin(&mut self, _: usize) -> bool {
        true
    }
    fn end(&mut self, _: usize) -> bool {
        true
    }
    fn read(&mut self, i: usize) -> Result<Option<Duration>, ()> {
        Ok(self.ready.then(|| Duration::from_micros(500 + i as u64)))
    }
    fn disjoint(&self) -> bool {
        self.disjoint
    }
}
fn timer(s: &Collector) -> Timer<Fake> {
    Timer::new(s, || {
        Some(Fake {
            ready: false,
            disjoint: false,
        })
    })
}
#[test]
fn renderer_stats_log_waits_for_pending_gpu_samples_instead_of_logging_empty_window() {
    let s = Collector::new(false, true, None);
    let mut t = timer(&s);
    let mut due = Instant::now();
    let mut report = || {
        let now = due;
        s.log_window(&mut due, now)
    };
    s.record(Metric::Present, Duration::from_millis(1));
    t.measure(|active| assert!(active));
    assert!(t.poll().is_some());
    assert!(report().is_none());
    // New work proceeds in a new window without extending the closing one.
    t.measure(|_| ());
    assert_eq!(s.reading(Peek).unwrap().counts.gpu.pending_samples, 1);
    assert!(report().is_none());
    t.0.as_mut().unwrap().device.ready = true;
    assert!(t.poll().is_none());
    let first = report().unwrap();
    assert_eq!(first.frames().frame_count, 1);
    assert_eq!(first.counts.gpu.render_elapsed.avg_ms, 0.5);
    assert_eq!(
        s.reading(Take).unwrap().counts.gpu.render_elapsed.avg_ms,
        0.501
    );
    s.record(Metric::Present, Duration::ZERO);
    t.measure(|_| ());
    assert!(report().is_none());
    drop(t);
    let cancelled = report().unwrap();
    assert!(s.log_window(&mut due, Instant::now()).is_none());
    assert_eq!(cancelled.frames().frame_count, 1);
    assert_eq!(cancelled.counts.gpu.failed_samples, 1);
    assert_eq!(cancelled.counts.gpu.render_elapsed.count, 0);
}
#[test]
fn saturation_disjoint_reset_and_unavailable_never_invent_zeroes() {
    let off = Collector::new(false, false, None);
    Timer::<Fake>::new(&off, || panic!()).measure(|on| assert!(!on));
    let s = Collector::new(true, false, None);
    Timer::<Fake>::new(&s, || None).measure(|on| assert!(!on));
    assert!(!s.reading(Peek).unwrap().counts.gpu.available);
    let mut t = timer(&s);
    for i in 0..=SLOTS {
        t.measure(|active| assert_eq!(active, i < SLOTS));
    }
    t.0.as_mut().unwrap().device.disjoint = true;
    assert!(t.poll().is_none());
    let g = s.reading(Take).unwrap().counts.gpu;
    assert_eq!(g.pool_saturated_sample_skips, 1);
    assert_eq!(g.disjoint_discarded_samples, SLOTS as u64);
    assert_eq!(g.render_elapsed.count, 0);
    t.measure(|_| ());
    assert!(s.reading(Take).is_err());
    assert!(s.reading(Reset).unwrap().counts.gpu.available);
    t.poll();
    let g = s.reading(Take).unwrap().counts.gpu;
    assert_eq!(g.stale_epoch_samples, 1);
    assert_eq!(g.disjoint_discarded_samples, 0);
}

#[test]
fn a_stalled_query_retires_as_failed_without_stalling_drawing_or_further_windows() {
    let s = Collector::new(true, false, None);
    let mut t = timer(&s);
    t.measure(|on| assert!(on));
    let slot = t.0.as_mut().unwrap().slots[0].as_mut().unwrap();
    slot.1 -= MAX_PENDING;
    assert_eq!(s.reading(Take).err(), Some(1));
    assert!(t.poll().is_none());
    let closed = s.reading(Take).unwrap();
    assert_eq!(closed.counts.gpu.failed_samples, 1);
    assert_eq!(closed.counts.gpu.render_elapsed.count, 0);
    t.measure(|on| assert!(!on));
    assert!(!s.reading(Take).unwrap().counts.gpu.available);
}
