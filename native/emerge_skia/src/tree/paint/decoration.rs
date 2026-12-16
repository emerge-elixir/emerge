//! Immutable paint inputs owned by a candidate drawing. The variable part of
//! a gradient or shadow list is copied once, not once per continuation/word.
use super::*;
use crate::tree::{
    decoration::{Bytes, Decor},
    wire::Reader,
};
use skia_safe::{
    BlurStyle, Canvas, ClipOp, MaskFilter, PathBuilder, PathFillType, RRect, Rect as SkRect,
    TileMode,
    gradient::{Colors, Gradient, Interpolation},
    paint::Style,
    shaders,
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Brush {
    Solid(u32),
    Background(u32, Rect),
    Font(u32, Rect),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Phase {
    Under,
    // A file backdrop paints between outer and inset shadows.
    OuterShadow,
    Inset,
    Border,
}
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Material {
    decor: Decor,
    background: Option<u32>,
    font: Bytes,
    svg: Bytes,
    pub(super) scale: f32,
}
// Exit swatches can reach solid endpoints or continue through solid segments.
fn sampled_color(value: Option<u32>, span: Bytes, raw: &[u8]) -> Option<u32> {
    match span.get(raw) {
        bytes @ [0 | 1, ..] => Some(Reader(bytes).color().unwrap()),
        _ => value,
    }
}
impl Material {
    pub(super) fn from_owner(e: &Elements, k: Key, mut copy: impl FnMut(Bytes) -> Bytes) -> Self {
        let a = &e.attrs[k];
        Self {
            decor: Decor {
                background_gradient: copy(a.decor.background_gradient),
                border_gradient: copy(a.decor.border_gradient),
                shadows: copy(a.decor.shadows),
                ..a.decor.paint()
            },
            font: copy(a.font_gradient),
            svg: copy(a.svg_gradient),
            background: a.background,
            scale: e.layout_scale(k),
        }
    }
}
#[derive(Default, PartialEq)]
pub(super) struct Materials {
    styles: Vec<Material>,
    bytes: Vec<u8>,
    pub(super) shared: Buffer<pages::Ref<recording::Swatch>>,
}
impl Materials {
    pub(super) fn capacities(&self) -> [usize; 2] {
        [self.styles.capacity(), self.bytes.capacity()]
    }
    pub fn reserve(&mut self, styles: usize, bytes: usize, b: Budget) -> Result<(), String> {
        if styles > self.styles.capacity() {
            pool::reserve(&mut self.styles, b.capacity(styles))?;
        }
        if bytes > self.bytes.capacity() {
            pool::reserve(&mut self.bytes, b.capacity(bytes))?;
        }
        Ok(())
    }
    pub fn clear(&mut self) {
        self.styles.clear();
        self.bytes.clear();
        self.shared.clear();
    }
    fn add(&mut self, e: &Elements, k: Key) -> u32 {
        let m = Material::from_owner(e, k, |span: Bytes| {
            if span.len == 0 {
                return Bytes::default();
            }
            let start = self.bytes.len() as u32;
            e.visit_material(k, span, |part| self.bytes.extend_from_slice(part));
            Bytes {
                start,
                len: self.bytes.len() as u32 - start,
            }
        });
        let idx = self.styles.len() as u32;
        self.styles.push(m);
        idx
    }
    fn parts(&self, i: u32) -> (Material, &[u8]) {
        if self.shared.is_empty() {
            (self.styles[i as usize], &self.bytes)
        } else {
            self.shared[i as usize].parts()
        }
    }
    pub fn paint(&self, b: Brush) -> Paint {
        match b {
            Brush::Solid(c) => solid(c),
            Brush::Background(i, r) => {
                let (m, raw) = self.parts(i);
                ink(
                    sampled_color(m.background, m.decor.background_gradient, raw),
                    m.decor.background_gradient,
                    raw,
                    r,
                )
            }
            Brush::Font(i, r) => {
                let (m, raw) = self.parts(i);
                ink(sampled_color(None, m.font, raw), m.font, raw, r)
            }
        }
    }
    pub fn svg_tint(&self, i: u32, r: Rect) -> Option<(Paint, u8)> {
        let (m, raw) = self.parts(i);
        let (span, coverage) = match m.svg.get(raw) {
            [crate::tree::decoration::TINT_COVERAGE, 0, ..] => return None,
            [crate::tree::decoration::TINT_COVERAGE, share, tint @ ..] => {
                (Bytes::of(raw, tint), *share)
            }
            _ => (m.svg, 255),
        };
        Some((ink(sampled_color(None, span, raw), span, raw, r), coverage))
    }
    pub fn shadow_pass(&self, i: u32, phase: Phase) -> bool {
        matches!(phase, Phase::Under | Phase::OuterShadow) && self.parts(i).0.decor.shadows.len != 0
    }
    pub fn paint_bounds(&self, i: u32, r: Rect, phase: Phase, clip: Rect) -> SkRect {
        let (m, _) = self.parts(i);
        // Each of offset, spread and blur is <= max_shadow. Include both
        // offset and spread, three blur sigmas (sigma = blur / 2), and AA.
        if self.shadow_pass(i, phase) {
            let outset = 4. * scale::pixels(m.decor.max_shadow, m.scale) + 2.;
            sk(r).with_outset((outset, outset))
        } else {
            let mut area = sk(r).with_outset((1., 1.));
            if area.intersect(sk(clip)) {
                area
            } else {
                SkRect::default()
            }
        }
    }
    pub fn outer_shadow(&self, canvas: &Canvas, i: u32, r: Rect, pass: Pass) {
        let (m, raw) = self.parts(i);
        draw_shadows(
            canvas,
            m.decor.shadows.get(raw),
            m.scale,
            r,
            m.decor.radii(m.scale),
            false,
            pass,
        );
    }
    pub fn draw(&self, canvas: &Canvas, i: u32, r: Rect, clip: Rect, phase: Phase, pass: Pass) {
        let (m, raw) = self.parts(i);
        let d = m.decor;
        let corners = d.radius.map(|v| scale::pixels(v, m.scale));
        let outer = rounded(r, corners);
        let shadows = d.shadows.get(raw);
        // Outer shadows escape ordinary host clips; the surface still clips.
        // Future scroll boundaries belong here, not in the line-breaking code.
        canvas.save();
        canvas.clip_rect(sk(clip), ClipOp::Intersect, false);
        if phase != Phase::Border {
            if phase != Phase::Inset && (m.background.is_some() || d.background_gradient.len != 0) {
                let color = sampled_color(m.background, d.background_gradient, raw);
                let p = pass.paint(
                    ink(color, d.background_gradient, raw, r),
                    Ink::Fill {
                        gradient: color.is_none(),
                    },
                );
                if corners == [0.; 4] {
                    canvas.draw_rect(sk(r), &p);
                } else {
                    canvas.save();
                    canvas.clip_rrect(outer, ClipOp::Intersect, true);
                    canvas.draw_rect(sk(r), &p);
                    canvas.restore();
                }
            }
            draw_shadows(canvas, shadows, m.scale, r, corners, true, pass);
        }
        if phase == Phase::Border
            && (d.border_color.is_some() || d.border_gradient.len != 0)
            && d.border != [0.; 4]
        {
            border(
                canvas,
                r,
                outer,
                corners,
                d.border.map(|v| scale::pixels(v, m.scale)),
                d.style(),
                pass.paint(
                    ink(
                        sampled_color(d.border_color, d.border_gradient, raw),
                        d.border_gradient,
                        raw,
                        r,
                    ),
                    Ink::Protected,
                ),
            );
        }
        canvas.restore();
    }
}
#[derive(Default)]
pub(super) struct MaterialIndex {
    epoch: u64,
    by_owner: SecondaryMap<Key, (u64, u32, Option<pages::Ref<recording::Swatch>>)>,
    recording: bool,
    pub(super) versions: recording::Swatches,
}
impl MaterialIndex {
    pub fn reserve(&mut self, n: usize) -> Result<(), String> {
        self.by_owner
            .try_set_capacity(n)
            .map_err(pool::capacity_error)
    }
    pub fn forget(&mut self, k: Key) {
        self.by_owner.remove(k);
    }
    pub fn prepare(&mut self, e: &Elements, k: Key) {
        if !e.attrs[k].material() {
            self.forget(k);
            return;
        }
        let (_, _, s) = self.by_owner.entry(k).unwrap().or_default();
        if s.as_ref().is_some_and(|s| !s.matches(e, k)) {
            *s = None;
        }
    }
    pub fn begin(&mut self, recording: bool) {
        self.recording = recording;
        self.epoch += 1;
    }
    pub fn get(&mut self, draw: &mut Drawing, e: &Elements, k: Key) -> u32 {
        let (stamp, index, saved) = &mut self.by_owner[k];
        if *stamp != self.epoch {
            *index = if self.recording {
                let i = draw.materials.shared.len();
                draw.materials
                    .shared
                    .push(self.versions.resolve(saved, e, k));
                i as u32
            } else {
                draw.materials.add(e, k)
            };
            *stamp = self.epoch;
        }
        *index
    }
    pub fn brush(
        &mut self,
        draw: &mut Drawing,
        e: &Elements,
        ctx: PaintContext,
        bounds: Rect,
    ) -> Brush {
        ctx.gradient.map_or(Brush::Solid(ctx.color), |(owner, _)| {
            Brush::Font(self.get(draw, e, owner), bounds)
        })
    }
}
fn sk(r: Rect) -> SkRect {
    SkRect::from_xywh(r.x, r.y, r.width, r.height)
}
fn rgba(v: u32) -> Color {
    let [r, g, b, a] = v.to_be_bytes();
    Color::from_argb(a, r, g, b)
}
fn solid(v: u32) -> Paint {
    let mut p = Paint::default();
    p.set_anti_alias(true);
    p.set_color(rgba(v));
    p
}
fn ink(value: Option<u32>, gradient: Bytes, raw: &[u8], r: Rect) -> Paint {
    if let Some(c) = value {
        return solid(c);
    }
    let mut s = Reader(gradient.get(raw));
    if s.0[0] == crate::tree::decoration::CROSSFADE {
        // Combine premultiplied samples before applying the common mask,
        // opacity or grayscale pass. No extra scene commands or surfaces.
        use skia_safe::BlendMode;
        let share = s.0[1];
        s.0 = &s.0[2..];
        let mut weighted = |alpha| {
            let paint = ramp(&mut s, r);
            let shader = paint
                .shader()
                .unwrap_or_else(|| shaders::color(paint.color()));
            shaders::blend(
                BlendMode::DstIn,
                shader,
                shaders::color(Color::BLACK.with_a(alpha)),
            )
        };
        let mut p = solid(0xffffffff);
        p.set_shader(shaders::blend(
            BlendMode::Plus,
            weighted(255 - share),
            weighted(share),
        ));
        return p;
    }
    ramp(&mut s, r)
}
fn ramp(s: &mut Reader, r: Rect) -> Paint {
    let _ = s.byte().expect("validated gradient");
    let n = s.long().unwrap();
    let colors: smallvec::SmallVec<[skia_safe::Color4f; crate::tree::decoration::INLINE_STOPS]> =
        (0..n).map(|_| rgba(s.color().unwrap()).into()).collect();
    let theta = ((s.signed().unwrap() % 360.) as f32 as f64).to_radians();
    if colors.iter().all(|c| *c == colors[0]) {
        let mut p = Paint::default();
        p.set_anti_alias(true);
        p.set_color4f(colors[0], None);
        return p;
    }
    let half = f64::from(r.width).hypot(f64::from(r.height)) * 0.5;
    let x = f64::from(r.x) + f64::from(r.width) * 0.5;
    let y = f64::from(r.y) + f64::from(r.height) * 0.5;
    let dx = half * theta.cos();
    let dy = half * theta.sin();
    let pts = (
        ((x - dx) as f32, (y - dy) as f32),
        ((x + dx) as f32, (y + dy) as f32),
    );
    let gradient = Gradient::new(
        Colors::new_evenly_spaced(&colors, TileMode::Clamp, None),
        Interpolation::default(),
    );
    let mut p = solid(0);
    if let Some(shader) = shaders::linear_gradient(pts, &gradient, None) {
        p.set_color(Color::WHITE);
        p.set_shader(shader);
    }
    p
}
fn rounded(r: Rect, c: [f32; 4]) -> RRect {
    let cap = r.width.min(r.height).max(0.) * 0.5;
    RRect::new_rect_radii(
        sk(r),
        &c.map(|v| {
            let v = v.clamp(0., cap);
            Point::new(v, v)
        }),
    )
}
fn draw_shadows(
    canvas: &Canvas,
    raw: &[u8],
    scale: f32,
    r: Rect,
    c: [f32; 4],
    inset: bool,
    pass: Pass,
) {
    if raw.is_empty() {
        return;
    }
    let mut s = Reader(raw);
    // A validated ordinary stack is exactly its count and records. Private
    // exit stacks use zero plus self-delimiting records with a coverage byte.
    let sampled = s.byte().unwrap() == 0;
    while !s.0.is_empty() {
        let [ox, oy, blur, size] =
            std::array::from_fn(|_| scale::pixels(s.signed().unwrap(), scale));
        let (v, g) = if sampled && s.0[0] == crate::tree::decoration::CROSSFADE {
            let start = s.0;
            s.take(2).unwrap();
            s.ink(raw).unwrap();
            s.ink(raw).unwrap();
            (None, Bytes::of(raw, &start[..start.len() - s.0.len()]))
        } else {
            s.ink(raw).unwrap()
        };
        let inner = s.byte().unwrap() != 0;
        let coverage = if sampled { s.byte().unwrap() } else { 255 };
        if inner != inset {
            continue;
        }
        let mut p = pass.paint(ink(v, g, raw, r), Ink::Picture);
        if coverage != 255 {
            let alpha = (u16::from(p.alpha()) * u16::from(coverage) + 127) / 255;
            p.set_alpha(alpha as u8);
        }
        if blur > 0. {
            p.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, blur * 0.5, false));
        }
        let size = if inset { -size } else { size };
        let shadow = Rect {
            x: r.x + ox - size,
            y: r.y + oy - size,
            width: (r.width + 2. * size).max(0.),
            height: (r.height + 2. * size).max(0.),
        };
        let rr = rounded(shadow, c.map(|n| (n + size).max(0.)));
        if inset {
            canvas.save();
            canvas.clip_rrect(rounded(r, c), ClipOp::Intersect, true);
            let margin = (blur + size.abs()) * 4. + 100.;
            let mut path = PathBuilder::new_with_fill_type(PathFillType::EvenOdd);
            path.add_rect(sk(r).with_outset((margin, margin)), None, None);
            path.add_rrect(rr, None, None);
            canvas.draw_path(&path.detach(), &p);
            canvas.restore();
        } else {
            canvas.draw_rrect(rr, &p);
        }
    }
}
fn border(
    canvas: &Canvas,
    r: Rect,
    outer: RRect,
    c: [f32; 4],
    widths: [f32; 4],
    style: u8,
    mut p: Paint,
) {
    let [t, ri, b, l] = widths;
    let constrain = |a: f32, b: f32, w: f32| {
        if a + b > w && a + b > 0. {
            w / (a + b)
        } else {
            1.
        }
    };
    let sx = constrain(l, ri, r.width);
    let sy = constrain(t, b, r.height);
    let [t, ri, b, l] = [t * sy, ri * sx, b * sy, l * sx];
    let inner = Rect {
        x: r.x + l,
        y: r.y + t,
        width: (r.width - l - ri).max(0.),
        height: (r.height - t - b).max(0.),
    };
    let ic = [(l, t), (ri, t), (ri, b), (l, b)];
    let cap = r.width.min(r.height) * 0.5;
    let hole = (inner.width > 0. && inner.height > 0.).then(|| {
        RRect::new_rect_radii(
            sk(inner),
            &std::array::from_fn(|i| {
                let rad = c[i].min(cap);
                Point::new(
                    (rad - ic[i].0).clamp(0., inner.width * 0.5),
                    (rad - ic[i].1).clamp(0., inner.height * 0.5),
                )
            }),
        )
    });
    if style == 0 {
        if let Some(h) = hole {
            canvas.draw_drrect(outer, h, &p);
        } else {
            canvas.draw_rrect(outer, &p);
        }
        return;
    }
    let mut band = PathBuilder::new_with_fill_type(PathFillType::EvenOdd);
    band.add_rrect(outer, None, None);
    if let Some(h) = hole {
        band.add_rrect(h, None, None);
    }
    canvas.save();
    canvas.clip_path(&band.detach(), ClipOp::Intersect, true);
    p.set_style(Style::Stroke);
    let pts = |rect: Rect| {
        [
            (rect.x, rect.y),
            (rect.x + rect.width, rect.y),
            (rect.x + rect.width, rect.y + rect.height),
            (rect.x, rect.y + rect.height),
        ]
    };
    let margin = t.max(ri).max(b).max(l) * 2. + 20.;
    let a = pts(Rect {
        x: r.x - margin,
        y: r.y - margin,
        width: r.width + 2. * margin,
        height: r.height + 2. * margin,
    });
    let z = [
        (r.x + l, r.y + t),
        (r.x + r.width - ri, r.y + t),
        (r.x + r.width - ri, r.y + r.height - b),
        (r.x + l, r.y + r.height - b),
    ];
    let same = [ri, b, l].iter().all(|w| (*w - t).abs() <= 0.001);
    for (i, width) in [t, ri, b, l]
        .into_iter()
        .enumerate()
        .filter(|(_, w)| *w > 0.)
    {
        canvas.save();
        if !same {
            let j = (i + 1) % 4;
            let path = PathBuilder::new()
                .move_to(a[i])
                .line_to(a[j])
                .line_to(z[j])
                .line_to(z[i])
                .close()
                .detach();
            canvas.clip_path(&path, ClipOp::Intersect, false);
        }
        p.set_stroke_width(2. * width);
        let dash = if style == 1 {
            [(3. * width).max(4.), (2. * width).max(3.)]
        } else {
            [width.max(1.), (1.5 * width).max(2.)]
        };
        p.set_path_effect(skia_safe::PathEffect::dash(&dash, 0.));
        canvas.draw_rrect(outer, &p);
        canvas.restore();
        if same {
            break;
        }
    }
    canvas.restore();
}
