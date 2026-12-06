//! Soft keys keep the focused recipient. Each pressed source owns only its
//! installed attachment, position and next deadline, not a scene or a timer thread.
use super::super::{Bundle, Owner};
use super::*;
use crate::input::TouchPhase;
use crate::tree::{
    Listener,
    interaction::styles::SOFT_CONTACTS,
    key_bindings::{Hold, VirtualKey},
};
use arrayvec::ArrayVec;
use std::time::Duration;

rustler::atoms! { virtual_key_hold }
type Spec = VirtualKey<Box<str>>;
fn spec(s: &Scene, k: Attachment) -> Option<&Spec> {
    s.navigation.as_ref()?.virtual_key(k)
}
fn pick(s: &Scene, at: [f32; 2], source: Source) -> Option<Listener> {
    match source {
        Source::Mouse => s
            .hits
            .match_at(s.viewport, at[0], at[1], Actions::PRIMARY_PRESS),
        Source::Touch(_) => s.hits.listener_at(s.viewport, at[0], at[1]),
    }
    .filter(|l| l.actions.has(Actions::VIRTUAL))
}
#[derive(Clone, Copy)]
struct Held {
    source: Source,
    key: Attachment,
    id: u64,
    at: [f32; 2],
    styled: Option<Attachment>,
    clock: HoldClock,
}
impl Held {
    fn inside(self, scene: &Scene) -> bool {
        pick(scene, self.at, self.source).is_some_and(|l| l.key == self.key)
    }
}
#[derive(Clone, Copy)]
struct HoldClock {
    fired: bool,
    due: Option<Instant>,
}
impl HoldClock {
    fn new(now: Instant, v: &Spec) -> Self {
        Self {
            fired: false,
            due: (v.hold != Hold::None).then(|| now + Duration::from_millis(v.hold_ms.into())),
        }
    }
    // At most one action per opportunity, never a burst of missed repeats.
    fn fire(&mut self, now: Instant, spec: &Spec) -> bool {
        if self.due.is_none_or(|d| d > now) {
            return false;
        }
        self.fired = true;
        self.due =
            (spec.hold == Hold::Repeat).then(|| now + Duration::from_millis(spec.repeat_ms.into()));
        true
    }
}
#[derive(Default)]
pub(super) struct Contacts(ArrayVec<Held, SOFT_CONTACTS>);
impl Contacts {
    pub fn deadline(&self) -> Option<Instant> {
        self.0.iter().filter_map(|h| h.clock.due).min()
    }
    #[cfg(all(feature = "wayland", target_os = "linux"))]
    pub fn remap(&mut self, map: impl Fn([f32; 2]) -> [f32; 2]) {
        for h in &mut self.0 {
            h.at = map(h.at)
        }
    }
}
impl Dispatcher {
    fn soft_feedback(&mut self, owner: &Owner) {
        let next = self.soft.0.iter().filter_map(|h| h.styled).collect();
        if self.styles.soft_down != next {
            self.styles.soft_down = next;
            self.post_style(owner)
        }
    }
    pub(super) fn clear_soft(&mut self, source: Option<Source>, owner: &Owner) {
        if self.soft.0.is_empty() {
            return;
        }
        self.soft
            .0
            .retain(|h| source.is_some_and(|s| h.source != s));
        self.soft_feedback(owner)
    }
    pub(super) fn install_soft(&mut self, old: Option<&Bundle>, new: &Bundle, owner: &Owner) {
        let s = &new.scene;
        if self.soft.0.is_empty()
            || old.is_some_and(|o| {
                o.id.generation == new.id.generation && o.scene.same_hover_frame(s)
            })
        {
            return;
        }
        self.soft.0.retain(|h| {
            h.styled = h
                .styled
                .filter(|k| Self::pressed_target(s, h.at) == Some(*k));
            old.and_then(|o| spec(&o.scene, h.key))
                .zip(spec(s, h.key))
                .is_some_and(|(a, b)| std::ptr::eq(a, b) || a == b)
                && h.inside(s)
        });
        self.soft_feedback(owner)
    }
    pub(super) fn soft_contact(
        &mut self,
        s: &Scene,
        source: Source,
        phase: TouchPhase,
        at: [f32; 2],
        now: Instant,
        cx: &Context,
    ) -> Result<bool, &'static str> {
        use TouchPhase::*;
        if self.soft.0.is_empty() && !s.navigation.as_ref().is_some_and(|n| n.has_virtual_keys()) {
            return Ok(false);
        }
        let i = self.soft.0.iter().position(|h| h.source == source);
        if phase == Down {
            if i.is_some() {
                return Ok(true);
            }
            if self.blurred || self.gesture.is_some_and(|g| g.contact_sample().0 == source) {
                return Ok(false);
            }
            let Some(l) = pick(s, at, source) else {
                return Ok(false);
            };
            let Some(v) = spec(s, l.key) else {
                return Ok(false);
            };
            let styled = Self::pressed_target(s, at);
            self.soft
                .0
                .try_push(Held {
                    source,
                    key: l.key,
                    id: l.id,
                    at,
                    styled,
                    clock: HoldClock::new(now, v),
                })
                .map_err(|_| "too many simultaneous virtual key contacts")?;
            if self.gesture.is_none() {
                self.interrupt_momentum(cx.owner)
            }
        } else if let Some(i) = i {
            let h = &mut self.soft.0[i];
            h.at = at;
            h.styled = h.styled.filter(|k| Self::pressed_target(s, at) == Some(*k));
            let inside = phase != Cancel && h.inside(s);
            if phase != Move || !inside {
                let mut h = self.soft.0.remove(i);
                self.soft_feedback(cx.owner);
                if phase == Up
                    && inside
                    && !h.clock.fired
                    && let Some(v) = spec(s, h.key)
                {
                    if h.clock.fire(now, v) && v.hold == Hold::Event {
                        cx.bare(h.id, virtual_key_hold())
                    } else {
                        self.soft_tap(s, v, cx)?
                    }
                }
            }
        } else {
            return Ok(false);
        }
        if source == Source::Mouse {
            self.styles.over = Self::hover(s, Some(at));
            self.post_style(cx.owner)
        }
        self.soft_feedback(cx.owner);
        Ok(true)
    }
    pub(super) fn tick_soft(&mut self, s: &Scene, cx: &Context, now: Instant) {
        while let Some((i, _)) = self
            .soft
            .0
            .iter()
            .enumerate()
            .filter_map(|(i, h)| Some((i, h.clock.due.filter(|d| *d <= now)?)))
            .min_by_key(|(_, d)| *d)
        {
            let h = &mut self.soft.0[i];
            let key = h.key;
            let source = h.source;
            let Some(v) = spec(s, key) else {
                self.soft.0.remove(i);
                self.soft_feedback(cx.owner);
                continue;
            };
            h.clock.fire(now, v);
            if v.hold == Hold::Event {
                cx.bare(h.id, virtual_key_hold())
            } else if let Err(why) = self.soft_tap(s, v, cx) {
                self.clear_soft(Some(source), cx.owner);
                if let Some(pid) = *cx.owner.log.lock().unwrap_or_else(|l| l.into_inner()) {
                    let _ = cx.env.send(
                        &pid,
                        (
                            super::super::emerge_skia_log(),
                            super::super::error(),
                            "virtual_key",
                            why,
                        ),
                    );
                }
            }
        }
    }
    fn soft_tap(&mut self, s: &Scene, v: &Spec, cx: &Context) -> Result<(), &'static str> {
        let key_target = cx
            .pid
            .filter(|_| self.observer.accepts_mask(input::INPUT_MASK_KEY));
        let text_target = cx
            .pid
            .filter(|_| self.observer.accepts_mask(input::INPUT_MASK_CODEPOINT));
        let raw_key = |action| {
            if let (Some(key), Some(pid)) = (v.key, key_target) {
                cx.raw(
                    pid,
                    InputEvent::Key {
                        key,
                        action,
                        mods: v.mods,
                    },
                )
            }
        };
        let focus = self.focus;
        // A synthetic pair cannot complete a physical press of the same key,
        // or consume a pending physical text commit.
        let physical = v.key.map(|_| std::mem::take(&mut self.keyboard));
        let result = (|| {
            let handled = if let Some(key) = v.key {
                raw_key(input::ACTION_PRESS);
                self.key_event(s, key, input::ACTION_PRESS, v.mods, cx)?
            } else {
                false
            };
            let mut edit = Ok(());
            if let Some(text) = &v.text {
                if let Some(pid) = text_target {
                    cx.raw(
                        pid,
                        InputEvent::TextCommit {
                            text: text.to_string(),
                            mods: v.mods,
                        },
                    );
                }
                if !handled {
                    edit = self.commit_text(s, text, v.mods, cx)
                }
            }
            if let Some(key) = v.key {
                raw_key(input::ACTION_RELEASE);
                self.key_event(s, key, input::ACTION_RELEASE, v.mods, cx)?;
            }
            edit
        })();
        if let Some(physical) = physical
            && self.focus == focus
        {
            self.keyboard = physical
        }
        result
    }
}

#[cfg(test)]
#[test]
fn a_late_hold_ticks_once_and_only_repeat_rearms() {
    let t = Instant::now();
    for hold in [Hold::None, Hold::Event, Hold::Repeat] {
        let spec = Spec {
            key: None,
            text: Some("x".into()),
            mods: 0,
            hold,
            hold_ms: 350,
            repeat_ms: 40,
        };
        let mut clock = HoldClock::new(t, &spec);
        assert!(!clock.fire(t + Duration::from_millis(349), &spec));
        let late = t + Duration::from_secs(3);
        assert_eq!(clock.fire(late, &spec), hold != Hold::None);
        assert_eq!(clock.fired, hold != Hold::None);
        assert!(!clock.fire(late, &spec));
        assert_eq!(
            clock.fire(late + Duration::from_millis(40), &spec),
            hold == Hold::Repeat
        );
    }
}
