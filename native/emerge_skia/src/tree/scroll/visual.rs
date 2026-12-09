//! Transient pixels are not controller positions. The actor samples only the
//! scheduled ports, into ordinary immutable frames; replay never reads a clock.
use super::*;
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Elastic {
    pub offset: [f32; 2],
    pub velocity: Option<[f32; 2]>,
}
#[derive(Clone, Copy, Default)]
pub(crate) struct VisualInput {
    pub version: u64,
    pub epochs: [u64; 2],
    pub held: Option<bool>,
    // Current absolute resisted displacement and optional release velocity.
    pub elastic: Option<Elastic>,
}
#[derive(Clone, Copy)]
struct Spring {
    start: Instant,
    from: [f32; 2],
    velocity: [f32; 2],
}
#[derive(Default)]
pub(super) struct Visual {
    last: Option<Instant>,
    held: bool,
    spring: Option<Spring>,
    pub(super) listed: bool,
}
impl Visual {
    pub fn reset(&mut self, view: &mut View) {
        self.held = false;
        self.spring = None;
        view.elastic = [0.; 2];
    }
    pub fn activity(&mut self, now: Instant, view: &mut View) {
        self.last = Some(now);
        if view.policy.timed() {
            view.activity = 255;
        }
    }
    pub fn update(&mut self, input: VisualInput, view: &mut View, now: Instant) {
        if input.version != view.visual_epoch || input.epochs != view.axes.map(|p| p.epoch) {
            return;
        }
        if let Some(Elastic { offset, velocity }) = input.elastic
            && view.policy.bounce
        {
            if view.elastic == offset
                && velocity.is_none()
                && self.spring.is_none()
                && input.held.is_none()
            {
                return;
            }
            view.elastic = offset;
            self.spring = velocity.map(|velocity| Spring {
                start: now,
                from: offset,
                velocity,
            });
        }
        if let Some(held) = input.held {
            self.held = held;
            if !held && self.spring.is_none() && view.elastic != [0.; 2] {
                self.spring = Some(Spring {
                    start: now,
                    from: view.elastic,
                    velocity: [0.; 2],
                });
            }
        }
        self.activity(now, view);
    }
    fn live(&self, v: &View) -> bool {
        self.spring.is_some() || !self.held && v.activity != 0 && v.policy.timed()
    }
    pub(super) fn sample(
        &mut self,
        v: &mut View,
        now: Instant,
        period: Duration,
    ) -> Option<Instant> {
        if let Some(s) = self.spring {
            let t = now.saturating_duration_since(s.start).as_secs_f32();
            v.elastic = std::array::from_fn(|i| {
                let (from, v, t) = (f64::from(s.from[i]), f64::from(s.velocity[i]), f64::from(t));
                ((from + (v + 15. * from) * t) * (-15. * t).exp()) as f32
            });
            if t >= 1.2 || (t > 0.066 && v.elastic.iter().all(|v| v.abs() < 0.5)) {
                self.spring = None;
                v.elastic = [0.; 2];
            }
            self.activity(now, v);
        }
        let next = self.spring.map(|_| now + period);
        if !v.policy.timed() {
            v.activity = 0;
            return next;
        }
        let Some(last) = self.last else {
            v.activity = 0;
            return next;
        };
        if self.held || next.is_some() {
            v.activity = 255;
            return next;
        }
        let begin = last + Duration::from_millis(v.policy.hide_after.into());
        if now < begin {
            v.activity = 255;
            return Some(begin);
        }
        let end = begin + Duration::from_millis(v.policy.fade.into());
        if now >= end {
            v.activity = 0;
            return None;
        }
        v.activity =
            (255. * (end - now).as_secs_f64() * 1000. / f64::from(v.policy.fade)).round() as u8;
        Some((now + period).min(end))
    }
}
impl Ports {
    pub(super) fn schedule(&mut self, k: Key) {
        let s = self.states.get_mut(&k).expect("settled scroll port");
        if !s.visual.listed && s.visual.live(&s.view) {
            self.active.push(k);
            s.visual.listed = true;
        }
    }
}
impl Tree {
    pub(crate) fn sample_scroll(
        &mut self,
        now: Instant,
        period: Duration,
    ) -> (bool, Option<Instant>) {
        let mut deadline = None;
        let mut changed = false;
        let mut i = 0;
        while i < self.layers.scroll.active.len() {
            let k = self.layers.scroll.active[i];
            let s = self.layers.scroll.states.get_mut(&k).unwrap();
            if self.elements.slots[k].private() {
                s.visual.listed = false;
                self.layers.scroll.active.swap_remove(i);
                continue;
            }
            let old = s.view;
            if let Some(at) = s.visual.sample(&mut s.view, now, period) {
                i += 1;
                deadline = Some(deadline.map_or(at, |d: Instant| d.min(at)));
            } else {
                s.visual.listed = false;
                self.layers.scroll.active.swap_remove(i);
            }
            if s.view != old {
                self.scroll_pixels_changed(k);
                changed = true;
            }
        }
        (changed, deadline)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn held_activity_waits_for_release_then_samples_one_absolute_fade() {
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let mut v = View::default();
        v.policy.thumb.mode = Visibility::Active;
        v.policy.hide_after = 40;
        v.policy.fade = 100;
        let mut m = Visual::default();
        let period = Duration::from_millis(8);
        let input = |held| VisualInput {
            held: Some(held),
            ..Default::default()
        };
        assert_eq!(m.sample(&mut v, t, period), None);
        m.update(input(true), &mut v, t);
        assert_eq!(m.sample(&mut v, at(700), period), None);
        assert_eq!(v.activity, 255);
        m.update(input(false), &mut v, at(700));
        assert_eq!(m.sample(&mut v, at(701), period), Some(at(740)));
        assert_eq!(m.sample(&mut v, at(790), period), Some(at(798)));
        assert_eq!(v.activity, 128);
        m.activity(at(800), &mut v);
        assert_eq!(m.sample(&mut v, at(810), period), Some(at(840)));
        v.policy.fade = 0;
        assert_eq!(m.sample(&mut v, at(840), period), None);
        assert_eq!(v.activity, 0);
    }
}
