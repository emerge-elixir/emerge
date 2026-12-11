//! Monitor the leased connector, not all outputs on the card. Only a transition
//! starts a new output generation; a missing mode consumes no retry budget.
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Change {
    Suspend,
    Resume,
}
pub(super) struct Monitor {
    interval: Option<Duration>,
    next: Option<Instant>,
    suspended: bool,
}
impl Monitor {
    pub fn new(interval: Option<Duration>, now: Instant) -> Self {
        Self {
            interval,
            next: interval.map(|d| now + d),
            suspended: false,
        }
    }
    pub fn deadline(&self) -> Option<Instant> {
        self.next
    }
    pub fn suspended(&self) -> bool {
        self.suspended
    }
    pub fn poll(
        &mut self,
        now: Instant,
        available: impl FnOnce() -> Result<bool, String>,
    ) -> Result<Option<Change>, String> {
        if self.next.is_none_or(|at| at > now) {
            return Ok(None);
        }
        let present = available()?;
        // A forced EDID probe can itself take longer than the interval.
        self.next = self.interval.map(|d| now.max(Instant::now()) + d);
        if self.suspended == present {
            self.suspended = !present;
            Ok(Some(if present {
                Change::Resume
            } else {
                Change::Suspend
            }))
        } else {
            Ok(None)
        }
    }
    // HPD can race a blocking commit between periodic probes. If the cable was
    // already reinserted, allow one fresh handoff after an *installed* frame;
    // a rejected first handoff on a healthy connector is not a retry loop.
    pub fn failed_commit(
        &mut self,
        error: String,
        was_installed: bool,
        available: impl FnOnce() -> Result<bool, String>,
    ) -> Result<(), String> {
        if self.interval.is_none() || (available()? && !was_installed) {
            return Err(error);
        }
        self.suspended = true;
        self.next = self.interval.map(|d| Instant::now() + d);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn poll(m: &mut Monitor, present: bool) -> Option<Change> {
        m.poll(m.deadline().unwrap(), || Ok(present)).unwrap()
    }

    #[test]
    fn repeated_cable_cycles_have_one_suspend_and_one_new_handoff_each() {
        let now = Instant::now();
        let mut m = Monitor::new(Some(Duration::from_millis(750)), now);
        assert_eq!(m.poll(now, || panic!("early probe")).unwrap(), None);
        for _ in 0..3 {
            assert_eq!(poll(&mut m, true), None);
            assert_eq!(poll(&mut m, false), Some(Change::Suspend));
            // No retry budget and no catch-up polling during a long absence.
            let late = m.deadline().unwrap() + Duration::from_secs(86_400);
            assert_eq!(m.poll(late, || Ok(false)).unwrap(), None);
            assert!(m.suspended());
            assert!(m.deadline().unwrap() > late);
            assert_eq!(poll(&mut m, true), Some(Change::Resume));
            assert!(!m.suspended());
        }
    }
    #[test]
    fn commit_racing_disconnect_or_fast_replug_recovers_but_invalid_first_modeset_is_terminal() {
        for (installed, present) in [(true, true), (true, false), (false, false)] {
            let mut m = Monitor::new(Some(Duration::from_millis(50)), Instant::now());
            m.failed_commit("atomic commit".into(), installed, || Ok(present))
                .unwrap();
            assert!(m.suspended());
            assert_eq!(poll(&mut m, true), Some(Change::Resume));
            assert_eq!(
                m.failed_commit("fresh handoff".into(), false, || Ok(true)),
                Err("fresh handoff".into())
            );
        }
    }
    #[test]
    fn disabled_monitor_and_probe_errors_do_not_start_recovery() {
        let now = Instant::now();
        let mut m = Monitor::new(None, now);
        assert_eq!(m.poll(now, || panic!("disabled probe")).unwrap(), None);
        assert_eq!(
            m.failed_commit("failed".into(), true, || panic!("disabled probe")),
            Err("failed".into())
        );
        let mut m = Monitor::new(Some(Duration::from_millis(1)), now);
        assert!(
            m.poll(m.deadline().unwrap(), || Err("lease lost".into()))
                .is_err()
        );
        assert!(!m.suspended());
        assert!(
            m.failed_commit("commit".into(), true, || Err("card gone".into()))
                .is_err()
        );
    }
}
