//! Editor targeting reads only an installed navigation/geometry pair. Keyboard
//! edits continue the endpoint's predicted selection between presentations.
use super::*;
use crate::tree::{
    Listener,
    editor::{self, Command},
};
impl Dispatcher {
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
                .zip(n.pick(listener.key, listener.local[0], word, extend))
            && cx.owner.editors.pick(listener.key, field, pick)
        {
            cx.owner.actor.notify();
        }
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
        let note = editor::Note {
            field,
            now: Instant::now(),
            emit: cx.pid.is_some() && stop.actions.has(Actions::CHANGE),
            send: |value: &str| cx.payload(stop.id, change(), value),
        };
        if cx.owner.editors.command(stop.key, cmd, note)? {
            cx.owner.actor.notify();
        }
        Ok(())
    }
}
