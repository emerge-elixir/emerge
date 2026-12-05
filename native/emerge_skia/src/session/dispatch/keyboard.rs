//! Only the focused installed stop owns key state. No PIDs, scene pins or
//! per-repeat records in the dispatcher. A key can arm 16 exact and 16 subset
//! matcher slots, regardless of how long it is held.
use super::*;
use crate::tree::key_bindings::{Bindings, Phase, matches_mods};
use CanonicalKey as Key;
use Phase::{Down, Press, Up};
rustler::atoms! { key_down,key_up,key_press }
const KEYS: usize = Key::Unknown as usize + 1;
#[derive(Default)]
pub(super) struct Keyboard {
    // Release follows arm order even if modifiers change between repeats.
    armed: arrayvec::ArrayVec<(Key, arrayvec::ArrayVec<u8, 32>), KEYS>,
    pending: Option<(Key, u8, usize)>,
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
    pub fn consume(&mut self, text: &str, mods: u8) -> bool {
        let Some((key, m, n)) = self.pending.take() else {
            return false;
        };
        let mut chars = text.chars();
        let matched = m == mods
            && chars.next().is_some_and(|ch| key.corresponds(ch))
            && chars.next().is_none();
        if matched && n > 1 {
            self.pending = Some((key, m, n - 1));
        }
        matched
    }
    fn down(
        &mut self,
        b: Bindings,
        key: Key,
        mods: u8,
        editor: bool,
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
            if editor && mods & (input::MOD_CTRL | input::MOD_META) == 0 && key.emits_text() {
                let n = previous
                    .filter(|(k, m, _)| (*k, *m) == (key, mods))
                    .map_or(1, |(_, _, n)| n.saturating_add(1));
                self.pending = Some((key, mods, n));
            }
        }
        down.is_some() || (!editor && slot.is_some())
    }
    fn up(&mut self, b: Bindings, key: Key, mods: u8, mut emit: impl FnMut(Phase, &str)) {
        if self.pending.is_some_and(|(k, _, _)| k == key) {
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
    pub(super) fn key_event(
        &mut self,
        s: &Scene,
        key: Key,
        action: u8,
        mods: u8,
        cx: &Context<'_, '_>,
    ) -> Result<(), &'static str> {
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
            return Ok(());
        }
        if key == Key::Tab && (mods == 0 || mods == input::MOD_SHIFT) {
            self.keyboard.pending = None;
            self.focus_to(s, nav.and_then(|n| n.tab(self.focus, mods != 0)), cx);
            return Ok(());
        }
        let editor = stop.is_some_and(|t| t.actions.has(Actions::EDITOR));
        // Ordinary on_press has higher precedence than an Enter binding on
        // main. Editors, in contrast, let the user override default commands.
        if !editor
            && mods == 0
            && key == Key::Enter
            && let Some(t) = stop.filter(|s| s.actions.has(Actions::PRESS))
        {
            self.keyboard.pending = None;
            cx.bare(t.id, press());
            return Ok(());
        }
        if !editor
            && mods == 0
            && let Some((n, t)) = nav.zip(stop).filter(|(_, t)| t.actions.has(Actions::KEYS))
            && self.scroll.own_arrow(n, t, key, cx.owner.line_pixels, cx)
        {
            self.keyboard.pending = None;
            return Ok(());
        }
        if self
            .keyboard
            .down(b, key, mods, editor, |r| emit(key_down(), r))
        {
            return Ok(());
        }
        if editor && let Some(cmd) = Command::key(key, mods) {
            self.edit_command(s, cmd, cx)?;
        } else if mods == 0
            && key == Key::Enter
            && let Some(t) = stop.filter(|s| s.actions.has(Actions::PRESS))
        {
            cx.bare(t.id, press());
        } else if mods == 0 {
            self.scroll.key(s, stop, key, cx.owner.line_pixels, cx);
        }
        Ok(())
    }
}
