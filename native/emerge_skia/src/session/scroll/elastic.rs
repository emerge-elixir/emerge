//! Drag in unresisted port pixels. Logical progress never leaves [0,1]; the
//! display sends a separate absolute visual pose for the actor to seal.
use super::*;
pub(super) type Stamp = (Attachment, [u64; 2], u64);
pub(super) fn stamp(p: ScrollHit) -> Stamp {
    (p.key, p.view.axes.map(|p| p.epoch), p.view.visual_epoch)
}
fn extent(p: ScrollHit, i: usize) -> f64 {
    f64::from([p.frame.width, p.frame.height][i])
}
fn resist(raw: f64, l: f64) -> f32 {
    if l <= 0. {
        0.
    } else {
        (l * (0.55 * raw / (l + 0.55 * raw.abs()))) as f32
    }
}
pub(super) fn initial(p: ScrollHit) -> [f64; 2] {
    std::array::from_fn(|i| {
        let v = f64::from(p.view.elastic[i]);
        let l = extent(p, i);
        if l > v.abs() {
            v * l / (0.55 * (l - v.abs()))
        } else {
            0.
        }
    })
}
fn shown(p: ScrollHit, raw: [f64; 2]) -> [f32; 2] {
    std::array::from_fn(|i| resist(raw[i], extent(p, i)))
}
impl Inbox {
    fn visual(&self, id: Stamp, held: Option<bool>, elastic: Option<Elastic>) {
        let mut inbox = self.0.lock().unwrap_or_else(|p| p.into_inner());
        Self::merge_visual(inbox.entry(id.0).or_default(), id, held, elastic);
    }
    pub(super) fn merge_visual(
        update: &mut Update,
        (_, epochs, version): Stamp,
        held: Option<bool>,
        elastic: Option<Elastic>,
    ) {
        let slot = &mut update.visual;
        let input = slot.get_or_insert_with(Default::default);
        if input.epochs != epochs || input.version != version {
            *input = VisualInput {
                epochs,
                version,
                ..Default::default()
            };
        }
        if held.is_some() {
            input.held = held;
        }
        if elastic.is_some() {
            input.elastic = elastic;
        }
    }
}
impl Driver {
    // A spring is integrated by the tree actor. Interrupt its last posted pose
    // too, even if an old frame is still displayed or release is in the inbox.
    pub fn stop_elastic(&mut self, owner: &Owner, takeover: Option<ScrollHit>) {
        let Some(id) = self.elastic_owner.take() else {
            return;
        };
        let offset = takeover
            .filter(|p| stamp(*p) == id)
            .map_or([0.; 2], |p| p.view.elastic);
        self.elastic_owner = (offset != [0.; 2]).then_some(id);
        owner.scroll.visual(
            id,
            None,
            Some(Elastic {
                offset,
                velocity: None,
            }),
        );
        owner.actor.notify();
        if let Some(Capture::Pan { raw, .. }) = &mut self.capture {
            *raw = [0.; 2];
        }
    }
    pub fn sync_hold(&mut self, owner: &Owner, scene: Option<&Scene>) {
        let key = match self.capture {
            Some(
                Capture::Thumb { key, .. }
                | Capture::Pan {
                    primary: Some(_),
                    key,
                    ..
                },
            ) => Some(key),
            Some(Capture::Pan { key, raw, .. }) if raw != [0.; 2] => Some(key),
            _ => self.fling.map(|f| f.key()),
        };
        // A live edit can turn an always-visible grabbed thumb into a timed
        // one. Record the hold even while it has no effect on current pixels.
        let next = key.and_then(|k| scene?.hits.scroll_port(k)).map(stamp);
        if self.held == next {
            return;
        }
        if let Some(old) = self.held {
            owner.scroll.visual(old, Some(false), None);
        }
        if let Some(new) = next {
            owner.scroll.visual(new, Some(true), None);
        }
        self.held = next;
        owner.actor.notify();
    }
    pub(super) fn elastic_pose(p: ScrollHit, raw: [f64; 2], velocity: Option<[f32; 2]>) -> Elastic {
        let offset = shown(p, raw);
        let velocity = velocity.map(|v| {
            std::array::from_fn(|i| {
                let cap =
                    ((extent(p, i) - f64::from(offset[i].abs())).max(0.) * 15.).min(6000.) as f32;
                if v[i].is_finite() {
                    v[i].clamp(-cap, cap)
                } else {
                    0.
                }
            })
        });
        Elastic { offset, velocity }
    }
    pub(super) fn drag_pixels(
        &mut self,
        p: ScrollHit,
        delta: [f32; 2],
        raw: &mut [f64; 2],
        cx: &Context<'_, '_>,
    ) {
        let old = *raw;
        let pos = self.axes(p).map(|p| p.pos);
        let next = std::array::from_fn(|i| {
            if !p.view.policy.bounce || p.view.range[i] <= 0. {
                raw[i] = 0.;
                return moved_axis(pos[i], delta[i], p.view.range[i]);
            }
            if !delta[i].is_finite() {
                return pos[i];
            }
            let range = f64::from(p.view.range[i]);
            let base = pos[i] * range;
            let target = base - (raw[i] + f64::from(delta[i]));
            let clamped = target.clamp(0., range);
            raw[i] = clamped - target;
            if range > 0. && base != clamped {
                clamped / range
            } else {
                pos[i]
            }
        });
        self.commit_pose(
            p,
            next,
            (old != *raw).then(|| Self::elastic_pose(p, *raw, None)),
            cx,
        );
    }
}
