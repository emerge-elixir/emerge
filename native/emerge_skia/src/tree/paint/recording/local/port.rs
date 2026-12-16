//! One captured image per owner: an ordinary vertical window or, on PRIME,
//! a stationary flat panel. A PRIME owner is tied to one context and layout.
//! No callbacks into the writer and no references to recordings between draws.
use super::*;
use arrayvec::ArrayVec;
use skia_safe::{AutoCanvasRestore, BlendMode, Canvas, IRect, Image, Rect as Bounds, RoundOut};
use std::cell::RefCell;

const MAX_ROWS: usize = 64;
const MAX_BYTES: usize = 2 << 20;
const STALE: u64 = 120;

// A closed program can still have a shader, nested pose or borrowed clip.
// Prove the simpler solid, untransformed command subset at publication;
// combine child results during the existing order fold, not during replay.
pub(super) fn plain(body: &Body) -> bool {
    let Body::Ink(d, _) = body else {
        return matches!(body, Body::Empty);
    };
    d.commands.iter().all(|(scope, cmd)| {
        scope.plane == 0
            && scope.mask == OPEN
            && matches!(
                cmd,
                Command::Glyphs {
                    color: Brush::Solid(_),
                    ..
                } | Command::Order {
                    call: Call::Children,
                    defer_clips: false,
                    ..
                } | Command::Fill(_, Brush::Solid(_))
                    | Command::LocalRule(_, Brush::Solid(_), _)
            )
    })
}

pub(super) fn coverage(reach: scroll::Reach, commands: usize) -> Option<IRect> {
    match (reach.ink, reach.shadow) {
        (scroll::Extent::Box(b), scroll::Extent::Empty) if b.is_finite() => {
            let rect: IRect = b.with_outset((1., 1.)).round_out();
            (!rect.is_empty()).then_some(rect)
        }
        (scroll::Extent::Empty, scroll::Extent::Empty) if commands == 0 => Some(IRect::default()),
        _ => None,
    }
}

// A full opaque overwrite immediately before entering the window erases
// *all* earlier ink. No looking back through the command stream, or reading
// the destination to guess the colour. Reject even slightly rounded corners.
pub(in crate::tree::paint) fn backdrop(
    draw: &Drawing,
    index: usize,
    mask: Mask,
    port: Rect,
) -> Option<u32> {
    let (scope, Command::Fill(rect, Brush::Solid(color))) = &draw.commands[index.checked_sub(1)?]
    else {
        return None;
    };
    if *scope != Scope::default() || *rect != port || *color as u8 != 255 {
        return None;
    }
    if let Some(clip) = draw.clips.one(mask)
        && (clip.rect != port || clip.radii != [0.; 4] || draw.clips.parent(mask) != OPEN)
    {
        return None;
    }
    Some(*color)
}

#[derive(Default, Debug, Clone, Copy)]
pub(crate) struct Stats {
    pub candidates: u64,
    pub stores: u64,
    pub hits: u64,
    pub reused: u64,
    pub peak: usize,
}
#[derive(PartialEq)]
struct Port {
    key: Key,
    device: IRect,
    background: u32,
    scale: f32,
}
struct Sample {
    port: Port,
    content: IRect,
    // Publication tickets are unique in the workspace. Bound both lookups
    // and recorded evidence by the number of selected rows, never document size.
    rows: ArrayVec<(u32, IRect), MAX_ROWS>,
}
impl Sample {
    fn overlap(&self, new: &Self) -> Option<IRect> {
        if self.port != new.port {
            return None;
        }
        let band = IRect::intersect(&self.content, &new.content)?;
        // Selection uses unpadded reach. A newly selected row's one-pixel
        // guard may touch this intersection. Retry the *whole* ordered proof
        // for the interior, never ignore a changed contributor inside it.
        [band, band.with_inset((0, 1))].into_iter().find(|region| {
            let intersects = |(_, r): &&(u32, IRect)| IRect::intersects(r, region);
            !region.is_empty()
                && self
                    .rows
                    .iter()
                    .filter(intersects)
                    .eq(new.rows.iter().filter(intersects))
        })
    }
}
struct Stored {
    sample: Sample,
    pixels: Pixels,
}
enum Pixels {
    Snapshot(Image),
    Raster(Image, skia_safe::Surface),
    Private(skia_safe::Surface),
}
impl Pixels {
    fn blit(&mut self, canvas: &Canvas, source: IRect) {
        let at = (source.left as f32, source.top as f32);
        let mut paint = Paint::default();
        paint.set_blend_mode(BlendMode::Src);
        match self {
            Self::Snapshot(image) | Self::Raster(image, _) => {
                canvas.draw_image(image, at, Some(&paint));
            }
            Self::Private(surface) => surface.draw(
                canvas,
                at,
                skia_safe::SamplingOptions::default(),
                Some(&paint),
            ),
        }
    }
}
#[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
struct Flat {
    panel: layer_probe::flat::Panel,
    info: ImageInfo,
    props: SurfaceProps,
    viewport: Rect,
    turn: u64,
    pixels: Option<Pixels>,
}
// Only a denied renewal can leave the verified image in place. A failed
// transfer releases the old image, never its completion proof.
#[cfg_attr(
    not(all(target_os = "linux", any(feature = "vulkan", feature = "opengl"))),
    allow(dead_code) // No GPU capture callback in a raster-only build.
)]
pub(crate) enum Capture {
    Replace(Image),
    Private(skia_safe::Surface),
    Keep,
    Discard,
}

// Borrow the target only for this replay. Copy only the port into private
// storage, never retain an alias of the leased export.
pub(in crate::tree::paint) type Store<'a> =
    dyn Fn(IRect, bool, Option<skia_safe::Surface>) -> Capture + 'a;
pub(in crate::tree::paint) struct Run<'a> {
    pub cache: &'a Cache,
    pub can_replace: bool,
    pub capture: Option<&'a Store<'a>>,
}
#[derive(Default)]
struct State {
    previous: Option<Sample>,
    stored: Option<Stored>,
    age: u64,
    used: bool,
    stats: Stats,
}
#[derive(Default)]
pub(crate) struct Cache {
    session: Option<Arc<()>>,
    turn: Option<u64>,
    viewport: Option<Rect>,
    state: RefCell<State>,
    #[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
    flat: Option<Flat>,
}
impl Cache {
    pub(crate) fn report(&self) {
        eprintln!("CPU port {:?}", self.stats());
    }
    pub(crate) fn stats(&self) -> Stats {
        self.state.borrow().stats
    }
    #[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
    pub(crate) fn scroll_resident(&self) -> bool {
        self.state.borrow().stored.is_some()
    }
    #[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
    pub(crate) fn resident(&self) -> bool {
        self.scroll_resident() || self.flat.as_ref().is_some_and(|f| f.pixels.is_some())
    }
    #[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
    pub(crate) fn trim(&mut self) {
        self.flat = None;
        let state = self.state.get_mut();
        state.stored = None;
        state.previous = None;
    }
    #[cfg(all(
        test,
        target_os = "linux",
        feature = "wayland",
        feature = "vulkan",
        feature = "opengl"
    ))]
    pub(crate) fn private_texture(&mut self) -> Option<u32> {
        let Pixels::Private(surface) = &mut self.state.get_mut().stored.as_mut()?.pixels else {
            return None;
        };
        let image = surface.make_temporary_image().unwrap();
        let (texture, _) =
            skia_safe::gpu::images::get_backend_texture_from_image(&image, false).unwrap();
        Some(texture.gl_texture_info().unwrap().id)
    }
    #[cfg(test)]
    pub(in crate::tree) fn snapshot_address(&mut self) -> *const std::ffi::c_void {
        let entry = self.state.get_mut().stored.as_mut().unwrap();
        let Pixels::Raster(image, surface) = &mut entry.pixels else {
            panic!()
        };
        let pixels = surface.peek_pixels().unwrap();
        assert_eq!(pixels.addr(), image.peek_pixels().unwrap().addr());
        assert_eq!(pixels.row_bytes(), pixels.width() as usize * 4);
        pixels.addr()
    }
    pub(in crate::tree::paint) fn begin(&mut self, scene: &Scene) -> bool {
        #[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
        {
            self.flat = None;
        }
        let Some(token) = scene.hits.tables().session.as_ref() else {
            return false;
        };
        let state = self.state.get_mut();
        if !self.session.as_ref().is_some_and(|s| Arc::ptr_eq(s, token))
            || self.viewport != Some(scene.viewport)
        {
            self.session = Some(token.clone());
            self.turn = None;
            self.viewport = Some(scene.viewport);
            state.previous = None;
            state.stored = None;
        }
        if self.turn.is_some_and(|turn| turn >= scene.draw_turn) {
            return false;
        }
        self.turn = Some(scene.draw_turn);
        if !state.used {
            state.previous = None;
        }
        state.used = false;
        state.age = state.age.saturating_add(1);
        if state.age > STALE {
            state.stored = None;
        }
        Self::supported(scene)
    }
    fn supported(scene: &Scene) -> bool {
        !(scene.has_video
            || scene.video.is_some()
            || scene
                .fonts
                .as_ref()
                .is_some_and(|f| f.base.catalog.custom())
            || scene.exit_frame.values.as_ref().is_some_and(|v| v.streamed))
    }
    // A flat panel and a scroll window are mutually exclusive. Both use the
    // same owner's single reservation, completion and pressure policy.
    #[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
    pub(in crate::tree::paint) fn panel(
        &mut self,
        canvas: &Canvas,
        scene: &Scene,
        panel: layer_probe::flat::Panel,
        capture: &Store<'_>,
        mut draw: impl FnMut(Range<usize>) -> Result<(), String>,
    ) -> Result<(), String> {
        use skia_safe::Contains;
        let state = self.state.get_mut();
        state.previous = None;
        state.stored = None;
        let end = scene.drawing.commands.len();
        let info = canvas.image_info();
        let props = canvas.base_props();
        let target = info.bounds();
        let Some(rect) = IRect::intersect(&target, &panel.bounds) else {
            self.flat = None;
            return draw(0..end);
        };
        let pixels = rect.width() as usize * rect.height() as usize;
        // Never promote partial ink, including a clipped first exposure.
        // Only the two-pixel guard can fall outside this fixed viewport.
        if !Self::supported(scene)
            || rect == target
            || !target.contains(panel.bounds.with_inset((2, 2)))
            || pixels > (4 << 20) / 4
            || !canvas.is_clip_rect()
            || canvas.device_clip_bounds() != Some(target)
            || !canvas.local_to_device_as_3x3().is_identity()
            || 3 * panel.glyphs * 125 <= 3 * 4000 + 4 * (pixels * 14 / 100)
        {
            self.flat = None;
            return draw(0..end);
        }
        state.stats.candidates += 1;
        let Some(entry) = self.flat.as_mut().filter(|f| {
            f.panel == panel && f.info == info && f.props == props && f.viewport == scene.viewport
        }) else {
            self.flat = Some(Flat {
                panel,
                info,
                props,
                turn: scene.draw_turn,
                viewport: scene.viewport,
                pixels: None,
            });
            return draw(0..end);
        };
        if scene.draw_turn <= entry.turn {
            return draw(0..end);
        }
        entry.turn = scene.draw_turn;
        // Capture the real, cleared target after drawing the entire range,
        // before any suffix. Preserve subpixel phase and rounding. The prefix
        // is proven disjoint, so Src replaces exactly the same backdrop.
        if let Some(image) = &mut entry.pixels {
            draw(0..panel.start)?;
            image.blit(canvas, rect);
            state.stats.hits += 1;
            state.stats.reused += pixels as u64;
        } else {
            draw(0..panel.end)?;
            entry.pixels = match capture(rect, false, None) {
                Capture::Private(s) => Some(Pixels::Private(s)),
                Capture::Replace(i) => Some(Pixels::Snapshot(i)),
                Capture::Keep | Capture::Discard => None,
            };
            if entry.pixels.is_some() {
                state.stats.stores += 1;
                state.stats.peak = state.stats.peak.max(pixels * 4);
            }
        }
        if panel.end < end {
            draw(panel.end..end)?;
        }
        Ok(())
    }
    pub(crate) fn raster(&mut self, scene: &Scene) -> Result<Vec<u8>, String> {
        if !self.begin(scene) {
            return scene.rasterize();
        }
        // raster_target fixes format, alpha, colour space and surface props.
        let run = Run {
            cache: self,
            can_replace: false,
            capture: None,
        };
        let mut replay = scene.replay();
        replay.port = Some(&run);
        raster_target(scene.viewport, |c| {
            raster_replay(c, &scene.drawing, replay, scene.fonts.as_ref())
        })
    }
}
// Project one equal step. Only price rows a fresh image would cover fully
// within that view, but the verified old band would still have to replay.
// This is a cost estimate only; the next hit still needs its own proof.
fn newly_covered(row: &IRect, band: IRect, content: IRect, step: i32) -> bool {
    if row.right <= content.left || row.left >= content.right {
        return false;
    }
    if step > 0 {
        row.bottom > band.bottom
            && row.bottom <= content.bottom
            && row.bottom > content.top.saturating_add(step)
    } else {
        row.top < band.top
            && row.top >= content.top
            && row.top < content.bottom.saturating_add(step)
    }
}

#[test]
fn renewal_prices_only_newly_skippable_rows_in_the_predicted_view() {
    let content = IRect::new(0, 100, 200, 200);
    let band = IRect::new(0, 120, 200, 180);
    let price =
        |top, bottom, step| newly_covered(&IRect::new(10, top, 90, bottom), band, content, step);
    assert!(price(170, 200, 10));
    assert!(!price(170, 201, 10)); // still needed at the exposed edge
    assert!(!price(170, 180, 10)); // already covered
    assert!(!price(170, 190, 90)); // leaves the viewport
    assert!(price(100, 130, -10));
    assert!(!price(99, 130, -10));
    assert!(!price(120, 130, -10));
    assert!(!price(110, 130, -90));
    assert!(!newly_covered(
        &IRect::new(201, 170, 250, 200),
        band,
        content,
        10
    ));
}

impl Run<'_> {
    pub(in crate::tree::paint) fn draw(
        &self,
        w: &Window,
        canvas: &Canvas,
        glyphs: &mut impl FnMut(&Canvas, GlyphPaintRun, &Paint) -> Result<(), String>,
        replay: Replay<'_>,
        background: u32,
    ) -> Result<bool, String> {
        let state = &mut *self.cache.state.borrow_mut();
        // At most one composite and one store per frame. Skip cheap windows.
        if state.used
            || w.counts[1] < 64
            || w.host != w.key
            || w.banded
            || w.floats
            || w.shift[0] != 0.
            || w.shift[1].fract() != 0.
            || w.shift[1].abs() > 1_000_000.
            || !canvas.is_clip_rect()
            || !canvas.local_to_device_as_3x3().is_identity()
        {
            return Ok(false);
        }
        let Some(device) = canvas.device_clip_bounds() else {
            return Ok(false);
        };
        if replay
            .limit
            .is_none_or(|a| sk(a.body) != Bounds::from(device))
            || sk(w.clip) != Bounds::from(device)
        {
            return Ok(false);
        }
        let pixels = device.width() as usize * device.height() as usize;
        if pixels > MAX_BYTES / 4
            || (self.capture.is_some() && device == canvas.image_info().bounds())
        {
            return Ok(false);
        }
        let content = device.with_offset((0, -w.shift[1] as i32));
        let mut rows = ArrayVec::<&Local, MAX_ROWS>::new();
        if w.children(0)
            .find(false, |r| {
                (r.closed == 0
                    || !r.plain
                    || r.input.reach().is_none()
                    || rows.try_push(r).is_err())
                .then_some(())
            })
            .is_some()
        {
            return Ok(false);
        }
        let now = Sample {
            port: Port {
                key: w.key.expect("sealed window"),
                device,
                background,
                scale: w.view.scale,
            },
            content,
            rows: rows
                .iter()
                .map(|r| (r.closed, r.input.reach().unwrap()))
                .collect(),
        };
        state.used = true;
        state.stats.candidates += 1;
        let previous = state.previous.replace(now);
        let now = state.previous.as_ref().unwrap();
        // Only count work we can skip entirely. Rows touching an exposed
        // edge must still run their full program. Prices in ns are initial
        // CPU estimates from the Cards direct, copy and cold-store controls.
        // Keep initial admission and hit thresholds fixed. Only replacement
        // or in-place GPU refresh uses batched edge prices below.
        let transfer = pixels as u64 * 14 / 100;
        let composite = 4_000 + transfer;
        let skipped = |band: IRect| -> u64 {
            rows.iter()
                .zip(&now.rows)
                .filter(|(_, (_, b))| {
                    IRect::intersects(b, &band)
                        && (band.top == content.top || b.top >= band.top)
                        && (band.bottom == content.bottom || b.bottom <= band.bottom)
                })
                .map(|(r, _)| {
                    let [commands, glyphs, _] = r.counts;
                    // Price dispatch as well as glyphs, but never reward
                    // batches of cheap fills just for having many commands.
                    glyphs as u64 * 125 + commands.min(glyphs) as u64 * 650
                })
                .sum()
        };
        let recent = || {
            previous
                .as_ref()
                .filter(|last| last.content != content)
                .and_then(|last| last.overlap(now))
        };
        let renewal = if let Some(entry) = &mut state.stored
            && let Some(band) = entry.sample.overlap(now)
            && let saved = skipped(band)
            && saved > composite
        {
            let _guard = AutoCanvasRestore::guard(canvas, true);
            canvas.translate((0., w.shift[1]));
            let source = entry.sample.content;
            {
                let _clip = AutoCanvasRestore::guard(canvas, true);
                canvas.clip_rect(Bounds::from(band), None, false);
                entry.pixels.blit(canvas, source);
            }
            for edge in [
                IRect {
                    bottom: band.top,
                    ..content
                },
                IRect {
                    top: band.bottom,
                    ..content
                },
            ] {
                if edge.is_empty() {
                    continue;
                }
                let _clip = AutoCanvasRestore::guard(canvas, true);
                canvas.clip_rect(Bounds::from(edge), None, false);
                let replay = replay.translated(w.shift);
                for (r, (_, bounds)) in rows.iter().zip(&now.rows) {
                    if IRect::intersects(bounds, &edge) {
                        r.draw(canvas, glyphs, replay)?;
                    }
                }
            }
            // On a continuing pan, price a fresh capture against paying for
            // increasingly wide edges. Require three predicted uses to pay
            // back the extra copy; a reversal toward the anchor doesn't roll.
            let roll = previous.as_ref().is_some_and(|last| {
                let a = source.top;
                let b = last.content.top;
                let c = content.top;
                if !((a < b && b < c) || (a > b && b > c)) {
                    return false;
                }
                let Some(next) = recent() else {
                    return false;
                };
                if !self.can_replace && !matches!(entry.pixels, Pixels::Private(_)) {
                    return 3 * skipped(next) > 3 * saved + transfer;
                }
                // Experimental GPU prices in ns. Don't wait for the back
                // edge of the previous view to pass a complete row again.
                let extra: u64 = rows
                    .iter()
                    .zip(&now.rows)
                    .filter(|(_, (_, r))| newly_covered(r, band, content, c - b))
                    .map(|(r, _)| {
                        let [commands, glyphs, _] = r.counts;
                        glyphs as u64 * 100 + commands.min(glyphs) as u64 * 650
                    })
                    .sum();
                3 * extra > pixels as u64 * 7 / 100
            });
            state.age = 0;
            state.stats.hits += 1;
            state.stats.reused += band.width() as u64 * band.height() as u64;
            if !roll {
                return Ok(true);
            }
            true
        } else {
            if recent().is_none_or(|next| 3 * skipped(next) <= 3 * composite + transfer) {
                return Ok(false);
            }
            w.draw(canvas, glyphs, replay)?;
            false
        };
        // Capture before chrome. On a deferred renewal keep the *original*
        // sample and its pixels together. The next draw must still prove its
        // own band against them. Never replay a finished frame a second time.
        let capture = if let Some(snapshot) = self.capture {
            let buffer = state.stored.as_ref().and_then(|entry| match &entry.pixels {
                Pixels::Private(surface) => Some(surface.clone()),
                _ => None,
            });
            match snapshot(device, renewal, buffer) {
                Capture::Private(surface) => Some(Pixels::Private(surface)),
                Capture::Replace(image) => Some(Pixels::Snapshot(image)),
                Capture::Keep if renewal => return Ok(true),
                Capture::Keep | Capture::Discard => {
                    state.stored = None;
                    return Ok(true);
                }
            }
        } else {
            capture_raster(canvas, device, state.stored.take())
        };
        if let Some(backing) = capture {
            let sample = state.previous.take().unwrap();
            state.stored = Some(Stored {
                sample,
                pixels: backing,
            });
            state.age = 0;
            state.stats.stores += 1;
            state.stats.peak = state.stats.peak.max(pixels * 4);
        }
        Ok(true)
    }
}

fn capture_raster(canvas: &Canvas, device: IRect, previous: Option<Stored>) -> Option<Pixels> {
    let info = canvas.image_info().with_dimensions(device.size());
    let buffer = previous.and_then(|entry| {
        let Stored {
            sample,
            pixels: Pixels::Raster(image, mut surface),
        } = entry
        else {
            return None;
        };
        // The snapshot shares raster storage. Drop the sole reader first.
        drop(image);
        if sample.port.device.size() != device.size() {
            return None;
        }
        surface.notify_content_will_change(skia_safe::surface::ContentChangeMode::Discard);
        Some(surface)
    });
    if let Some(mut surface) =
        buffer.or_else(|| surfaces::raster(&info, None, Some(&canvas.base_props())))
        && let Some(mut dst) = surface.peek_pixels()
        && canvas.read_pixels_to_pixmap(&mut dst, (device.left, device.top))
        && let Some(image) = surface.image_snapshot_with_bounds(info.bounds())
    {
        Some(Pixels::Raster(image, surface))
    } else {
        None
    }
}
