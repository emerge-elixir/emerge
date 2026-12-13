//! Only the focused installed stop owns key state. No PIDs, scene pins or
//! per-repeat records in the dispatcher. A key can arm 16 exact and 16 subset
//! matcher slots, regardless of how long it is held.
use super::*;
use crate::tree::key_bindings::{Bindings, Phase, matches_mods};
use CanonicalKey as Key;
use Phase::{Down, Press, Up};
rustler::atoms! { key_down,key_up,key_press }
const KEYS: usize = Key::Unknown as usize + 1;
struct PendingCommit {
    key: Key,
    mods: u8,
    count: usize,
    newline: bool,
}
#[derive(Default)]
pub(super) struct Keyboard {
    // Release follows arm order even if modifiers change between repeats.
    armed: arrayvec::ArrayVec<(Key, arrayvec::ArrayVec<u8, 32>), KEYS>,
    pending: Option<PendingCommit>,
}
fn bindings(scene: Option<&Scene>, focus: Option<Attachment>) -> Bindings<'_> {
    scene
        .and_then(|s| Some(s.navigation.as_ref()?.bindings(focus?)))
        .unwrap_or_default()
}
impl Keyboard {
    pub fn clear(&mut self) {
        self.armed.clear();
        self.pending = None;
    }
    pub fn installed(&mut self, focus: Option<Attachment>, old: Option<&Scene>, new: &Scene) {
        // A down already consumed on a surviving attachment still owns its
        // associated commit, even if its handler reset the field or unbound it.
        if self.armed.is_empty() {
            return;
        }
        let (old, new) = (bindings(old, focus), bindings(Some(new), focus));
        if old.same(new) {
            return;
        }
        self.armed.retain(|(k, slots)| {
            slots.retain(|&mut m| old.routes(*k, Press, m).eq(new.routes(*k, Press, m)));
            !slots.is_empty()
        });
    }
    // The IME protocol doesn't carry keyboard modifiers. Match the armed
    // key's own modifiers rather than sampling wl_keyboard later.
    pub fn consume_ime(&mut self, text: &str) -> bool {
        self.pending
            .as_ref()
            .map(|p| p.mods)
            .is_some_and(|m| self.consume(text, m))
    }
    pub fn consume(&mut self, text: &str, mods: u8) -> bool {
        let Some(mut p) = self.pending.take() else {
            return false;
        };
        let mut chars = text.chars();
        let matched = p.mods == mods
            && ((chars.next().is_some_and(|ch| p.key.corresponds(ch)) && chars.next().is_none())
                || (p.newline && text == "\r\n"));
        if matched && p.count > 1 {
            p.count -= 1;
            self.pending = Some(p);
        }
        matched
    }
    fn down(
        &mut self,
        b: Bindings,
        key: Key,
        mods: u8,
        editor: bool,
        newline: bool,
        mut emit: impl FnMut(&str),
    ) -> bool {
        let down = b.winner(key, Down, mods);
        let slot = down.or_else(|| b.winner(key, Press, mods));
        if let Some(m) = slot
            && b.routes(key, Press, m).next().is_some()
        {
            if let Some((_, slots)) = self.armed.iter_mut().find(|(k, _)| *k == key) {
                if !slots.contains(&m) {
                    slots.push(m);
                }
            } else {
                self.armed.push((key, [m].into_iter().collect()));
            }
        }
        let previous = self.pending.take();
        if let Some(m) = down {
            b.routes(key, Down, m).for_each(&mut emit);
        }
        if newline
            || (down.is_some()
                && editor
                && mods & (input::MOD_CTRL | input::MOD_META) == 0
                && key.emits_text())
        {
            let n = previous
                .filter(|p| (p.key, p.mods) == (key, mods))
                .map_or(1, |p| p.count.saturating_add(1));
            self.pending = Some(PendingCommit {
                key,
                mods,
                count: n,
                newline,
            });
        }
        down.is_some() || (!editor && slot.is_some())
    }
    fn up(&mut self, b: Bindings, key: Key, mods: u8, mut emit: impl FnMut(Phase, &str)) {
        if self.pending.as_ref().is_some_and(|p| p.key == key) {
            self.pending = None;
        }
        if let Some(m) = b.winner(key, Up, mods) {
            for r in b.routes(key, Up, m) {
                emit(Up, r);
            }
        }
        if let Some(i) = self.armed.iter().position(|(k, _)| *k == key) {
            for m in self
                .armed
                .swap_remove(i)
                .1
                .into_iter()
                .filter(|&m| matches_mods(m, mods))
            {
                for r in b.routes(key, Press, m) {
                    emit(Press, r);
                }
            }
        }
    }
}
impl Dispatcher {
    // True when this down handled the associated text (binding or multiline Enter).
    pub(super) fn key_event(
        &mut self,
        s: &Scene,
        key: Key,
        action: u8,
        mods: u8,
        cx: &Context<'_, '_>,
    ) -> Result<bool, &'static str> {
        let nav = s.navigation.as_ref();
        let stop = self.focus.and_then(|k| nav?.get(k));
        let b = stop
            .filter(|s| s.actions.has(Actions::KEYS))
            .and_then(|t| Some(nav?.bindings(t.key)))
            .unwrap_or_default();
        let emit = |kind, route: &str| {
            if let Some(t) = stop {
                cx.payload(t.id, kind, route);
            }
        };
        if action == input::ACTION_RELEASE {
            self.keyboard.up(b, key, mods, |p, r| {
                emit(if p == Up { key_up() } else { key_press() }, r)
            });
            return Ok(false);
        }
        if key == Key::Tab && (mods == 0 || mods == input::MOD_SHIFT) {
            self.keyboard.pending = None;
            self.focus_to(s, nav.and_then(|n| n.tab(self.focus, mods != 0)), cx);
            return Ok(false);
        }
        let editor = stop.is_some_and(|t| t.actions.has(Actions::EDITOR));
        // Plain Enter activates a button before bindings. Shift+Enter is a
        // fallback after bindings; editors can override their own commands.
        if !editor
            && mods == 0
            && key == Key::Enter
            && let Some(t) = stop.filter(|s| s.actions.has(Actions::PRESS))
        {
            self.keyboard.pending = None;
            cx.bare(t.id, press());
            return Ok(false);
        }
        if !editor
            && mods == 0
            && let Some((n, t)) = nav.zip(stop).filter(|(_, t)| t.actions.has(Actions::KEYS))
            && self.scroll.own_arrow(n, t, key, cx.owner.line_pixels, cx)
        {
            self.keyboard.pending = None;
            return Ok(false);
        }
        let field = stop.filter(|_| editor).and_then(|t| nav?.editor(t.key));
        let plain = mods & !input::MOD_SHIFT == 0;
        let multiline = plain && field.is_some_and(|f| f.multiline());
        let composing = plain && field.is_some_and(|f| f.composing());
        let newline = multiline && key == Key::Enter && !composing;
        if self
            .keyboard
            .down(b, key, mods, editor, newline, |r| emit(key_down(), r))
        {
            return Ok(true);
        }
        if plain
            && let Some(t) = stop.filter(|s| s.actions.has(Actions::SLIDER))
            && let Some(edit) = crate::tree::slider::Edit::key(key)
            && let Some((ep, _)) = nav.and_then(|n| n.slider(t.key))
        {
            if cx
                .owner
                .sliders
                .edit(t.key, ep, edit, cx.change_receipt(t.actions), |v| {
                    cx.payload(t.id, change(), v)
                })?
            {
                cx.owner.actor.notify();
            }
            return Ok(false);
        }
        if composing {
            // The IM owns navigation, deletion and acceptance of its marked text.
            if key == Key::Escape
                && let Some((t, f)) = stop.zip(field)
                && cx.owner.editors.cancel_preedit(t.key, f)
            {
                cx.owner.actor.notify();
            }
            return Ok(false);
        }
        if newline {
            self.edit_command(s, Command::Newline, cx)?;
        } else if multiline
            && let Some(m) = crate::tree::editor::Motion::key(key)
            && let Some((n, t)) = nav.zip(stop)
        {
            if n.navigate(t.key, m, mods != 0, &cx.owner.editors) {
                cx.owner.actor.notify();
            }
        } else if editor && let Some(cmd) = Command::key(key, mods) {
            self.edit_command(s, cmd, cx)?;
        } else if key == Key::Enter
            && let Some(t) = stop.filter(|s| s.actions.has(Actions::PRESS))
            // Matching button down and completed-press bindings already
            // returned above. Reserve an up-only shortcut for release too.
            && (mods == 0 || (!editor && mods == input::MOD_SHIFT && b.winner(key, Up, mods).is_none()))
        {
            cx.bare(t.id, press());
        } else if mods == 0 {
            self.scroll.key(s, stop, key, self.mouse.position, cx);
        }
        Ok(newline)
    }
}
