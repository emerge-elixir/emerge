//! Observe closed local programs at the existing replay call. No walk of the
//! order, no pixels, no references to drawings, command banks or leases.
//! These are nominations, not proof that replacing a draw is legal or cheaper.
use super::*;
use skia_safe::Rect as Bounds;
use slotmap::Key as _;

const SETS: usize = 128;
const WAYS: usize = 4;
const STALE: u64 = 120;
const THRESHOLDS: [u64; 4] = [1, 2, 4, 8];

// Capture the common caller state once, not three Skia queries for every
// token on every line. Every sibling restores this canvas before returning.
pub(in crate::tree::paint) struct View {
    origin: [f32; 2],
    clip: Bounds,
}
impl View {
    pub(in crate::tree::paint) fn at(
        canvas: &Canvas,
        limit: Option<pose::Aperture>,
    ) -> Option<Self> {
        let matrix = canvas.local_to_device_as_3x3();
        if !matrix.is_translate() || !canvas.is_clip_rect() {
            return None;
        }
        let origin = [matrix.translate_x(), matrix.translate_y()];
        let mut clip =
            Bounds::from(canvas.device_clip_bounds()?).with_offset((-origin[0], -origin[1]));
        if limit.is_some_and(|l| !clip.intersect(sk(l.body))) {
            return None;
        }
        Some(Self { origin, clip })
    }
}

pub(in crate::tree::paint) struct Program {
    pub offset: [f32; 2],
    pub attachment: Attachment,
    pub version: u32,
    pub own: u64,
    pub bounds: Bounds,
    pub counts: [usize; 3],
}

#[derive(Clone, Copy)]
struct Sample {
    key: Attachment,
    version: u32,
    own: u64,
    frame: u64,
    stable_region: u64,
    origin: [f32; 2],
    exposure: Bounds,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::tree) struct Work {
    pub bodies: u64,
    pub cropped: u64,
    pub commands: u64,
    pub glyphs: u64,
    pub pixels: u64,
}
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::tree) struct Counts {
    pub frames: u64,
    pub cold: u64,
    pub own_changed: u64,
    pub rebuilt: u64,
    pub reuse: u64,
    pub moved: u64,
    pub exposure_changed: u64,
    pub phase_changed: u64,
    pub partial: u64,
    pub expired: u64,
    pub evicted: u64,
    pub dropped: u64,
    pub highest: [Work; 4],
}

pub(in crate::tree) struct Trace {
    // This identity token belongs to the recording workspace. It has no
    // backreference to its owner. Tickets and draw turns are workspace-local.
    session: Option<Arc<()>>,
    turn: Option<u64>,
    sets: Box<[[Option<Sample>; WAYS]]>,
    pub totals: Counts,
}
impl Default for Trace {
    fn default() -> Self {
        Self {
            session: None,
            turn: None,
            sets: vec![[None; WAYS]; SETS].into_boxed_slice(),
            totals: Counts::default(),
        }
    }
}
impl Trace {
    pub(super) fn begin(&mut self, scene: &Scene, canvas: &Canvas) -> bool {
        let Some(token) = scene.hits.tables().session.as_ref() else {
            return false;
        };
        if !self.session.as_ref().is_some_and(|s| Arc::ptr_eq(s, token)) {
            self.sets.fill([None; WAYS]);
            self.session = Some(token.clone());
            self.turn = None;
        }
        // An older pinned reader, a hit-only patch and any duplicate pass
        // must not age evidence. Coalesced changes count as one visible draw.
        if self.turn.is_some_and(|turn| turn >= scene.draw_turn) {
            return false;
        }
        self.turn = Some(scene.draw_turn);
        self.totals.frames = self.totals.frames.saturating_add(1);
        !scene.has_video
            && scene.video.is_none()
            && !scene.exit_frame.values.as_ref().is_some_and(|v| v.streamed)
            && canvas.local_to_device_as_3x3().is_identity()
            && canvas.is_clip_rect()
            && canvas.device_clip_bounds() == Some(canvas.image_info().bounds())
    }

    // Four ways limit both lookup and eviction work. Never evict a sample
    // already observed in this frame: a collision can only lose evidence.
    fn observe_sample(&mut self, p: &Program, origin: [f32; 2], exposure: Bounds) -> u64 {
        let set = &mut self.sets[p.attachment.0.data().as_ffi() as usize % SETS];
        let n = &mut self.totals;
        let i = set
            .iter()
            .position(|s| s.is_some_and(|s| s.key == p.attachment))
            .unwrap_or_else(|| {
                set.iter()
                    .enumerate()
                    .min_by_key(|(_, s)| s.map(|s| s.frame))
                    .unwrap()
                    .0
            });
        let slot = &mut set[i];
        let previous = slot.filter(|s| n.frames - s.frame <= STALE);
        let stable_region = match previous {
            Some(s) if s.frame == n.frames => {
                if s.key != p.attachment {
                    n.dropped = n.dropped.saturating_add(1);
                }
                return 0;
            }
            Some(s) if s.key == p.attachment && s.version == p.version => {
                n.reuse = n.reuse.saturating_add(1);
                n.moved = n.moved.saturating_add(u64::from(s.origin != origin));
                n.exposure_changed = n
                    .exposure_changed
                    .saturating_add(u64::from(s.exposure != exposure));
                // A clipped observation is only evidence for that exact
                // local region. A stable fraction with an integer translation
                // keeps its phase; a fractional pan resets the region streak.
                let same_phase = |x: f32, y: f32| x - x.floor() == y - y.floor();
                let aligned =
                    same_phase(s.origin[0], origin[0]) && same_phase(s.origin[1], origin[1]);
                n.phase_changed = n.phase_changed.saturating_add(u64::from(!aligned));
                if aligned && s.exposure == exposure {
                    s.stable_region.saturating_add(1)
                } else {
                    0
                }
            }
            Some(s) if s.key == p.attachment => {
                // A new child order, geometry rebuild or re-recording after
                // eviction need not mean that the owner's own ink changed.
                let counter = if s.own == p.own {
                    &mut n.rebuilt
                } else {
                    &mut n.own_changed
                };
                *counter = counter.saturating_add(1);
                0
            }
            _ => {
                n.expired = n
                    .expired
                    .saturating_add(u64::from(slot.is_some() && previous.is_none()));
                n.evicted = n.evicted.saturating_add(u64::from(previous.is_some()));
                n.cold = n.cold.saturating_add(1);
                0
            }
        };
        n.partial = n.partial.saturating_add(u64::from(exposure != p.bounds));
        *slot = Some(Sample {
            key: p.attachment,
            version: p.version,
            own: p.own,
            frame: n.frames,
            stable_region,
            origin,
            exposure,
        });
        stable_region
    }

    pub(in crate::tree::paint) fn observe(&mut self, view: &View, covered: u8, p: Program) -> u8 {
        let [dx, dy] = p.offset;
        let origin = [view.origin[0] + dx, view.origin[1] + dy];
        let mut exposure = p.bounds;
        if !exposure.is_finite() || !exposure.intersect(view.clip.with_offset((-dx, -dy))) {
            return 0;
        }
        let stable = self.observe_sample(&p, origin, exposure);
        if stable == 0 {
            return 0;
        }
        let cropped = exposure != p.bounds;
        let device = exposure.with_offset((origin[0], origin[1]));
        let area = ((device.right.ceil() - device.left.floor()) as u64)
            .saturating_mul((device.bottom.ceil() - device.top.floor()) as u64);
        // Four independent highest-stable controls. Continue observing the
        // children so an inner body can survive a later parent edit, but
        // never count a selected ancestor's work twice for the same N.
        let mut selected = 0;
        for (i, threshold) in THRESHOLDS.into_iter().enumerate() {
            let bit = 1 << i;
            if stable >= threshold && covered & bit == 0 {
                selected |= bit;
                let work = &mut self.totals.highest[i];
                work.bodies = work.bodies.saturating_add(1);
                work.cropped = work.cropped.saturating_add(u64::from(cropped));
                work.commands = work.commands.saturating_add(p.counts[0] as u64);
                work.glyphs = work.glyphs.saturating_add(p.counts[1] as u64);
                work.pixels = work.pixels.saturating_add(area);
            }
        }
        selected
    }
}
