//! A receipt contains display values, never editor/slider endpoints, focus routes,
//! image tickets, or a reference to the mutable scroll or animation controller.
use super::*;
use crate::raster_assets::Source;
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::tree) struct Field {
    pub selection: editor::Selection,
    pub marked: Option<editor::Marked>,
    pub reveal: f32,
    pub focused: bool,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::tree) struct Look {
    pub field: Option<Field>,
    pub fraction: Option<f32>,
    pub slider_role: Option<usize>,
    pub image: Option<Source>,
    pub backdrop: Option<Source>,
    pub port: Option<scroll::View>,
}
#[derive(Debug)]
pub(in crate::tree) struct Frozen {
    pub look: Look,
    pub grant: storage::Grant,
}
impl Elements {
    pub fn ghost_look(&self, k: Key) -> Option<&Look> {
        self.slots[k]
            .private()
            .then(|| {
                self.attrs
                    .version
                    .as_ref()?
                    .get(k)?
                    .frozen
                    .as_deref()
                    .map(|f| &f.look)
            })
            .flatten()
    }
    pub fn field_look(&self, k: Key) -> Option<Field> {
        self.ghost_look(k).and_then(|v| v.field).or_else(|| {
            self.editors.get(&k).map(|v| Field {
                selection: v.selection,
                marked: v.marked,
                reveal: v.reveal.get(),
                focused: self.editor_focus == Some(Attachment(k, self.slots[k].attachment)),
            })
        })
    }
}
impl Look {
    fn at(k: Key, e: &Elements, s: &scroll::Ports) -> Self {
        if let Some(look) = e.ghost_look(k) {
            return look.clone();
        }
        Self {
            field: e.field_look(k),
            slider_role: None,
            fraction: e.sliders.get(&k).map(|v| v.fraction),
            // An exit replays only the displayed paint, not a file hidden by motion.
            image: (e.attrs[k].image_src.len != 0).then(|| e.images.source(k).clone()),
            backdrop: (e.attrs[k].backdrop.len != 0)
                .then(|| e.images.source_at(images::Site::Background(k)).clone()),
            port: e.attrs[k].scroll.tracked().then(|| s.view(k)),
        }
    }
}
// A parent outside the cut can change between installation and removal. Pin
// only its ink declaration and sampled phase, never its subtree or clock.
#[derive(Clone)]
pub(in crate::tree) enum Inherited {
    Solid(u32),
    Gradient(Arc<declaration::Block>, decoration::Bytes, Option<f64>),
}
impl PartialEq for Inherited {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Solid(a), Self::Solid(b)) => a == b,
            (Self::Gradient(a, x, p), Self::Gradient(b, y, q)) => {
                Arc::ptr_eq(a, b) && x == y && p == q
            }
            _ => false,
        }
    }
}
impl Inherited {
    pub(super) fn at(
        k: Key,
        e: &Elements,
        paint: &SecondaryMap<Key, paint::PaintContext>,
    ) -> Option<Self> {
        let a = &e.attrs[k];
        if !a.animation.has_exit() || a.color.is_some() || a.font_gradient.len != 0 {
            return None;
        }
        let ctx = paint.get(k)?;
        let Some((owner, _)) = ctx.gradient else {
            return Some(Self::Solid(ctx.color));
        };
        let block = &e.attrs.version.as_ref()?.get(owner)?.block;
        let position = e.attrs.motion.tracks.get(&owner).and_then(|t| {
            let table = t.property.spec()?.material?;
            t.current.value().filter(|_| table.has(Material::Font))
        });
        Some(Self::Gradient(
            block.clone(),
            e.attrs[owner].font_gradient,
            position,
        ))
    }
    fn bytes(&self) -> Result<usize, String> {
        match self {
            Self::Solid(_) => Ok(0),
            Self::Gradient(_, _, Some(_)) => Ok(13 + 5 * decoration::INLINE_STOPS),
            Self::Gradient(b, span, None) => {
                span.check_exit_stops(&b.raw)?;
                Ok(span.len as usize)
            }
        }
    }
    fn freeze(&self, a: &mut Attrs, raw: &mut declaration::Raw) {
        match self {
            Self::Solid(c) => a.color = Some(*c),
            Self::Gradient(b, span, position) => {
                let start = raw.len();
                if let Some(pos) = position {
                    let (spec, pos) = b
                        .raw
                        .window(None, *pos)
                        .unwrap_or_else(|| (Spec::from_attrs(&b.attrs, &b.raw), *pos));
                    spec.blend(&b.raw, pos, Material::Font)
                        .visit_ramp(|part| raw.extend_from_slice(part));
                } else {
                    raw.extend_from_slice(span.get(&b.raw));
                }
                a.font_gradient = decoration::Bytes {
                    start: start as u32,
                    len: (raw.len() - start) as u32,
                };
            }
        }
    }
}
#[derive(Clone, Default)]
pub(in crate::tree) struct Visual {
    pub look: Look,
    pub value: Option<Arc<str>>,
    resolved: Option<(usize, f64)>,
    pose: Option<Attrs>,
    sample: Option<(Spec, f64)>,
}
impl PartialEq for Visual {
    fn eq(&self, b: &Self) -> bool {
        self.pose.is_none()
            && b.pose.is_none()
            && self.look == b.look
            && self.value == b.value
            && self.resolved == b.resolved
    }
}
impl Visual {
    // Freeze the installed extent of an offered dimension: an imposed slot
    // can differ from its effective attribute. A ghost has no live offer.
    fn extent(k: Key, e: &Elements, frames: &SecondaryMap<Key, Rect>) -> Option<(usize, f64)> {
        let a = &e.attrs[k];
        let axis = a.shared_paint_axis().or_else(|| {
            if a.has_fill_enter() {
                Some(0)
            } else {
                a.motion_effect.resolved_axis()
            }
        })?;
        let f = frames.get(k)?;
        Some((
            axis,
            f64::from([f.width, f.height][axis]) / f64::from(e.layout_scale(k)),
        ))
    }
    pub fn needed(a: &Attrs, shape: Shape, stats: &Subtree) -> bool {
        stats.mounted_enter
            || a.animation.sampled()
            || a.possible_art()
            || a.scroll.tracked()
            || shape.editor()
            || shape == Shape::Slider
    }
    pub(super) fn at(
        k: Key,
        e: &Elements,
        s: &scroll::Ports,
        frames: &SecondaryMap<Key, Rect>,
    ) -> Self {
        Self {
            look: Look::at(k, e, s),
            value: e
                .editors
                .get(&k)
                .filter(|v| v.wrap.is_some())
                .map(|v| Arc::from(v.value.as_str())),
            pose: e.attrs.motion.get(k).cloned(),
            resolved: Self::extent(k, e, frames),
            sample: e.attrs.motion.tracks.get(&k).and_then(|t| {
                Some((
                    match t.property {
                        Property::Exit(spec, _) => Some(spec),
                        _ => t.property.spec(),
                    }
                    .filter(|s| s.material.is_some() || t.pose.decor.sampled_padding())?,
                    t.current.value()?,
                ))
            }),
        }
    }
    // Convert changing inputs into ordinary immutable paint/layout operands once,
    // at admission. A ghost can then replay without ticking its former clocks.
    pub fn freeze(
        &self,
        r: &declaration::Record,
        mask: u8,
        single: Option<&str>,
        child_policy: Option<&declaration::Block>,
        inherited: Sources<'_>,
        q: &mut storage::Allowance,
    ) -> Result<Arc<declaration::Block>, String> {
        let b = &r.block;
        let value = single.or(self.value.as_deref()).map(str::as_bytes);
        if self.pose.is_none()
            && value.is_none()
            && self.resolved.is_none()
            && !inherited.needed(&b.attrs)
        {
            return Ok(b.clone());
        }
        let mut a = self.pose.clone().unwrap_or_else(|| b.styled(mask).clone());

        let bound = b.raw.len()
            + inherited.ink.map_or(Ok(0), Inherited::bytes)?
            + value.map_or(0, <[u8]>::len)
            + usize::from(a.decor.sampled_padding()) * 33
            + if self.sample.is_some_and(|(s, _)| s.material.is_some()) {
                a.material_bytes()
            } else {
                0
            };
        let grant = q.reserve(size_of::<declaration::Block>() + bound + 96)?;
        let mut raw = declaration::Raw::with_capacity(bound);
        raw.extend_from_slice(&b.raw);
        if let Some((spec, pos)) = self.sample {
            let (spec, pos) = if child_policy.is_some() {
                (spec, pos)
            } else {
                b.raw.window(Some(spec), pos).unwrap()
            };
            if a.decor.sampled_padding() {
                a.decor.padding_at = raw.len() as u32;
                raw.push(1);
                for edge in spec.padding_sample(&b.raw, pos) {
                    raw.extend_from_slice(&edge.to_be_bytes());
                }
                a.decor.set_sampled_padding(false);
            }
            for kind in spec.material.unwrap_or_default().kinds() {
                let dest = kind.span(&mut a);
                if dest.len != 0 {
                    let start = raw.len();
                    let emit = |bytes: &[u8]| raw.extend_from_slice(bytes);
                    if let Some(policy) = child_policy {
                        // Freeze every displayed swatch of a child already exiting.
                        spec.visit_exit_ink(&policy.raw, pos, kind, (b.styled(mask), &b.raw), emit);
                    } else if kind == Material::Svg {
                        // A regular solid tint replays as a constant two-stop ramp.
                        // Keep it solid here so it lifts to any destination gradient.
                        spec.blend(&b.raw, pos, kind).visit_exit(emit);
                    } else {
                        spec.blend(&b.raw, pos, kind).visit(emit);
                    }
                    *dest = decoration::Bytes {
                        start: start as u32,
                        len: (raw.len() - start) as u32,
                    };
                }
            }
        }
        if let Some(font) = inherited.ink {
            font.freeze(&mut a, &mut raw);
        }
        // An enclosing cut must preserve the original metric basis of a
        // child already partway through a layout-scale exit.
        let mut fixed_metrics = a.motion_effect.fixed_metrics();
        if let Some((shown, geometry)) = inherited.metrics {
            if geometry.layout_scale() {
                fixed_metrics = geometry.fixed_metrics(&a);
            }
            // Local operands are already exact. Inherited values are device
            // pixels; convert once at the installed root, not the new parent.
            if a.font_size == scale::FontSize::Inherit {
                a.font_size = shown.size.freeze(shown.pose.scale);
            }
            for (i, (gap, v)) in a.font_spacing.iter_mut().zip(shown.spacing).enumerate() {
                let gap = gap.get_or_insert_with(|| f64::from(v) / f64::from(shown.pose.scale));
                if !fixed_metrics.has(i + 1) {
                    a.largest_length_px = a.largest_length_px.max(scale::pen_extent(*gap));
                }
            }
        }
        if let Some(v) = value {
            a.leaf = decoration::Bytes {
                start: raw.len() as u32,
                len: v.len() as u32,
            }
            .into();
            raw.extend_from_slice(v);
        }
        if let Some((axis, px)) = self.resolved {
            if axis == 0 {
                a.sizing.width = Length::Px(px);
                a.line_floor = None;
            } else {
                a.sizing.height = Length::Px(px);
                a.height_floor = None;
            }
        }
        // After dropping state tables the frozen pose pays for its own plane.
        a.transforms.reserve(a.posed());
        a.states = Default::default();
        a.animation = Default::default();
        if let Some(axes) = inherited.turn_axes(&a) {
            if !a.transforms.supports_turn(axes) {
                return Err("layout rotation exit requires installed pixel axes for size keys and a compatible local box".into());
            }
            // Only authored lengths need scaling. Content and a parent's
            // independent cross offer are already in device units.
            let bound = |i: usize| {
                let animated = axes & (1 << i) != 0;
                match a.sizing.axis(i) {
                    Length::Px(px) if !animated => Ok(Some(px)),
                    Length::Px(px) if px <= wire::ENTER_OFFSET_LIMIT => {
                        Ok(Some(wire::ENTER_OFFSET_LIMIT))
                    }
                    Length::Px(_) => Err("installed exit extent exceeds pixel range"),
                    Length::Auto | Length::Content if !animated => Ok(None),
                    Length::Fill | Length::Weighted(_)
                        if a.transforms.turn_fill() == Some(i) && !animated =>
                    {
                        Ok(None)
                    }
                    _ => Err("unsupported installed layout rotation axis"),
                }
            };
            let extent = match (bound(0)?, bound(1)?) {
                (Some(w), Some(h)) => w.hypot(h),
                (w, h) => {
                    a.transforms.flags |= Transforms::REFLOW_TURN;
                    w.or(h).unwrap_or(0.)
                }
            };
            a.largest_length_px = a.largest_length_px.max(extent);
        }
        if inherited.scale_upper != 0. {
            if a.transforms.has(Transforms::PAINT_ZOOM) {
                return Err("exit layout scale conflicts with installed paint scale".into());
            }
            a.check_scale_source()?;
            // Every exit is nested. Mark even an implicit 1 as a scale site
            // so ordinary descendant admission and sampled strikes see it.
            let start = a
                .layout_scale
                .get_or_insert_with(|| scale::Factor::from_positive(1.))
                .value() as f32;
            a.animation.0 |= AnimationDecl::SCALE;
            // Nested composition floors every edge at EPSILON, so a private
            // range needs only its upper bound. Keep the installed factor
            // in the first slot to resolve metrics declared above the cut.
            a.motion_scale_range = [start, start.max(inherited.scale_upper)];
            // Validate the same translation and pixel-axis envelope at every
            // reachable scale, including later display changes.
            a.largest_length_px = a.largest_length_px.max(wire::ENTER_OFFSET_LIMIT);
        }
        if b.attrs.animation.has_exit() {
            a.animation.declare_exit();
        }
        a.motion_effect = MotionEffect::Frozen {
            reveal: a.reveals_size(),
            font_size: inherited.metrics.is_some_and(|(_, g)| g.font_size()),
            fixed_metrics,
        };
        Ok(Arc::new(declaration::Block {
            attrs: a,
            raw: wire::regular::Code::Plain(raw),
            owners: Default::default(),
            media: b.media.clone(),
            bindings: None,
            _grant: grant,
        }))
    }
}
