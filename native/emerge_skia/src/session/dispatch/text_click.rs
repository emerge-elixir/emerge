//! Shared, deterministic multi-click classification. Times are captured before queueing.
use std::time::{Duration, Instant};

use crate::{
    input::{ACTION_PRESS, ACTION_RELEASE, InputEvent},
    tree::Attachment,
};

const DOUBLE_CLICK_INTERVAL: Duration = Duration::from_millis(500);
const DOUBLE_CLICK_DISTANCE: f32 = 5.0;

struct Click {
    element_id: Attachment,
    position: (f32, f32),
    at: Instant,
    released: bool,
}

#[derive(Default)]
pub(super) struct TextClicks {
    previous: Option<Click>,
    pending_press: bool,
    word_drag: Option<(Attachment, (f32, f32))>,
}

impl TextClicks {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    pub(super) fn retain_mount(&mut self, same_mount: impl FnOnce(&Attachment) -> bool) {
        if self
            .previous
            .as_ref()
            .is_some_and(|click| !same_mount(&click.element_id))
        {
            self.reset();
        }
    }

    pub(super) fn begin_input(&mut self, event: &InputEvent) {
        match event {
            InputEvent::CursorButton {
                button,
                action,
                mods: 0,
                x,
                y,
            } if button == "left" => {
                if *action == ACTION_PRESS {
                    self.pending_press = true;
                } else if *action == ACTION_RELEASE {
                    // Keep the word through a final sub-slop up displacement.
                    if let Some(previous) = self.previous.as_mut() {
                        previous.released = close(previous.position, (*x, *y));
                        if !previous.released {
                            self.reset();
                        }
                    }
                }
            }
            InputEvent::CursorPos { x, y } => {
                if self
                    .previous
                    .as_ref()
                    .is_some_and(|click| !close(click.position, (*x, *y)))
                {
                    self.reset();
                }
            }
            InputEvent::CursorEntered { entered: true } | InputEvent::Focused { focused: true } => {
            }
            _ => self.reset(),
        }
    }

    pub(super) fn end_input(&mut self) {
        // A press on a different kind of element must break a text-click chain.
        if self.pending_press {
            self.reset();
        }
    }

    pub(super) fn press(
        &mut self,
        element_id: Attachment,
        position: (f32, f32),
        at: Instant,
    ) -> bool {
        if !self.pending_press {
            return false;
        }
        self.pending_press = false;
        let repeated = self.previous.as_ref().is_some_and(|click| {
            click.element_id == element_id
                && click.released
                && close(click.position, position)
                && at
                    .checked_duration_since(click.at)
                    .is_some_and(|elapsed| elapsed <= DOUBLE_CLICK_INTERVAL)
        });
        self.previous = Some(Click {
            element_id,
            position,
            at,
            released: false,
        });
        self.word_drag = repeated.then_some((element_id, position));
        repeated
    }

    pub(super) fn preserve_word(&self, element_id: Attachment, position: (f32, f32)) -> bool {
        self.word_drag
            .is_some_and(|(id, origin)| id == element_id && close(origin, position))
    }
}

fn close(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).hypot(a.1 - b.1) <= DOUBLE_CLICK_DISTANCE
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeated_clicks_require_release_and_use_occurrence_time() {
        let key = Attachment::default();
        let mut c = TextClicks::default();
        let now = Instant::now();
        let event = |action| InputEvent::CursorButton {
            button: "left".into(),
            action,
            mods: 0,
            x: 8.,
            y: 8.,
        };
        for (ms, repeated) in [(0, false), (700, false), (1200, true)] {
            c.begin_input(&event(ACTION_PRESS));
            assert_eq!(
                c.press(key, (8., 8.), now + Duration::from_millis(ms)),
                repeated
            );
            c.end_input();
            c.begin_input(&event(ACTION_RELEASE));
        }
        c.retain_mount(|_| false);
        c.begin_input(&event(ACTION_PRESS));
        assert!(!c.press(key, (8., 8.), now + Duration::from_millis(1201)));
    }
}
