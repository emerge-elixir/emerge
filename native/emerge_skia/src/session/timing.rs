//! Monotonic opportunity predictions, not wire edits or simulated display
//! feedback. Without active tracks this clock never arms a timer.
use super::*;
pub(super) use crate::frame_interval::DEFAULT_PERIOD as HEADLESS_PERIOD;
use crate::frame_interval::FrameIntervalEstimator;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tick {
    pub output_generation: u64,
    pub opportunity_id: u64,
    pub sample_at: Instant,
}
#[derive(Default)]
pub(super) struct Clock {
    generation: u64,
    opportunity: u64,
    output: FrameIntervalEstimator,
    pending: Option<Tick>,
    sampled: Option<Tick>,
    observed: Option<Instant>,
    cost: Duration,
    retry_at: Option<Instant>,
    retry_delay: Duration,
}
impl Clock {
    pub fn reset(&mut self, generation: u64) {
        self.generation = generation;
        self.opportunity = 1;
        self.retry_at = None;
        self.retry_delay = Duration::ZERO;
        self.pending = None;
        self.output.reset_observations();
        self.observed = None;
    }
    pub fn period(&self) -> Duration {
        self.output.estimated_frame_interval()
    }
    pub fn slider_receipt_window(&self) -> Duration {
        crate::tree::slider::receipt_window(self.output.reported_period())
    }
    pub fn report_period(&mut self, period: Option<Duration>) {
        self.output.report_period(period);
        self.pending = None;
    }
    pub fn opportunity(&self) -> u64 {
        self.opportunity
    }
    pub fn progress(&mut self, at: Instant, work: Option<Duration>) {
        self.opportunity += 1;
        self.retry_at = None;
        self.retry_delay = Duration::ZERO;
        self.observed = Some(at);
        self.pending = None;
        if let Some(d) = work {
            self.cost = if self.cost.is_zero() {
                d
            } else {
                self.cost.mul_f32(0.75) + d.mul_f32(0.25)
            };
        }
    }
    /// Rebase on the actual output clock when available. Handoff and frame
    /// callback times are not evidence of physical scanout.
    #[cfg_attr(
        not(any(test, all(target_os = "linux", feature = "wayland"))),
        allow(
            dead_code,
            reason = "fixed-rate headless outputs have no phase feedback"
        )
    )]
    pub fn feedback(&mut self, at: Instant, observed_interval: Option<Duration>) {
        // A callback refines the next prediction. An already armed sample
        // still represents a useful slot: postponing it by a whole refresh
        // here misses the compositor's repaint window and biases the next
        // callback interval upward. Caps, output changes and retries continue
        // to use the normal poll/reset rules.
        self.output.observe_phase(at, observed_interval);
    }
    /// Failure returns draw credit, not output progress. Rearm only that
    /// unobserved opportunity, without delaying an independent edit.
    pub fn failed(&mut self, tick: Option<Tick>, now: Instant) -> Option<Instant> {
        let t = tick?;
        if self.sampled != tick
            || (t.output_generation, t.opportunity_id) != (self.generation, self.opportunity)
        {
            return None;
        }
        if self.retry_at.is_none() {
            self.retry_delay = (2 * self.retry_delay)
                .max(Duration::from_millis(16))
                .min(Duration::from_millis(250));
            self.retry_at = Some(now + self.retry_delay);
        }
        self.retry_at
    }
    pub fn poll(
        &mut self,
        active: bool,
        now: Instant,
        draw_at: Option<Instant>,
    ) -> (Option<Tick>, Option<Instant>) {
        let Some(due) = active.then_some(draw_at).flatten() else {
            self.pending = None;
            return (None, None);
        };
        if let Some(retry) = self.retry_at {
            if now < retry {
                return (None, Some(retry));
            }
        } else if self.sampled.is_some_and(|t| {
            t.output_generation == self.generation && t.opportunity_id == self.opportunity
        }) {
            return (None, None);
        }
        // Some compositors expose no refresh mode. A prediction still needs a
        // period; this fallback is pacing, not measured presentation feedback.
        let period = self.period();
        let lead = self.cost.min(period);
        // Layout can run *before* the next admissible draw. Charging the
        // entire lead after that deadline can turn a 60 Hz cap into 30 Hz.
        let threshold = (now + lead).max(due);
        // Pick one next useful interval, even after a long stall; never enqueue
        // the missed poses. Don't move a still-useful prediction just because
        // the worker woke a little late to prepare it.
        if self
            .pending
            .is_none_or(|p| (due > now && p.sample_at < due) || p.sample_at + period <= now)
        {
            let predicted = self
                .output
                .next_frame_time(self.observed.unwrap_or(now), threshold);
            let at = self
                .sampled
                .map_or(predicted, |p| predicted.max(p.sample_at));
            self.pending = Some(Tick {
                output_generation: self.generation,
                opportunity_id: self.opportunity,
                sample_at: at,
            });
        }
        let tick = self.pending.unwrap();
        let wake = tick.sample_at - lead;
        if now < wake {
            return (None, Some(wake));
        }
        self.sampled = self.pending.take();
        self.retry_at = None;
        (Some(tick), None)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_callback_at_the_armed_deadline_does_not_defer_work_another_refresh() {
        let t = Instant::now();
        let p = HEADLESS_PERIOD;
        let mut c = Clock::default();
        c.reset(1);
        c.report_period(Some(p));
        c.progress(t, None);
        assert_eq!(c.poll(true, t, Some(t)).1, Some(t + p));
        c.feedback(t + p, None);
        assert_eq!(c.poll(true, t + p, Some(t + p)).0.unwrap().sample_at, t + p);
        assert_eq!(c.poll(true, t + p, Some(t + p)), (None, None));
    }
    #[test]
    fn a_refresh_estimate_selects_a_sample_not_another_opportunity() {
        let t = Instant::now();
        let ms = |m| t + Duration::from_millis(m);
        let mut c = Clock::default();
        c.reset(1);
        c.report_period(Some(Duration::from_millis(8)));
        c.progress(t, Some(Duration::from_millis(3)));
        c.feedback(t, None);
        // 30 ms cap/work deadline on an 8 ms display grid -> sample 32, wake 29.
        assert_eq!(c.poll(true, t, Some(ms(30))), (None, Some(ms(29))));
        let tick = c.poll(true, ms(29), Some(ms(30))).0.unwrap();
        assert_eq!(tick.sample_at, ms(32));
        c.feedback(ms(32), Some(Duration::from_millis(32)));
        assert_eq!(c.period(), Duration::from_millis(8));
        assert_eq!(c.poll(true, ms(40), Some(ms(40))), (None, None));
        assert_eq!(c.opportunity(), tick.opportunity_id);
    }
    #[test]
    fn frame_caps_round_up_even_at_subnanosecond_intervals() {
        assert_eq!(interval(Some(60)).unwrap(), Some(HEADLESS_PERIOD));
        assert_eq!(
            interval(Some(u32::MAX)).unwrap(),
            Some(Duration::from_nanos(1))
        );
        assert_eq!(interval(None).unwrap(), None);
        assert!(interval(Some(0)).is_err());
    }
    #[test]
    fn a_cap_costs_one_period_not_two_when_layout_can_start_before_drawing() {
        let period = HEADLESS_PERIOD;
        let last_draw = Instant::now();
        let lead = Duration::from_micros(200);
        let handed = last_draw + lead / 4;
        let mut c = Clock::default();
        c.reset(1);
        c.report_period(Some(period));
        c.progress(handed, Some(lead));
        let due = last_draw + period;
        let predicted = handed + period;
        let wake = predicted - lead;
        assert!(wake < due);
        assert_eq!(c.poll(true, handed, Some(due)), (None, Some(wake)));
        assert_eq!(
            c.poll(true, wake, Some(due)).0.unwrap().sample_at,
            predicted
        );
    }
    #[test]
    fn a_failed_opportunity_retries_without_progress_and_recovers_ordinary_pacing() {
        let start = Instant::now();
        let mut c = Clock::default();
        c.reset(1);
        c.progress(start, None);
        let ms = |n| start + Duration::from_millis(n);
        let mut tick = c.poll(true, ms(20), Some(ms(20))).0.unwrap();
        let original = tick;
        for delay in [16, 32, 64, 128, 250, 250] {
            let now = tick.sample_at;
            let due = now + Duration::from_millis(delay);
            assert_eq!(c.failed(Some(tick), now), Some(due));
            assert_eq!(c.poll(true, now, Some(now)), (None, Some(due)));
            tick = c.poll(true, due, Some(due)).0.unwrap();
            assert_eq!(tick.opportunity_id, original.opportunity_id);
        }
        c.progress(tick.sample_at, None);
        assert_eq!(c.failed(Some(tick), tick.sample_at), None);
        assert_eq!(
            c.poll(false, tick.sample_at, Some(tick.sample_at)),
            (None, None)
        );
    }
    #[test]
    fn predictions_replace_missed_time_and_disarm_without_credit_or_tracks() {
        let start = Instant::now();
        for hz in [60., 120.] {
            let period = Duration::from_secs_f64(1. / hz);
            let mut c = Clock::default();
            c.reset(1);
            c.report_period(Some(period));
            assert_eq!(
                c.poll(true, start, Some(start)),
                (None, Some(start + period))
            );
            let one = c.poll(true, start + period, Some(start)).0.unwrap();
            assert_eq!(one.sample_at, start + period);
            assert_eq!(c.poll(true, start + 10 * period, None), (None, None));
            c.progress(start + 10 * period, Some(period / 4));
            let cap = start + 20 * period;
            let wake = c.poll(true, start + 10 * period, Some(cap)).1.unwrap();
            assert_eq!(wake, cap - period / 4);
            let skipped = c.poll(true, wake, Some(cap)).0.unwrap();
            assert!(skipped.sample_at >= cap);
            assert_eq!(skipped.opportunity_id, one.opportunity_id + 1);
            c.reset(2);
            c.report_period(Some(period / 2));
            let (_, next) = c.poll(true, start, Some(start));
            assert!(next.unwrap() >= skipped.sample_at - period / 2);
            assert_eq!(c.poll(false, start, Some(start)), (None, None));
            assert!(c.pending.is_none());
        }
    }
}
