use super::*;
use crate::raster_assets::{BitmapRef, Source};
use skia_safe::QuickReject;
use skia_safe::{
    Canvas, FilterMode, MipmapMode, PathBuilder, RRect, Rect as SkRect, SamplingOptions,
    canvas::SrcRectConstraint, paint::Style,
};

#[derive(Clone, Copy, Default)]
pub(super) struct Host {
    pub rounded: bool,
    pub outer: Option<Mask>,
}

// The fitted bitmap overlaps the border by one device pixel. Clipping it
// against the ordinary inner edge would cut that overlap in half. Substitute
// the outer edge only for this draw, never for layout, hits or earlier clips.
pub(super) fn borrowed_border(e: &Elements, layers: &Layers, k: Key) -> Option<(Rect, bool)> {
    let a = &e.attrs[k];
    if a.image_host_clip || !matches!(e.images.source(k), Source::Ready(_) | Source::Sized(_)) {
        return None;
    }
    let parent = e.layout_parent(k)?;
    let host = layers.painted(parent);
    let clip = if a.posed() {
        // Sample::new applies the device allowance in the image's plane.
        host.frame
    } else {
        host.frame.media_clip(Some(host))
    };
    Some((clip, e.attrs[parent].decor.radius != [0.; 4]))
}

/// Source crop, destination and full fitted extent (before any bitmap bleed).
/// A cover crop can require more texels than the slot; a repeated tile never does
/// more decode work just because the slot is large.
struct Placement {
    src: Rect,
    dst: SkRect,
    full: SkRect,
}
impl ImageFit {
    fn place(self, slot: Rect, iw: f32, ih: f32) -> Placement {
        let src = Rect {
            width: iw,
            height: ih,
            ..Rect::default()
        };
        let (w, h) = (slot.width, slot.height);
        let centered =
            |dw, dh| SkRect::from_xywh(slot.x + (w - dw) * 0.5, slot.y + (h - dh) * 0.5, dw, dh);
        match self {
            Self::Cover => {
                let factor = (w / iw).max(h / ih);
                let (cw, ch) = ((w / factor).min(iw), (h / factor).min(ih));
                Placement {
                    src: Rect {
                        x: (iw - cw) * 0.5,
                        y: (ih - ch) * 0.5,
                        width: cw,
                        height: ch,
                    },
                    dst: sk(slot),
                    full: centered(iw * factor, ih * factor),
                }
            }
            Self::Contain => {
                let factor = (w / iw).min(h / ih);
                let dst = centered((iw * factor).min(w), (ih * factor).min(h));
                Placement {
                    src,
                    dst,
                    full: dst,
                }
            }
            Self::Repeat | Self::RepeatX | Self::RepeatY => Placement {
                src,
                dst: sk(slot),
                full: sk(src),
            },
        }
    }
}

// A sample has either a source/crop or a retained binding, never both. In
// particular, a sealed local bitmap need not pin its compressed input.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Pixels {
    Direct(fits::Bound),
    Fitted(fits::Slot),
    Video(Arc<str>, Attachment, bool),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Bleed {
    None,
    Host,
    Entry,
}
// A backdrop never takes a foreground SVG tint. Keep the two effects in
// the same command space, including the full box for a contained file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Effect {
    Tint(u32),
    Gradient(u32, Rect),
    Crossfade(u8, u32, Rect),
    CrossfadeSwatch(u8, u32, Rect),
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sample {
    pub pixels: Pixels,
    pub fit: ImageFit,
    pub dst: SkRect,
    pub clip: SkRect,
    pub relaxed_masks: u8,
    // A retained call may be below an authored pose in another recording.
    pub antialias: bool,
    // The unrelaxed host must still intersect the current exposure before its
    // half-pixel sampling allowance applies. Never relax an empty clip.
    pub host_clip: Rect,
    pub bleed: Bleed,
    pub alpha: u8,
    pub effect: Option<Effect>,
}
impl Sample {
    pub fn video(e: &Elements, k: Key, ctx: PaintContext) -> Option<Self> {
        let a = &e.attrs[k];
        let [t, r, b, l] = a.sizing.padding.map(|n| scale::pixels(n, ctx.scale));
        let f = ctx.frame;
        let dst = SkRect::from_xywh(f.x + l, f.y + t, f.width - l - r, f.height - t - b);
        let clip = sk(ctx.clip);
        if dst.is_empty() || !dst.intersects(clip) {
            return None;
        }
        Some(Self {
            pixels: Pixels::Video(
                a.leaf.video_target(e.raw(k)).into(),
                Attachment(k, e.slots[k].attachment),
                e.slots[k].private(),
            ),
            fit: a.image_fit,
            dst,
            clip,
            relaxed_masks: 0,
            antialias: ctx.transformed,
            host_clip: ctx.clip,
            bleed: Bleed::None,
            alpha: 255,
            effect: None,
        })
    }
    pub fn new(
        e: &Elements,
        site: images::Site,
        ctx: PaintContext,
        (plane, antialias): (Option<Plane>, bool),
        relaxed_masks: u8,
        gradient: Option<u32>,
        fits: &mut fits::Fits,
    ) -> Option<Self> {
        let k = site.owner();
        let a = &e.attrs[k];
        let leaf = matches!(site, images::Site::Foreground(_));
        let fit = if leaf { a.image_fit } else { a.backdrop_fit };
        let [t, r, b, l] = if leaf {
            a.sizing.padding.map(|n| scale::pixels(n, ctx.scale))
        } else {
            [0.; 4]
        }; // backgrounds cover the border box
        let f = ctx.frame;
        let (w, h) = (f.width - l - r, f.height - t - b);
        if w <= 0. || h <= 0. {
            return None;
        }
        let (x, y) = (f.x + l, f.y + t);
        let slot = Rect {
            x,
            y,
            width: w,
            height: h,
        };
        let rect = sk(slot);
        let source = e.images.source_at(site);
        let mix = !leaf && a.backdrop_mix != 0;
        if !mix && matches!(source, Source::Pending) {
            return None;
        }
        let own_clip = leaf && a.image_host_clip;
        // The half-pixel clip relaxation and extra texel at a fitted edge are
        // bitmap sampling rules. They must not enlarge vector geometry.
        let picture = matches!(source, Source::Picture(_));
        let relaxed = leaf && !picture && (own_clip || e.layout_parent(k).is_some());
        let pad = if fits.recording.is_some() {
            let v = ctx.zoom.recip();
            if v.is_finite() { (v, v) } else { (0., 0.) }
        } else {
            plane.map_or((1., 1.), |p| pose::allowance(p.matrix, 1.))
        };
        let bleed = if picture {
            (0., 0.)
        } else {
            (0.5 * pad.0, 0.5 * pad.1)
        };
        let zoom = ctx.zoom;
        let mut clip = if !leaf {
            sk(ctx.clip)
        } else if a.posed() {
            let borrowed = !own_clip
                && e.layout_parent(k)
                    .is_some_and(|p| !e.attrs[p].scroll.port() && e.attrs[p].clips_media());
            sk(ctx.child_clip).with_outset(if borrowed || picture { bleed } else { pad })
        } else {
            sk(if picture { ctx.clip } else { ctx.child_clip })
        };
        if own_clip && !clip.intersect(sk(a.decor.inner_rect(f, ctx.scale)).with_outset(bleed)) {
            return None;
        }
        let mut dst = rect;
        let mut src = Rect::default();
        let mut target = None;
        if let Some((iw, ih)) = source.dimensions() {
            let placement = fit.place(slot, iw, ih);
            (src, dst) = (placement.src, placement.dst);
            if let Source::Sized(record) = source {
                let full = placement.full;
                if !full.is_finite() {
                    return None;
                }
                let width = (full.width() * zoom).ceil().clamp(1., iw) as i32;
                let height = (full.height() * zoom).ceil().clamp(1., ih) as i32;
                target = Some((record, (width, height).into()));
            }
            if relaxed {
                let fills = |a: f32, b: f32| (a - b).abs() <= 0.01;
                let dx = fills(dst.left, rect.left) && fills(dst.right, rect.right);
                let dy = fills(dst.top, rect.top) && fills(dst.bottom, rect.bottom);
                dst.outset((if dx { pad.0 } else { 0. }, if dy { pad.1 } else { 0. }));
            }
        } else if relaxed {
            dst.outset(pad);
        }
        let mut visible = if mix { rect } else { dst };
        if !visible.intersect(clip) || plane.is_some_and(|p| p.bounds(visible).is_empty()) {
            return None;
        }
        let pixels =
            if let Some(slot) = target.and_then(|(r, size)| fits.sample(site, r, size, src, fit)) {
                Pixels::Fitted(slot)
            } else if let Source::Picture(art) = source {
                let fits = if fit.tiled() {
                    art.fits_tile(zoom) && art.fits(zoom, zoom)
                } else {
                    art.fits(
                        dst.width() / src.width * zoom,
                        dst.height() / src.height * zoom,
                    )
                };
                Pixels::Direct(fits::Bound {
                    source: if fits { source.clone() } else { Source::Failed },
                    src,
                })
            } else {
                Pixels::Direct(fits::Bound {
                    source: source.clone(),
                    src,
                })
            };
        let bleed = if !relaxed || a.posed() {
            Bleed::None
        } else if fits.recording == Some(k)
            || e.layout_parent(k).is_some_and(|p| e.attrs[p].scroll.port())
        {
            Bleed::Entry
        } else {
            Bleed::Host
        };
        Some(Self {
            pixels,
            antialias,
            host_clip: ctx.clip,
            bleed,
            fit,
            effect: if mix {
                Some(match gradient {
                    Some(i) => Effect::CrossfadeSwatch(a.backdrop_mix, i, slot),
                    None => Effect::Crossfade(a.backdrop_mix, a.background.unwrap_or(0), slot),
                })
            } else if leaf {
                a.svg_color
                    .map(Effect::Tint)
                    .or_else(|| gradient.map(|i| Effect::Gradient(i, slot)))
            } else {
                None
            },
            dst,
            clip,
            relaxed_masks: if picture { 0 } else { relaxed_masks },
            alpha: 255,
        })
    }
    pub(super) fn limit(&self, view: pose::Aperture) -> Rect {
        match self.bleed {
            Bleed::None => view.body,
            _ if self.host_clip.intersection(view.body).is_none() => Rect::default(),
            Bleed::Entry => view.media,
            Bleed::Host => view.body,
        }
    }
    fn crossfade(&self) -> Option<(u8, Brush, Rect)> {
        match self.effect? {
            Effect::Crossfade(share, color, slot) => Some((share, Brush::Solid(color), slot)),
            Effect::CrossfadeSwatch(share, i, slot) => {
                Some((share, Brush::Background(i, slot), slot))
            }
            _ => None,
        }
    }
    pub(super) fn bounds(&self) -> SkRect {
        self.crossfade().map_or(self.dst, |(_, _, slot)| sk(slot))
    }
    // A group opacity must cover both halves of a crossfade.
    pub(super) fn is_bitmap(&self) -> bool {
        if self.crossfade().is_some() {
            return false;
        }
        match &self.pixels {
            Pixels::Fitted(_) | Pixels::Video(..) => true,
            Pixels::Direct(b) => matches!(b.source, Source::Ready(_) | Source::Sized(_)),
        }
    }
    pub fn draw(
        &self,
        canvas: &Canvas,
        clips: &Clips,
        mask: Mask,
        plane: Option<Plane>,
        materials: &Materials,
        replay: recording::Replay<'_>,
    ) {
        canvas.save();
        // Rasterize the AA mask inside the rectangular device clip. Reversing
        // these operations changes edge coverage even at opacity one.
        canvas.clip_rect(self.clip, None, false);
        clips.apply(
            mask,
            plane.map_or(OPEN, |p| p.stop),
            canvas,
            self.relaxed_masks,
            pose::allowance(canvas.local_to_device_as_3x3(), 0.5),
        );
        if let Some((share, brush, slot)) = self.crossfade() {
            // Add weighted premultiplied samples on transparent black. Two
            // source-over fades would dim the image twice and expose the parent.
            let rect = sk(slot);
            canvas.save_layer_alpha(rect, 255);
            canvas.save();
            self.draw_source(canvas, materials, replay);
            canvas.restore();
            // Fade the composited source once, including overlapping SVG paths.
            canvas.draw_color(Color::BLACK.with_a(share), skia_safe::BlendMode::DstOut);
            let mut paint = replay.pass.fill(materials, brush);
            let alpha = (u16::from(share) * u16::from(paint.alpha()) + 127) / 255;
            paint
                .set_alpha(alpha as u8)
                .set_blend_mode(skia_safe::BlendMode::Plus);
            canvas.draw_rect(rect, &paint);
            canvas.restore();
        } else {
            self.draw_source(canvas, materials, replay);
        }
        canvas.restore();
    }
    fn draw_source(&self, canvas: &Canvas, materials: &Materials, replay: recording::Replay<'_>) {
        let pass = replay.pass;
        let b = match &self.pixels {
            Pixels::Video(name, key, private) => {
                if pass != Pass::Color {
                    let mut paint = Paint::default();
                    paint.set_alpha(self.alpha);
                    canvas.draw_rect(self.dst, &pass.paint(paint, Ink::Picture));
                } else if !canvas.quick_reject(&self.dst)
                    && let Some(pic) = replay.video.and_then(|v| v.sample(name, *key, *private))
                {
                    let crop = pic.crop;
                    let place = self.fit.place(
                        Rect {
                            x: self.dst.left,
                            y: self.dst.top,
                            width: self.dst.width(),
                            height: self.dst.height(),
                        },
                        crop.width(),
                        crop.height(),
                    );
                    let mut paint = Paint::default();
                    paint.set_alpha(self.alpha).set_anti_alias(self.antialias);
                    pic.draw(
                        canvas,
                        sk(place.src).with_offset((crop.left, crop.top)),
                        place.dst,
                        paint,
                    );
                }
                return;
            }
            Pixels::Direct(b) => b,
            Pixels::Fitted(slot) => slot.get().expect("sealed image binding"),
        };
        let (source, src) = (&b.source, b.src);
        if self.fit.tiled() && self.draw_tiles(canvas, source, src, pass) {
            return;
        }
        match source {
            Source::Ready(b) => {
                #[cfg(test)]
                opacity::bitmap_drawn();
                let mut p = Paint::default();
                p.set_alpha(self.alpha).set_anti_alias(self.antialias);
                let p = pass.paint(p, Ink::Picture);
                canvas.draw_image_rect_with_sampling_options(
                    b.image(),
                    Some((&sk(src), SrcRectConstraint::Strict)),
                    self.dst,
                    SamplingOptions::new(FilterMode::Linear, MipmapMode::None),
                    &p,
                );
            }
            Source::Picture(art) => {
                canvas.clip_rect(self.dst, None, false);
                // Tint replaces the RGB of the *composited* source, not each
                // component path. The gradient's coordinates are the content box.
                let tint = match self.effect {
                    Some(Effect::Tint(c)) => Some((materials.paint(Brush::Solid(c)), 255)),
                    Some(Effect::Gradient(i, r)) => materials.svg_tint(i, r),
                    _ => None,
                };
                let isolated = tint.is_some() || pass != Pass::Color;
                if isolated {
                    canvas.save_layer_alpha(self.dst, 255);
                }
                canvas.save();
                canvas.translate((self.dst.left, self.dst.top));
                canvas.scale((self.dst.width() / src.width, self.dst.height() / src.height));
                canvas.translate((-src.x, -src.y));
                canvas.draw_picture(art.picture(), None, None);
                canvas.restore();
                if pass != Pass::Color && tint.as_ref().is_none_or(|(_, share)| *share < 255) {
                    // The untinted share is also protected SVG ink, not RGB
                    // from the artwork leaking into the grayscale policy planes.
                    let mut mask = pass.paint(Paint::default(), Ink::Protected);
                    mask.set_blend_mode(skia_safe::BlendMode::SrcIn);
                    canvas.draw_paint(&mask);
                }
                if let Some((paint, coverage)) = tint {
                    // Coverage interpolates the result of SrcIn with the original
                    // picture. Changing paint alpha would discard its original RGB.
                    if coverage < 255 {
                        canvas.clip_shader(
                            skia_safe::shaders::color(Color::BLACK.with_a(coverage)),
                            None,
                        );
                    }
                    let mut p = pass.paint(paint, Ink::Protected);
                    p.set_blend_mode(skia_safe::BlendMode::SrcIn);
                    canvas.draw_paint(&p);
                }
                if isolated {
                    canvas.restore();
                }
            }
            Source::Sized(_) => unreachable!("fitted samples must be bound before sealing"),
            Source::Pending => (), // A silent open contributes clear pixels during a fade.
            Source::Loading | Source::Failed if pass != Pass::Color => {
                let mut paint = Paint::default();
                paint.set_anti_alias(true);
                canvas.draw_rect(self.dst, &pass.paint(paint, Ink::Protected));
            }
            Source::Loading => {
                let r = self.dst;
                let size = r.width().min(r.height()).min(24.);
                let paint = indicator(220, 148, 163, 184);
                for offset in [-1., 0., 1.] {
                    canvas.draw_circle(
                        (r.center_x() + offset * size / 3., r.center_y()),
                        size / 12.,
                        &paint,
                    );
                }
            }
            Source::Failed => failed(canvas, self.dst),
        }
    }
    // One shader operation even for a one-pixel tile in a large box. A
    // picture shader references the existing recording, never the SVG bytes.
    fn draw_tiles(&self, canvas: &Canvas, source: &Source, src: Rect, pass: Pass) -> bool {
        use skia_safe::{
            Matrix,
            TileMode::{Decal, Repeat},
        };
        let modes = match self.fit {
            ImageFit::Repeat => (Repeat, Repeat),
            ImageFit::RepeatX => (Repeat, Decal),
            ImageFit::RepeatY => (Decal, Repeat),
            _ => return false,
        };
        let mut matrix = Matrix::translate((self.dst.left, self.dst.top));
        let shader = match source {
            Source::Ready(b) => {
                // The fitted bitmap can be smaller than the tile, or a larger
                // cached decode may be reused. Neither changes its period.
                let image = b.image();
                matrix.pre_scale(
                    (
                        src.width / image.width() as f32,
                        src.height / image.height() as f32,
                    ),
                    None,
                );
                image.to_shader(modes, SamplingOptions::from(FilterMode::Linear), &matrix)
            }
            Source::Picture(art) => {
                Some(
                    art.picture()
                        .to_shader(modes, FilterMode::Linear, &matrix, &sk(src)),
                )
            }
            _ => return false, // normal pending/failed indicator
        };
        if let Some(shader) = shader {
            let mut paint = Paint::default();
            paint.set_shader(shader).set_alpha(self.alpha);
            let paint = pass.paint(
                paint,
                if matches!(source, Source::Ready(_)) {
                    Ink::Picture
                } else {
                    Ink::Protected
                },
            );
            canvas.draw_rect(self.dst, &paint);
        } else if pass == Pass::Color {
            failed(canvas, self.dst);
        } else {
            canvas.draw_rect(self.dst, &pass.paint(Paint::default(), Ink::Protected));
        }
        true
    }
}
pub(super) fn bound_crop(
    src: Rect,
    bitmap: &BitmapRef,
    intrinsic: skia_safe::ISize,
    fit: ImageFit,
) -> Rect {
    if fit.tiled() {
        return src; // intrinsic period, not a crop in bitmap texels
    }
    let actual = bitmap.image().dimensions();
    let (sx, sy) = (
        actual.width as f32 / intrinsic.width as f32,
        actual.height as f32 / intrinsic.height as f32,
    );
    Rect {
        x: src.x * sx,
        y: src.y * sy,
        width: src.width * sx,
        height: src.height * sy,
    }
}
fn indicator(a: u8, r: u8, g: u8, b: u8) -> Paint {
    let mut p = Paint::default();
    p.set_anti_alias(true)
        .set_color(Color::from_argb(a, r, g, b));
    p
}
fn failed(canvas: &Canvas, r: SkRect) {
    let side = r.width().min(r.height());
    canvas.draw_rect(r, &indicator(255, 254, 242, 242));
    if side >= 28. {
        let w = (side * 0.38).clamp(18., 52.);
        let h = w * 0.72;
        let x = r.x() + (r.width() - w) * 0.5;
        let y = r.y() + (r.height() - h) * 0.5;
        let mut p = indicator(210, 248, 113, 113);
        p.set_style(Style::Stroke)
            .set_stroke_width((side * 0.018).clamp(1., 2.));
        canvas.draw_rrect(
            RRect::new_rect_xy(SkRect::from_xywh(x, y, w, h), 3., 3.),
            &p,
        );
        canvas.draw_circle((x + w * 0.72, y + h * 0.28), (w * 0.055).max(1.2), &p);
        let mut path = PathBuilder::new();
        path.move_to((x + w * 0.18, y + h * 0.74));
        for (dx, dy) in [(0.40, 0.52), (0.54, 0.65), (0.68, 0.48), (0.84, 0.74)] {
            path.line_to((x + w * dx, y + h * dy));
        }
        canvas.draw_path(&path.detach(), &p);
    }
    let stroke = (side * 0.08).clamp(1., 6.);
    let mut p = indicator(230, 220, 38, 38);
    p.set_style(Style::Stroke).set_stroke_width(stroke);
    let inset = stroke * 1.6;
    canvas.draw_line(
        (r.left + inset, r.top + inset),
        (r.right - inset, r.bottom - inset),
        &p,
    );
    canvas.draw_line(
        (r.right - inset, r.top + inset),
        (r.left + inset, r.bottom - inset),
        &p,
    );
}

#[test]
fn centered_fits_keep_source_crop_destination_and_decode_extent_distinct() {
    fn check(r: SkRect, expected: [f32; 4]) {
        let actual = [r.left, r.top, r.width(), r.height()];
        assert!(
            actual
                .into_iter()
                .zip(expected)
                .all(|(a, b)| (a - b).abs() <= 0.001),
            "{actual:?} vs {expected:?}"
        );
    }
    for (w, h, contained, crop, scaled) in [
        (
            280.,
            120.,
            [48.571426, 0., 182.85715, 120.],
            [0., 72.85715, 640., 274.2857],
            [280., 183.75],
        ),
        (
            140.,
            240.,
            [0., 74.0625, 140., 91.875],
            [197.5, 0., 245., 420.],
            [365.7143, 240.],
        ),
        (
            180.,
            180.,
            [0., 30.9375, 180., 118.125],
            [110., 0., 420., 420.],
            [274.2857, 180.],
        ),
    ] {
        for (x, y) in [(0., 0.), (8.25, 12.75)] {
            let slot = Rect {
                x,
                y,
                width: w,
                height: h,
            };
            let fit = ImageFit::Contain.place(slot, 640., 420.);
            let [left, top, dw, dh] = contained;
            check(sk(fit.src), [0., 0., 640., 420.]);
            check(fit.dst, [x + left, y + top, dw, dh]);
            assert_eq!(fit.full, fit.dst);
            let fill = ImageFit::Cover.place(slot, 640., 420.);
            check(sk(fill.src), crop);
            check(fill.dst, [x, y, w, h]);
            let [iw, ih] = scaled;
            check(fill.full, [x + (w - iw) / 2., y + (h - ih) / 2., iw, ih]);
        }
    }
}
