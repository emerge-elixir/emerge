//! To add a supported wire shape, implement its metadata and layout, choose
//! shared or custom paint, and register the module below. Shapes do not own a
//! second child order, allocate plans, schedule passes or install output.
use super::{
    layers::{Constraint, Demand, FlowCx, Heights, Measuring, PlaceCx, ReflowCx, Size},
    paint::{OwnPaint, PaintContext},
    text::Run,
    *,
};
mod fill;
mod linear;
pub(super) use linear::{ColumnGroups, column_demand, column_height, column_width, pack_edge};
mod payload;
pub(super) use fill::FillShares;
pub(super) use image::width_at_height as image_width_at_height;
pub(super) use payload::LeafRefs;
use payload::{Children, NoData, OnlyChild, Payload, Utf8};

trait ShapeMeta {
    const TAG: u8;
    type Payload: Payload;
    type Paint: PaintBehaviour<Self::Payload>;
}
type PayloadOf<S> = <S as ShapeMeta>::Payload;
type Data<'a, S> = <PayloadOf<S> as Payload>::Data<'a>;
type PaintOf<S> = <S as ShapeMeta>::Paint;

/// Read the shape's declaration only when a pass needs it. In particular,
/// painting text reads its settled glyph run, not its UTF-8 a second time.
struct Mounted<'a, P> {
    elements: &'a Elements,
    key: Key,
    payload: std::marker::PhantomData<P>,
}
impl<'a, P: Payload> Mounted<'a, P> {
    fn new(elements: &'a Elements, key: Key) -> Self {
        Self {
            elements,
            key,
            payload: std::marker::PhantomData,
        }
    }
    fn data(&self) -> P::Data<'a> {
        P::get(self.elements, self.key)
    }
    fn children(&self) -> &'a [Key] {
        self.elements.children(self.key)
    }
    fn attrs(&self) -> &'a Attrs {
        &self.elements.attrs[self.key]
    }
}

impl Elements {
    // Imposed travel is a definite width for distribution and placement, not
    // an authored pixel length. Measure still reads the rail's own demand.
    fn definite_axis(&self, k: Key, a: &Attrs, axis: usize) -> bool {
        a.sizing.axis(axis).definite()
            || axis == 0
                && self.layout_parent(k).is_some_and(|p| {
                    self.slots[p].shape == Shape::Slider && self.slider_role(p, k) < 2
                })
    }
    pub(super) fn spacing_at(&self, k: Key, a: &Attrs, axis: usize) -> MainSpacing {
        a.spacing_for(axis, a.space_evenly && self.definite_axis(k, a, axis))
    }
}

/// Inputs to child width offers that can change even if our outer size is equal.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum FlowInput {
    ChildWidth(Length),
    ChildFill,  // changed whether the child requests fill
    ChildSplit, // changed the policy or scale of an existing fill
    HorizontalGaps { authored: bool, charge: bool },
    Order,
}
trait LayoutBehaviour: ShapeMeta {
    /// Which main-axis length this shape distributes among its children.
    const MAIN_AXIS: Option<usize> = None;
    /// Each fill child receives the full placed inner height without a split.
    const OFFERS_INNER_HEIGHT: bool = false;
    /// Place advances a row member or a wrapped column along X.
    const ADVANCES_X: bool = false;
    fn reads_placed_width(align_x: impl FnOnce() -> Alignment) -> bool {
        Self::ADVANCES_X || align_x() != Alignment::Start
    }
    fn measure(data: Data<'_, Self>, cx: &mut Measuring<'_>) -> Demand;
    fn auto_fills(_node: Mounted<'_, Self::Payload>) -> bool {
        false
    }
    fn reads_flow(_node: Mounted<'_, Self::Payload>, _input: FlowInput) -> bool {
        false
    }
    fn offer_widths(node: Mounted<'_, Self::Payload>, cx: &mut FlowCx<'_>) {
        cx.offer_inner_width(node.key);
    }
    fn reflow(node: Mounted<'_, Self::Payload>, cx: &mut ReflowCx<'_>) -> Heights;
    fn place_children(node: Mounted<'_, Self::Payload>, cx: &mut PlaceCx<'_>) {
        cx.translate_children(node.children());
    }
}
trait PaintBehaviour<P: Payload> {
    const CLIP_CHILDREN: bool = false;
    fn reads_context(a: &Attrs, old: Option<PaintContext>, ctx: PaintContext) -> bool {
        (a.background.is_some() || a.has_art())
            && old.is_none_or(|p| p.frame != ctx.frame || p.clip != ctx.clip)
    }
    fn attrs_changed(a: &Attrs, b: &Attrs) -> bool {
        a.background != b.background
    }
    fn paint(node: Mounted<'_, P>, ctx: &PaintContext, _run: Option<&Run>) -> OwnPaint {
        OwnPaint::background(node.attrs(), ctx)
    }
}
struct BoxPaint;
impl<P: Payload> PaintBehaviour<P> for BoxPaint {}

// Intersect the inherited paint and hit clip with the container's frame.
// An oversized child keeps its layout size without spilling into a sibling's gap.
struct ClippedBoxPaint;
impl PaintBehaviour<Children> for ClippedBoxPaint {
    const CLIP_CHILDREN: bool = true;
}

// Generate wire decoding and exhaustive static dispatch from the same list.
macro_rules! define_shapes {
    ($($module:ident::$shape:ident),+ $(,)?) => {
        $(mod $module;)+
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub(super) enum Shape { $($shape = $module::$shape::TAG),+ }
        impl Shape {
            pub fn from_tag(tag: u8) -> Result<Self, String> {
                match tag {
                    $($module::$shape::TAG => Ok(Self::$shape),)+
                    _ => Err(format!("unsupported element {tag} in first slice")),
                }
            }
        }
        macro_rules! with_shape {
            ($value:expr, |$ty:ident| $body:expr) => {
                match $value { $(Shape::$shape => { type $ty = $module::$shape; $body }),+ }
            };
        }
    };
}
define_shapes!(
    row::Row,
    wrapped_row::WrappedRow,
    column::Column,
    wrapped_column::WrappedColumn,
    el::El,
    text_leaf::Text,
    text_input::TextInput,
    multiline::Multiline,
    slider::Slider,
    paragraph::Paragraph,
    text_column::TextColumn,
    image::Image,
    video::Video,
    empty::Empty
);

impl Shape {
    pub fn paints_box(self) -> bool {
        !matches!(self, Self::Text | Self::Empty)
    }
    pub fn layout_container(self) -> bool {
        matches!(
            self,
            Self::El
                | Self::Row
                | Self::Column
                | Self::WrappedRow
                | Self::WrappedColumn
                | Self::Paragraph
                | Self::TextColumn
        )
    }
    pub fn editor(self) -> bool {
        matches!(self, Self::TextInput | Self::Multiline)
    }
    pub fn wrap_width(self) -> bool {
        matches!(self, Self::Paragraph | Self::Multiline)
    }
    pub fn check_children(self, count: usize) -> Result<(), String> {
        if self == Self::Slider && count != 3 {
            return Err("slider requires three slots".into());
        }
        match with_shape!(self, |S| PayloadOf::<S>::MAX_CHILDREN) {
            max if count <= max => Ok(()),
            0 => Err("leaf has children".into()),
            1 => Err(format!("{self:?} supports at most one child")),
            max => Err(format!("{self:?} supports at most {max} children")),
        }
    }
    pub fn decode_attr(
        self,
        tag: u8,
        r: &mut wire::Reader<'_>,
        raw: &[u8],
        a: &mut Attrs,
    ) -> Result<(), String> {
        with_shape!(self, |S| PayloadOf::<S>::decode(tag, r, raw, a))
    }
    pub fn main_axis(self) -> Option<usize> {
        with_shape!(self, |S| S::MAIN_AXIS)
    }
    pub fn allots_width(self) -> bool {
        self.main_axis() == Some(linear::X)
    }
    pub fn reads_placed_width(self, e: &Elements, child: Key) -> bool {
        with_shape!(self, |S| S::reads_placed_width(
            || e.alignment(child, linear::X)
        ))
    }
    /// Even a fill can use packed content in its intrinsic demand or as a cap.
    pub fn measures_packed_width(self, width: Length) -> bool {
        self == Self::WrappedColumn && !matches!(width, Length::Px(_))
    }
    pub fn packs_width(self, width: Length) -> bool {
        self == Self::WrappedColumn && !width.definite()
    }
    pub fn projects_height(self, a: &Attrs) -> bool {
        self.projects_height_when(&a.sizing, a.rotation.mixes_axes())
    }
    pub fn projects_height_when(self, sizing: &BoxStyle, mixes_axes: bool) -> bool {
        (self == Self::Image && sizing.width_from_height())
            || (mixes_axes && sizing.height.weight().is_some())
    }
    pub fn has_intrinsic_height(self, a: &Attrs) -> bool {
        let style = a.sizing;
        if a.rotation.mixes_axes() && !matches!(style.width, Length::Px(_)) {
            return false;
        }
        matches!(style.height, Length::Px(_))
            || matches!(
                self,
                Self::TextInput | Self::Text | Self::Empty | Self::Video
            )
            || (self == Self::Image && !style.height_from_width())
    }
    /// A child's packed intrinsic width is an input to this Column's width,
    /// or to the child's own content-bearing fill width.
    pub fn reads_group_height(self, a: &Attrs, column: BoxStyle) -> bool {
        let style = a.sizing;
        if self.projects_height(a) && !matches!(column.width, Length::Px(_)) {
            return true;
        }
        match self {
            Self::WrappedColumn => {
                style.height.weight().is_some()
                    && !matches!(style.width, Length::Px(_))
                    && (!matches!(column.width, Length::Px(_)) || style.width.reads_fill_content())
            }
            _ => false,
        }
    }
    pub fn independent_height_slot(self, a: &Attrs) -> bool {
        let style = a.sizing;
        if a.rotation.mixes_axes() {
            return style.height.independent_fill()
                || (matches!(style.width, Length::Px(_)) && matches!(style.height, Length::Px(_)));
        }
        style.height.declared_height_slot() || (self == Self::Image && !style.height_from_width())
    }
    pub fn passes_cross_height(self) -> bool {
        self.offers_inner_height() || self == Self::WrappedRow
    }
    /// Authored outer pixels at a site which offers the whole padded height.
    pub fn cross_height_px(self, style: BoxStyle) -> Option<f64> {
        match style.height {
            Length::Px(px) if self.offers_inner_height() || self == Self::WrappedRow => Some(px),
            _ => None,
        }
    }
    pub fn offers_inner_height(self) -> bool {
        with_shape!(self, |S| S::OFFERS_INNER_HEIGHT)
    }
    pub fn allots_height(self) -> bool {
        self.main_axis() == Some(linear::Y)
    }
    pub fn has_prose_sites(self) -> bool {
        matches!(self, Self::Paragraph | Self::TextColumn)
    }
    pub fn reads_prose_box(self, e: &Elements, c: Key) -> bool {
        self == Self::TextColumn || (self == Self::Paragraph && !e.is_span(c))
    }
    pub fn uses_glyphs(self) -> bool {
        with_shape!(self, |S| PayloadOf::<S>::USES_GLYPHS)
    }
    pub fn measure(self, e: &Elements, k: Key, cx: &mut Measuring<'_>) -> Demand {
        with_shape!(self, |S| S::measure(PayloadOf::<S>::get(e, k), cx))
    }
    /// A layout fill request, distinct from aligning a Text inside an available box.
    pub fn requests_fill_width(self, e: &Elements, k: Key) -> bool {
        match e.attrs[k].sizing.width {
            Length::Auto => with_shape!(self, |S| S::auto_fills(Mounted::new(e, k))),
            length => length.weight().is_some(),
        }
    }
    pub fn reads_flow(self, e: &Elements, k: Key, input: FlowInput) -> bool {
        with_shape!(self, |S| S::reads_flow(Mounted::new(e, k), input))
    }
    pub fn offer_widths(self, e: &Elements, k: Key, cx: &mut FlowCx<'_>) {
        with_shape!(self, |S| S::offer_widths(Mounted::new(e, k), cx))
    }
    pub fn reflow(self, e: &Elements, k: Key, cx: &mut ReflowCx<'_>) -> Heights {
        with_shape!(self, |S| S::reflow(Mounted::new(e, k), cx))
    }
    pub fn place_children(self, e: &Elements, k: Key, cx: &mut PlaceCx<'_>) {
        with_shape!(self, |S| S::place_children(Mounted::new(e, k), cx))
    }
    pub fn clips_children(self, a: &Attrs) -> bool {
        // A size-change owner reveals its ordinary content inside its sampled
        // frame. Keep an unqualified El's ordinary overflow behavior.
        a.reveals_size()
            || with_shape!(self, |S| {
                <PaintOf<S> as PaintBehaviour<PayloadOf<S>>>::CLIP_CHILDREN
            })
    }
    pub fn child_clip(self, a: &Attrs, inherited: Rect, frame: Rect) -> Rect {
        if self.clips_children(a) {
            inherited.intersection(frame).unwrap_or_default()
        } else {
            inherited
        }
    }
    pub fn reads_paint_context(
        self,
        a: &Attrs,
        old: Option<PaintContext>,
        ctx: PaintContext,
    ) -> bool {
        with_shape!(self, |S| {
            <PaintOf<S> as PaintBehaviour<PayloadOf<S>>>::reads_context(a, old, ctx)
        })
    }
    pub fn paint_attrs_changed(self, a: &Attrs, b: &Attrs) -> bool {
        with_shape!(self, |S| {
            <PaintOf<S> as PaintBehaviour<PayloadOf<S>>>::attrs_changed(a, b)
        })
    }
    pub fn paint(self, e: &Elements, k: Key, ctx: &PaintContext, run: Option<&Run>) -> OwnPaint {
        with_shape!(self, |S| PaintOf::<S>::paint(
            Mounted::<PayloadOf<S>>::new(e, k),
            ctx,
            run
        ))
    }
}

// A single row fits the tallest unallotted child. El uses the same fit;
// WrappedRow also uses it as the cross-axis basis before stacking lines.
fn line_height(children: &[Key], cx: &ReflowCx<'_>) -> Heights {
    if cx.fixed_basis {
        return cx.measured_height.into();
    }
    children
        .iter()
        .map(|&c| cx.child(c).heights())
        .fold(Heights::default(), Heights::max)
        .map(|n| cx.box_height(n))
}
