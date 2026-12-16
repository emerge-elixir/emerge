//! Replay experiments. Only built with bench-diagnostics. Track one
//! ordinary child of a plain root, not every slot in the document. The flat
//! command comparison is a conservative experimental oracle, not the policy
//! or the incremental versioning scheme for production.
pub(in crate::tree) mod flat;
pub(in crate::tree) mod visible;
use super::*;
use skia_safe::{Canvas, Color, Image};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(in crate::tree) struct Counts {
    pub updates: u64,
    pub stops: u64,
}
#[derive(Default)]
struct Watch {
    key: Option<Attachment>,
    seen: bool,
    requested: bool,
    changed: bool,
    counts: Counts,
}
impl Watch {
    fn commit(&mut self) {
        if self.seen && self.requested {
            let n = if self.changed {
                &mut self.counts.updates
            } else {
                &mut self.counts.stops
            };
            *n = n.saturating_add(1);
        }
        self.seen |= self.requested;
        self.requested = false;
        self.changed = false;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Cursor {
    commands: usize,
    ids: usize,
    points: usize,
    planes: usize,
}
impl Cursor {
    fn at(d: &Drawing) -> Self {
        Self {
            commands: d.commands.len(),
            ids: d.ids.len(),
            points: d.positions.len(),
            planes: d.planes.0.len(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Body {
    attachment: Attachment,
    start: Cursor,
    end: Cursor,
}
impl Body {
    fn matches(self, a: &Drawing, b: &Drawing) -> bool {
        let (s, e) = (self.start, self.end);
        // Flat buffers are contiguous. No command reads a plane created
        // later by the moving sibling. Compare all shared style/clip data.
        a.commands.vec()[s.commands..e.commands] == b.commands.vec()[s.commands..e.commands]
            && a.ids.vec()[s.ids..e.ids] == b.ids.vec()[s.ids..e.ids]
            && a.positions.vec()[s.points..e.points] == b.positions.vec()[s.points..e.points]
            && a.planes.0.vec()[..e.planes] == b.planes.0.vec()[..e.planes]
            && a.clips == b.clips
            && a.materials == b.materials
            && a.shadow_guards == b.shadow_guards
    }
}
#[derive(Clone, Copy, Debug)]
pub(in crate::tree) struct Layer {
    body: Body,
    version: u64,
    draw_turn: u64,
    picture: u64,
    scale: f32,
}

#[derive(Default)]
pub(in crate::tree) struct Probe {
    pub ordinal: Option<usize>,
    pub(super) flat: flat::Selector,
    pub(super) draw_turn: u64,
    picture: u64,
    ticket: u32,
    target: Option<Attachment>,
    open: Option<(usize, Cursor)>,
    pending: Option<Body>,
    installed: Option<Layer>,
    watch: Option<Box<[Watch; 3]>>,
}
impl Probe {
    pub(super) fn issue(&mut self) -> u32 {
        // A spent workspace stops nominating, never recycles a live ticket.
        let Some(next) = self.ticket.checked_add(1) else {
            return 0;
        };
        self.ticket = next;
        next
    }
    #[cfg(test)]
    pub(in crate::tree) fn watch(&mut self, keys: [Attachment; 3]) {
        self.watch = Some(Box::new(keys.map(|key| Watch {
            key: Some(key),
            ..Default::default()
        })));
    }
    #[cfg(test)]
    pub(in crate::tree) fn counts(&self) -> [Counts; 3] {
        self.watch.as_ref().unwrap().each_ref().map(|w| w.counts)
    }
    pub(in crate::tree) fn compose(
        &mut self,
        k: Attachment,
        requested: Outputs,
        result: Option<Outputs>,
    ) {
        if let Some(watch) = &mut self.watch
            && requested.includes(0)
            && let Some(w) = watch.iter_mut().find(|w| w.key == Some(k))
        {
            w.requested = true;
            w.changed |= result.is_some_and(|o| o.includes(0));
        }
    }
    pub(super) fn begin(&mut self, e: &Elements, root: Option<Key>, stationary: bool) {
        self.flat.begin(e, root.filter(|_| stationary));
        static ORDINAL: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
        let ordinal = self.ordinal.or_else(|| {
            *ORDINAL.get_or_init(|| std::env::var("EMERGE_BENCH_LAYER").ok()?.parse().ok())
        });
        self.open = None;
        self.pending = None;
        self.target = ordinal.and_then(|i| {
            let r = root?;
            // No ancestor group can fold or enclose the chosen range.
            if e.attrs[r].opacity.is_some()
                || !matches!(e.slots[r].shape, Shape::El | Shape::Column | Shape::Row)
            {
                return None;
            }
            let &k = e.children(r).get(i)?;
            Some(Attachment(k, e.slots[k].attachment))
        });
    }
    pub(super) fn open(&mut self, k: Key, depth: usize, d: &Drawing, e: &Elements, l: &Layers) {
        self.flat.open(k, depth, d, e, l);
        if self.target.is_some_and(|a| a.0 == k) {
            self.open = Some((depth, Cursor::at(d)));
        }
    }
    pub(super) fn close(&mut self, depth: usize, d: &Drawing) {
        self.flat.close(depth, d);
        if let Some((at, start)) = self.open
            && at == depth
        {
            self.open = None;
            let end = Cursor::at(d);
            if end.commands > start.commands {
                self.pending = Some(Body {
                    attachment: self.target.unwrap(),
                    start,
                    end,
                });
            }
        }
    }
    // Compare before publish while both generations already exist. Never
    // pin a scene/slot for the probe. An abandoned build is not a version.
    pub(super) fn commit(
        &mut self,
        draw: &Buffers<Drawing, 8>,
        dirty: bool,
        picture: u64,
        scale: f32,
    ) -> Option<Layer> {
        if let Some(watch) = &mut self.watch {
            watch.iter_mut().for_each(Watch::commit);
        }
        // A warm pan can change only bindings, not a single flat command.
        if dirty || self.picture != picture {
            self.draw_turn = self.draw_turn.saturating_add(1);
            self.picture = picture;
        }
        if dirty {
            self.flat.publish(&draw.build, scale);
        }
        let old = self.installed;
        self.installed = if dirty {
            self.pending
        } else {
            old.map(|l| l.body)
        }
        .map(|body| {
            let version = old
                .filter(|l| {
                    l.body == body
                        && l.picture == picture
                        && l.scale == scale
                        && (!dirty || body.matches(draw.current(), &draw.build))
                })
                .map_or_else(
                    || {
                        static NEXT: AtomicU64 = AtomicU64::new(1);
                        NEXT.fetch_add(1, Ordering::Relaxed)
                    },
                    |l| l.version,
                );
            Layer {
                body,
                version,
                draw_turn: self.draw_turn,
                picture,
                scale,
            }
        });
        self.installed
    }
}

// One full, stationary viewport. Never grow the texture with document size.
// This ceiling bounds the snapshot payload, not driver allocations or MSAA.
const MAX_BYTES: usize = 32 * 1024 * 1024;
#[derive(Default, Debug)]
pub(in crate::tree) struct Stats {
    pub hits: u64,
    pub stores: u64,
    pub direct: u64,
    pub opportunities: u64,
    pub bytes: usize,
    pub verified: u64,
}
struct Entry {
    info: ImageInfo,
    props: SurfaceProps,
    version: u64,
    last_turn: u64,
    fonts: Option<text::Catalog>,
    image: Option<Image>,
}
#[derive(Default)]
pub(crate) struct LayerCache {
    entry: Option<Entry>,
    pub(in crate::tree) visible: Option<Box<std::cell::RefCell<visible::Trace>>>,
    pub(in crate::tree) stats: Stats,
    trace_only: bool,
    verify: bool,
    // Opt in only for fixtures whose earlier ink is disjoint. SrcOver on
    // arbitrary earlier ink need not round like direct replay.
    pub(crate) disjoint_prefix: bool,
}
impl LayerCache {
    pub(in crate::tree) fn visible() -> Self {
        Self {
            visible: Some(Box::default()),
            ..Self::default()
        }
    }
    #[cfg(test)]
    pub(in crate::tree) fn trace() -> Self {
        Self {
            trace_only: true,
            ..Self::default()
        }
    }
    #[cfg(all(target_os = "linux", any(feature = "opengl", feature = "vulkan")))]
    pub(crate) fn prime() -> Option<Self> {
        if std::env::var_os("EMERGE_BENCH_VISIBLE").is_some() {
            return Some(Self::visible());
        }
        std::env::var_os("EMERGE_BENCH_LAYER")?;
        Some(Self {
            trace_only: std::env::var_os("EMERGE_BENCH_TRACE_ONLY").is_some(),
            verify: std::env::var_os("EMERGE_BENCH_VERIFY").is_some(),
            disjoint_prefix: std::env::var_os("EMERGE_BENCH_DISJOINT_PREFIX").is_some(),
            ..Self::default()
        })
    }
    #[cfg(all(target_os = "linux", any(feature = "opengl", feature = "vulkan")))]
    pub(crate) fn report(&self) {
        if let Some(trace) = &self.visible {
            eprintln!("visible locals {:?}", trace.borrow().totals);
        } else {
            eprintln!("layer probe {:?}", self.stats);
        }
    }
    pub(in crate::tree) fn raster(&mut self, scene: &Scene) -> Result<Vec<u8>, String> {
        raster_target(scene.viewport, |canvas| {
            self.paint(canvas, scene, false, |c, replay, r| {
                raster_range(c, &scene.drawing, replay, scene.fonts.as_ref(), r)
            })
        })
    }
    // Only called on a fresh clear, by one owner on one context. Wait for
    // actual reuse before storing. A changing body never allocates a surface.
    pub(super) fn paint(
        &mut self,
        canvas: &Canvas,
        scene: &Scene,
        gpu: bool,
        mut replay_range: impl FnMut(&Canvas, recording::Replay<'_>, Range<usize>) -> Result<(), String>,
    ) -> Result<(), String> {
        let end = scene.drawing.commands.len();
        let mut replay = scene.replay();
        if let Some(trace) = self.visible.as_deref() {
            if trace.borrow_mut().begin(scene, canvas) {
                replay.visible = Some(trace);
            }
            return replay_range(canvas, replay, 0..end);
        }
        let mut draw = |c: &Canvas, range| replay_range(c, replay, range);
        let Some(layer) = scene.layer.filter(|l| {
            !scene.has_video
                && scene.video.is_none()
                && !scene.exit_frame.values.as_ref().is_some_and(|v| v.streamed)
                && (!gpu || self.disjoint_prefix || l.body.start.commands == 0)
        }) else {
            self.entry = None;
            self.stats.direct += 1;
            return draw(canvas, 0..end);
        };
        let info = canvas.image_info();
        let props = canvas.base_props();
        let bytes = info.compute_min_byte_size();
        let (a, b) = (layer.body.start.commands, layer.body.end.commands);
        if bytes == 0
            || bytes > MAX_BYTES
            || !canvas.local_to_device_as_3x3().is_identity()
            || !canvas.is_clip_rect()
            || canvas.device_clip_bounds() != Some(info.bounds())
            || (a != 0 && info.is_opaque())
        {
            self.stats.direct += 1;
            return draw(canvas, 0..end);
        }
        let fonts = scene.fonts.as_ref().map(|f| &f.base.catalog);
        let Some(entry) = self.entry.as_mut().filter(|e| {
            e.version == layer.version
                && e.info == info
                && e.props == props
                && match (&e.fonts, fonts) {
                    (None, None) => true,
                    (Some(x), Some(y)) => x.same(y),
                    _ => false,
                }
        }) else {
            self.entry = Some(Entry {
                info,
                props,
                version: layer.version,
                last_turn: layer.draw_turn,
                fonts: fonts.cloned(),
                image: None,
            });
            self.stats.direct += 1;
            return draw(canvas, 0..end);
        };
        let next = entry.last_turn != layer.draw_turn;
        entry.last_turn = layer.draw_turn;
        self.stats.opportunities = self.stats.opportunities.saturating_add(u64::from(next));
        if self.trace_only || (!next && entry.image.is_none()) {
            self.stats.direct += 1;
            return draw(canvas, 0..end);
        }
        if entry.image.is_none() {
            let surface = if gpu {
                canvas.new_surface(&info, Some(&props))
            } else {
                surfaces::raster(&info, None, Some(&props))
            };
            if let Some(mut surface) = surface {
                surface.canvas().clear(Color::TRANSPARENT);
                draw(surface.canvas(), a..b)?;
                entry.image = surface
                    .image_snapshot_with_bounds(info.bounds())
                    .filter(|image| image.is_texture_backed() == gpu);
            }
            if entry.image.is_none() {
                self.stats.direct += 1;
                return draw(canvas, 0..end);
            }
            self.stats.stores += 1;
            self.stats.bytes = bytes;
        } else {
            self.stats.hits += 1;
        }
        if a != 0 {
            draw(canvas, 0..a)?;
        }
        let mut paint = Paint::default();
        if a == 0 {
            paint.set_blend_mode(skia_safe::BlendMode::Src);
        }
        canvas.draw_image(entry.image.as_ref().unwrap(), (0., 0.), Some(&paint));
        if b != end {
            draw(canvas, b..end)?;
        }
        // Read both results from the same GPU target. Vulkan additionally
        // checks its final source copy into the linear export image.
        if self.verify {
            let read = || {
                let mut pixels = vec![0; bytes];
                canvas
                    .read_pixels(&info, &mut pixels, info.min_row_bytes(), (0, 0))
                    .then_some(pixels)
                    .ok_or("layer comparison readback failed")
            };
            let cached = read()?;
            canvas.clear(Color::TRANSPARENT);
            draw(canvas, 0..end)?;
            let direct = read()?;
            if cached != direct {
                let differences = cached
                    .chunks_exact(4)
                    .zip(direct.chunks_exact(4))
                    .filter(|(x, y)| x != y)
                    .count();
                let i = cached
                    .iter()
                    .zip(&direct)
                    .position(|(a, b)| a != b)
                    .unwrap()
                    & !3;
                canvas.clear(Color::TRANSPARENT);
                draw(canvas, 0..end)?;
                let again = read()?;
                let msg = format!(
                    "layer comparison failed: {differences} different pixels; first at ({}, {}): {:?} vs {:?}, direct repeat identical: {}",
                    (i % info.min_row_bytes()) / 4,
                    i / info.min_row_bytes(),
                    &cached[i..i + 4],
                    &direct[i..i + 4],
                    again == direct
                );
                eprintln!("{msg}");
                return Err(msg);
            }
            self.stats.verified += 1;
        }
        Ok(())
    }
}
