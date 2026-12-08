//! Headless ingress constructs the same InputEvent as a backend. Observation is
//! optional; click tracking is not. No wire IDs are accepted from the caller.
use crate::{
    binary,
    input::{self, InputEvent, InputHandler},
    keys::CanonicalKey,
    tree::{Attachment, Scene, Stop, interaction::Actions},
};
use rustler::{Atom, Encoder, Env, Error, LocalPid, NifResult, Term};
use std::time::Instant;
mod editing;
mod gesture;
mod keyboard;
mod mouse;
mod soft_keys;
mod styles;
mod text_click;
use crate::tree::editor::Command;
use gesture::{Gesture, Source};

rustler::atoms! { press, release, pointer_move, pointer_button, pointer_scroll, pointer_enter, focus, blur, change }
fn action(a: Atom) -> NifResult<u8> {
    if a == press() {
        Ok(input::ACTION_PRESS)
    } else if a == release() {
        Ok(input::ACTION_RELEASE)
    } else {
        Err(Error::BadArg)
    }
}
fn mods(mut list: Term) -> NifResult<u8> {
    let mut bits = 0;
    for _ in 0..4 {
        if list.is_empty_list() {
            return Ok(bits);
        }
        let (t, tail) = list.list_get_cell()?;
        list = tail;
        let a: Atom = t.decode()?;
        let bit = if a == input::shift() {
            input::MOD_SHIFT
        } else if a == input::ctrl() {
            input::MOD_CTRL
        } else if a == input::alt() {
            input::MOD_ALT
        } else if a == input::meta() {
            input::MOD_META
        } else {
            return Err(Error::BadArg);
        };
        if bits & bit != 0 {
            return Err(Error::BadArg);
        }
        bits |= bit;
    }
    list.is_empty_list().then_some(bits).ok_or(Error::BadArg)
}
fn point((x, y): (f32, f32)) -> NifResult<(f32, f32)> {
    if x.is_finite() && y.is_finite() {
        Ok((x, y))
    } else {
        Err(Error::BadArg)
    }
}
pub(super) fn decode(raw: Term) -> NifResult<InputEvent> {
    if raw.decode::<Atom>().ok() == Some(input::text_preedit_clear()) {
        return Ok(InputEvent::TextPreeditClear);
    }
    let (tag, payload): (Atom, Term) = raw.decode()?;
    Ok(if tag == pointer_move() {
        let (x, y) = point(payload.decode()?)?;
        InputEvent::CursorPos { x, y }
    } else if tag == pointer_button() {
        let (button, a, m, pos): (Term, Atom, Term, (f32, f32)) = payload.decode()?;
        let (x, y) = point(pos)?;
        let button = button.atom_to_string()?;
        if button != input::pointer::canonical_button_label(&button) {
            return Err(Error::BadArg);
        }
        InputEvent::CursorButton {
            button,
            action: action(a)?,
            mods: mods(m)?,
            x,
            y,
        }
    } else if tag == input::key() {
        let (key, a, m): (Term, Atom, Term) = payload.decode()?;
        let key = CanonicalKey::from_atom_name(&key.atom_to_string()?).ok_or(Error::BadArg)?;
        InputEvent::Key {
            key,
            action: action(a)?,
            mods: mods(m)?,
        }
    } else if tag == pointer_scroll() {
        let (delta, pos) = payload.decode()?;
        let (dx, dy) = point(delta)?;
        let (x, y) = point(pos)?;
        InputEvent::CursorScroll { dx, dy, x, y }
    } else if tag == input::touch() {
        let (id, phase, pos): (u64, Atom, (f32, f32)) = payload.decode()?;
        let phase = if phase == input::down() {
            input::TouchPhase::Down
        } else if phase == input::move_touch() {
            input::TouchPhase::Move
        } else if phase == input::up() {
            input::TouchPhase::Up
        } else if phase == input::cancel() {
            input::TouchPhase::Cancel
        } else {
            return Err(Error::BadArg);
        };
        let (x, y) = point(pos)?;
        InputEvent::Touch { id, phase, x, y }
    } else if tag == pointer_enter() {
        InputEvent::CursorEntered {
            entered: payload.decode()?,
        }
    } else if tag == focus() {
        InputEvent::Focused {
            focused: payload.decode()?,
        }
    } else if tag == input::text_preedit() {
        let (text, cursor): (rustler::Binary, Option<(u32, u32)>) = payload.decode()?;
        if text.len() > 4000 {
            return Err(Error::BadArg);
        }
        InputEvent::TextPreedit {
            text: std::str::from_utf8(text.as_slice())
                .map_err(|_| Error::BadArg)?
                .to_owned(),
            cursor,
        }
    } else if tag == input::delete_surrounding() {
        let (before_length, after_length) = payload.decode()?;
        InputEvent::DeleteSurrounding {
            before_length,
            after_length,
        }
    } else if tag == input::text_commit() {
        let (text, m): (rustler::Binary, Term) = payload.decode()?;
        if text.len() > 64 * 1024 {
            return Err(Error::BadArg);
        }
        InputEvent::TextCommit {
            text: std::str::from_utf8(text.as_slice())
                .map_err(|_| Error::BadArg)?
                .to_owned(),
            mods: mods(m)?,
        }
    } else {
        return Err(Error::BadArg);
    })
}

#[derive(Default)]
pub(super) struct Dispatcher {
    pub observer: InputHandler,
    pub target: Option<LocalPid>,
    gesture: Option<Gesture>,
    focus: Option<Attachment>,
    clicks: text_click::TextClicks,
    mouse: mouse::Mouse,
    soft: soft_keys::Contacts,
    styles: crate::tree::interaction::styles::Selection,
    keyboard: keyboard::Keyboard,
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    pub(super) clipboard: Option<super::wayland::ClipboardRequest>,
    autofocus_mount: u64,
    blurred: bool,
    scroll: super::scroll::Driver,
}
#[derive(rustler::NifMap)]
pub(super) struct Position {
    x: f64,
    y: f64,
}
impl From<[f64; 2]> for Position {
    fn from([x, y]: [f64; 2]) -> Self {
        Self { x, y }
    }
}
// No env is stored in the dispatcher or the gesture.
pub(super) struct Context<'a, 'env> {
    pub owner: &'a super::Owner,
    pub pid: Option<LocalPid>,
    env: Env<'env>,
    epoch: u64,
    slider_receipt_window: std::time::Duration,
    mods: u8,
}
impl<'a, 'env> Context<'a, 'env> {
    fn new(
        owner: &'a super::Owner,
        env: Env<'env>,
        pid: Option<LocalPid>,
        f: &super::Bundle,
    ) -> Self {
        Self {
            owner,
            env,
            pid,
            epoch: f.route.epoch,
            slider_receipt_window: f.slider_receipt_window,
            mods: 0,
        }
    }
    fn raw(&self, pid: LocalPid, event: InputEvent) {
        let _ = self.env.send(&pid, (input::emerge_skia_event(), event));
    }
    fn send(&self, event: impl Encoder) {
        if let Some(pid) = self.pid {
            if self.epoch == 0 {
                let _ = self.env.send(&pid, (input::emerge_skia_event(), event));
            } else {
                let _ = self
                    .env
                    .send(&pid, (super::emerge_skia_routed(), self.epoch, event));
            }
        }
    }
    pub fn payload(&self, id: u64, kind: Atom, value: impl Encoder) {
        if self.pid.is_some() {
            self.send((binary(self.env, &id.to_be_bytes()), kind, value));
        }
    }
    fn change_receipt(&self, actions: Actions) -> Option<std::time::Duration> {
        (self.pid.is_some() && actions.has(Actions::CHANGE)).then_some(self.slider_receipt_window)
    }
    fn bare(&self, id: u64, kind: Atom) {
        if self.pid.is_some() {
            self.send((binary(self.env, &id.to_be_bytes()), kind));
        }
    }
}
impl Dispatcher {
    pub fn after_draw(
        &mut self,
        owner: &super::Owner,
        env: Env,
        f: &super::Bundle,
        old: Option<&super::Bundle>,
    ) {
        let s = &f.scene;
        let cx = Context::new(owner, env, self.target, f);
        self.mouse.install(&old.unwrap_or(f).scene, s, &cx);
        self.install_soft(old, f, owner);
        self.install_style(s, old, f, owner);
        let changed = old.is_none_or(|o| {
            o.revision != f.revision
                || o.id.generation != f.id.generation
                || !same_navigation(&o.scene, s)
        });
        let same_editor = |key: &Attachment| {
            old.and_then(|o| o.scene.navigation.as_ref()?.editor(*key))
                .zip(s.navigation.as_ref().and_then(|n| n.editor(*key)))
                .is_some_and(|(a, b)| std::sync::Arc::ptr_eq(a, b))
        };
        self.keyboard
            .installed(self.focus, old.map(|f| &f.scene), s);
        self.clicks.retain_mount(same_editor);
        if let Some(g) = &mut self.gesture
            && g.editing().is_some_and(|k| !same_editor(&k))
        {
            g.suppress();
            self.scroll.cancel();
        }
        if let Some(g) = self.gesture.as_mut()
            && let Some(k) = g.sliding()
            && !old
                .and_then(|o| o.scene.navigation.as_ref()?.slider(k))
                .zip(s.navigation.as_ref().and_then(|n| n.slider(k)))
                .is_some_and(|((a, _), (b, _))| std::sync::Arc::ptr_eq(a, b))
        {
            g.suppress();
        }
        self.scroll.hover(owner, s, self.mouse.position);
        self.scroll.installed(s, changed);
        if let Some(g) = self.gesture.as_mut().filter(|g| !g.valid(s, &self.scroll)) {
            g.suppress();
            self.scroll.cancel();
        }
        self.scroll.sync_hold(owner, Some(s));
        let nav = s.navigation.as_ref();
        if self
            .focus
            .is_some_and(|k| nav.and_then(|n| n.get(k)).is_none())
        {
            self.keyboard.clear();
            self.clear_soft(None, owner);
            self.focus = None;
            owner.editors.focus(None);
            owner.actor.notify();
        }
        if let Some((stamp, key)) = nav.and_then(|n| n.autofocus())
            && stamp > self.autofocus_mount
        {
            self.autofocus_mount = stamp;
            if !self.blurred {
                self.focus_to(s, nav.and_then(|n| n.get(key)), &cx);
            }
        }
    }
    fn focus_to(&mut self, s: &Scene, next: Option<Stop>, cx: &Context<'_, '_>) {
        self.focus_field(s, next, false, None, cx);
    }
    fn focus_field(
        &mut self,
        s: &Scene,
        next: Option<Stop>,
        touch: bool,
        pick: Option<crate::tree::editor::Pick>,
        cx: &Context<'_, '_>,
    ) {
        let nav = s.navigation.as_ref();
        let pick_new = || {
            next.zip(pick).is_some_and(|(stop, pick)| {
                nav.and_then(|n| n.editor(stop.key))
                    .is_some_and(|f| cx.owner.editors.pick(stop.key, f, pick))
            })
        };
        if self.focus == next.map(|t| t.key) {
            if pick_new() {
                cx.owner.actor.notify();
            }
            return;
        }
        if let Some(g) = self.gesture.as_mut().filter(|g| g.sliding().is_some()) {
            g.suppress();
        }
        if let Some(old) = self.focus.and_then(|k| nav?.get(k))
            && old.actions.has(Actions::BLUR)
        {
            cx.bare(old.id, blur());
        }
        let editor = |k| nav.and_then(|n| n.editor(k)).is_some();
        self.keyboard.clear();
        self.clear_soft(None, cx.owner);
        let old = self.focus;
        self.focus = next.map(|t| t.key);
        self.style_focus(next, cx.owner);
        if old.is_some_and(editor) || self.focus.is_some_and(editor) {
            for k in [old, self.focus].into_iter().flatten() {
                if let Some(field) = nav.and_then(|n| n.editor(k)) {
                    cx.owner.editors.collapse(
                        k,
                        field,
                        touch && self.focus == Some(k) && field.multiline(),
                    );
                }
            }
            if let Some(g) = self.gesture.as_mut().filter(|g| g.editing().is_some()) {
                g.suppress();
                self.scroll.cancel();
            }
            // Publish the mouse pick from the installed line *before* focus.
            // Otherwise a raced actor can reveal the old end caret first and
            // move the line underneath the next drag event.
            pick_new();
            cx.owner.editors.focus(self.focus.filter(|&k| editor(k)));
            cx.owner.actor.notify();
        }
        if let Some((stop, nav)) = next.zip(nav) {
            self.scroll.interrupt();
            if stop.actions.has(Actions::FOCUS) {
                cx.bare(stop.id, focus());
            }
            self.scroll.reveal(nav, stop, cx);
        }
    }
    pub fn interrupt_momentum(&mut self, owner: &super::Owner) {
        self.scroll.stop_elastic(owner, None);
        if let Some(g) = &mut self.gesture {
            g.interrupt_velocity();
        }
        self.scroll.interrupt();
    }
    pub fn has_timer(&self) -> bool {
        self.scroll.kinetic() || self.soft.deadline().is_some()
    }
    pub fn tick(
        &mut self,
        owner: &super::Owner,
        env: Env,
        f: &super::Bundle,
        now: Instant,
    ) -> Option<Instant> {
        let cx = Context::new(owner, env, self.target, f);
        self.tick_soft(&f.scene, &cx, now);
        let deadline = self.scroll.tick(&f.scene, &cx, now);
        self.scroll.sync_hold(owner, Some(&f.scene));
        deadline.into_iter().chain(self.soft.deadline()).min()
    }
    pub fn set_target(
        &mut self,
        owner: &super::Owner,
        target: Option<LocalPid>,
        frame: Option<&super::Bundle>,
    ) {
        if let Some((stop, f)) = frame.and_then(|f| self.field(f)) {
            owner.editors.cancel_preedit(stop.key, f);
        }
        self.gesture = None;
        self.clicks.reset();
        self.keyboard.clear();
        if self.focus.take().is_some() {
            owner.editors.focus(None);
            owner.actor.notify();
        }
        self.scroll.cancel();
        self.scroll.stop_elastic(owner, None);
        self.scroll.sync_hold(owner, None);
        self.clear_soft(None, owner);
        self.mouse = mouse::Mouse::default();
        if let Some(f) = frame {
            self.scroll.hover(owner, &f.scene, None);
        }
        self.target = target;
    }
    pub fn dispatch(
        &mut self,
        owner: &super::Owner,
        env: Env,
        frame: Option<&super::Bundle>,
        event: InputEvent,
        at: Instant,
    ) -> Result<(), &'static str> {
        if let Some(pid) = self.target
            && self.observer.accepts(&event)
        {
            let _ = env.send(&pid, (input::emerge_skia_event(), &event));
        }
        if let InputEvent::Focused { focused } = event {
            self.blurred = !focused;
        }
        self.mouse.observe(&event, frame.is_some());
        let Some(f) = frame else { return Ok(()) };
        self.clicks.begin_input(&event);
        let cx = Context {
            mods: match &event {
                InputEvent::CursorButton { mods, .. } => *mods,
                _ => 0,
            },
            ..Context::new(owner, env, self.target, f)
        };
        let s = &f.scene;
        self.mouse.input(s, &cx, &event);
        use input::InputEvent::*;
        let contact = gesture::sample(&event);
        let soft = match contact {
            Some((source, phase, point)) => self.soft_contact(s, source, phase, point, at, &cx)?,
            None => false,
        };
        if !soft {
            self.pointer_style(s, &event, owner);
        }
        match event {
            TextCommit { text, mods } if !self.blurred && !self.keyboard.consume(&text, mods) => {
                self.commit_text(s, &text, mods, &cx)?
            }
            TextPreedit { text, cursor } => self.ime_edit(
                f,
                crate::tree::editor::ImeBatch {
                    preedit: Some(text),
                    cursor,
                    ..Default::default()
                },
                &cx,
            )?,
            TextPreeditClear => self.ime_edit(f, Default::default(), &cx)?,
            DeleteSurrounding {
                before_length,
                after_length,
            } => self.ime_edit(
                f,
                crate::tree::editor::ImeBatch {
                    delete: (before_length, after_length),
                    ..Default::default()
                },
                &cx,
            )?,
            CursorButton {
                button,
                action: input::ACTION_PRESS,
                x,
                y,
                ..
            } if button == input::pointer::BUTTON_MIDDLE => {
                self.interrupt_momentum(owner);
                if let Some(t) = s
                    .hits
                    .listener_at(s.viewport, x, y)
                    .filter(|t| t.actions.has(Actions::EDITOR))
                    && let Some(stop) = s.navigation.as_ref().and_then(|n| n.get(t.key))
                {
                    self.focus_to(s, Some(stop), &cx);
                    self.pick_text(s, t, false, false, &cx);
                    self.edit_command(s, Command::Primary, &cx)?;
                }
            }
            CursorButton {
                action: input::ACTION_PRESS,
                ..
            } if contact.is_none() => self.interrupt_momentum(owner),
            CursorPos { .. } => {
                self.scroll.hover(owner, s, self.mouse.position);
            }
            CursorScroll { dx, dy, x, y } => {
                self.interrupt_momentum(owner);
                self.scroll.wheel(s, [x, y], [dx, dy], &cx);
            }
            CursorEntered { entered: false } => {
                self.scroll.hover(owner, s, self.mouse.position);
                self.clear_soft(Some(Source::Mouse), owner);
                self.cancel_contact(s, Some(Source::Mouse), &cx);
            }
            Focused { focused: false } => {
                self.scroll.hover(owner, s, self.mouse.position);
                self.clear_soft(None, owner);
                self.cancel_contact(s, None, &cx);
                self.focus_to(s, None, &cx);
            }
            Key { key, action, mods } if !self.blurred => {
                self.key_event(s, key, action, mods, &cx)?;
            }
            _ => (),
        }
        if !soft && let Some((source, phase, point)) = contact {
            self.contact(s, source, phase, point, at, &cx)?;
        }
        self.clicks.end_input();
        self.scroll.sync_hold(owner, Some(s));
        Ok(())
    }
}
fn same_navigation(a: &Scene, b: &Scene) -> bool {
    match (&a.navigation, &b.navigation) {
        (Some(a), Some(b)) => a.same_receipts(b),
        (None, None) => true,
        _ => false,
    }
}
