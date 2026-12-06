//! Hover holds an attachment, not a scene pin. The installed sparse parent links
//! reconstruct both paths while the previous frame is still available at handoff.
use super::*;
use crate::tree::{Listener, MAX_DEPTH};
use arrayvec::ArrayVec;

rustler::atoms! { mouse_down, mouse_up, mouse_move, mouse_enter, mouse_leave }

#[derive(Default)]
pub(super) struct Mouse {
    pub(super) position: Option<[f32; 2]>,
    remapped_from: Option<[f32; 2]>,
    position_changed: bool,
    leaf: Option<Attachment>,
}

type Chain = ArrayVec<Attachment, { MAX_DEPTH + 1 }>;
fn chain(scene: &Scene, leaf: Option<Attachment>) -> Chain {
    leaf.into_iter()
        .zip(scene.navigation.as_ref())
        .flat_map(|(k, n)| n.hover_chain(k))
        .collect()
}
fn emit(cx: &Context, listener: Listener, kind: Atom) {
    cx.payload(listener.id, kind, Position::from(listener.local));
}
fn dispatch_at(scene: &Scene, xy: [f32; 2], cx: &Context, event: Option<(u32, Atom)>) {
    if let Some((mask, kind)) = event
        && scene.mouse_mask & mask != 0
        && let Some(l) = scene
            .hits
            .match_at(
                scene.viewport,
                xy[0],
                xy[1],
                match mask {
                    Actions::MOUSE_MOVE => !Actions::STYLE,
                    Actions::MOUSE_DOWN => Actions::PRIMARY_PRESS,
                    _ => mask,
                },
            )
            .filter(|l| l.actions.has(mask))
    {
        emit(cx, l, kind);
    }
}
impl Mouse {
    pub fn observe(&mut self, event: &InputEvent, installed: bool) {
        use InputEvent::*;
        match *event {
            CursorPos { x, y } | CursorButton { x, y, .. } | CursorScroll { x, y, .. } => {
                self.position_changed |= self.position.replace([x, y]) != Some([x, y]);
            }
            CursorEntered { entered: false } | Focused { focused: false } if !installed => {
                self.position = None
            }
            _ => (),
        }
    }
    pub fn input(&mut self, scene: &Scene, cx: &Context, event: &InputEvent) {
        use InputEvent::*;
        let event = match event {
            CursorPos { .. } => Some((Actions::MOUSE_MOVE, mouse_move())),
            CursorButton {
                button,
                action,
                x,
                y,
                ..
            } if button == input::pointer::BUTTON_LEFT => {
                if *action == input::ACTION_PRESS {
                    dispatch_at(
                        scene,
                        [*x, *y],
                        cx,
                        Some((Actions::MOUSE_DOWN, mouse_down())),
                    );
                    return;
                }
                Some((Actions::MOUSE_UP, mouse_up()))
            }
            CursorEntered { entered: false } | Focused { focused: false } => None,
            _ => return,
        };
        self.transition(event.is_some(), scene, scene, cx, event);
        if event.is_none() {
            self.position = None;
        }
    }
    #[cfg(all(feature = "wayland", target_os = "linux"))]
    pub fn remap(&mut self, map: impl Fn([f32; 2]) -> [f32; 2]) {
        self.remapped_from = self.position;
        self.position = self.position.map(map);
    }
    pub fn install(&mut self, old: &Scene, next: &Scene, cx: &Context) {
        // A draw-only animation is not a reason to search an unchanged hit
        // program. A new point (including a pre-install point) still needs a pick.
        if self.position.is_some()
            && (self.position_changed
                || self.remapped_from.is_some()
                || !old.same_hover_frame(next))
        {
            self.transition(true, old, next, cx, None);
        }
    }
    fn transition(
        &mut self,
        inside: bool,
        old: &Scene,
        next: &Scene,
        cx: &Context,
        event: Option<(u32, Atom)>,
    ) {
        let Some(xy) = self.position else { return };
        let [x, y] = xy;
        self.position_changed = false;
        let old_xy = self.remapped_from.take().unwrap_or(xy);
        let leaf = if inside && next.mouse_mask & Actions::HOVER != 0 {
            next.hits
                .match_at(next.viewport, x, y, Actions::HOVER)
                .map(|l| l.key)
        } else {
            None
        };
        if self.leaf == leaf
            && (leaf.is_none()
                || std::ptr::eq(old, next)
                || old
                    .navigation
                    .as_ref()
                    .zip(next.navigation.as_ref())
                    .is_some_and(|(a, b)| a.same_order(b)))
        {
            dispatch_at(next, xy, cx, event);
            return;
        }
        let before = chain(old, self.leaf);
        let after = chain(next, leaf);
        self.leaf = leaf;
        // All common ancestors are one suffix in a single tree. Across an
        // install, a surviving subtree can also move to a new hover parent.
        let shared = before
            .iter()
            .rev()
            .zip(after.iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let before = &before[..before.len() - shared];
        let after = &after[..after.len() - shared];
        for k in before.iter().rev().filter(|k| !after.contains(k)) {
            // The old path supplies departure coordinates, never a subscription.
            if next
                .navigation
                .as_ref()
                .is_some_and(|n| n.listens_for_leave(*k))
                && let Some(l) = old.hits.captured(*k, old_xy[0], old_xy[1])
            {
                emit(cx, l, mouse_leave());
            }
        }
        dispatch_at(next, xy, cx, event);
        for k in after.iter().rev().filter(|k| !before.contains(k)) {
            if let Some(l) = next
                .hits
                .captured(*k, x, y)
                .filter(|l| l.actions.has(Actions::MOUSE_ENTER))
            {
                emit(cx, l, mouse_enter());
            }
        }
    }
}
