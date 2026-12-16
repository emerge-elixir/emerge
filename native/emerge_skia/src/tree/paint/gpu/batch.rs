//! Pack warm, solid glyphs in one translated run into a single draw. Keep
//! the usual SkVertices for cold or unsupported runs and charge both forms
//! to the same outline FIFO. No run, position or scene survives the draw.
use super::*;
use arrayvec::ArrayVec;
use skia_safe::AutoCanvasRestore;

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
    pub(super) fn batch(&mut self, canvas: &Canvas, run: &GlyphPaintRun, paint: &Paint) -> bool {
        const MAX: usize = 64;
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
            let Some(entry) = self.meshes.get(&key) else {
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
        assert!(!painter.batch(c, &run, &paint));
        painter.remember(key, &entry, bytes);
        assert_eq!(painter.bytes, bytes);
        c.translate((0.5, 1.));
        let matrix = c.local_to_device();
        assert!(painter.batch(c, &run, &paint));
        assert_eq!(matrix, c.local_to_device());
        assert_eq!(painter.combined, 1);
        // Missing the last glyph must not emit a prefix before fallback.
        let cold = GlyphPaintRun {
            ids: &[id, u16::MAX],
            ..run
        };
        assert!(!painter.batch(c, &cold, &paint));
        paint.set_alpha(128);
        assert!(!painter.batch(c, &run, &paint));
        paint.set_alpha(255);
        c.scale((2., 1.));
        assert!(!painter.batch(c, &run, &paint));
        assert_eq!(painter.combined, 1);
    }
}
