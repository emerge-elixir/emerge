//! wl_callback timestamps have an unspecified epoch. Keep only a wrapping
//! difference for consecutive, uncapped animation opportunities. In particular
//! a GPU callback may precede the device thread's install report.
use std::time::Duration;

#[derive(Default)]
pub(super) struct Pulse {
    armed: Option<(u64, Option<u64>)>, // output generation, animation opportunity
    previous: Option<(u64, u64, u32)>,
}
impl Pulse {
    pub fn arm(&mut self, generation: u64, opportunity: Option<u64>) {
        self.armed = Some((generation, opportunity));
    }
    pub fn receive(&mut self, view: Option<u64>, capped: bool, ms: u32) -> Option<Observation> {
        let previous = self.previous.take();
        let (generation, opportunity) = self.armed.take().filter(|(g, _)| Some(*g) == view)?;
        self.previous = opportunity
            .filter(|_| !capped)
            .map(|id| (generation, id, ms));
        let interval = previous
            .zip(self.previous)
            .and_then(|((old, a, stamp), (_, b, _))| {
                (old == generation && a.checked_add(1) == Some(b))
                    .then(|| Duration::from_millis(u64::from(ms.wrapping_sub(stamp))))
            });
        Some(Observation { interval })
    }
}
pub(super) struct Observation {
    pub interval: Option<Duration>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callbacks_only_estimate_intervals_between_consecutive_uncapped_samples() {
        let mut p = Pulse::default();
        let mut feedback = |generation, id, view, capped, ms| {
            p.arm(generation, id);
            p.receive(Some(view), capped, ms).map(|s| s.interval)
        };
        assert_eq!(feedback(1, Some(1), 1, false, u32::MAX - 4), Some(None));
        assert_eq!(
            feedback(1, Some(2), 1, false, 3),
            Some(Some(Duration::from_millis(8)))
        );
        assert_eq!(feedback(1, Some(4), 1, false, 35), Some(None)); // no estimate from skipped opportunities
        assert_eq!(feedback(1, Some(5), 1, true, 85), Some(None));
        assert_eq!(feedback(1, Some(6), 1, false, 94), Some(None));
        assert_eq!(feedback(1, None, 1, false, 100), Some(None));
        assert_eq!(feedback(1, Some(7), 1, false, 112), Some(None));
        assert_eq!(feedback(1, Some(8), 2, false, 128), None);
        assert_eq!(feedback(2, Some(1), 2, false, 142), Some(None));
    }
}
