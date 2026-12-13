//! Selection uses the installed hit program. Style sites do not compete for
//! gesture capture, focus stops or ordinary mouse callbacks.
use super::super::{Bundle, Owner};
use super::*;
use crate::input::TouchPhase;
use crate::tree::interaction::styles::Path;
impl Dispatcher {
    pub(super) fn post_style(&self, owner: &Owner) {
        if owner.styles.post(&self.styles) {
            owner.actor.notify();
        }
    }
    pub(super) fn style_focus(&mut self, stop: Option<Stop>, owner: &Owner) {
        let next = stop
            .filter(|s| s.actions.has(Actions::STYLE_FOCUS))
            .map(|s| s.key);
        if self.styles.focus != next {
            self.styles.focus = next;
            self.post_style(owner)
        }
    }
    pub(super) fn hover(s: &Scene, xy: Option<[f32; 2]>) -> Path {
        xy.filter(|_| s.mouse_mask & Actions::STYLE_OVER != 0)
            .and_then(|[x, y]| s.hits.match_at(s.viewport, x, y, u32::MAX))
            .zip(s.navigation.as_ref())
            .into_iter()
            .flat_map(|(l, n)| n.styled_chain(l.key))
            .collect()
    }
    pub(super) fn pressed_target(s: &Scene, [x, y]: [f32; 2]) -> Option<Attachment> {
        if s.mouse_mask & Actions::STYLE_DOWN == 0 {
            return None;
        }
        s.hits
            .match_at(
                s.viewport,
                x,
                y,
                Actions::PRIMARY_PRESS | Actions::STYLE_DOWN,
            )
            .filter(|l| l.actions.has(Actions::STYLE_DOWN))
            .map(|l| l.key)
    }
    fn pressed(&mut self, s: &Scene, xy: Option<[f32; 2]>, press: bool) {
        if press || self.styles.down.is_some() {
            let next = xy.and_then(|at| Self::pressed_target(s, at));
            self.styles.down = if press {
                next
            } else {
                self.styles.down.filter(|k| Some(*k) == next)
            };
        }
    }
    pub(super) fn install_style(
        &mut self,
        s: &Scene,
        old: Option<&Bundle>,
        f: &Bundle,
        owner: &Owner,
    ) {
        if s.mouse_mask & Actions::STYLE == 0 && self.styles == Default::default() {
            return;
        }
        self.style_focus(
            self.focus.and_then(|k| s.navigation.as_ref()?.get(k)),
            owner,
        );
        // A hover transform may move its own hit box away. Install its hit
        // geometry for other consumers without feeding its own pose back into
        // the picker forever. A new point or external layout repicks normally.
        if old.is_none_or(|o| {
            o.revision != f.revision
                || o.id.generation != f.id.generation
                || !o.scene.same_hover_frame(s)
        }) {
            let reconcile_only = old.is_some_and(|o| {
                o.revision == f.revision
                    && o.id.generation == f.id.generation
                    && o.scene.same_fonts(s)
                    && o.scene.hover_epoch != s.hover_epoch
            });
            let mut over = Self::hover(s, self.mouse.position);
            if reconcile_only {
                over.retain(|k| self.styles.over.contains(k));
            }
            #[cfg(feature = "stage-probes")]
            let entered = self.styles.over.is_empty() && !over.is_empty();
            self.styles.over = over;
            let touch = self
                .gesture
                .map(Gesture::contact_sample)
                .and_then(|(src, at)| matches!(src, Source::Touch(_)).then_some(at));
            self.pressed(s, touch.or(self.mouse.position), false);
            self.post_style(owner);
            #[cfg(feature = "stage-probes")]
            if entered {
                owner.probes.emit(
                    super::super::probes::Stage::HoverSelected,
                    f.id.serial,
                    f.revision,
                );
            }
        }
    }
    pub(super) fn pointer_style(&mut self, s: &Scene, event: &InputEvent, owner: &Owner) {
        if s.mouse_mask & (Actions::STYLE_OVER | Actions::STYLE_DOWN) == 0 {
            return;
        }
        use InputEvent::*;
        let contact = self.gesture.map(Gesture::contact_sample).map(|p| p.0);
        let (point, press) = match event {
            Touch { id, phase, x, y } => {
                let src = Source::Touch(*id);
                match phase {
                    TouchPhase::Down if contact.is_none() => self.pressed(s, Some([*x, *y]), true),
                    TouchPhase::Move if contact == Some(src) => {
                        self.pressed(s, Some([*x, *y]), false)
                    }
                    TouchPhase::Cancel | TouchPhase::Up if contact == Some(src) => {
                        self.styles.down = None
                    }
                    _ => return,
                }
                self.post_style(owner);
                return;
            }
            Focused { focused: false } => {
                self.styles.down = None;
                (None, false)
            }
            CursorPos { x, y } => (Some([*x, *y]), false),
            CursorButton {
                x,
                y,
                action,
                button,
                ..
            } if button == input::pointer::BUTTON_LEFT => {
                let press = *action == input::ACTION_PRESS;
                if !press && !matches!(contact, Some(Source::Touch(_))) {
                    self.styles.down = None
                }
                (Some([*x, *y]), press)
            }
            CursorEntered { entered: false } => (None, false),
            _ => return,
        };
        self.styles.over = Self::hover(s, point);
        if !matches!(contact, Some(Source::Touch(_))) {
            self.pressed(s, point, press);
        }
        self.post_style(owner);
    }
}
