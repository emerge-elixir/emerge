//! Content pan release uses ingress time, not how long layout or dispatch
//! happened to take. Once running, sample elapsed time (never missed ticks).
use super::*;
const SAMPLE_WINDOW: Duration = Duration::from_millis(100);
const IOS_DECAY: f32 = 2.002_002_7; // -1000 ln(0.998)
const DECELERATION_RATE: f32 = 2.358_201_7;

#[derive(Clone, Copy)]
pub(in crate::session) struct Velocity {
    at: Instant,
    point: [f32; 2],
    last_move: Instant,
    velocity: [f32; 2],
}
impl Velocity {
    pub fn new(at: Instant, point: [f32; 2]) -> Self {
        Self {
            at,
            point,
            last_move: at,
            velocity: [0.; 2],
        }
    }
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    pub fn remap(&mut self, map: impl Fn([f32; 2]) -> [f32; 2]) {
        self.point = map(self.point);
        self.velocity = map(self.velocity);
    }
    pub fn moved(&mut self, at: Instant, point: [f32; 2]) {
        self.last_move = at;
        let dt = at.saturating_duration_since(self.at);
        if dt < Duration::from_millis(4) {
            return;
        }
        self.velocity = if dt >= SAMPLE_WINDOW {
            [0.; 2]
        } else {
            std::array::from_fn(|i| {
                let current = (point[i] - self.point[i]) / dt.as_secs_f32();
                let old = self.velocity[i];
                if old == 0. {
                    current
                } else {
                    old + 0.25 * (current - old)
                }
            })
        };
        self.point = point;
        self.at = at;
    }
    pub fn released(self, at: Instant) -> [f32; 2] {
        if at.saturating_duration_since(self.last_move) >= SAMPLE_WINDOW {
            [0.; 2]
        } else {
            self.velocity
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Fling {
    key: Attachment,
    epoch: u64,
    axis: usize,
    start: Instant,
    curve: Curve,
    previous: f32,
    sampled_at: Instant,
    pending: Option<u64>,
}
impl Fling {
    pub(super) fn key(self) -> Attachment {
        self.key
    }
}
#[derive(Clone, Copy)]
struct Curve {
    ios: bool,
    seconds: f32,
    distance: f32,
}
enum Step {
    Wait,
    Stop,
    Move {
        next: f64,
        distance: f32,
        done: bool,
    },
}
impl Curve {
    #[cfg(test)]
    fn new(speed: f32) -> Option<Self> {
        Self::launch(speed, false)
    }
    fn launch(speed: f32, ios: bool) -> Option<Self> {
        if !speed.is_finite() || speed.abs() < 500. {
            return None;
        }
        // Same finite velocity envelope/trajectory as main's adaptive drag.
        let v = speed.clamp(-6000., 6000.);
        if ios {
            return Some(Self {
                ios,
                seconds: (v.abs() / (0.5 * IOS_DECAY)).ln() / IOS_DECAY,
                distance: v / IOS_DECAY,
            });
        }
        let seconds = DECELERATION_RATE
            * 0.35
            * (v.abs() / (0.015 * 51_890.203 / 0.35)).powf(1. / (DECELERATION_RATE - 1.));
        Some(Self {
            ios,
            seconds,
            distance: v * seconds / DECELERATION_RATE,
        })
    }
    fn velocity(self, elapsed: f32) -> f32 {
        if self.ios {
            self.distance * IOS_DECAY * (-IOS_DECAY * elapsed).exp()
        } else {
            self.distance * DECELERATION_RATE / self.seconds
                * (1. - (elapsed / self.seconds).min(1.)).powf(DECELERATION_RATE - 1.)
        }
    }
    fn sample(self, elapsed: Duration) -> (f32, bool) {
        if self.ios {
            let t = elapsed.as_secs_f32().min(self.seconds);
            return (
                -self.distance * (-IOS_DECAY * t).exp_m1(),
                t >= self.seconds,
            );
        }
        let t = (elapsed.as_secs_f32() / self.seconds).min(1.);
        (
            self.distance * (1. - (1. - t).powf(DECELERATION_RATE)),
            t >= 1.,
        )
    }
    fn step(self, elapsed: Duration, emitted: f32, pos: f64, range: f32) -> Step {
        let (distance, done) = self.sample(elapsed);
        let delta = distance - emitted;
        let next = moved_axis(pos, delta, range);
        if next == pos
            && (done || self.distance > 0. && pos == 0. || self.distance < 0. && pos == 1.)
        {
            Step::Stop
        } else if !done && (delta.abs() <= 0.5 || next == pos) {
            // No receipt without a commit. Retain the last *emitted* distance.
            Step::Wait
        } else {
            Step::Move {
                next,
                distance,
                done: done || next == 0. || next == 1.,
            }
        }
    }
}
impl Driver {
    pub fn release(&mut self, s: &Scene, velocity: [f32; 2], now: Instant, cx: &Context<'_, '_>) {
        let Some(Capture::Pan {
            key,
            primary: Some(axis),
            epochs,
            raw,
            version,
            locked,
            ..
        }) = self.capture.take()
        else {
            return;
        };
        let Some(p) = s.hits.scroll_port(key) else {
            return;
        };
        let [dx, dy] = components(velocity, locked);
        let v = p.vector(dx, dy);
        if p.view.policy.bounce && p.view.visual_epoch == version && raw != [0.; 2] {
            let pose = Self::elastic_pose(
                p,
                raw,
                Some(std::array::from_fn(
                    |i| if raw[i] != 0. { v[i] } else { 0. },
                )),
            );
            self.commit_pose(p, self.axes(p).map(|p| p.pos), Some(pose), cx);
            return;
        }
        let pos = self.axes(p).map(|p| p.pos);
        if p.view.axes[axis].epoch == epochs[axis]
            && p.view.range[axis] > 0.
            && (v[axis] > 0. && pos[axis] > 0. || v[axis] < 0. && pos[axis] < 1.)
        {
            self.fling = Curve::launch(v[axis], p.view.policy.ios).map(|curve| Fling {
                key,
                epoch: epochs[axis],
                axis,
                start: now,
                curve,
                previous: 0.,
                sampled_at: now,
                pending: None,
            });
        }
    }
    pub(super) fn reconcile_fling(&mut self, s: &Scene) {
        if let Some(f) = self.fling.as_mut() {
            if let Some(p) = s.hits.scroll_port(f.key)
                && p.view.policy.ios == f.curve.ios
                && p.view.axes[f.axis].epoch == f.epoch
                && p.view.range[f.axis] > 0.
            {
                if f.pending
                    .is_some_and(|serial| p.view.axes[f.axis].input >= serial)
                {
                    f.pending = None;
                }
            } else {
                self.interrupt();
            }
        }
    }
    pub fn tick(&mut self, s: &Scene, cx: &Context<'_, '_>, now: Instant) -> Option<Instant> {
        let mut f = self.fling?;
        // No input timer while presentation is stalled. Otherwise use the
        // existing output cadence without consuming animation opportunity IDs.
        if f.pending.is_some() {
            return None;
        }
        let period = cx.owner.pipe.lock().ok()?.clock.period();
        let due = f.sampled_at + period;
        if due > now {
            return Some(due);
        }
        self.interrupt();
        let p = s.hits.scroll_port(f.key)?;
        let mut pos = self.axes(p).map(|a| a.pos);
        f.sampled_at = now;
        match f.curve.step(
            now.saturating_duration_since(f.start),
            f.previous,
            pos[f.axis],
            p.view.range[f.axis],
        ) {
            Step::Wait => {
                self.fling = Some(f);
                return Some(now + period);
            }
            Step::Stop => (),
            Step::Move {
                next,
                distance,
                done,
            } => {
                let pose = if p.view.policy.bounce && (next == 0. || next == 1.) {
                    let elapsed = now.saturating_duration_since(f.start).as_secs_f32();
                    let v = f.curve.velocity(elapsed);
                    let mut raw = [0.; 2];
                    raw[f.axis] = f64::from(distance - f.previous)
                        - (pos[f.axis] - next) * f64::from(p.view.range[f.axis]);
                    let mut velocity = [0.; 2];
                    velocity[f.axis] = v;
                    Some(Self::elastic_pose(p, raw, Some(velocity)))
                } else {
                    None
                };
                pos[f.axis] = next;
                self.commit_pose(p, pos, pose, cx);
                if !done {
                    f.previous = distance;
                    f.pending = Some(self.serial);
                    self.fling = Some(f);
                }
            }
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sample_uses_real_time_and_a_paused_contact_has_no_release_velocity() {
        let t = Instant::now();
        let mut v = Velocity::new(t, [0., 60.]);
        v.moved(t + Duration::from_millis(1), [0., 55.]);
        assert_eq!(v.released(t + Duration::from_millis(2)), [0.; 2]);
        v.moved(t + Duration::from_millis(20), [0., 30.]);
        assert_eq!(v.released(t + Duration::from_millis(30)), [0., -1500.]);
        assert_eq!(v.released(t + Duration::from_millis(120)), [0.; 2]);
    }

    #[test]
    fn accumulated_bursts_noisy_release_and_reversal_match_main_filter() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut v = Velocity::new(t, [0.; 2]);
        for ms in 1..=4 {
            v.moved(at(ms), [0., ms as f32 * -4.]);
        }
        assert!((v.released(at(5))[1] + 4000.).abs() < 0.001);
        v.moved(at(14), [0., -15.]); // +100 px/s is not yet a reversal
        assert!((v.released(at(15))[1] + 2975.).abs() < 0.001);
        v.moved(at(24), [0., 105.]); // sustained, faster opposite motion
        assert!((v.released(at(25))[1] - 768.75).abs() < 0.001);
        v.moved(at(124), [0., 106.]);
        assert_eq!(v.released(at(125))[1], 0.);
        v.moved(at(134), [0., 101.]);
        assert!((v.released(at(135))[1] + 500.).abs() < 0.001);
    }

    #[test]
    fn elapsed_samples_match_main_curve_independent_of_cadence() {
        for speed in [499.99, -499.99, f32::NAN, f32::INFINITY] {
            assert!(Curve::new(speed).is_none());
        }
        // Sampled from AdaptiveScrollSimulation in main@1807828.
        for (speed, early, later, end) in [
            (500., 4.8771, 38.2275, 58.3223),
            (1000., 9.8522, 85.5807, 194.3136),
            (-1500., -14.8354, -133.8349, -392.8663),
            (16000., 59.7623, 576.3948, 4360.9595),
        ] {
            let curve = Curve::new(speed).unwrap();
            for (ms, expected) in [(10, early), (100, later)] {
                let (x, done) = curve.sample(Duration::from_millis(ms));
                assert!(!done && (x - expected).abs() < 0.002);
            }
            for steps in [&[16667][..], &[8333], &[7000, 100000, 11000]] {
                let mut elapsed = Duration::ZERO;
                let mut emitted = 0.;
                let mut pos = 0.5;
                for us in steps.iter().cycle() {
                    elapsed += Duration::from_micros(*us);
                    match curve.step(elapsed, emitted, pos, 20000.) {
                        Step::Move {
                            next,
                            distance,
                            done,
                        } => {
                            assert!((pos - next) * f64::from(speed) > 0.);
                            pos = next;
                            emitted = distance;
                            if done {
                                assert!(((0.5 - pos) * 20000. - f64::from(end)).abs() < 0.002);
                                break;
                            }
                        }
                        Step::Wait => (),
                        Step::Stop => {
                            assert!((emitted - end).abs() < 0.002);
                            break;
                        }
                    }
                    assert!(elapsed < Duration::from_secs(2));
                }
            }
        }
    }

    #[test]
    fn rounded_noop_waits_without_a_receipt_and_the_boundary_is_terminal() {
        let curve = Curve::new(1000.).unwrap();
        let sample = |ms, pos, range| curve.step(Duration::from_millis(ms), 0., pos, range);
        assert!(matches!(sample(10, 0.5, 1e18), Step::Wait));
        assert!(matches!(sample(100, 0.5, 1e18), Step::Move {next, ..} if next < 0.5));
        assert!(matches!(
            sample(100, 0.5, 100.),
            Step::Move {
                next: 0.,
                done: true,
                ..
            }
        ));
        assert!(matches!(sample(10, 0., 100.), Step::Stop));
        assert!(matches!(sample(1000, 0.5, 1e30), Step::Stop));
    }
}

#[test]
fn ios_integrates_signed_velocity_not_frame_count() {
    for speed in [1000., -1000.] {
        let c = Curve::launch(speed, true).unwrap();
        assert!((c.velocity(0.1) - speed * 0.998_f32.powi(100)).abs() < 0.01);
        assert!((c.sample(Duration::from_millis(100)).0 - 0.09063 * speed).abs() < 0.02);
        let (end, done) = c.sample(Duration::from_secs(8));
        assert!(done && (end.abs() - 499.).abs() < 0.01);
    }
}
