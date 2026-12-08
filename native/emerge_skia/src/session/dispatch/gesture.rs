//! One physical source owns a contact. Mouse and touch share decisions, not
//! synthetic raw events. Only an accepted content pan can launch momentum.
use super::*;
use crate::{
    input::TouchPhase,
    session::scroll::{Driver, PAN_SLOP, Velocity},
    tree::Listener,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Mouse,
    Touch(u64),
}
pub(super) fn sample(event: &InputEvent) -> Option<(Source, TouchPhase, [f32; 2])> {
    use TouchPhase::*;
    Some(match event {
        InputEvent::Touch { id, phase, x, y } => (Source::Touch(*id), *phase, [*x, *y]),
        InputEvent::CursorButton {
            button,
            action,
            x,
            y,
            ..
        } if button == input::pointer::BUTTON_LEFT => (
            Source::Mouse,
            if *action == input::ACTION_PRESS {
                Down
            } else {
                Up
            },
            [*x, *y],
        ),
        InputEvent::CursorPos { x, y } => (Source::Mouse, Move, [*x, *y]),
        _ => return None,
    })
}
#[derive(Clone, Copy)]
enum Mode {
    Pending,
    Editor,
    Slider,
    Scroll,
    Drag,
    Swipe(usize),
    Suppressed,
}
#[derive(Clone, Copy)]
pub(super) struct Gesture {
    source: Source,
    mode: Mode,
    listener: Option<Listener>,
    port: bool,
    tap: bool,
    origin: [f32; 2],
    last: [f32; 2],
    start: Instant,
    velocity: Velocity,
}
rustler::atoms! {drag, start, end_phase="end", swipe_left, swipe_right, swipe_up, swipe_down}
#[derive(rustler::NifMap)]
struct Drag {
    phase: Atom,
    x: f64,
    y: f64,
}
#[derive(rustler::NifMap)]
struct Swipe {
    start: Position,
    end: Position,
    duration_ms: f64,
}
fn drag_event(cx: &Context<'_, '_>, t: Listener, phase: Atom) {
    let [x, y] = t.local;
    cx.payload(t.id, drag(), Drag { phase, x, y });
}
fn swipe_direction(axis: usize, d: f32) -> (u32, Atom) {
    match (axis, d > 0.) {
        (0, false) => (Actions::LEFT, swipe_left()),
        (0, true) => (Actions::RIGHT, swipe_right()),
        (_, false) => (Actions::UP, swipe_up()),
        (_, true) => (Actions::DOWN, swipe_down()),
    }
}
const SWIPE_SLOP: f32 = 10.;
// With a directional listener, wait for intent rather than assigning a
// diagonal wobble to either the scrollport or the swipe.
fn direction([dx, dy]: [f32; 2]) -> Option<usize> {
    let (x, y) = (dx.abs(), dy.abs());
    if x >= 1.25 * y && x - y >= 6. {
        Some(0)
    } else if y >= 1.25 * x && y - x >= 6. {
        Some(1)
    } else {
        None
    }
}
impl Gesture {
    pub(super) fn contact_sample(self) -> (Source, [f32; 2]) {
        (self.source, self.last)
    }
    pub(super) fn sliding(self) -> Option<Attachment> {
        self.listener
            .filter(|_| matches!(self.mode, Mode::Slider))
            .map(|l| l.key)
    }
    pub(super) fn editing(&self) -> Option<Attachment> {
        self.listener
            .filter(|t| {
                matches!(self.mode, Mode::Editor)
                    || (matches!(self.mode, Mode::Pending) && t.actions.has(Actions::EDITOR))
            })
            .map(|l| l.key)
    }
    pub(super) fn interrupt_velocity(&mut self) {
        self.velocity = Velocity::new(Instant::now(), self.last);
    }
    pub(super) fn suppress(&mut self) {
        self.mode = Mode::Suppressed;
        self.listener = None;
    }
    fn target(self, s: &Scene, at: [f32; 2]) -> Option<Listener> {
        let old = self.listener?;
        s.hits
            .captured(old.key, at[0], at[1])
            .filter(|h| match self.mode {
                Mode::Drag => h.actions.drag(),
                Mode::Slider => h.actions.has(Actions::SLIDER),
                Mode::Editor => h.actions.has(Actions::EDITOR),
                Mode::Swipe(_) => h.actions.swipes(),
                _ => h.actions.same_behavior(old.actions),
            })
    }
    pub(super) fn valid(self, s: &Scene, driver: &Driver) -> bool {
        match self.mode {
            Mode::Scroll => driver.has_capture(),
            Mode::Pending => {
                (!self.port || driver.has_capture())
                    && (self.listener.is_none() || self.target(s, self.last).is_some())
            }
            Mode::Swipe(_) | Mode::Drag | Mode::Editor | Mode::Slider => {
                self.target(s, self.last).is_some()
            }
            Mode::Suppressed => true,
        }
    }
}
impl Dispatcher {
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    pub fn remap(
        &mut self,
        map: impl Fn([f32; 2]) -> [f32; 2],
        contact: impl FnOnce(u64) -> Option<[f32; 2]>,
    ) {
        self.mouse.remap(&map);
        self.soft.remap(&map);
        self.scroll.remap(&map);
        if let Some(g) = &mut self.gesture {
            let last = match g.source {
                Source::Touch(id) => contact(id),
                Source::Mouse => None,
            };
            g.origin = map(g.origin);
            g.last = last.unwrap_or_else(|| map(g.last));
            g.velocity.remap(map);
        }
    }
    pub(super) fn cancel_contact(
        &mut self,
        s: &Scene,
        source: Option<Source>,
        cx: &Context<'_, '_>,
    ) {
        if self
            .gesture
            .is_some_and(|g| source.is_some_and(|k| k != g.source))
        {
            return;
        }
        if let Some(g) = self.gesture.take()
            && matches!(g.mode, Mode::Drag)
            && let Some(h) = g.target(s, g.last)
        {
            drag_event(cx, h, input::cancel());
        }
        self.scroll.stop_elastic(cx.owner, None);
        self.scroll.cancel();
    }
    pub(super) fn contact(
        &mut self,
        s: &Scene,
        source: Source,
        phase: TouchPhase,
        at: [f32; 2],
        now: Instant,
        cx: &Context<'_, '_>,
    ) -> Result<(), &'static str> {
        use TouchPhase::*;
        let [x, y] = at;
        let press_target = || {
            if source == Source::Mouse {
                s.hits.match_at(s.viewport, x, y, Actions::PRIMARY_PRESS)
            } else {
                s.hits.listener_at(s.viewport, x, y)
            }
        };
        if phase == Down {
            if self.gesture.is_some() {
                return Ok(());
            }
            let chrome = self.scroll.press(s, x, y, cx);
            let listener = press_target();
            if !chrome {
                let focus = listener.and_then(|t| s.navigation.as_ref()?.get(t.key));
                let pick = listener
                    .filter(|t| source == Source::Mouse && t.actions.has(Actions::EDITOR))
                    .and_then(|t| {
                        let word = self.clicks.press(t.key, (x, y), now);
                        s.navigation.as_ref()?.pick(
                            t.key,
                            t.local,
                            word,
                            cx.mods & input::MOD_SHIFT != 0,
                        )
                    });
                self.focus_field(s, focus, source != Source::Mouse, pick, cx);
            }
            let mode = if chrome {
                Mode::Scroll
            } else if listener.is_some_and(|t| t.actions.has(Actions::SLIDER)) {
                self.scroll.cancel();
                Mode::Slider
            } else if source == Source::Mouse
                && listener.is_some_and(|t| t.actions.has(Actions::EDITOR))
            {
                self.scroll.cancel();
                Mode::Editor
            } else if let Some(t) = listener.filter(|t| t.actions.drag()) {
                self.scroll.stop_elastic(cx.owner, None);
                self.scroll.cancel();
                drag_event(cx, t, start());
                Mode::Drag
            } else {
                Mode::Pending
            };
            self.gesture = Some(Gesture {
                source,
                mode,
                port: self.scroll.has_capture(),
                tap: true,
                listener,
                origin: at,
                last: at,
                start: now,
                velocity: Velocity::new(now, at),
            });
            if let Some(t) = listener.filter(|_| matches!(mode, Mode::Slider)) {
                self.slider_point(s, t, cx)?;
            }
            return Ok(());
        }
        let Some(mut g) = self.gesture.filter(|g| g.source == source) else {
            return Ok(());
        };
        if phase == Cancel {
            self.cancel_contact(s, Some(source), cx);
            return Ok(());
        }
        // A contact up may carry its last displacement without a separate move.
        // Never synthesize a drag :move or a hover from that release.
        if at != g.last
            && (phase == Move
                || phase == Up
                    && (source != Source::Mouse
                        || self.scroll.panning()
                        || matches!(g.mode, Mode::Editor)))
        {
            match g.mode {
                Mode::Pending | Mode::Scroll => {
                    let swipes = g.listener.is_some_and(|t| t.actions.swipes());
                    let [dx, dy] = [x - g.origin[0], y - g.origin[1]];
                    if (swipes || g.port || source != Source::Mouse) && dx.hypot(dy) >= PAN_SLOP {
                        g.tap = false;
                    }
                    let intent = direction([dx, dy]);
                    if matches!(g.mode, Mode::Scroll) || !swipes || intent.is_some() {
                        if self.scroll.motion(s, x, y, swipes, cx) {
                            g.velocity.moved(now, at);
                            g.mode = Mode::Scroll;
                        } else if !g.tap {
                            let axis = intent.unwrap_or(usize::from(dy.abs() >= dx.abs()));
                            let mask = if axis == 0 {
                                Actions::LEFT | Actions::RIGHT
                            } else {
                                Actions::UP | Actions::DOWN
                            };
                            g.mode = if g.listener.is_some_and(|t| t.actions.has(mask)) {
                                Mode::Swipe(axis)
                            } else {
                                Mode::Suppressed
                            };
                            self.scroll.cancel();
                        }
                    }
                }
                Mode::Slider if phase == Move => {
                    if let Some(t) = g.target(s, at) {
                        self.slider_point(s, t, cx)?;
                    }
                }
                Mode::Editor => {
                    if let Some(t) = g.target(s, at)
                        && !self.clicks.preserve_word(t.key, (x, y))
                    {
                        self.pick_text(s, t, false, true, cx);
                        g.tap = false;
                    }
                }
                Mode::Drag if phase == Move => {
                    if let Some(t) = g.target(s, at) {
                        drag_event(cx, t, input::move_touch());
                    }
                }
                _ => (),
            }
            g.last = at;
        }
        if phase != Up {
            self.gesture = Some(g);
            return Ok(());
        }
        self.gesture = None;
        match g.mode {
            Mode::Scroll => {
                // The protocol timestamp preserves input intervals even if a
                // queued press reached us late. Never arm a future trajectory.
                self.scroll
                    .release(s, g.velocity.released(now), now.min(Instant::now()), cx);
            }
            Mode::Drag => {
                if let Some(t) = g.target(s, at) {
                    drag_event(cx, t, end_phase());
                }
            }
            Mode::Swipe(axis) => {
                let d = at[axis] - g.origin[axis];
                let (flag, kind) = swipe_direction(axis, d);
                if d.abs() >= SWIPE_SLOP
                    && let Some(start) = g.listener.filter(|t| t.actions.has(flag))
                    && let Some(t) = g.target(s, at).filter(|t| t.actions.has(flag))
                {
                    cx.payload(
                        t.id,
                        kind,
                        Swipe {
                            start: start.local.into(),
                            end: t.local.into(),
                            duration_ms: now.saturating_duration_since(g.start).as_secs_f64()
                                * 1000.,
                        },
                    );
                }
            }
            Mode::Pending | Mode::Editor => {
                self.scroll.cancel();
                if g.tap
                    && let Some((a, b)) = g.listener.zip(press_target())
                    && a.key == b.key
                {
                    if source != Source::Mouse && b.actions.has(Actions::EDITOR) {
                        self.pick_text(s, b, false, false, cx);
                    }
                    if b.actions.has(Actions::CLICK) {
                        cx.payload(b.id, input::click(), Position::from(b.local));
                    }
                    if b.actions.has(Actions::PRESS) {
                        cx.bare(b.id, press());
                    }
                }
            }
            Mode::Slider | Mode::Suppressed => (),
        }
        Ok(())
    }
    fn slider_point(
        &self,
        s: &Scene,
        t: Listener,
        cx: &Context<'_, '_>,
    ) -> Result<(), &'static str> {
        if let Some((ep, [start, w])) = s.navigation.as_ref().and_then(|n| n.slider(t.key))
            && w > 0.
            && cx.owner.sliders.edit(
                t.key,
                ep,
                crate::tree::slider::Edit::Point((t.local[0] - start) / w),
                cx.change_receipt(t.actions),
                |v| cx.payload(t.id, change(), v),
            )?
        {
            cx.owner.actor.notify();
        }
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux", feature = "wayland"))]
#[test]
fn mapping_change_preserves_the_last_surface_sample_not_a_new_displacement() {
    let at = Instant::now();
    let mut velocity = Velocity::new(at, [5., 0.]);
    velocity.moved(at + std::time::Duration::from_millis(20), [10., 16.]);
    let mut d = Dispatcher {
        gesture: Some(Gesture {
            source: Source::Touch(9),
            mode: Mode::Pending,
            listener: None,
            port: false,
            tap: true,
            origin: [5., 0.],
            last: [10., 16.],
            start: at,
            velocity,
        }),
        ..Default::default()
    };
    // The protocol adapter still has the surface position at f64 precision.
    let exact = [15.000001, 24.];
    d.remap(|p| p.map(|x| 1.5 * x), |id| (id == 9).then_some(exact));
    let g = d.gesture.unwrap();
    assert_eq!((g.origin, g.last), ([7.5, 0.], exact));
    assert_eq!(
        g.velocity
            .released(at + std::time::Duration::from_millis(25)),
        [375., 1200.]
    );
}
