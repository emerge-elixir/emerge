//! Forced CPU experiment for one static document on one vertical port. Only
//! the test writer may supply reach from the exact layout just sealed. Never
//! use live Parts for installed readers. Compare every output with direct.
use super::*;
use arrayvec::ArrayVec;
use skia_safe::{AutoCanvasRestore, Canvas, Color, IRect, Image, Rect as Bounds, RoundOut};
use std::cell::RefCell;

const LIMIT: usize = 2 << 20;
const MAX: usize = 64;
#[derive(Clone, Copy, Debug)]
pub(in crate::tree) enum Mode {
    Rows,
    Strips(Transfer),
    Overlap(Transfer),
}
#[derive(Clone, Copy, Debug)]
pub(in crate::tree) enum Transfer {
    Blend,
    Src,
    Copy,
}
#[derive(Default, Debug, Clone, Copy)]
pub(in crate::tree) struct Stats {
    pub hits: usize,
    pub stores: usize,
    pub direct: usize,
    pub reused: usize,
    pub peak: usize,
}
struct Entry {
    rect: IRect,
    contributors: Vec<(u32, IRect)>,
    image: Image,
}
impl Entry {
    fn draw(&self, canvas: &Canvas, mode: Mode, overlap: IRect) {
        let at = (self.rect.left as f32, self.rect.top as f32);
        match mode {
            Mode::Rows | Mode::Overlap(Transfer::Blend) | Mode::Strips(Transfer::Blend) => {
                canvas.draw_image(&self.image, at, None);
            }
            Mode::Overlap(Transfer::Src) | Mode::Strips(Transfer::Src) => {
                let mut paint = Paint::default();
                paint.set_blend_mode(skia_safe::BlendMode::Src);
                canvas.draw_image(&self.image, at, Some(&paint));
            }
            Mode::Overlap(Transfer::Copy) | Mode::Strips(Transfer::Copy) => {
                // write_pixels ignores the CTM and clip. Only copy the exact
                // intersection, in device coordinates, on this raster target.
                let pixels = self.image.peek_pixels().unwrap();
                let src = overlap.with_offset((-self.rect.left, -self.rect.top));
                let piece = pixels.extract_subset(src).unwrap();
                let top = overlap.top + canvas.local_to_device_as_3x3().translate_y() as i32;
                assert!(canvas.write_pixels(
                    piece.info(),
                    piece.bytes().unwrap(),
                    piece.row_bytes(),
                    (overlap.left, top)
                ));
            }
        }
    }
    fn bytes(&self) -> usize {
        4 * self.image.width() as usize * self.image.height() as usize
    }
}
struct State {
    mode: Mode,
    entries: Vec<Entry>,
    bytes: usize,
    stats: Stats,
    backdrop: Option<Color>,
    verify: bool,
}
pub(in crate::tree) struct Cache(RefCell<State>);
pub(in crate::tree) struct Probe<'a> {
    cache: &'a Cache,
    parts: &'a Parts,
}
impl Cache {
    pub(in crate::tree) fn new(mode: Mode, verify: bool) -> Self {
        Self(RefCell::new(State {
            mode,
            entries: Vec::with_capacity(MAX),
            bytes: 0,
            stats: Stats::default(),
            backdrop: None,
            verify,
        }))
    }
    pub(in crate::tree) fn stats(&self) -> Stats {
        self.0.borrow().stats
    }
    pub(in crate::tree) fn raster(&self, scene: &Scene, parts: &Parts) -> Vec<u8> {
        let probe = Probe { cache: self, parts };
        let mut replay = scene.replay();
        replay.scroll = Some(&probe);
        raster_target(scene.viewport, |c| {
            raster_replay(c, &scene.drawing, replay, scene.fonts.as_ref())
        })
        .unwrap()
    }
}
fn pixels(area: IRect) -> usize {
    area.width() as usize * area.height() as usize
}
fn contributors<'a>(
    rows: &'a [(&Local, IRect)],
    area: IRect,
) -> impl Iterator<Item = (u32, IRect)> + 'a {
    rows.iter()
        .filter(move |(_, r)| IRect::intersects(r, &area))
        .map(|(r, b)| (r.closed, *b))
}
impl State {
    fn region(
        &mut self,
        canvas: &Canvas,
        area: IRect,
        rows: &[(&Local, IRect)],
        mut draw: impl FnMut(&Canvas, &Local) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut direct = |c: &Canvas, band: IRect| {
            let _guard = AutoCanvasRestore::guard(c, true);
            c.clip_rect(Bounds::from(band), None, false);
            rows.iter()
                .filter(|(_, r)| IRect::intersects(r, &band))
                .try_for_each(|(r, _)| draw(c, r))
        };
        let hit = self.entries.iter().find_map(|e| {
            let overlap = IRect::intersect(&area, &e.rect)?;
            if (e.rect != area && !matches!(self.mode, Mode::Overlap(_)))
                || overlap.width() != area.width()
                || overlap.height() * 2 < area.height()
            {
                return None;
            }
            let old = e
                .contributors
                .iter()
                .copied()
                .filter(|(_, r)| IRect::intersects(r, &overlap));
            old.eq(contributors(rows, overlap)).then_some((e, overlap))
        });
        if let Some((e, overlap)) = hit {
            self.stats.hits += 1;
            self.stats.reused += pixels(overlap);
            e.draw(canvas, self.mode, overlap);
            if overlap.top > area.top {
                direct(
                    canvas,
                    IRect {
                        bottom: overlap.top,
                        ..area
                    },
                )?;
            }
            if overlap.bottom < area.bottom {
                direct(
                    canvas,
                    IRect {
                        top: overlap.bottom,
                        ..area
                    },
                )?;
            }
            self.stats.direct += pixels(area) - pixels(overlap);
            return Ok(());
        }
        let bytes = 4 * pixels(area);
        if bytes > LIMIT {
            self.stats.direct += pixels(area);
            return direct(canvas, area);
        }
        if matches!(self.mode, Mode::Overlap(_)) {
            self.entries.clear();
            self.bytes = 0;
        }
        while self.bytes + bytes > LIMIT || self.entries.len() == MAX {
            self.bytes -= self.entries.remove(0).bytes();
        }
        let info = canvas.image_info().with_dimensions(area.size());
        let mut surface = surfaces::raster(&info, None, Some(&canvas.base_props())).unwrap();
        if matches!(self.mode, Mode::Rows) {
            let c = surface.canvas();
            c.clear(Color::TRANSPARENT);
            c.translate((-area.left as f32, -area.top as f32));
            direct(c, area)?;
        } else {
            // Preserve direct glyph placement and backdrop rounding. Capture
            // before the caller resumes drawing the live chrome and overlays.
            direct(canvas, area)?;
            let top = area.top + canvas.local_to_device_as_3x3().translate_y() as i32;
            surface.write_pixels_from_pixmap(&canvas.peek_pixels().unwrap(), (-area.left, -top));
        }
        let entry = Entry {
            rect: area,
            contributors: contributors(rows, area).collect(),
            image: surface.image_snapshot(),
        };
        if matches!(self.mode, Mode::Rows) {
            entry.draw(canvas, self.mode, area);
        }
        self.entries.push(entry);
        self.bytes += bytes;
        self.stats.stores += 1;
        self.stats.peak = self.stats.peak.max(self.bytes);
        Ok(())
    }
}
impl Probe<'_> {
    pub(super) fn draw(
        &self,
        children: Children<'_>,
        canvas: &Canvas,
        glyphs: &mut impl FnMut(&Canvas, GlyphPaintRun, &Paint) -> Result<(), String>,
        replay: Replay<'_>,
    ) -> Result<(), String> {
        let m = canvas.local_to_device_as_3x3();
        assert!(
            m.is_translate()
                && m.translate_x() == 0.
                && m.translate_y().fract() == 0.
                && canvas.is_clip_rect()
        );
        assert!(!children.floats && children.slice.is_none());
        let port = canvas
            .device_clip_bounds()
            .unwrap()
            .with_offset((0, -m.translate_y() as i32));
        assert_eq!(Bounds::from(port), sk(replay.limit.unwrap().body));
        let mut rows = ArrayVec::<_, MAX>::new();
        children.find::<()>(false, |r| {
            assert_ne!(r.closed, 0);
            let reach = self.parts.at(r.key.unwrap().0).reach();
            assert!(matches!(reach.shadow, scroll::Extent::Empty));
            match reach.ink {
                scroll::Extent::Box(b) => rows.push((r, b.with_outset((1., 1.)).round_out())),
                scroll::Extent::Empty => assert_eq!(r.counts[0], 0),
                scroll::Extent::Unknown => panic!("fixture needs bounded ink"),
            }
            None
        });
        let mut state = self.cache.0.borrow_mut();
        // The Cards listing is a solid, invariant underlay. Splitting text
        // from it changes raster coverage rounding. Verify the fixture in a
        // separate untimed replay. Never infer a backdrop from one pixel in
        // a real cache, or overpaint neighbouring rows with a solid image.
        if !matches!(state.mode, Mode::Rows) {
            let clip = canvas.device_clip_bounds().unwrap();
            let map = canvas.peek_pixels().unwrap();
            let color = map.get_color((clip.left, clip.top));
            if state.verify {
                for y in clip.top..clip.bottom {
                    for x in clip.left..clip.right {
                        assert_eq!(map.get_color((x, y)), color, "underlay at {x},{y}");
                    }
                }
            }
            assert!(color.a() == 255 || color == Color::TRANSPARENT);
            assert_eq!(*state.backdrop.get_or_insert(color), color);
        }
        let mut draw = |c: &Canvas, r: &Local| r.draw(c, glyphs, replay);
        match state.mode {
            Mode::Strips(_) => {
                let mut top = port.top;
                while top < port.bottom {
                    let bottom = (top.div_euclid(64) * 64 + 64).min(port.bottom);
                    let area = IRect {
                        top,
                        bottom,
                        ..port
                    };
                    if area.height() == 64 {
                        state.region(canvas, area, &rows, &mut draw)?;
                    } else {
                        state.stats.direct += pixels(area);
                        let _guard = AutoCanvasRestore::guard(canvas, true);
                        canvas.clip_rect(Bounds::from(area), None, false);
                        rows.iter()
                            .filter(|(_, r)| IRect::intersects(r, &area))
                            .try_for_each(|(r, _)| draw(canvas, r))?;
                    }
                    top = bottom;
                }
                Ok(())
            }
            Mode::Overlap(_) => state.region(canvas, port, &rows, draw),
            Mode::Rows => rows.iter().try_for_each(|row| {
                let Some(area) = IRect::intersect(&row.1, &port) else {
                    return Ok(());
                };
                if area.height() != row.1.height() {
                    state.stats.direct += pixels(area);
                    draw(canvas, row.0)
                } else {
                    state.region(canvas, area, std::slice::from_ref(row), &mut draw)
                }
            }),
        }
    }
}
