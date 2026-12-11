//! The output supplies a rate and, optionally, refresh-phase observations. The
//! consumer supplies its earliest useful draw time. Neither input acknowledges
//! that a particular scene was displayed. All absolute times are monotonic.
use std::time::{Duration, Instant};

pub const DEFAULT_PERIOD: Duration = Duration::from_nanos(16_666_667);

pub fn plausible_frame_interval(interval: Duration) -> bool {
    (Duration::from_millis(4)..=Duration::from_millis(100)).contains(&interval)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameIntervalEstimator {
    fallback: Duration,
    reported: Option<Duration>,
    measured: Option<Duration>,
    phase: Option<Instant>,
    previous_interval: Option<Duration>,
}

impl FrameIntervalEstimator {
    pub fn new(fallback: Duration) -> Self {
        assert!(!fallback.is_zero());
        Self {
            fallback,
            reported: None,
            measured: None,
            phase: None,
            previous_interval: None,
        }
    }

    /// An explicit mode (or the configured headless rate) outranks timing
    /// inferred from callbacks. A configured 1 fps is not a bad observation.
    /// A new output can have the same frequency but a different phase.
    pub fn report_period(&mut self, period: Option<Duration>) {
        self.reported = period.filter(|p| !p.is_zero());
        self.reset_observations();
    }

    pub fn reset_observations(&mut self) {
        self.measured = None;
        self.previous_interval = None;
        self.phase = None;
    }

    pub fn observe_interval(&mut self, interval: Duration) -> bool {
        if self.reported.is_none() && plausible_frame_interval(interval) {
            self.measured = Some(interval);
            true
        } else {
            false
        }
    }

    pub fn observe_phase(&mut self, at: Instant, interval: Option<Duration>) -> bool {
        if self.phase.is_some_and(|p| at <= p) {
            return false;
        }
        // Callback spacing includes missed repaint slots. Without a mode, use
        // the shortest corroborated interval on this output, not the last
        // client/compositor stall. One anomalously short callback cannot latch
        // a new rate. A cap, idle spell or skipped opportunity breaks the pair.
        let next = interval.filter(|d| self.reported.is_none() && plausible_frame_interval(*d));
        if let (Some(a), Some(b)) = (self.previous_interval, next) {
            let period = a.max(b);
            self.observe_interval(self.measured.map_or(period, |seen| seen.min(period)));
        }
        self.previous_interval = next;
        self.phase = Some(at);
        true
    }

    pub fn reported_period(&self) -> Option<Duration> {
        self.reported
    }

    pub fn known_period(&self) -> Option<Duration> {
        self.reported.or(self.measured).or(self.previous_interval)
    }
    pub fn estimated_frame_interval(&self) -> Duration {
        self.known_period().unwrap_or(self.fallback)
    }
    pub fn predict_next_present_after(&self, presented_at: Instant) -> Instant {
        presented_at + self.estimated_frame_interval()
    }

    /// With a display phase, choose the first refresh at or after the work/cap
    /// deadline. Without one (headless), predict from delivery, not a fictional
    /// refresh grid. A late wake skips periods rather than replaying them.
    pub fn next_frame_time(&self, delivery: Instant, earliest: Instant) -> Instant {
        let Some(phase) = self.phase else {
            return self.predict_next_present_after(delivery).max(earliest);
        };
        let period = self.estimated_frame_interval();
        if earliest <= phase {
            return phase + period;
        }
        let remainder = (earliest - phase).as_nanos() % period.as_nanos();
        if remainder == 0 {
            earliest
        } else {
            let elapsed = Duration::new(
                (remainder / 1_000_000_000) as u64,
                (remainder % 1_000_000_000) as u32,
            );
            earliest + (period - elapsed)
        }
    }
}

impl Default for FrameIntervalEstimator {
    fn default() -> Self {
        Self::new(DEFAULT_PERIOD)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_output_report_wins_over_callback_spacing_until_withdrawn() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut clock = FrameIntervalEstimator::default();
        assert_eq!(clock.known_period(), None);
        assert!(clock.observe_phase(t, Some(ms(8))));
        assert_eq!(clock.next_frame_time(t, t + ms(9)), t + ms(16));
        assert!(!clock.observe_interval(ms(500))); // idle, not 2 Hz
        assert!(!clock.observe_phase(t, Some(ms(10)))); // stale
        assert_eq!(clock.known_period(), Some(ms(8)));
        clock.report_period(Some(ms(5)));
        clock.observe_phase(t + ms(12), Some(ms(20)));
        assert_eq!(clock.next_frame_time(t, t + ms(27)), t + ms(27)); // on-grid deadline
        assert_eq!(clock.next_frame_time(t, t + ms(28)), t + ms(32));
        clock.report_period(Some(ms(5))); // same rate on another output, not the old phase
        assert_eq!(clock.next_frame_time(t, t + ms(28)), t + ms(28));
        clock.report_period(None);
        assert_eq!(clock.next_frame_time(t, t), t + DEFAULT_PERIOD);
    }

    #[test]
    fn missed_callback_slots_do_not_teach_a_slower_output_mode() {
        let mut c = FrameIntervalEstimator::default();
        let mut t = Instant::now();
        for ms in [17, 17, 34, 51, 5, 17] {
            let d = Duration::from_millis(ms);
            t += d;
            c.observe_phase(t, Some(d));
            assert_eq!(c.known_period(), Some(Duration::from_millis(17)));
        }
        c.report_period(None);
        for _ in 0..2 {
            let d = Duration::from_millis(33);
            t += d;
            c.observe_phase(t, Some(d));
            assert_eq!(c.known_period(), Some(d));
        }
    }
    #[test]
    fn a_fixed_rate_never_learns_from_delivery_latency() {
        let start = Instant::now();
        let mut clock = FrameIntervalEstimator::default();
        for period in [
            Duration::from_secs(1),
            DEFAULT_PERIOD,
            Duration::from_nanos(1),
        ] {
            clock.report_period(Some(period));
            let late = start + Duration::from_millis(127);
            assert_eq!(clock.next_frame_time(late, late), late + period);
            let due = late + 3 * period;
            assert_eq!(clock.next_frame_time(late, due), due);
        }
    }
}
