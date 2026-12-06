//! Editor targeting reads only an installed navigation/geometry pair. Keyboard
//! edits continue the endpoint's predicted selection between presentations.
use super::*;
use crate::tree::{
    Listener,
    editor::{self, Command},
};
impl Dispatcher {
    pub(in crate::session) fn field<'f>(
        &self,
        f: &'f crate::session::Bundle,
    ) -> Option<(Stop, &'f std::sync::Arc<editor::Endpoint>)> {
        if self.blurred {
            return None;
        }
        let nav = f.scene.navigation.as_ref()?;
        let key = self.focus?;
        Some((nav.get(key)?, nav.editor(key)?))
    }
    pub(super) fn ime_edit(
        &mut self,
        frame: &crate::session::Bundle,
        mut b: editor::ImeBatch,
        cx: &Context<'_, '_>,
    ) -> Result<(), &'static str> {
        let Some((stop, field)) = self.field(frame) else {
            return Ok(());
        };
        if b.commit
            .as_ref()
            .is_some_and(|s| self.keyboard.consume_ime(s))
        {
            b.commit = None;
        }
        if cx.owner.editors.ime(
            stop.key,
            &b,
            editor::Note {
                field,
                now: Instant::now(),
                emit: cx.pid.is_some() && stop.actions.has(Actions::CHANGE),
                send: |s: &str| cx.payload(stop.id, change(), s),
            },
        )? {
            cx.owner.actor.notify();
        }
        Ok(())
    }
    #[cfg(all(feature = "wayland", target_os = "linux"))]
    pub(in crate::session) fn protocol_done(
        &mut self,
        owner: &crate::session::Owner,
        env: Env,
        frame: &crate::session::Bundle,
        b: editor::ImeBatch,
    ) -> Result<(), &'static str> {
        // Observe the protocol edges separately from the atomic native edit.
        if let Some(pid) = self
            .target
            .filter(|_| self.observer.accepts(&InputEvent::TextPreeditClear))
        {
            let observe = |event: InputEvent| {
                let _ = env.send(&pid, (input::emerge_skia_event(), &event));
            };
            if b.delete != (0, 0) {
                observe(InputEvent::DeleteSurrounding {
                    before_length: b.delete.0,
                    after_length: b.delete.1,
                });
            }
            if let Some(text) = &b.commit {
                observe(InputEvent::TextCommit {
                    text: text.clone(),
                    mods: 0,
                });
            }
            if let Some(text) = &b.preedit {
                if text.is_empty() {
                    observe(InputEvent::TextPreeditClear)
                } else {
                    observe(InputEvent::TextPreedit {
                        text: text.clone(),
                        cursor: b.cursor,
                    });
                }
            }
        }
        self.ime_edit(frame, b, &Context::new(owner, env, self.target, frame))
    }

    #[cfg(all(target_os = "linux", feature = "wayland"))]
    pub(in crate::session) fn paste(
        &self,
        owner: &crate::session::Owner,
        env: Env,
        frame: &crate::session::Bundle,
        text: &str,
    ) -> Result<(), &'static str> {
        if let Some((stop, f)) = self.field(frame) {
            let cx = Context::new(owner, env, self.target, frame);
            if owner.editors.append(
                stop.key,
                f,
                text,
                Instant::now(),
                cx.pid.is_some() && stop.actions.has(Actions::CHANGE),
                |s| cx.payload(stop.id, change(), s),
            )? {
                owner.actor.notify();
            }
        }
        Ok(())
    }
    pub(super) fn pick_text(
        &mut self,
        s: &Scene,
        listener: Listener,
        word: bool,
        extend: bool,
        cx: &Context<'_, '_>,
    ) {
        let Some(n) = &s.navigation else { return };
        if let Some((field, pick)) =
            n.editor(listener.key)
                .zip(n.pick(listener.key, listener.local, word, extend))
            && cx.owner.editors.pick(listener.key, field, pick)
        {
            cx.owner.actor.notify();
        }
    }
    pub(super) fn commit_text(
        &self,
        s: &Scene,
        text: &str,
        mods: u8,
        cx: &Context,
    ) -> Result<(), &'static str> {
        if mods & (input::MOD_CTRL | input::MOD_META) == 0
            && let Some(n) = &s.navigation
            && let Some(k) = self.focus
            && let Some((stop, field)) = n.get(k).zip(n.editor(k))
            && cx.owner.editors.append(
                k,
                field,
                text,
                Instant::now(),
                cx.pid.is_some() && stop.actions.has(Actions::CHANGE),
                |v| cx.payload(stop.id, change(), v),
            )?
        {
            cx.owner.actor.notify();
        }
        Ok(())
    }
    pub(super) fn edit_command(
        &mut self,
        s: &Scene,
        cmd: Command,
        cx: &Context<'_, '_>,
    ) -> Result<(), &'static str> {
        let Some((stop, field)) = s.navigation.as_ref().and_then(|n| {
            let k = self.focus?;
            Some((n.get(k)?, n.editor(k)?))
        }) else {
            return Ok(());
        };
        #[cfg(all(target_os = "linux", feature = "wayland"))]
        let copy = self.clipboard.is_some() && matches!(cmd, Command::Copy | Command::Cut) && {
            let (_, c, a, _) = field.stamp();
            c != a
        };
        #[cfg(all(target_os = "linux", feature = "wayland"))]
        if self.clipboard.is_some() && matches!(cmd, Command::Paste) {
            self.clipboard = Some(crate::session::wayland::ClipboardRequest::Paste);
            return Ok(());
        }
        let note = editor::Note {
            field,
            now: Instant::now(),
            emit: cx.pid.is_some() && stop.actions.has(Actions::CHANGE),
            send: |value: &str| cx.payload(stop.id, change(), value),
        };
        if cx.owner.editors.command(stop.key, cmd, note)? {
            cx.owner.actor.notify();
        }
        #[cfg(all(target_os = "linux", feature = "wayland"))]
        if copy {
            self.clipboard = Some(crate::session::wayland::ClipboardRequest::Copy(
                field.clipboard_copy(),
            ));
        }
        Ok(())
    }
}
