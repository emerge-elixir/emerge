//! text-input-v3 on the display owner. A batch has three last-value slots,
//! not a queue. Only `done` may edit, and only during the original enable.
use super::*;
use crate::tree::{
    Attachment,
    editor::{Endpoint, ImeBatch},
};
use std::sync::Weak;
use wayland_client::{Dispatch, globals::GlobalList};
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3::ZwpTextInputManagerV3,
    zwp_text_input_v3::{ChangeCause, ContentHint, ContentPurpose, Event, ZwpTextInputV3},
};

type Stamp = (u64, usize, usize, bool);
#[derive(Default)]
struct Batch {
    edits: ImeBatch,
    invalid: bool,
    // Serial of enable and latest commit on this object (both wrap).
    since: u32,
    serial: u32,
    waiting: bool,
}
impl Batch {
    fn commit(&mut self, ime: &ZwpTextInputV3) {
        self.serial = self.serial.wrapping_add(1);
        ime.commit();
    }
    fn reset(&mut self) {
        self.edits = Default::default();
        self.invalid = false;
        self.waiting = false;
        self.since = self.serial;
    }
    fn take(&mut self, serial: u32) -> Option<ImeBatch> {
        let b = std::mem::take(&mut self.edits);
        let invalid = std::mem::take(&mut self.invalid);
        if serial.wrapping_sub(self.since) > self.serial.wrapping_sub(self.since) {
            return None;
        }
        self.waiting = serial != self.serial;
        (!invalid).then_some(b)
    }
    fn preedit(&mut self, text: Option<String>, begin: i32, end: i32) {
        let text = text.unwrap_or_default();
        self.invalid = false; // Only the last preedit slot is applied at done.
        self.edits.cursor = if begin == -1 && end == -1 {
            None
        } else if let Some((a, b)) = usize::try_from(begin)
            .ok()
            .zip(usize::try_from(end).ok())
            .and_then(|(a, b)| text.get(..a).zip(text.get(..b)))
        {
            Some((a.chars().count() as u32, b.chars().count() as u32))
        } else {
            self.invalid = true;
            None
        };
        self.edits.preedit = Some(text);
    }
}
#[derive(Default)]
pub(super) struct TextInput {
    manager: Option<ZwpTextInputManagerV3>,
    object: Option<ZwpTextInputV3>,
    entered: bool,
    field: Option<(Attachment, Weak<Endpoint>)>,
    stamp: Option<Stamp>,
    rect: Option<[i32; 4]>,
    batch: Batch,
    ime_change: bool,
    // A forwarded wl_keyboard press works even with a v3-capable compositor
    // and no IM process. An IM commit for the *same pre-key state* must not
    // insert the same character again. Never compare arbitrary later text.
    forwarded: Option<(u32, String)>,
}
impl TextInput {
    pub fn bind(globals: &GlobalList, q: &QueueHandle<WindowApp>) -> Self {
        Self {
            manager: globals.bind(q, 1..=1, ()).ok(),
            ..Default::default()
        }
    }
    pub fn seat(&mut self, q: &QueueHandle<WindowApp>, s: &wl_seat::WlSeat) {
        self.object = self.manager.as_ref().map(|m| m.get_text_input(s, q, ()));
        self.batch = Default::default();
    }
    pub fn release(&mut self) {
        if let Some(o) = self.object.take() {
            o.destroy()
        }
        self.entered = false;
        self.stamp = None;
        self.rect = None;
        self.field = None;
        self.forwarded = None;
    }
    pub fn composing(&self) -> bool {
        self.field
            .as_ref()
            .and_then(|(_, w)| w.upgrade())
            .is_some_and(|f| f.composing())
            || self.batch.edits.preedit.is_some()
            || self.batch.edits.commit.is_some()
    }
    pub fn forwarded(&mut self, text: Option<String>) {
        self.forwarded = text
            .filter(|_| self.field.is_some())
            .map(|s| (self.batch.serial, s));
    }
}
impl WindowApp {
    pub(super) fn sync_text(&mut self) {
        let ime = &mut self.ime;
        let Some(obj) = ime.object.as_ref() else {
            return;
        };
        let frame = self.display.installed.as_ref().map(|i| &i.bundle);
        let field = frame
            .filter(|_| ime.entered && self.key_focus)
            .and_then(|f| self.display.input.field(f));
        let same = match (field, &ime.field) {
            (None, None) => true,
            (Some((s, f)), Some((k, w))) => s.key == *k && std::ptr::eq(w.as_ptr(), Arc::as_ptr(f)),
            _ => false,
        };
        if !same {
            if let Some((key, w)) = ime.field.take() {
                if let Some(f) = w.upgrade()
                    && self.owner.editors.cancel_preedit(key, &f)
                {
                    self.owner.actor.notify();
                }
                if ime.entered {
                    obj.disable();
                    ime.batch.commit(obj);
                }
            }
            ime.forwarded = None;
            ime.rect = None;
            ime.stamp = None;
            ime.batch.reset();
            ime.ime_change = false;
        }
        let Some((stop, f)) = field else { return };
        let stamp = f.stamp();
        let rect = frame
            .and_then(|b| b.scene.ime_caret)
            .filter(|(k, _)| *k == stop.key)
            .zip(self.installed)
            .map(|((_, r), map)| {
                let [x, y] = map.ratios();
                let a = (r.x as f64 / x).floor();
                let b = (r.y as f64 / y).floor();
                [
                    a as i32,
                    b as i32,
                    (((r.x + r.width) as f64 / x).ceil() - a).max(1.) as i32,
                    (((r.y + r.height) as f64 / y).ceil() - b).max(1.) as i32,
                ]
            });
        if !same {
            ime.field = Some((stop.key, Arc::downgrade(f)));
            obj.enable();
            obj.set_content_type(
                if f.multiline() {
                    ContentHint::Multiline
                } else {
                    ContentHint::None
                },
                ContentPurpose::Normal,
            );
        }
        if ime.batch.waiting || (same && ime.stamp == Some(stamp) && ime.rect == rect) {
            return;
        }
        if ime.stamp != Some(stamp) {
            f.surrounding(|s, c, a| obj.set_surrounding_text(s.to_owned(), c as i32, a as i32));
            obj.set_text_change_cause(if ime.ime_change {
                ChangeCause::InputMethod
            } else {
                ChangeCause::Other
            });
        }
        if let Some([x, y, w, h]) = rect {
            obj.set_cursor_rectangle(x, y, w, h)
        } else if ime.rect.is_some() {
            obj.set_cursor_rectangle(0, 0, 0, 0)
        }
        ime.batch.commit(obj);
        if !same {
            ime.batch.since = ime.batch.serial;
        }
        ime.stamp = Some(stamp);
        ime.rect = rect;
        ime.ime_change = false;
    }
}
wayland_client::delegate_noop!(WindowApp: ignore ZwpTextInputManagerV3);
impl Dispatch<ZwpTextInputV3, ()> for WindowApp {
    fn event(
        app: &mut Self,
        obj: &ZwpTextInputV3,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if app.ime.object.as_ref() != Some(obj) {
            return;
        }
        match event {
            Event::Enter { surface } => {
                app.ime.entered = &surface == app.window.wl_surface();
                app.sync_text();
            }
            Event::Leave { surface } if &surface == app.window.wl_surface() => {
                app.ime.entered = false;
                app.sync_text();
            }
            _ if app.ime.field.is_none() => (),
            Event::PreeditString {
                text,
                cursor_begin,
                cursor_end,
            } => app.ime.batch.preedit(text, cursor_begin, cursor_end),
            Event::CommitString { text } => app.ime.batch.edits.commit = text,
            Event::DeleteSurroundingText {
                before_length,
                after_length,
            } => app.ime.batch.edits.delete = (before_length, after_length),
            Event::Done { serial } => {
                let Some(mut b) = app.ime.batch.take(serial) else {
                    return;
                };
                if let Some((s, t)) = app.ime.forwarded.take()
                    && s == serial
                    && b.delete == (0, 0)
                    && b.commit
                        .as_deref()
                        .is_some_and(|c| c == t || (t == "\n" && matches!(c, "\r" | "\r\n")))
                {
                    b.commit = None;
                }
                // An absent preedit slot resets to empty at done. Report the
                // transition to raw subscribers as well as clearing the mark.
                if app.ime.composing() && b.preedit.is_none() {
                    b.preedit = Some(String::new());
                }
                if let Some(i) = &app.display.installed {
                    let result = app.env.run(|env| {
                        app.display
                            .input
                            .protocol_done(&app.owner, env, &i.bundle, b)
                    });
                    app.env.clear();
                    app.input_result(result);
                }
                app.ime.ime_change = true;
                app.sync_text();
                app.ime.ime_change = false;
            }
            _ => (),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_serial_is_scoped_to_the_enable_even_across_wrap() {
        let mut batch = Batch {
            since: u32::MAX - 1,
            serial: 1,
            ..Batch::default()
        };
        batch.preedit(Some("に🙂".into()), 7, 3);
        assert_eq!(batch.take(0).unwrap().cursor, Some((2, 1)));
        assert!(batch.waiting);
        assert!(batch.take(1).is_some());
        assert!(!batch.waiting);
        batch.preedit(Some("🙂".into()), 1, 1);
        assert!(batch.take(1).is_none());
        batch.edits.commit = Some("stale".into());
        assert!(batch.take(u32::MAX - 2).is_none());
        assert!(batch.take(1).unwrap().commit.is_none());
    }
}
