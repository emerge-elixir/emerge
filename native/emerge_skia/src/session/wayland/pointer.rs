use super::*;
use crate::{
    input::{self, InputEvent::*},
    keys::wayland::{key_from_keysym, mods_from_sctk},
};
use sctk::seat::{
    Capability, SeatHandler,
    keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
    pointer::{AxisScroll, CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec},
};
use wayland_client::protocol::wl_pointer::WlPointer;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape, WpCursorShapeDeviceV1,
};
pub(super) enum Pointer {
    Theme(ThemedPointer),
    Server(WlPointer, Option<WpCursorShapeDeviceV1>),
}
impl Pointer {
    fn pointer(&self) -> &WlPointer {
        match self {
            Self::Theme(p) => p.pointer(),
            Self::Server(p, _) => p,
        }
    }
    fn enter(&self, conn: &Connection, serial: u32) {
        match self {
            Self::Theme(p) => {
                let _ = p.set_cursor(conn, CursorIcon::Default);
            }
            Self::Server(_, Some(d)) => d.set_shape(serial, Shape::Default),
            Self::Server(_, None) => {}
        }
    }
}
impl Drop for Pointer {
    fn drop(&mut self) {
        if let Self::Server(p, d) = self {
            if let Some(d) = d.take() {
                d.destroy();
            }
            if p.version() >= 3 {
                p.release();
            }
        }
    }
}
impl SeatHandler for WindowApp {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        cap: Capability,
    ) {
        match cap {
            Capability::Pointer if self.pointer.is_none() => {
                if !self.allow_cursor_theme {
                    if let Ok(p) = self.seats.get_pointer(qh, &seat) {
                        let shape = self
                            .cursor_shapes
                            .as_ref()
                            .map(|m| m.get_shape_device(&p, qh));
                        self.pointer = Some((seat, Pointer::Server(p, shape)));
                    }
                    return;
                }
                let cursor = self.compositor.create_surface(qh);
                if let Ok(pointer) = self
                    .seats
                    .get_pointer_with_theme::<Self, sctk::compositor::SurfaceData>(
                        qh,
                        &seat,
                        self.shm.wl_shm(),
                        cursor,
                        ThemeSpec::default(),
                    )
                {
                    self.pointer = Some((seat, Pointer::Theme(pointer)));
                }
            }
            Capability::Keyboard if self.keyboard.is_none() => {
                if let Ok(k) = self.seats.get_keyboard_with_repeat(
                    qh,
                    &seat,
                    None,
                    self.loop_handle.clone(),
                    Box::new(|app, k, event| app.key(k, event, input::ACTION_PRESS)),
                ) {
                    self.clipboard.seat(qh, &seat);
                    self.display.input.clipboard =
                        self.clipboard.enabled().then_some(ClipboardRequest::Idle);
                    self.ime.seat(qh, &seat);
                    self.keyboard = Some((seat, k));
                }
            }
            Capability::Touch if self.touch.device.is_none() => {
                if let Ok(t) = self.seats.get_touch(qh, &seat) {
                    self.touch.device = Some((seat, t));
                }
            }
            _ => (),
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        cap: Capability,
    ) {
        if cap == Capability::Pointer && self.pointer.as_ref().is_some_and(|(s, _)| s == &seat) {
            self.pointer.take();
            self.pointer_clock = None;
            self.input(CursorEntered { entered: false });
        }
        if cap == Capability::Keyboard && self.keyboard.as_ref().is_some_and(|(s, _)| s == &seat) {
            if let Some((_, k)) = self.keyboard.take()
                && k.version() >= 3
            {
                k.release();
            }
            self.key_focus = false;
            self.mods = 0;
            self.input(Focused { focused: false });
            self.ime.release();
            self.display.input.clipboard = None;
            self.clipboard.release(&self.loop_handle);
        }
        if cap == Capability::Touch && self.touch.device.as_ref().is_some_and(|(s, _)| s == &seat) {
            self.remove_touch();
        }
    }
    fn remove_seat(&mut self, c: &Connection, q: &QueueHandle<Self>, s: wl_seat::WlSeat) {
        self.remove_capability(c, q, s.clone(), Capability::Pointer);
        self.remove_capability(c, q, s.clone(), Capability::Keyboard);
        self.remove_capability(c, q, s, Capability::Touch);
    }
}
impl WindowApp {
    fn key(&mut self, k: &wl_keyboard::WlKeyboard, event: KeyEvent, action: u8) {
        if self.key_focus
            && self
                .keyboard
                .as_ref()
                .is_some_and(|(_, current)| current == k)
        {
            let key = key_from_keysym(event.keysym);
            let utf8 = (action == input::ACTION_PRESS
                && !self.ime.composing()
                && !matches!(
                    key,
                    crate::keys::CanonicalKey::Tab | crate::keys::CanonicalKey::Enter
                ))
            .then_some(event.utf8.as_deref())
            .flatten()
            .and_then(|s| input::keyboard::text_commit_from_key_and_text(key, self.mods, s));
            if action == input::ACTION_PRESS {
                // Multiline Enter is spliced by the key dispatcher itself.
                let newline = key == crate::keys::CanonicalKey::Enter
                    && self.mods & !input::MOD_SHIFT == 0
                    && !self.ime.composing()
                    && self
                        .display
                        .installed
                        .as_ref()
                        .and_then(|i| self.display.input.field(&i.bundle))
                        .is_some_and(|(_, f)| f.multiline());
                self.ime
                    .forwarded(utf8.clone().or_else(|| newline.then(|| "\n".into())));
            }
            self.input(Key {
                key,
                action,
                mods: self.mods,
            });
            if let Some(text) = utf8 {
                self.input(TextCommit {
                    text,
                    mods: self.mods,
                });
            }
        }
    }
}
impl KeyboardHandler for WindowApp {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        k: &wl_keyboard::WlKeyboard,
        s: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        if s == self.window.wl_surface()
            && self
                .keyboard
                .as_ref()
                .is_some_and(|(_, current)| current == k)
        {
            self.key_focus = true;
            self.input(Focused { focused: true });
        }
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        k: &wl_keyboard::WlKeyboard,
        s: &wl_surface::WlSurface,
        _: u32,
    ) {
        if s == self.window.wl_surface()
            && self
                .keyboard
                .as_ref()
                .is_some_and(|(_, current)| current == k)
        {
            self.key_focus = false;
            self.mods = 0;
            self.input(Focused { focused: false });
        }
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        k: &wl_keyboard::WlKeyboard,
        serial: u32,
        event: KeyEvent,
    ) {
        self.clipboard.serial = Some(serial);
        self.key(k, event, input::ACTION_PRESS);
    }
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        k: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(k, event, input::ACTION_PRESS);
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        k: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(k, event, input::ACTION_RELEASE);
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        k: &wl_keyboard::WlKeyboard,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        if self
            .keyboard
            .as_ref()
            .is_some_and(|(_, current)| current == k)
        {
            self.mods = mods_from_sctk(m);
        }
    }
}
// SCTK can report the same wheel step in three forms. Prefer value120,
// then discrete steps; only a precise surface delta uses buffer mapping.
fn axis(a: AxisScroll, line: f32, precise: f32) -> f32 {
    if a.value120 != 0 {
        -(a.value120 as f32 / 120.) * line
    } else if a.discrete != 0 {
        -(a.discrete as f32) * line
    } else {
        -precise
    }
}
impl PointerHandler for WindowApp {
    fn pointer_frame(
        &mut self,
        conn: &Connection,
        _: &QueueHandle<Self>,
        p: &WlPointer,
        events: &[PointerEvent],
    ) {
        if self
            .pointer
            .as_ref()
            .is_none_or(|(_, current)| current.pointer() != p)
        {
            return;
        }
        for e in events {
            if &e.surface != self.window.wl_surface() {
                continue;
            }
            // A bufferless surface has no seat-coordinate mapping. Never
            // interpret a click using a requested but not yet submitted size.
            let Some(mapping) = self.installed else {
                continue;
            };
            let (x, y) = mapping.point(e.position);
            match e.kind {
                PointerEventKind::Enter { serial } => {
                    if let Some((_, cursor)) = &self.pointer {
                        cursor.enter(conn, serial);
                    }
                    self.input(CursorEntered { entered: true });
                    self.input(CursorPos { x, y });
                }
                PointerEventKind::Leave { .. } => {
                    self.pointer_clock = None;
                    self.input(CursorEntered { entered: false });
                }
                PointerEventKind::Motion { time } => {
                    let at = self.pointer_clock.map_or_else(Instant::now, |c| c.at(time));
                    self.input_at(CursorPos { x, y }, at);
                }
                PointerEventKind::Axis {
                    horizontal,
                    vertical,
                    ..
                } => {
                    let (px, py) = mapping.point((horizontal.absolute, vertical.absolute));
                    let dx = axis(horizontal, self.owner.line_pixels, px);
                    let dy = axis(vertical, self.owner.line_pixels, py);
                    if dx.is_finite() && dy.is_finite() && (dx != 0. || dy != 0.) {
                        self.input(CursorScroll { dx, dy, x, y });
                    }
                }
                PointerEventKind::Press {
                    button: 0x110,
                    time,
                    ..
                }
                | PointerEventKind::Release {
                    button: 0x110,
                    time,
                    ..
                } => {
                    // Keep a protocol time base across consecutive presses as well
                    // as within a pan. Batched dispatch is not a double click clock.
                    let (action, at) = if matches!(e.kind, PointerEventKind::Press { .. }) {
                        let clock = self.pointer_clock.map_or_else(
                            || ContactClock::new(time),
                            |old| ContactClock {
                                down_ms: time,
                                down_at: old.at(time),
                            },
                        );
                        self.pointer_clock = Some(clock);
                        (input::ACTION_PRESS, clock.down_at)
                    } else {
                        (
                            input::ACTION_RELEASE,
                            self.pointer_clock.map_or_else(Instant::now, |c| c.at(time)),
                        )
                    };
                    self.input_at(
                        CursorButton {
                            button: input::pointer::BUTTON_LEFT.into(),
                            action,
                            mods: self.mods,
                            x,
                            y,
                        },
                        at,
                    );
                }
                PointerEventKind::Press { button, .. }
                | PointerEventKind::Release { button, .. } => {
                    self.input(CursorButton {
                        button: match button {
                            sctk::seat::pointer::BTN_RIGHT => input::pointer::BUTTON_RIGHT,
                            sctk::seat::pointer::BTN_MIDDLE => input::pointer::BUTTON_MIDDLE,
                            sctk::seat::pointer::BTN_SIDE | sctk::seat::pointer::BTN_BACK => {
                                input::pointer::BUTTON_BACK
                            }
                            sctk::seat::pointer::BTN_EXTRA | sctk::seat::pointer::BTN_FORWARD => {
                                input::pointer::BUTTON_FORWARD
                            }
                            _ => input::pointer::BUTTON_OTHER,
                        }
                        .into(),
                        action: if matches!(e.kind, PointerEventKind::Press { .. }) {
                            input::ACTION_PRESS
                        } else {
                            input::ACTION_RELEASE
                        },
                        mods: self.mods,
                        x,
                        y,
                    });
                }
            }
        }
    }
}
sctk::delegate_seat!(WindowApp);
sctk::delegate_pointer!(WindowApp);
sctk::delegate_keyboard!(WindowApp);

#[test]
fn wheel_units_choose_one_source_per_axis_and_precise_uses_the_installed_ratio() {
    let mut sample = AxisScroll {
        value120: 60,
        discrete: 1,
        absolute: 3.5,
        ..Default::default()
    };
    let mapping = super::geometry::Geometry {
        logical: (101, 75),
        scale: super::geometry::Scale::Fractional(180),
    }
    .mapping()
    .unwrap();
    let precise = mapping.point((0., sample.absolute)).1;
    assert_eq!(axis(sample, 45., precise), -22.5);
    sample.value120 = 0;
    assert_eq!(axis(sample, 45., precise), -45.);
    sample.discrete = 0;
    assert_eq!(axis(sample, 45., precise), -(3.5 * 113. / 75.) as f32);
}

#[test]
fn batched_pointer_events_use_protocol_elapsed_time_across_wrap() {
    let c = ContactClock::new(u32::MAX - 2);
    assert_eq!(c.at(5) - c.down_at, Duration::from_millis(8));
}
