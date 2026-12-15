//! Numeric prediction lives on the installed attachment, never on a shared
//! attribute block. The tree consumes a coalesced value for layout; old frames
//! may still dispatch to their endpoint after a replacement is prepared.
use super::{Attachment, Attrs, Tree, storage};
use crate::keys::CanonicalKey as Key;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Range {
    min: f64,
    max: f64,
    step: f64,
}
impl super::Elements {
    // Semantic rail/filled/thumb slots are the public order, not ordinals in
    // the merged paint order. A ghost retains its displayed role. A claimed
    // thumb need not be present in a departing slider.
    pub(super) fn slider_slot(&self, k: super::Key, role: usize) -> Option<super::Key> {
        if self.slots[k].private() {
            return self
                .children(k)
                .iter()
                .copied()
                .find(|&c| self.ghost_look(c).and_then(|s| s.slider_role) == Some(role));
        }
        self.attrs
            .version
            .as_ref()
            .and_then(|v| v.public(k))
            .map_or_else(
                || self.children(k).get(role),
                |r| r.children.edges().children().get(role),
            )
            .copied()
    }
    pub(super) fn slider_role(&self, k: super::Key, c: super::Key) -> usize {
        self.ghost_look(c)
            .and_then(|s| s.slider_role)
            .unwrap_or_else(|| {
                (0..3)
                    .find(|&i| self.slider_slot(k, i) == Some(c))
                    .expect("declared slider slot")
            })
    }
}
impl Attrs {
    // A reflow driver needs shape_at[0] for change timing and [3] for its
    // allocation mask. Keep the range in the slider's unused leaf payload.
    pub(super) fn slider_param_mut(&mut self, tag: u8) -> &mut u32 {
        match tag {
            80 | 81 => &mut self.leaf.0[usize::from(tag - 80)],
            82 | 83 => &mut self.shape_at[usize::from(tag - 81)],
            _ => unreachable!(),
        }
    }
    pub(super) fn slider_params(&self, raw: &[u8]) -> Result<(Range, f64), &'static str> {
        let [min, max] = self.leaf.0;
        let [_, value, step, _] = self.shape_at;
        let offsets = [min, max, value, step];
        if offsets.contains(&0) {
            return Err("missing slider range, value or step");
        }
        let [min, max, value, step] =
            offsets.map(|at| f64::from_be_bytes(raw[at as usize..][..8].try_into().unwrap()));
        if min >= max || step < 0. {
            return Err("invalid slider range or step");
        }
        let range = Range { min, max, step };
        Ok((range, range.normalize(value)))
    }
}
impl Range {
    // Work in half units if subtracting two finite endpoints overflows.
    fn scale(self) -> f64 {
        if (self.max - self.min).is_finite() {
            1.
        } else {
            0.5
        }
    }
    fn normalize(self, value: f64) -> f64 {
        let value = value.clamp(self.min, self.max);
        if self.step == 0. {
            return value;
        }
        let s = self.scale();
        let units = (value * s - self.min * s) / (self.step * s);
        if !units.is_finite() {
            return value;
        }
        ((self.min * s + units.round() * (self.step * s)) / s).clamp(self.min, self.max)
    }
    pub(super) fn fraction(self, v: f64) -> f32 {
        let s = self.scale();
        ((v * s - self.min * s) / (self.max * s - self.min * s)) as f32
    }
    fn at(self, r: f64) -> f64 {
        let r = r.clamp(0., 1.);
        if r == 0. {
            return self.min;
        }
        if r == 1. {
            return self.max;
        }
        let s = self.scale();
        (self.min * s + r * (self.max * s - self.min * s)) / s
    }
    fn advance(self, v: f64, steps: f64) -> f64 {
        let s = self.scale();
        let delta = if self.step > 0. {
            self.step * s
        } else {
            (self.max * s - self.min * s) / 100.
        };
        (v * s + steps * delta) / s
    }
}
const COUNT: usize = 1024;
const ENDPOINT: usize = 512;
const HISTORY: usize = COUNT * size_of::<(Instant, f64)>() + 512;
pub(crate) const DEFAULT_TTL: Duration = Duration::from_millis(100);
pub(crate) fn receipt_window(period: Option<Duration>) -> Duration {
    period.filter(|p| !p.is_zero()).map_or(DEFAULT_TTL, |p| {
        p.saturating_mul(4)
            .clamp(Duration::from_millis(40), Duration::from_millis(400))
    })
}
pub(super) const RESIDENT: usize = ENDPOINT + HISTORY;
type Link = Option<(Attachment, Arc<Endpoint>)>;
struct History {
    entries: Mutex<VecDeque<(Instant, f64)>>,
    _grant: storage::Grant,
}
impl History {
    fn entries(&self, now: Instant) -> std::sync::MutexGuard<'_, VecDeque<(Instant, f64)>> {
        let mut h = self.entries.lock().unwrap();
        while h.front().is_some_and(|(t, _)| *t <= now) {
            h.pop_front();
        }
        h
    }
}
struct Prediction {
    value: f64,
    queued: bool,
    next: Link,
}
pub(crate) struct Endpoint {
    range: Range,
    state: Mutex<Prediction>,
    history: Option<Arc<History>>,
    _grant: storage::Grant,
}
pub(super) struct Mounted {
    pub input: Arc<Endpoint>,
    pub fraction: f32,
    pub layout_dirty: bool,
}
impl Mounted {
    pub fn prepare(
        range: Range,
        value: f64,
        new_history: bool,
        a: &mut storage::Allowance,
    ) -> Result<Self, String> {
        let grant = a.reserve(ENDPOINT)?;
        let history = if new_history {
            let grant = a.reserve(HISTORY)?;
            Some(Arc::new(History {
                entries: Mutex::new(VecDeque::with_capacity(COUNT)),
                _grant: grant,
            }))
        } else {
            None
        };
        Ok(Self {
            fraction: range.fraction(value),
            layout_dirty: true,
            input: Arc::new(Endpoint {
                range,
                history,
                _grant: grant,
                state: Mutex::new(Prediction {
                    value,
                    queued: false,
                    next: None,
                }),
            }),
        })
    }
    pub fn replaces(&mut self, old: &Self, now: Instant) -> bool {
        if self.input.range != old.input.range {
            return true;
        }
        let history = old.input.history.as_ref().unwrap();
        let ep = Arc::get_mut(&mut self.input).unwrap();
        let value = ep.state.get_mut().unwrap().value;
        let predicted = old.input.state.lock().unwrap().value;
        let mut h = history.entries(now);
        if let Some(i) = h
            .iter()
            .position(|(expires, v)| *expires > now && same(*v, value))
        {
            h.drain(..=i);
            return false;
        }
        if same(predicted, value) {
            return false;
        }
        ep.history = Some(history.clone());
        true
    }
}
#[derive(Default)]
pub(crate) struct Inbox(Mutex<Link>);
#[derive(Clone, Copy)]
pub(crate) enum Edit {
    Point(f64),
    Min,
    Max,
    Steps(f64),
}
impl Edit {
    pub fn key(key: Key) -> Option<Self> {
        Some(match key {
            Key::Home => Self::Min,
            Key::End => Self::Max,
            Key::ArrowUp | Key::ArrowRight => Self::Steps(1.),
            Key::ArrowDown | Key::ArrowLeft => Self::Steps(-1.),
            Key::PageUp => Self::Steps(10.),
            Key::PageDown => Self::Steps(-10.),
            _ => return None,
        })
    }
}
fn same(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= f64::EPSILON
}
impl Inbox {
    pub fn edit(
        &self,
        k: Attachment,
        e: &Arc<Endpoint>,
        edit: Edit,
        receipt: Option<Duration>,
        send: impl FnOnce(f64),
    ) -> Result<bool, &'static str> {
        let mut p = e.state.lock().unwrap();
        let r = e.range;
        let v = match edit {
            Edit::Point(ratio) => r.at(ratio),
            Edit::Min => r.min,
            Edit::Max => r.max,
            Edit::Steps(n) => r.advance(p.value, n),
        };
        let v = r.normalize(v);
        if same(v, p.value) {
            return Ok(false);
        }
        if let Some(ttl) = receipt {
            let now = Instant::now();
            let mut h = e.history.as_ref().unwrap().entries(now);
            if h.len() == COUNT {
                return Err("pending slider callbacks exceed receipt capacity");
            }
            h.push_back((now + ttl, v));
        }
        p.value = v;
        if !p.queued {
            p.queued = true;
            p.next = self.0.lock().unwrap().replace((k, e.clone()));
        }
        drop(p);
        if receipt.is_some() {
            send(v);
        }
        Ok(true)
    }
    pub fn collect(&self, t: &mut Tree) -> bool {
        let mut head = self.0.lock().unwrap().take();
        let mut changed = false;
        while let Some((k, e)) = head {
            let mut p = e.state.lock().unwrap();
            p.queued = false;
            head = p.next.take();
            let f = e.range.fraction(p.value);
            drop(p);
            if t.elements.accepts_input(k)
                && let Some(m) = t.elements.sliders.get_mut(&k.0)
                && Arc::ptr_eq(&m.input, &e)
                && m.fraction != f
            {
                m.fraction = f;
                m.layout_dirty = true;
                t.elements.touch(k.0);
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_receipts_refuse_before_edit_or_send_and_expire_at_the_deadline() {
        for (ms, expected) in [
            (None, 100),
            (Some(0), 100),
            (Some(8), 40),
            (Some(30), 120),
            (Some(200), 400),
        ] {
            assert_eq!(
                receipt_window(ms.map(Duration::from_millis)),
                Duration::from_millis(expected)
            );
        }
        let mut funds = storage::Quota::detached_inline().allowance();
        let r = Range {
            min: 0.,
            max: 100.,
            step: 5.,
        };
        let owner = Mounted::prepare(r, 0., true, &mut funds).unwrap();
        let inbox = Inbox::default();
        let k = Attachment::default();
        for i in 0..COUNT {
            assert!(
                inbox
                    .edit(
                        k,
                        &owner.input,
                        Edit::Point(if i % 2 == 0 { 1. } else { 0. }),
                        Some(DEFAULT_TTL),
                        |_| {}
                    )
                    .unwrap()
            );
        }
        assert!(
            inbox
                .edit(k, &owner.input, Edit::Max, Some(DEFAULT_TTL), |_| panic!(
                    "refused callback"
                ))
                .is_err()
        );
        assert_eq!(owner.input.state.lock().unwrap().value, 0.);
        let history = owner.input.history.as_ref().unwrap();
        let expires = history.entries.lock().unwrap().back().unwrap().0;
        assert!(
            !history
                .entries(expires - Duration::from_nanos(1))
                .is_empty()
        );
        assert!(history.entries(expires).is_empty());
        assert!(
            inbox
                .edit(
                    k,
                    &owner.input,
                    Edit::Max,
                    Some(DEFAULT_TTL),
                    |v| assert_eq!(v, 100.)
                )
                .unwrap()
        );
    }
}
