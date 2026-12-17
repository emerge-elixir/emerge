//! Geometry only. Never call Skia's bitmap/atlas glyph renderer on a GPU session.
use super::*;
use lyon_tessellation::{
    BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, VertexBuffers,
    math::point,
    path::{Path, path::Builder},
};
use skia_safe::{BlendMode, Canvas, Vertices, vertices};
use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    instance::Size,
    outline::{DrawSettings, OutlinePen},
};
use std::collections::{HashMap, VecDeque};

#[cfg(feature = "bench-diagnostics")]
mod batch;

struct Pen(Builder);
impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.begin(point(x, -y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(point(x, -y));
    }
    fn quad_to(&mut self, x: f32, y: f32, x1: f32, y1: f32) {
        self.0.quadratic_bezier_to(point(x, -y), point(x1, -y1));
    }
    fn curve_to(&mut self, x: f32, y: f32, x1: f32, y1: f32, x2: f32, y2: f32) {
        self.0
            .cubic_bezier_to(point(x, -y), point(x1, -y1), point(x2, -y2));
    }
    fn close(&mut self) {
        self.0.close();
    }
}
#[derive(Clone)]
enum Outline {
    Mesh(Vertices),
    #[cfg(feature = "bench-diagnostics")]
    Batch(Vertices, std::sync::Arc<batch::Triangles>),
    Synthetic(skia_safe::Path),
}
fn mesh(face: text::Face, size: f32, id: u16, _batch: bool) -> Result<Option<Outline>, String> {
    // Synthetic embolden/skew changes the outline, not just the advance.
    if face.synthetic() {
        return Ok(face.font(size).get_path(id).map(Outline::Synthetic));
    }
    let font = FontRef::new(face.bytes()).map_err(|e| e.to_string())?;
    let outline = font
        .outline_glyphs()
        .get(GlyphId::new(id.into()))
        .ok_or("glyph has no vector outline")?;
    let mut pen = Pen(Path::builder());
    outline
        .draw(DrawSettings::from(Size::new(size)), &mut pen)
        .map_err(|e| e.to_string())?;
    let mut buf = VertexBuffers::<Point, u16>::new();
    FillTessellator::new()
        .tessellate_path(
            &pen.0.build(),
            &FillOptions::default()
                .with_fill_rule(FillRule::NonZero)
                .with_tolerance(0.12),
            &mut BuffersBuilder::new(&mut buf, |v: FillVertex| {
                Point::new(v.position().x, v.position().y)
            }),
        )
        .map_err(|e| format!("glyph geometry: {e:?}"))?;
    if buf.indices.is_empty() {
        return Ok(None);
    }
    let mut builder = vertices::Builder::new(
        vertices::VertexMode::Triangles,
        buf.vertices.len(),
        buf.indices.len(),
        vertices::BuilderFlags::empty(),
    );
    builder.positions().copy_from_slice(&buf.vertices);
    builder
        .indices()
        .ok_or("missing triangle indices")?
        .copy_from_slice(&buf.indices);
    #[cfg(feature = "bench-diagnostics")]
    if _batch {
        return Ok(Some(Outline::Batch(
            builder.detach(),
            batch::Triangles::from(buf).into(),
        )));
    }
    Ok(Some(Outline::Mesh(builder.detach())))
}
type MeshKey = (text::Face, u32, u16);
// Per painter, not per strike. The count also bounds empty glyphs and metadata.
const MAX_OUTLINES: usize = 2048;
const OUTLINE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq)]
enum Batching {
    Off,
    #[cfg(feature = "bench-diagnostics")]
    Warm,
    #[cfg(feature = "bench-diagnostics")]
    Panel,
}

#[derive(Default)]
pub(crate) struct GeometryPainter {
    meshes: HashMap<MeshKey, Option<Outline>>,
    fifo: VecDeque<(MeshKey, usize)>,
    bytes: usize,
    #[cfg(feature = "bench-diagnostics")]
    hot: batch::Hot,
    #[cfg(all(test, feature = "bench-diagnostics"))]
    pub(crate) combined: usize,
}
impl GeometryPainter {
    // Evict only what a miss needs. Clearing the entire table at capacity
    // repeatedly re-tessellates even common glyphs within a single frame.
    fn remember(&mut self, key: MeshKey, outline: &Option<Outline>, budget: usize) {
        let bytes = match outline {
            Some(Outline::Mesh(v)) => v.approximate_size(),
            #[cfg(feature = "bench-diagnostics")]
            Some(Outline::Batch(v, data)) => v.approximate_size() + data.bytes(),
            Some(Outline::Synthetic(path)) => path.approximate_bytes_used(),
            None => 0,
        };
        if bytes > budget {
            return;
        }
        while self.fifo.len() >= MAX_OUTLINES || self.bytes > budget - bytes {
            let (old, charge) = self.fifo.pop_front().expect("resident outline");
            self.meshes.remove(&old);
            #[cfg(feature = "bench-diagnostics")]
            self.hot.remove(old);
            self.bytes -= charge;
        }
        self.fifo.push_back((key, bytes));
        self.bytes += bytes;
        #[cfg(feature = "bench-diagnostics")]
        self.hot.fill(key, outline);
        self.meshes.insert(key, outline.clone());
    }

    pub(crate) fn record(&mut self, canvas: &Canvas, scene: &Scene) -> Result<(), String> {
        self.record_range(
            canvas,
            scene,
            scene.replay(),
            0..scene.drawing.commands.len(),
            Batching::Off,
        )
    }

    #[cfg(feature = "bench-diagnostics")]
    pub(crate) fn record_port(
        &mut self,
        canvas: &Canvas,
        scene: &Scene,
        cache: &mut PortCache,
        can_replace: bool,
        capture: Option<&recording::port::Store<'_>>,
    ) -> Result<(), String> {
        // Leave recording-backed scenes on their existing batched path.
        if let Some(panel) = scene.flat
            && scene.hits.tables().session.is_none()
            && PortCache::supported(scene)
        {
            // When painting the panel, include its proved, disjoint prefix:
            // it can share glyphs with the body. Keep hit-only prefixes and
            // uninspected overlays on the normal path.
            let mut draw = |mut range: Range<usize>| {
                if range.contains(&panel.start) {
                    self.record_range(
                        canvas,
                        scene,
                        scene.replay(),
                        range.start..panel.end,
                        Batching::Panel,
                    )?;
                    range.start = panel.end;
                }
                if !range.is_empty() {
                    self.record_range(canvas, scene, scene.replay(), range, Batching::Off)?;
                }
                Ok(())
            };
            return match capture {
                Some(capture) => cache.panel(canvas, scene, panel, capture, draw),
                None => draw(0..scene.drawing.commands.len()),
            };
        }
        if !cache.begin(scene) {
            return self.record(canvas, scene);
        }
        // The batch-only control uses the same scene eligibility and glyph
        // painter but never enters port selection, compositing or capture.
        let run = recording::port::Run {
            cache,
            capture,
            can_replace,
        };
        let mut replay = scene.replay();
        replay.port = capture.map(|_| &run);
        self.record_range(
            canvas,
            scene,
            replay,
            0..scene.drawing.commands.len(),
            Batching::Warm,
        )
    }

    #[cfg(feature = "bench-diagnostics")]
    pub(crate) fn record_probe(
        &mut self,
        canvas: &Canvas,
        scene: &Scene,
        cache: &mut layer_probe::LayerCache,
    ) -> Result<(), String> {
        cache.paint(canvas, scene, true, |c, replay, r| {
            self.record_range(c, scene, replay, r, Batching::Off)
        })
    }
    fn record_range(
        &mut self,
        canvas: &Canvas,
        scene: &Scene,
        replay: recording::Replay<'_>,
        range: Range<usize>,
        mode: Batching,
    ) -> Result<(), String> {
        let batching = mode != Batching::Off;
        replay_range(
            canvas,
            &scene.drawing,
            replay,
            range,
            &mut |canvas, run, paint| {
                if batching && canvas.is_clip_empty() {
                    return Ok(());
                }
                // PortCache::supported excludes custom catalogs for both GPU arms.
                let strike = scene
                    .fonts
                    .as_ref()
                    .filter(|_| !batching)
                    .map(|f| f.get(text::StrikeKey::new(run.face, run.size)));
                let custom = strike.and_then(|s| s.outlines());
                let sampled = strike.and_then(|s| s.sampled_custom_font());
                #[cfg(feature = "bench-diagnostics")]
                let batch = batching && !run.face.synthetic();
                #[cfg(not(feature = "bench-diagnostics"))]
                let batch = false;
                #[cfg(feature = "bench-diagnostics")]
                if batch {
                    let combined = if mode == Batching::Panel {
                        self.panel_batch(canvas, &run, paint)?
                    } else {
                        self.batch::<64>(canvas, &run, paint)
                    };
                    if combined {
                        return Ok(());
                    }
                }
                for (&id, p) in run.ids.iter().zip(run.positions) {
                    let key = (run.face, run.size.to_bits(), id);
                    let prepared;
                    let outline = if let Some(font) = &sampled {
                        prepared = font.get_path(id).map(Outline::Synthetic);
                        &prepared
                    } else if let Some(paths) = &custom {
                        prepared = paths
                            .get(id as usize)
                            .ok_or("custom glyph was not prepared")?
                            .clone()
                            .map(Outline::Synthetic);
                        &prepared
                    } else if let Some(cached) = self.meshes.get(&key) {
                        cached
                    } else {
                        prepared = mesh(run.face, run.size, id, batch)?;
                        self.remember(key, &prepared, OUTLINE_BYTES);
                        &prepared
                    };
                    if let Some(m) = outline {
                        canvas.save();
                        let (x, y) = (run.origin[0] + p.x, run.origin[1] + p.y);
                        canvas.translate((x, y));
                        let anchored = paint.shader().map(|shader| {
                            let mut local = paint.clone();
                            local.set_shader(
                                shader.with_local_matrix(&skia_safe::Matrix::translate((-x, -y))),
                            );
                            local
                        });
                        let paint = anchored.as_ref().unwrap_or(paint);
                        match m {
                            Outline::Mesh(v) => {
                                canvas.draw_vertices(v, BlendMode::SrcOver, paint);
                            }
                            #[cfg(feature = "bench-diagnostics")]
                            Outline::Batch(v, _) => {
                                canvas.draw_vertices(v, BlendMode::SrcOver, paint);
                            }
                            Outline::Synthetic(path) => {
                                canvas.draw_path(path, paint);
                            }
                        }
                        canvas.restore();
                    }
                }
                Ok(())
            },
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outline_budget_evicts_only_as_needed_and_skips_oversize_meshes() {
        let face = text::Face::from(Family::Sans);
        let id = FontRef::new(face.bytes())
            .unwrap()
            .charmap()
            .map('A')
            .unwrap()
            .to_u32() as u16;
        let a = mesh(face, 16., id, false).unwrap();
        let Some(Outline::Mesh(v)) = &a else {
            panic!("expected a mesh")
        };
        let bytes = v.approximate_size();
        let key = |n: u32| (face, n, id);
        let mut painter = GeometryPainter::default();
        for n in 0..3 {
            painter.remember(key(n), &a, bytes * 2);
        }
        assert_eq!(painter.bytes, bytes * 2);
        assert!(!painter.meshes.contains_key(&key(0)));
        assert!(painter.meshes.contains_key(&key(1)));
        painter.remember(key(3), &a, bytes - 1);
        assert_eq!(painter.meshes.len(), 2);
        assert!(!painter.meshes.contains_key(&key(3)));
        for n in 4..4 + MAX_OUTLINES as u32 {
            painter.remember(key(n), &None, OUTLINE_BYTES);
        }
        assert_eq!(painter.bytes, 0);
        assert_eq!(painter.meshes.len(), MAX_OUTLINES);
        assert_eq!(painter.fifo.len(), MAX_OUTLINES);
    }

    #[test]
    fn spaces_and_card_labels_need_only_outline_geometry() {
        for f in [Family::Sans, Family::Mono].map(text::Face::from) {
            let font = FontRef::new(f.bytes()).unwrap();
            assert!(
                mesh(f, 16., u16::MAX, false).is_err(),
                "a missing outline is not an empty or bitmap glyph"
            );
            for c in " Moves:123Coral".chars() {
                let id = font.charmap().map(c).unwrap();
                assert_eq!(
                    mesh(f, 16., id.to_u32() as u16, false).unwrap().is_some(),
                    c != ' '
                );
            }
        }
    }
}
