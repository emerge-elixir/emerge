//! Pack solid glyphs in one translated run into a single draw. Keep
//! the usual SkVertices for unsupported runs and charge both forms
//! to the same outline FIFO. No run, position or scene survives the draw.
use super::*;
use arrayvec::ArrayVec;
use skia_safe::AutoCanvasRestore;

// Most glyphs in a batch share a strike. Try one slot before hashing the
// full key, but never trust just the glyph id. The slots share both buffers
// with the FIFO and lose their references on eviction. Allocate only for
// batching painters, never on a direct frame or for each individual strike.
type Slot = Option<(MeshKey, Option<Outline>)>;
#[derive(Default)]
pub(super) struct Hot(Option<Box<[Slot; 256]>>);
impl Hot {
    fn index(key: MeshKey) -> usize {
        (key.2 & 255) as usize
    }
    fn get(&self, key: MeshKey) -> Option<&Option<Outline>> {
        let (stored, entry) = self.0.as_ref()?[Self::index(key)].as_ref()?;
        (*stored == key).then_some(entry)
    }
    pub fn fill(&mut self, key: MeshKey, outline: &Option<Outline>) {
        if matches!(outline, Some(Outline::Batch(..))) {
            let slots = self
                .0
                .get_or_insert_with(|| Box::new([const { None }; 256]));
            slots[Self::index(key)] = Some((key, outline.clone()));
        } else if outline.is_none()
            && let Some(slots) = &mut self.0
        {
            slots[Self::index(key)] = Some((key, None));
        }
    }
    pub fn remove(&mut self, key: MeshKey) {
        if let Some(slots) = &mut self.0 {
            let slot = &mut slots[Self::index(key)];
            if matches!(slot, Some((old, _)) if *old == key) {
                *slot = None;
            }
        }
    }
}

pub(super) struct Triangles {
    points: Box<[Point]>,
    indices: Box<[u16]>,
}
impl From<VertexBuffers<Point, u16>> for Triangles {
    fn from(buf: VertexBuffers<Point, u16>) -> Self {
        Self {
            points: buf.vertices.into(),
            indices: buf.indices.into(),
        }
    }
}
impl Triangles {
    pub fn bytes(&self) -> usize {
        size_of::<Self>() + size_of_val(&*self.points) + size_of_val(&*self.indices)
    }
}

impl GeometryPainter {
    // A flat panel can be captured on the very next draw. Fill its missing
    // bundled outlines before borrowing spans, so even a cold run can use
    // one draw. The FIFO may evict an earlier glyph; batch rechecks every
    // key and falls back without emitting a prefix in that case.
    pub(super) fn panel_batch(
        &mut self,
        canvas: &Canvas,
        run: &GlyphPaintRun,
        paint: &Paint,
    ) -> Result<bool, String> {
        const MAX: usize = 128;
        if !(2..=MAX).contains(&run.ids.len()) || paint.alpha_f() != 1. {
            return Ok(false);
        }
        for &id in run.ids {
            let key = (run.face, run.size.to_bits(), id);
            if !self.meshes.contains_key(&key) {
                let geometry = mesh(run.face, run.size, id, true)?;
                self.remember(key, &geometry, OUTLINE_BYTES);
            }
        }
        Ok(self.batch::<MAX>(canvas, run, paint))
    }

    pub(super) fn batch<const MAX: usize>(
        &mut self,
        canvas: &Canvas,
        run: &GlyphPaintRun,
        paint: &Paint,
    ) -> bool {
        if !(2..=MAX).contains(&run.ids.len())
            || paint.alpha_f() != 1.
            || paint.shader().is_some()
            || paint.as_blend_mode() != Some(BlendMode::SrcOver)
            || paint.mask_filter().is_some()
            || paint.image_filter().is_some()
            || paint.color_filter().is_some()
        {
            return false;
        }
        let matrix = canvas.local_to_device_as_3x3();
        if !matrix.is_translate() {
            return false;
        }
        let Some(clip) = canvas.device_clip_bounds() else {
            return true;
        };
        let clip = skia_safe::Rect::from(clip).with_outset((1., 1.));
        let mut spans = ArrayVec::<(&Triangles, Point), MAX>::new();
        let (mut n, mut m) = (0, 0);
        for (&id, p) in run.ids.iter().zip(run.positions) {
            let key = (run.face, run.size.to_bits(), id);
            let Some(entry) = self.hot.get(key).or_else(|| self.meshes.get(&key)) else {
                return false;
            };
            let Some(outline) = entry else {
                continue;
            };
            let Outline::Batch(v, data) = outline else {
                return false;
            };
            // Match canvas.translate: sum the two offsets before adding any
            // local vertex. Reassociating the additions can move a pixel.
            let offset = Point::new(
                matrix.translate_x() + (run.origin[0] + p.x),
                matrix.translate_y() + (run.origin[1] + p.y),
            );
            if !offset.is_finite() {
                return false;
            }
            if !clip.intersects(v.bounds().with_offset(offset)) {
                continue;
            }
            n += data.points.len();
            m += data.indices.len();
            if n > u16::MAX as usize || m > u16::MAX as usize {
                return false;
            }
            spans.push((data, offset));
        }
        if spans.is_empty() {
            return true;
        }
        let mut b = vertices::Builder::new(
            vertices::VertexMode::Triangles,
            n,
            m,
            vertices::BuilderFlags::empty(),
        );
        let points = b.positions();
        let mut start = 0;
        for (data, offset) in &spans {
            for (dst, src) in points[start..].iter_mut().zip(&data.points) {
                *dst = *src + *offset;
            }
            start += data.points.len();
        }
        let Some(indices) = b.indices() else {
            return false;
        };
        let (mut base, mut index) = (0, 0);
        for (data, _) in &spans {
            for (dst, src) in indices[index..].iter_mut().zip(&data.indices) {
                *dst = *src + base as u16;
            }
            base += data.points.len();
            index += data.indices.len();
        }
        #[cfg(test)]
        if spans.len() > 1 {
            self.combined += 1;
        }
        let _restore = AutoCanvasRestore::guard(canvas, true);
        canvas.reset_matrix();
        canvas.draw_vertices(&b.detach(), BlendMode::SrcOver, paint);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hot_collisions_fall_back_without_extending_fifo_residency() {
        let face = text::Face::from(Family::Sans);
        let id = FontRef::new(face.bytes())
            .unwrap()
            .charmap()
            .map('M')
            .unwrap()
            .to_u32() as u16;
        let a = (face, 16f32.to_bits(), id);
        let b = (face, 18f32.to_bits(), id);
        let space = (face, a.1, id.wrapping_add(256));
        let mut painter = GeometryPainter::default();
        let ink = mesh(face, 16., id, true).unwrap();
        painter.remember(a, &ink, OUTLINE_BYTES);
        let bytes = painter.bytes;
        assert!(painter.hot.get(a).unwrap().is_some());
        assert!(painter.hot.get(b).is_none());
        assert!(painter.hot.get(space).is_none());
        painter.remember(space, &None, bytes);
        assert!(painter.hot.get(a).is_none());
        assert!(painter.meshes[&a].is_some());
        assert!(painter.hot.get(space).unwrap().is_none());
        painter.remember(b, &mesh(face, 18., id, true).unwrap(), OUTLINE_BYTES);
        assert!(painter.hot.get(b).unwrap().is_some());
        // Force both nonempty entries out without touching their hot slot.
        painter.remember((face, a.1, id + 1), &ink, bytes);
        assert!(painter.hot.get(b).is_none());
        assert!(!painter.meshes.contains_key(&b));
        assert_eq!(painter.bytes, bytes);
    }

    #[test]
    fn panel_can_combine_a_cold_long_run_without_widening_warm_scroll_batches() {
        let face = text::Face::from(Family::Sans);
        let id = FontRef::new(face.bytes())
            .unwrap()
            .charmap()
            .map('M')
            .unwrap()
            .to_u32() as u16;
        let ids = [id; 129];
        let positions: [Point; 129] = std::array::from_fn(|i| Point::new(i as f32 * 14., 0.));
        let run = GlyphPaintRun {
            face,
            size: 16.,
            origin: [1., 16.],
            ids: &ids,
            positions: &positions,
        };
        let mut surface = skia_safe::surfaces::raster_n32_premul((2048, 24)).unwrap();
        let c = surface.canvas();
        let paint = Paint::default();
        let mut painter = GeometryPainter::default();
        assert!(!painter.panel_batch(c, &run, &paint).unwrap());
        assert_eq!(painter.bytes, 0);
        let run = GlyphPaintRun {
            ids: &ids[..128],
            positions: &positions[..128],
            ..run
        };
        assert!(painter.panel_batch(c, &run, &paint).unwrap());
        assert_eq!(painter.combined, 1);
        assert_eq!(painter.fifo.len(), 1);
        let bytes = painter.bytes;
        assert!((1..=OUTLINE_BYTES).contains(&bytes));
        assert!(!painter.batch::<64>(c, &run, &paint));
        assert!(painter.panel_batch(c, &run, &paint).unwrap());
        assert_eq!(painter.bytes, bytes);
        assert_eq!(painter.combined, 2);
    }

    #[test]
    fn warm_batches_charge_both_forms_and_fall_back_before_drawing() {
        let face = text::Face::from(Family::Sans);
        let id = FontRef::new(face.bytes())
            .unwrap()
            .charmap()
            .map('M')
            .unwrap()
            .to_u32() as u16;
        let key = (face, 16f32.to_bits(), id);
        let entry = mesh(face, 16., id, true).unwrap();
        let Some(Outline::Batch(v, data)) = &entry else {
            panic!("expected packed outline")
        };
        let bytes = v.approximate_size() + data.bytes();
        let mut painter = GeometryPainter::default();
        painter.remember(key, &entry, bytes - 1);
        assert_eq!(painter.bytes, 0);
        let run = GlyphPaintRun {
            face,
            size: 16.,
            origin: [1., 16.],
            ids: &[id, id],
            positions: &[Point::default(), Point::new(12.25, 0.)],
        };
        let mut surface = skia_safe::surfaces::raster_n32_premul((60, 30)).unwrap();
        let c = surface.canvas();
        let mut paint = Paint::default();
        assert!(!painter.batch::<64>(c, &run, &paint));
        painter.remember(key, &entry, bytes);
        assert_eq!(painter.bytes, bytes);
        c.translate((0.5, 1.));
        let matrix = c.local_to_device();
        assert!(painter.batch::<64>(c, &run, &paint));
        assert_eq!(matrix, c.local_to_device());
        assert_eq!(painter.combined, 1);
        // Missing the last glyph must not emit a prefix before fallback.
        let cold = GlyphPaintRun {
            ids: &[id, u16::MAX],
            ..run
        };
        assert!(!painter.batch::<64>(c, &cold, &paint));
        paint.set_alpha(128);
        assert!(!painter.batch::<64>(c, &run, &paint));
        paint.set_alpha(255);
        c.scale((2., 1.));
        assert!(!painter.batch::<64>(c, &run, &paint));
        assert_eq!(painter.combined, 1);
    }
}
