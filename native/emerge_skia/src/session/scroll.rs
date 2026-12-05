//! The display interprets an operation against installed geometry. Absolute
//! receipts coalesce per attachment; a slow layout/draw never replays a wheel
//! delta or becomes the source of a callback. No mutable tree crosses stages.
use super::{
    dispatch::{Context, Position},
    *,
};
mod elastic;
mod keyboard;
mod kinetic;
use crate::tree::{
    Attachment, Scene, ScrollHit,
    scroll::{Elastic, Progress, Update, VisualInput},
};
pub(super) use kinetic::Velocity;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Inbox(Mutex<HashMap<Attachment, Update>>);
impl Inbox {
    fn post(
        &self,
        p: ScrollHit,
        elastic: Option<Elastic>,
        axes: [Progress; 2],
        moved: [bool; 2],
        callback: Option<Instant>,
    ) {
        let mut inbox = self.0.lock().unwrap_or_else(|p| p.into_inner());
        let entry = inbox.entry(p.key).or_default();
        entry.record(axes, moved, callback);
        if elastic.is_some() {
            Self::merge_visual(entry, elastic::stamp(p), None, elastic);
        }
    }
    fn hover(&self, old: Option<(Attachment, usize)>, next: Option<(Attachment, usize)>) {
        let mut inbox = self.0.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((key, _)) = old {
            inbox.entry(key).or_default().hover = Some(None);
        }
        if let Some((key, axis)) = next {
            inbox.entry(key).or_default().hover = Some(Some(axis));
        }
    }
    pub fn collect(&self, tree: &mut Tree, scratch: &mut HashMap<Attachment, Update>) -> bool {
        {
            let mut pending = self.0.lock().unwrap_or_else(|p| p.into_inner());
            if pending.is_empty() {
                return false;
            }
            std::mem::swap(&mut *pending, scratch);
        }
        scratch.drain().fold(false, |changed, (key, update)| {
            tree.scroll_input(key, update) || changed
        })
    }
}
pub(super) const PAN_SLOP: f32 = 8.;

#[derive(Clone, Copy)]
enum Capture {
    Thumb {
        key: Attachment,
        axis: usize,
        epoch: u64,
        grip: f32,
        thumb: bool,
    },
    Pan {
        key: Attachment,
        epochs: [u64; 2],
        start: [f32; 2],
        last: [f32; 2],
        // Port-local launch axis, chosen once at promotion; direct movement
        // stays biaxial unless a competing swipe locked a screen axis.
        primary: Option<usize>,
        raw: [f64; 2],
        version: u64,
        locked: Option<usize>,
    },
}
#[derive(Default)]
pub(super) struct Driver {
    capture: Option<Capture>,
    cursor: Option<[f32; 2]>,
    hover: Option<(Attachment, usize)>,
    predicted: HashMap<Attachment, [Progress; 2]>,
    elastic_owner: Option<elastic::Stamp>,
    held: Option<elastic::Stamp>,
    serial: u64,
    fling: Option<kinetic::Fling>,
}
impl Driver {
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    pub fn remap(&mut self, map: impl Fn([f32; 2]) -> [f32; 2]) {
        self.cursor = self.cursor.map(&map);
        if let Some(Capture::Pan { start, last, .. }) = &mut self.capture {
            *start = map(*start);
            *last = map(*last);
        }
        // In-flight momentum was integrated in the old port's pixel units.
        self.interrupt();
    }
    pub fn cancel(&mut self) {
        self.capture = None;
        self.interrupt();
    }
    pub fn kinetic(&self) -> bool {
        self.fling.is_some()
    }
    pub fn interrupt(&mut self) {
        self.fling = None;
    }
    pub fn has_capture(&self) -> bool {
        self.capture.is_some()
    }
    pub fn panning(&self) -> bool {
        matches!(
            self.capture,
            Some(Capture::Pan {
                primary: Some(_),
                ..
            })
        )
    }
    pub fn pointer_at(&mut self, at: [f32; 2]) {
        self.cursor = Some(at);
    }
    pub fn cursor(&mut self, owner: &Owner, scene: &Scene, at: Option<[f32; 2]>) {
        self.cursor = at;
        self.hover(owner, scene);
    }
    fn axes(&self, p: ScrollHit) -> [Progress; 2] {
        let installed = p.view.axes;
        self.predicted.get(&p.key).map_or(installed, |pending| {
            std::array::from_fn(|i| {
                if pending[i].epoch == installed[i].epoch && pending[i].input > installed[i].input {
                    pending[i]
                } else {
                    installed[i]
                }
            })
        })
    }
    fn hover(&mut self, owner: &Owner, scene: &Scene) {
        let hover = self
            .cursor
            .and_then(|[x, y]| scene.hits.thumb_at(scene.viewport, x, y));
        if hover != self.hover {
            owner.scroll.hover(self.hover, hover);
            owner.actor.notify();
            self.hover = hover;
        }
    }
    pub fn installed(&mut self, owner: &Owner, scene: &Scene, changed: bool) {
        self.hover(owner, scene);
        // A hidden focus ancestor can receive a reveal before its wheel region
        // is visible. Keep newer predictions until another declaration/geometry
        // snapshot supersedes or acknowledges them. Never scan all past ports on a pan.
        if changed {
            self.predicted.retain(|key, pending| {
                scene
                    .navigation
                    .as_ref()
                    .and_then(|n| n.enclosure(*key))
                    .map(|(_, p)| p)
                    .or_else(|| scene.hits.scroll_port(*key))
                    .is_some_and(|p| {
                        (0..2).any(|i| {
                            pending[i].epoch == p.view.axes[i].epoch
                                && pending[i].input > p.view.axes[i].input
                        })
                    })
            });
        }
        self.reconcile_fling(scene);
        if !self.capture.is_none_or(|c| match c {
            Capture::Thumb {
                key,
                axis,
                epoch,
                thumb,
                ..
            } => scene.hits.scroll_port(key).is_some_and(|p| {
                p.view.axes[axis].epoch == epoch
                    && p.bar(axis)
                        .is_some_and(|b| b.travel > 0. && b.target(thumb))
            }),
            Capture::Pan { key, epochs, .. } => scene
                .hits
                .scroll_port(key)
                .is_some_and(|p| p.view.axes.map(|p| p.epoch) == epochs),
        }) {
            self.cancel();
        }
    }
    fn commit(&mut self, p: ScrollHit, next: [f64; 2], cx: &Context<'_, '_>) {
        self.commit_pose(p, next, None, cx);
    }
    fn commit_pose(
        &mut self,
        p: ScrollHit,
        next: [f64; 2],
        elastic: Option<Elastic>,
        cx: &Context<'_, '_>,
    ) {
        let mut axes = self.axes(p);
        let moved = std::array::from_fn(|i| next[i].is_finite() && axes[i].pos != next[i]);
        let logical = moved != [false; 2];
        if !logical && elastic.is_none() {
            return;
        }
        if let Some(e) = elastic {
            self.elastic_owner =
                (e.offset != [0.; 2] || e.velocity.is_some()).then(|| elastic::stamp(p));
        }
        if logical {
            self.serial += 1;
            for (i, a) in axes.iter_mut().enumerate().filter(|(i, _)| moved[*i]) {
                a.pos = next[i];
                a.input = self.serial;
            }
            self.predicted.insert(p.key, axes);
        }
        let to = cx.pid.filter(|_| logical && p.view.emit);
        cx.owner
            .scroll
            .post(p, elastic, axes, moved, to.map(|_| Instant::now()));
        cx.owner.actor.notify();
        if to.is_some() {
            cx.payload(p.id, scroll(), Position::from(axes.map(|p| p.pos)));
        }
    }
    fn moved(&self, p: ScrollHit, delta: [f32; 2]) -> [f64; 2] {
        let axes = self.axes(p);
        std::array::from_fn(|i| moved_axis(axes[i].pos, delta[i], p.view.range[i]))
    }
    pub fn wheel(&mut self, s: &Scene, at: [f32; 2], delta: [f32; 2], cx: &Context<'_, '_>) {
        self.pointer_at(at);
        // Route the two device components independently (e.g. a horizontal
        // strip inside a vertical page); combine them before notifying a port.
        let [x, y] = at;
        let Some((first, _)) = s.hits.region_at(s.viewport, x, y) else {
            return;
        };
        let mut changes: [Option<(ScrollHit, [f32; 2])>; 2] = [None, None];
        for (i, d) in delta.into_iter().enumerate().filter(|(_, d)| *d != 0.) {
            for p in s.hits.ancestors(Some(first)) {
                let local = if i == 0 {
                    p.vector(d, 0.)
                } else {
                    p.vector(0., d)
                };
                if self.moved(p, local) != self.axes(p).map(|a| a.pos) {
                    if let Some((_, first)) = changes[0].as_mut().filter(|(q, _)| q.key == p.key) {
                        first[0] += local[0];
                        first[1] += local[1];
                    } else {
                        changes[i] = Some((p, local));
                    }
                    break;
                }
            }
        }
        for (p, d) in changes.into_iter().flatten() {
            self.commit(p, self.moved(p, d), cx);
        }
    }
    pub fn press(&mut self, s: &Scene, x: f32, y: f32, cx: &Context<'_, '_>) -> bool {
        self.cancel();
        let region = s.hits.region_at(s.viewport, x, y);
        self.stop_elastic(
            cx.owner,
            region.and_then(|(p, axis)| axis.is_none().then_some(p)),
        );
        let Some((p, axis)) = region else {
            return false;
        };
        if let Some(axis) = axis {
            let bar = p.bar(axis).unwrap();
            let point = p.point(x, y)[axis];
            let mut next = self.axes(p).map(|a| a.pos);
            // Identify a thumb press from the displayed thumb, not its as-yet
            // uninstalled successor. A track press centers it on the pointer.
            let grip = (point - bar.start - (p.view.axes[axis].pos * f64::from(bar.travel)) as f32)
                / bar.length;
            let grip = if bar.thumb_hit(p.point(x, y)) {
                grip
            } else {
                if let Some(f) = bar.fraction(point, 0.5) {
                    next[axis] = f;
                    self.commit(p, next, cx);
                }
                0.5
            };
            self.capture = Some(Capture::Thumb {
                key: p.key,
                axis,
                epoch: p.view.axes[axis].epoch,
                grip,
                thumb: bar.thumb_hit(p.point(x, y)),
            });
            return true;
        }
        self.capture = Some(Capture::Pan {
            key: p.key,
            epochs: p.view.axes.map(|a| a.epoch),
            start: [x, y],
            last: [x, y],
            primary: None,
            raw: elastic::initial(p),
            version: p.view.visual_epoch,
            locked: None,
        });
        false
    }
    pub fn motion(
        &mut self,
        s: &Scene,
        x: f32,
        y: f32,
        competing_swipe: bool,
        cx: &Context<'_, '_>,
    ) -> bool {
        match self.capture {
            Some(Capture::Thumb {
                key, axis, grip, ..
            }) => {
                if let Some(p) = s.hits.scroll_port(key)
                    && let Some(f) = p
                        .bar(axis)
                        .and_then(|b| b.fraction(p.point(x, y)[axis], grip))
                {
                    let mut next = self.axes(p).map(|a| a.pos);
                    next[axis] = f;
                    self.commit(p, next, cx);
                }
                true
            }
            Some(Capture::Pan {
                key,
                start,
                last,
                primary,
                mut raw,
                version,
                locked,
                ..
            }) => {
                let Some(p) = s.hits.scroll_port(key) else {
                    self.cancel();
                    return false;
                };
                if primary.is_none() && (x - start[0]).hypot(y - start[1]) < PAN_SLOP {
                    return false;
                }
                // Choose the accepting ancestor only after the gesture has a
                // direction. Once captured it remains the owner up to release.
                let delta = [x - last[0], y - last[1]];
                let dominant = usize::from(delta[1].abs() >= delta[0].abs());
                let locked = locked.or_else(|| competing_swipe.then_some(dominant));
                let [dx, dy] = components(delta, locked);
                let choose = |axis| {
                    let [px, py] = components(delta, axis);
                    let candidate = |p: ScrollHit, fitting: bool| {
                        let pos = self.axes(p).map(|a| a.pos);
                        let probe = p.vector(px, py);
                        let accepts = |i: usize, d: f32| {
                            d != 0.
                                && p.view.enabled[i]
                                && (moved_axis(pos[i], d, p.view.range[i]) != pos[i]
                                    || p.view.policy.bounce && (p.view.range[i] > 0. || fitting))
                        };
                        if !(0..2).any(|i| accepts(i, probe[i])) {
                            return None;
                        }
                        // Rank the actual local movement, not the screen-space
                        // component used to probe nested ports.
                        let local = p.vector(dx, dy);
                        (0..2)
                            .filter(|&i| accepts(i, local[i]))
                            .max_by(|&a, &b| local[a].abs().total_cmp(&local[b].abs()))
                            .map(|axis| (p, axis))
                    };
                    s.hits
                        .ancestors(Some(p))
                        .find_map(|p| candidate(p, false))
                        .or_else(|| s.hits.ancestors(Some(p)).find_map(|p| candidate(p, true)))
                };
                let accepted = primary.map(|axis| (p, axis)).or_else(|| {
                    choose(Some(dominant))
                        .or_else(|| (!competing_swipe).then(|| choose(None)).flatten())
                });
                let Some((p, primary)) = accepted else {
                    return false;
                };
                if key != p.key || version != p.view.visual_epoch {
                    raw = elastic::initial(p);
                }
                self.drag_pixels(p, p.vector(dx, dy), &mut raw, cx);
                self.capture = Some(Capture::Pan {
                    key: p.key,
                    epochs: p.view.axes.map(|a| a.epoch),
                    start,
                    last: [x, y],
                    primary: Some(primary),
                    raw,
                    version: p.view.visual_epoch,
                    locked,
                });
                true
            }
            None => false,
        }
    }
}
fn moved_axis(pos: f64, delta: f32, range: f32) -> f64 {
    if range > 0. && delta.is_finite() {
        (pos - f64::from(delta) / f64::from(range)).clamp(0., 1.)
    } else {
        pos
    }
}
fn components(mut d: [f32; 2], axis: Option<usize>) -> [f32; 2] {
    if let Some(i) = axis {
        d[1 - i] = 0.;
    }
    d
}
rustler::atoms! {scroll}
