//! Wire IDs name declarations, keys name cache slots, and attachments name live input targets.
mod base_price;
mod capacity;
mod changes;
mod declaration;
mod decoration;
pub(crate) mod editor;
mod images;
pub(crate) mod interaction;
mod intrinsic;
pub(crate) mod key_bindings;
mod layers;
mod multiline;
mod nearby;
mod paint;
pub(crate) mod slider;
use nearby::{Edges, OrderSpan, Orders, Slot};
mod paragraph;
mod pool;
mod queue;
mod rotation;
use rotation::Rotation;
mod scale;
pub(crate) mod scroll;
mod shapes;
mod text;
mod wire;
pub(crate) use images::Ticket;
mod motion;
pub(crate) mod storage;
pub(crate) use motion::Endpoints;
pub(crate) use motion::exit::Frame as ExitFrame;
pub(crate) use wire::{
    media::Staged,
    publisher::{Draft, Publication, Publisher},
    stream::{CHUNK, Stream},
};

use layers::{Layers, Pass};
#[cfg(all(target_os = "linux", any(feature = "vulkan", feature = "opengl")))]
pub(crate) use paint::GeometryPainter;
pub(crate) use paint::{Attachment, Listener, Navigation, Raster, Scene, ScrollHit, Stop};
use pool::{Budget, Pool, Span};
use slotmap::{SecondaryMap, SlotMap, new_key_type};
use std::{cell::Cell, collections::HashMap, ops::Range};
pub(crate) use text::BUNDLED_FONTS;
pub(crate) use text::{Catalog, MAX_FILE, MAX_VARIANTS};
pub use text::{Family, TextMeasurer};
new_key_type! { pub(crate) struct Key; }
/// Root is at depth zero. Enforced during upload, before mounting.
pub(crate) const MAX_DEPTH: usize = 512;
const SESSION_READERS: usize = 5;

use shapes::{FlowInput, Shape};

/// Endpoints of a monotone pixel clamp. Infinity is the internal open cap,
/// never an authored pixel value. Folding min/max preserves floor <= cap.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds<T> {
    floor: T,
    cap: T,
}
impl<T> Bounds<T> {
    fn map<U>(self, f: impl Fn(T) -> U) -> Bounds<U> {
        Bounds {
            floor: f(self.floor),
            cap: f(self.cap),
        }
    }
}
impl Bounds<f64> {
    const OPEN: Self = Self {
        floor: 0.,
        cap: f64::INFINITY,
    };
    // Pointwise min/max of two clamps of the same input is another clamp.
    fn combine(self, other: Self, min: bool) -> Self {
        let choose = if min { f64::min } else { f64::max };
        Self {
            floor: choose(self.floor, other.floor),
            cap: choose(self.cap, other.cap),
        }
    }
    fn device(self, scale: f32) -> Bounds<f32> {
        self.map(|v| scale::pixels(v, scale))
    }
    fn resolve(self, basis: f32, scale: f32) -> f32 {
        let b = self.device(scale);
        basis.clamp(b.floor, b.cap)
    }
}
// Document blocks can legitimately occupy the largest device extent. Keep
// accumulated origins representable without changing ordinary f32 rounding.
fn coordinate(v: f32) -> f32 {
    v.clamp(f32::MIN, f32::MAX)
}

/// Only an authored floor replaces the automatic wrap minimum, even if it resolves to zero.
fn wrap_minimum(
    floor: Option<Bounds<f64>>,
    preferred: f32,
    automatic: f32,
    child_scale: impl FnOnce() -> f32,
) -> f32 {
    floor.map_or(automatic, |bounds| bounds.resolve(preferred, child_scale()))
}

/// Only a mixed expression which cannot be reduced to a single pixel clamp
/// retains a program. The offsets address *this owner's* validated attr block.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Formula {
    start: u32,
    end: u32,
    natural: Bounds<f64>,
    weight: f64,
    reads_content: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Length {
    #[default]
    Auto,
    Content,
    Px(f64),
    Fill,
    Weighted(f64),
    BoundedContent(Bounds<f64>),
    Formula(Formula),
    BoundedFill {
        bounds: Bounds<f64>,
        weight: f64,
    },
}
impl Length {
    fn weight(self) -> Option<f64> {
        match self {
            Self::Formula(f) => Some(f.weight),
            Self::Fill => Some(1.),
            Self::Weighted(w) | Self::BoundedFill { weight: w, .. } => Some(w),
            _ => None,
        }
    }
    // The splitter reads the folded interval, not the spelling of its operands.
    fn split_policy(self) -> Option<Self> {
        match self {
            Self::Weighted(1.) => Some(Self::Fill),
            policy => policy.weight().map(|_| policy),
        }
    }
    fn same_split(self, raw: &[u8], other: Self, other_raw: &[u8]) -> bool {
        match (self, other) {
            (Self::Formula(f), Self::Formula(g)) => f.bytes(raw) == g.bytes(other_raw),
            _ => self.split_policy() == other.split_policy(),
        }
    }
    fn reads_fill_content(self) -> bool {
        matches!(self, Self::Formula(f) if f.reads_content)
    }
    fn without_weight(self) -> Self {
        match self {
            // With no slot, every variable leaf reads the same intrinsic size.
            Self::Formula(f) => Self::BoundedFill {
                bounds: f.natural,
                weight: 1.,
            },
            Self::Weighted(_) => Self::Fill,
            Self::BoundedFill { bounds, .. } => Self::BoundedFill { bounds, weight: 1. },
            other => other,
        }
    }
    fn bounds(self) -> Option<Bounds<f64>> {
        match self {
            Self::BoundedContent(bounds) | Self::BoundedFill { bounds, .. } => Some(bounds),
            _ => None,
        }
    }
    fn natural_bounds(self) -> Bounds<f64> {
        match self {
            Self::Px(n) => Bounds { floor: n, cap: n },
            Self::Formula(f) => f.natural,
            _ => self.bounds().unwrap_or(Bounds::OPEN),
        }
    }
    fn definite(self) -> bool {
        !matches!(self, Self::Auto | Self::Content | Self::BoundedContent(_))
    }
    // An unconstrained column fits one group, even at fractional sizes.
    fn limits_column_height(self) -> bool {
        match self {
            Self::Auto | Self::Content => false,
            Self::BoundedContent(b) => b.cap.is_finite(),
            _ => true,
        }
    }
    fn independent_fill(self) -> bool {
        self.weight().is_some() && !self.reads_fill_content()
    }
    fn declared_height_slot(self) -> bool {
        matches!(self, Self::Px(_)) || self.independent_fill()
    }
    // Can wrapped content grow a floating paragraph beyond its intrinsic offer?
    // A min needs both branches to grow; a max needs just one. For a folded
    // content clamp the upper bound already answers this question.
    fn grows_with_content(self, raw: &[u8]) -> bool {
        match self {
            Self::Auto | Self::Content => true,
            Self::BoundedContent(b) => b.cap.is_infinite(),
            Self::Formula(f) => f.eval(
                raw,
                true,
                |_| false,
                |_| false,
                |min, a, b| if min { a && b } else { a || b },
            ),
            _ => false,
        }
    }
    // Unallotted fit at settled width, before an enclosing allocator assigns space.
    fn fits_content_height(self) -> bool {
        !matches!(self, Self::Px(_))
    }
    // The basis is already an outer extent in device pixels: intrinsic, a
    // parent's proportional share, or the viewport for a fill root. Only a
    // pixel operand needs to look up the declaring site's scale.
    fn resolve(self, basis: f32, scale: impl FnOnce() -> f32) -> f32 {
        let basis = basis.min(f32::MAX);
        match self {
            Self::Px(px) => scale::pixels(px, scale()),
            Self::Formula(Formula {
                natural: bounds, ..
            })
            | Self::BoundedContent(bounds)
            | Self::BoundedFill { bounds, .. } => bounds.resolve(basis, scale()),
            _ => basis,
        }
    }
    // For a fill policy on a cross axis (or at the root), every fill leaf
    // sees the same offer. Without a content leaf the folded clamp suffices.
    fn at_offer(self, e: &Elements, k: Key, basis: f32, offer: f32) -> f32 {
        if self.reads_fill_content() {
            self.allotted(e.raw(k), basis, e.layout_scale(k), |_| offer)
        } else {
            self.resolve(offer, || e.layout_scale(k))
        }
    }
    fn allotted(self, raw: &[u8], basis: f32, scale: f32, share: impl Fn(f64) -> f32) -> f32 {
        match self {
            Self::Formula(f) => f.eval(
                raw,
                basis,
                |p| scale::pixels(p, scale),
                share,
                |min, a, b| if min { a.min(b) } else { a.max(b) },
            ),
            _ => self.resolve(self.weight().map_or(basis, share), || scale),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct BoxStyle {
    width: Length,
    height: Length,
    padding: [f64; 4],
    spacing: [f64; 2],
}
impl BoxStyle {
    fn axis(self, axis: usize) -> Length {
        [self.width, self.height][axis]
    }
    fn width_from_height(self) -> bool {
        !self.width.definite() && self.height.weight().is_some()
    }
    fn height_from_width(self) -> bool {
        !self.height.definite() && self.width.weight().is_some()
    }
    // Weights belong to the distributing parent, not to this intrinsic box.
    fn without_weights(self) -> Self {
        Self {
            width: self.width.without_weight(),
            height: self.height.without_weight(),
            ..self
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Alignment {
    #[default]
    Start,
    Center,
    End,
}
impl Alignment {
    fn offset(self, slot: f32, extent: f32) -> f32 {
        match self {
            Self::Start => 0.,
            Self::Center => (slot - extent) * 0.5,
            Self::End => slot - extent,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum ImageFit {
    #[default]
    Contain,
    Cover,
    Repeat,
    RepeatX,
    RepeatY,
}
impl ImageFit {
    fn tiled(self) -> bool {
        matches!(self, Self::Repeat | Self::RepeatX | Self::RepeatY)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    // Compose only for geometry. Keep both signed angles for interruption,
    // using native bytes to avoid f64 alignment padding in Attrs.
    turn: [u8; 8],
    layout: [u8; 8],
    zoom: f32,
}
impl Pose {
    fn set_angle(&mut self, angle: f64) -> bool {
        let changed = self.angle() != angle;
        self.turn = angle.to_ne_bytes();
        changed
    }
    fn angle(self) -> f64 {
        f64::from_ne_bytes(self.turn)
    }
    fn layout_angle(self) -> f64 {
        f64::from_ne_bytes(self.layout)
    }
    fn degrees(self) -> f32 {
        let angle = self.angle();
        let paint = if angle.abs() < 360. {
            angle as f32
        } else {
            (angle % 360.) as f32
        };
        let layout = self.layout_angle();
        if layout == 0. {
            paint
        } else {
            (Rotation::snapped(layout) + paint) % 360.
        }
    }
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            turn: [0; 8],
            layout: [0; 8],
            zoom: 1.,
        }
    }
}
// Ownership survives identity samples. Interaction paint is a selected
// constant, not another animation clock.
#[derive(Clone, Copy, Debug, Default)]
struct Transforms(u8);
impl Transforms {
    const LAYOUT_TURN: u8 = 1;
    const PAINT_TURN: u8 = 2;
    const PAINT_ZOOM: u8 = 4;
    const PLANE: u8 = 8;
    const FIXED: u8 = 16;
    const NATURAL_HEIGHT: u8 = 32;
    const REFLOW_TURN: u8 = 64;
    fn basis(pixel: [bool; 2], natural_height: bool) -> Self {
        Self(match pixel {
            [true, true] => Self::FIXED,
            [true, false] if natural_height => Self::NATURAL_HEIGHT,
            _ => 0,
        })
    }
    fn supports_turn(self, axes: u8) -> bool {
        self.has(Self::FIXED) || (self.has(Self::NATURAL_HEIGHT) && axes & 2 == 0)
    }
    fn with_owners(self, layout: bool, turn: bool, zoom: bool) -> Self {
        Self(
            self.0
                | (u8::from(layout) * Self::LAYOUT_TURN)
                | (u8::from(turn) * Self::PAINT_TURN)
                | (u8::from(zoom) * Self::PAINT_ZOOM),
        )
    }
    fn has(self, field: u8) -> bool {
        self.0 & field != 0
    }
    fn plane(self) -> bool {
        self.0 & !(Self::FIXED | Self::NATURAL_HEIGHT) != 0
    }
    fn reserve(&mut self, needed: bool) {
        if needed {
            self.0 |= Self::PLANE;
        }
    }
}
/// Aspect inference and change enrollment distinguish literal dimensions from expressions which
/// happen to fold to the same allocation policy. Omission is bare content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DeclaredAxis {
    #[default]
    Content,
    // Omitted on the El; a regular pixel-width row supplied the effective width.
    SampledAuto,
    Pixel,
    Bound,
    BoundContent,
    Fill,
    FillContent,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PaintDemand {
    Reflow,
    #[default]
    Scalar,
    Alpha,
    Material,
    FontMaterial,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum BoxGoal {
    #[default]
    Fill,
    Content,
    Cross(u8),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum MotionEffect {
    #[default]
    None,
    Alpha,
    LiteralPair(u8),       // finite goal on a pixel axis
    LiteralLoop(u8),       // current pixel charge; never extends a finite deadline
    PaintOnly(bool),       // scalar paint transforms; bool prices the opacity group
    LayoutTransform(bool), // independent regular layout scale (true) or turn
    Material,
    FontMaterial,
    FontMetrics, // sampled strike demand, not a local layout scale
    Enter,
    FillEnter,
    OpeningHeight, // effective pose only, until the content entrance releases
    ChangeWidth,
    ChangeGroup(u8, Option<PaintDemand>),
    ChangePadding,
    PaintSize(u8, PaintDemand), // regular row and independently changing axis
    ChangeHeight,
    ShareWidth,
    ShareHeight,
    RowKeyframes(bool),
    ColumnKeyframes(bool),
    ContentWidth,
    ContentHeight,
    // Private visual sample only; not a change policy or a clock.
    Frozen {
        reveal: bool,
        font_size: bool,
        fixed_metrics: scale::FixedMetrics,
    },
    // Literal main-axis regular track on the allocating Row or Column itself.
    MainPixels,
    ReflowDriver(u8), // has an independent offer; its parent owns the change
    ReflowParent(u8),
    BoxKeys(BoxGoal),  // both dimensions use one regular phase
    NaturalParent(u8), // root linear main axis, measured from its independent literal child
    ViewportWidth,
    ViewportHeight,
}
// Eligibility stored with the immutable single-axis length table.
const RESTART_FILL: u32 = 2;
const PIXEL_TO_FILL: u32 = 3;
const FILL_TURN: u32 = 4;
// A two-key loop may read a definite cross offer or forecast beside a finite
// pixel-to-fill sibling. No other symbolic loop can share a distributing axis.
const LOOP_FORWARD: u32 = 5;
const FILL_TO_PIXEL: u32 = 6;
const PIXEL_TO_WEIGHT: u32 = 7;
const WEIGHTED_PARENT: u32 = 8;
const WEIGHTED_LOOP: u32 = 9;
const CROSS_LOOP: u32 = 10;
impl Attrs {
    fn weighted_parent(&self) -> bool {
        self.motion_effect.viewport_axis().is_some() && self.shape_at[2] == WEIGHTED_PARENT
    }
    fn starts_at_natural(&self) -> bool {
        matches!(self.motion_effect, MotionEffect::NaturalParent(_)) && self.shape_at[3] == 2
    }
    fn reflow_driver(&self) -> Option<usize> {
        match self.motion_effect {
            MotionEffect::ReflowDriver(i) => Some(i as usize),
            MotionEffect::PaintSize(i, PaintDemand::Reflow) => Some(1 - i as usize),
            _ => None,
        }
    }
    fn reflow_change(&self) -> Option<usize> {
        match self.motion_effect {
            MotionEffect::ReflowParent(i) | MotionEffect::PaintSize(i, PaintDemand::Reflow) => {
                Some(i as usize)
            }
            _ => None,
        }
    }
    fn shared_paint_axis(&self) -> Option<usize> {
        if self.reflow_change().is_some() {
            return None;
        }
        let MotionEffect::PaintSize(i, _) = self.motion_effect else {
            return None;
        };
        let i = usize::from(i);
        (matches!(
            self.declared_axes[i],
            DeclaredAxis::Fill | DeclaredAxis::FillContent
        ))
        .then_some(i)
    }
    // Layout qualifies the dimension, not the independent paint clock.
    fn allocation_effect(&self) -> MotionEffect {
        match self.motion_effect {
            MotionEffect::PaintSize(i, _) if self.shared_paint_axis().is_some() => {
                [MotionEffect::ShareWidth, MotionEffect::ShareHeight][i as usize]
            }
            MotionEffect::ReflowParent(i) | MotionEffect::PaintSize(i, _) => {
                [MotionEffect::ChangeWidth, MotionEffect::ChangeHeight][i as usize]
            }
            other => other,
        }
    }
    fn cross_keys(&self) -> bool {
        self.motion_effect.keyframe_axis().is_some() && self.shape_at[2] == CROSS_LOOP
    }
    fn feedback_loop(&self, i: usize) -> bool {
        self.motion_effect.keyframe_axis() == Some(i)
            && matches!(self.shape_at[2], LOOP_FORWARD | WEIGHTED_LOOP)
    }
    fn loop_axis(&self) -> Option<usize> {
        self.motion_effect
            .keyframe_axis()
            .filter(|_| self.shape_at[2] == LOOP_FORWARD)
    }
    fn direct_offer_axis(&self, parent: impl FnOnce() -> Option<Shape>) -> Option<usize> {
        self.motion_effect.viewport_axis().or_else(|| {
            self.loop_axis()
                .filter(|&axis| parent() == Some([Shape::Column, Shape::Row][axis]))
        })
    }
}
const RESET_POOL_LIMIT: usize = 8;
impl MotionEffect {
    fn fixed_metrics(self) -> scale::FixedMetrics {
        match self {
            Self::Frozen { fixed_metrics, .. } => fixed_metrics,
            _ => Default::default(),
        }
    }
    fn samples_font_size(self) -> bool {
        matches!(
            self,
            Self::FontMetrics
                | Self::Frozen {
                    font_size: true,
                    ..
                }
        )
    }
    fn paired_paint(self) -> bool {
        matches!(self, Self::PaintSize(..) | Self::ChangeGroup(_, Some(_)))
    }
    fn material(self) -> bool {
        matches!(
            self,
            Self::Material
                | Self::FontMaterial
                | Self::PaintSize(_, PaintDemand::Material | PaintDemand::FontMaterial)
                | Self::ChangeGroup(_, Some(PaintDemand::Material | PaintDemand::FontMaterial))
        )
    }
    fn font_material(self) -> bool {
        matches!(
            self,
            Self::FontMaterial
                | Self::PaintSize(_, PaintDemand::FontMaterial)
                | Self::ChangeGroup(_, Some(PaintDemand::FontMaterial))
        )
    }
    fn literal_axis(self) -> Option<usize> {
        match self {
            Self::LiteralPair(i) | Self::LiteralLoop(i) => Some(usize::from(i)),
            _ => None,
        }
    }
    fn viewport_axis(self) -> Option<usize> {
        match self {
            Self::ViewportWidth => Some(0),
            Self::ViewportHeight => Some(1),
            _ => None,
        }
    }
    fn length_table(self) -> bool {
        self.keyframe_axis().is_some()
            || self.viewport_axis().is_some()
            || matches!(
                self,
                Self::FillEnter
                    | Self::NaturalParent(_)
                    | Self::BoxKeys(_)
                    | Self::ReflowDriver(_)
                    | Self::PaintSize(_, PaintDemand::Reflow)
            )
    }
    fn moving_main(self) -> bool {
        self == Self::MainPixels || self.viewport_axis().is_some()
    }
    fn natural_key(self) -> bool {
        matches!(self, Self::RowKeyframes(true) | Self::ColumnKeyframes(true))
    }
    fn keyframe_axis(self) -> Option<usize> {
        match self {
            Self::RowKeyframes(_) => Some(0),
            Self::ColumnKeyframes(_) => Some(1),
            _ => None,
        }
    }
    // Axis whose curve needs an offer or an independently measured endpoint.
    fn resolved_axis(self) -> Option<usize> {
        match self {
            Self::ReflowDriver(i) => Some(i as usize),
            Self::ContentWidth
            | Self::ViewportWidth
            | Self::ShareWidth
            | Self::RowKeyframes(_)
            | Self::NaturalParent(0) => Some(0),
            Self::ContentHeight
            | Self::ViewportHeight
            | Self::ShareHeight
            | Self::ColumnKeyframes(_)
            | Self::NaturalParent(1) => Some(1),
            _ => None,
        }
    }
}
// A framed attr block is <=64 MiB. Keep the dormant exit bit alongside the
// sampled policy's wire offset, so static mounts don't pay another attr word.
#[derive(Clone, Copy, Debug, Default)]
struct AnimationDecl(u32);
impl AnimationDecl {
    const EXIT: u32 = 1 << 31;
    const SCALE: u32 = 1 << 27;
    const BORDER: u32 = 1 << 28;
    const WIDE_GAP: u32 = 1 << 29;
    const FOLLOW: u32 = 1 << 30;
    fn follows(self) -> bool {
        self.0 & Self::FOLLOW != 0
    }
    fn sampled(self) -> bool {
        self.offset() != 0
    }
    fn offset(self) -> usize {
        (self.0 & (Self::SCALE - 1)) as usize
    }
    fn set_offset(&mut self, offset: usize) {
        const {
            assert!(wire::MAX_BYTES < AnimationDecl::SCALE as usize);
        }
        debug_assert!(offset > 0 && offset < wire::MAX_BYTES);
        self.0 = (self.0 & Self::EXIT) | offset as u32;
    }
    fn declare_exit(&mut self) {
        self.0 |= Self::EXIT;
    }
    fn has_exit(self) -> bool {
        self.0 & Self::EXIT != 0
    }
}
#[derive(Clone, Debug, Default)]
struct Attrs {
    animation: AnimationDecl,
    motion_effect: MotionEffect,
    states: wire::states::Handle,
    sizing: BoxStyle,
    // Guaranteed floor of a fill width, as a clamp of preferred outer width.
    // Only a wrapped edge reads this. None keeps the automatic minimum.
    line_floor: Option<Bounds<f64>>,
    height_floor: Option<Bounds<f64>>,
    align: [Option<Alignment>; 2],
    space_evenly: bool,
    // The mask belongs to the mount declaration, not to the scalar wire offsets.
    enter_geometry: u32,
    // A change group binds only the raw operands it reads (Field::raw_slot).
    // Group slot zero holds an entrance offset OR intermediate material growth:
    // a regular material table cannot follow a captured entrance.
    shape_at: [u32; 4],
    secondary_policy_at: u32, // exit spec + flags, or the change table for an exit-free paired group
    exit_inks: wire::regular::Materials,

    // Admission also checks operands masked by a tighter bound. This is not a layout input.
    largest_length_px: f64,
    family: Option<Family>,
    weight: Option<text::Weight>,
    italic: Option<bool>,
    text_align: Option<Alignment>,
    font_size: scale::FontSize,
    font_spacing: [Option<f64>; 2],
    layout_scale: Option<scale::Factor>,
    motion_scale_range: [f32; 2],
    // Dormant until the cut. Never widen a concurrent regular clock.
    exit_scale: f32,
    color: Option<u32>,
    background: Option<u32>,
    backdrop: decoration::Bytes,
    backdrop_fit: ImageFit,
    // Color's share of a file/solid crossfade. Zero leaves the file alone.
    backdrop_mix: u8,
    image_src: decoration::Bytes,
    svg_expected: bool,
    svg_color: Option<u32>,
    svg_gradient: decoration::Bytes,
    image_fit: ImageFit,
    declared_axes: [DeclaredAxis; 2],
    pose: Pose, // same signed paint and hit transform for both angle tags
    transforms: Transforms,
    exit_geometry: wire::regular::ExitGeometry,
    rotation: Rotation,
    image_host_clip: bool,
    clip_nearby: bool,
    scroll: scroll::Spec,
    scroll_policy: decoration::Bytes,
    opacity: Option<u8>,
    decor: decoration::Decor,
    font_gradient: decoration::Bytes,
    underline: Option<bool>,
    strike: Option<bool>,
    offset: [f64; 2],
    actions: interaction::Actions,
    autofocus: bool,
    // Relative to the pooled wire block. No retained String or second copy of UTF-8.
    leaf: shapes::LeafRefs,
    glyph_count: u16,
    words: u16,
    multiline: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum MainSpacing {
    Fixed(f64),
    Even,
}
impl MainSpacing {
    // Only the share budget. Intrinsic sizing and wrap breaks use authored gaps.
    fn charge(self) -> f64 {
        match self {
            Self::Fixed(gap) => gap,
            Self::Even => 0.,
        }
    }
}
impl Attrs {
    fn possible_art(&self) -> bool {
        self.has_art() || self.states.art
    }
    fn has_art(&self) -> bool {
        self.image_src.len != 0 || self.backdrop.len != 0
    }
    fn shows_backdrop(&self) -> bool {
        self.backdrop.len != 0 && self.backdrop_mix != 255
    }
    fn possible_backdrop(&self) -> bool {
        self.backdrop.len != 0 || self.states.art
    }
    fn image_sites(&self, shape: Shape) -> usize {
        usize::from(self.image_src.len != 0 || shape == Shape::Video)
            + usize::from(self.possible_backdrop())
    }
    // A block is at most 64 MiB, so every field offset fits below bit 26.
    const GRADIENT_EXIT: u32 = 1 << 26;
    const FILE_EXIT: u32 = 1 << 27;
    const CONTENT_EXIT: u32 = 1 << 29;
    fn gradient_exit(&self) -> bool {
        self.secondary_policy_at & Self::GRADIENT_EXIT != 0
    }
    fn file_exit(&self) -> bool {
        self.secondary_policy_at & Self::FILE_EXIT != 0
    }
    fn content_exit(&self) -> bool {
        self.secondary_policy_at & Self::CONTENT_EXIT != 0
    }
    fn content_enter(&self) -> bool {
        self.enter_geometry & Subtree::ENTER_CONTENT != 0
    }
    fn exit_axes(&self) -> u8 {
        (self.secondary_policy_at >> 30) as u8
    }
    fn reveals_size(&self) -> bool {
        matches!(
            self.motion_effect,
            MotionEffect::Frozen { reveal: true, .. }
        ) || self.changes_size()
    }
    fn change_pixel_axes(&self) -> u8 {
        match self.motion_effect {
            MotionEffect::ChangeWidth => 1,
            MotionEffect::ChangeHeight => 2,
            MotionEffect::ChangeGroup(mask, _) => mask & 3,
            _ => 0,
        }
    }
    fn bounded_pixel_axes(&self, axes: u8) -> bool {
        [self.sizing.width, self.sizing.height]
            .into_iter()
            .enumerate()
            .all(|(i, l)| {
                axes & (1 << i) == 0
                    || self.declared_axes[i] == DeclaredAxis::Pixel
                        && matches!(l,Length::Px(v) if v<=wire::ENTER_OFFSET_LIMIT)
            })
    }
    fn exit_offset(&self) -> usize {
        if self.animation.has_exit() {
            (self.secondary_policy_at & (Self::GRADIENT_EXIT - 1)) as usize
        } else {
            0
        }
    }
    fn set_layout_angle(&mut self, angle: f64) {
        self.pose.layout = angle.to_ne_bytes();
        self.rotation = Rotation::degrees(angle);
    }
    fn posed(&self) -> bool {
        self.pose.zoom != 1. || self.pose.degrees() != 0.
    }
    fn float_side(&self) -> Option<Alignment> {
        self.align[0].filter(|a| *a != Alignment::Center)
    }
    fn clips_media(&self) -> bool {
        self.decor.radius != [0.; 4] || self.decor.border != [0.; 4]
    }
    fn main_spacing(&self, axis: usize) -> MainSpacing {
        let length = [self.sizing.width, self.sizing.height][axis];
        if self.space_evenly && length.definite() {
            MainSpacing::Even
        } else {
            MainSpacing::Fixed(self.sizing.spacing[axis])
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Subtree {
    text_readers: text::ReaderDemand,
    count: usize,
    height: usize,
    direct: usize,
    mounted_constraints: bool,
    reads_anchor_height: bool,
    // Per attachment: the writer must still price a captured enter after an attribute edit.
    mounted_enter: bool,
    enter_geometry: u32,
    mounts: usize,
    escapes: usize,
    child_group_runs: usize,
    group_runs: usize,
    hit: paint::HitTopology,
    draw: paint::DrawTopology,
    stops: interaction::FocusStops,
    // Cache the children's union separately: an attrs-only edit never needs
    // to reopen a kept order to prove its own layout dependencies.
    own: rotation::Dependencies,
    children: rotation::Dependencies,
}
impl Subtree {
    // Low two bits are captured literal pixel axes. A captured sharing entrance
    // instead needs proof of its linear site, even after its declaration is withdrawn.
    const INK_SHIFT: u32 = 10;
    const ENTER_SCALE: u32 = 1 << 16;
    const ENTER_CONTENT: u32 = 1 << 18;
    const ENTER_TURN: u32 = 1 << 17;
    const ENTER_LAYOUT: u32 = Self::ENTER_SCALE | Self::ENTER_TURN;
    const MIXED_FILL: u32 = 1 << 14;
    fn captured_mixed_fill(self) -> Option<usize> {
        Self::mixed_axis(self.enter_geometry)
    }
    fn mixed_axis(mask: u32) -> Option<usize> {
        (0..2).find(|i| mask & (Self::MIXED_FILL << i) != 0)
    }
    const FILL_ENTER: u32 = 1 << 8;
    // Dropping paint from a captured pair must not revoke its dimension handoff.
    const PAIRED_ENTER: u32 = 1 << 9;
    fn captures_fill(&self) -> bool {
        self.fill_enter() || self.captured_mixed_fill().is_some()
    }
    fn fill_enter(&self) -> bool {
        self.enter_geometry & Self::FILL_ENTER != 0
    }
    // If unchanged, even a retired literal entrance can only have released to the original width.
    const UNCHANGED_WIDTH: u32 = 128;
    fn enter_axes(&self) -> u8 {
        self.enter_geometry as u8 & 3
    }
    fn enter_fields(&self) -> u8 {
        self.enter_geometry as u8 & motion::fields::Field::HANDOFF
    }
    fn unchanged_enter_width(&self) -> bool {
        self.enter_geometry & Self::UNCHANGED_WIDTH != 0
    }
}
impl Default for Subtree {
    fn default() -> Self {
        Self {
            text_readers: Default::default(),
            count: 1,
            height: 0,
            direct: 0,
            mounted_constraints: false,
            reads_anchor_height: false,
            mounted_enter: false,
            enter_geometry: 0,
            mounts: 0,
            escapes: 0,
            child_group_runs: 0,
            group_runs: 0,
            hit: Default::default(),
            draw: Default::default(),
            stops: Default::default(),
            own: Default::default(),
            children: Default::default(),
        }
    }
}
impl Subtree {
    fn over(owned: impl Iterator<Item = (Option<Slot>, Self)>) -> Self {
        owned.fold(Self::default(), |s, (slot, c)| s.including(slot, c))
    }
    fn including(mut self, slot: Option<Slot>, c: Self) -> Self {
        let s = &mut self;
        s.hit.child(slot, c.hit);
        s.draw.child(c);
        s.count += c.count;
        s.text_readers.child(c.text_readers);
        s.height = s.height.max(1 + c.height);
        s.mounted_constraints |=
            c.mounted_constraints || (slot.is_some() && c.own.constrained_measure());
        s.mounts += c.mounts + usize::from(slot.is_some());
        s.escapes += c.escapes + usize::from(slot.is_some_and(Slot::escapes));
        s.child_group_runs += c.group_runs;
        s.stops.add_child(c.stops);
        if slot.is_none() {
            s.direct += 1;
            s.children = s.children.union(c.own);
        }
        self
    }
}
#[derive(Debug)]
struct Mount {
    id: u64,
    shape: Shape,
    parent: Option<Key>,
    slot: Option<Slot>,
    // Ownership depth (all edges) and layout rank (mount edges only), both <= MAX_DEPTH.
    depths: Cell<(u64, [u16; 2])>,
    stats: Subtree,
    // Resource inputs of the last accepted declaration, not installed geometry.
    admitted: scale::Inputs,
    index: usize,
    // Some only while this slot is in the detached cache.
    detached: Option<usize>,
    attachment: u64,
    ink_revision: u64,
    change: changes::Change,
    children: OrderSpan<Key>,
}
#[derive(Default)]
struct Elements {
    sample_domain: (f32, bool),
    sliders: HashMap<Key, slider::Mounted>,
    editors: HashMap<Key, editor::Mounted>,
    editor_focus: Option<Attachment>,
    slots: declaration::Mounts,
    ids: HashMap<u64, Key>,
    attrs: declaration::Attributes,
    orders: Orders<Key>,
    bytes: Pool<u8>,
    touched: Vec<Key>,
    images: images::Images,
    media: wire::media::Declarations,
    detached: Vec<Key>,
    free_indices: Vec<usize>,
    live_bytes: usize,
    topology: u64,
}
impl Elements {
    fn accepts_input(&self, Attachment(k, generation): Attachment) -> bool {
        self.slots
            .get(k)
            .is_some_and(|m| !m.private() && m.detached.is_none() && m.attachment == generation)
    }
    fn live(&self, id: u64) -> Option<Key> {
        self.ids
            .get(&id)
            .copied()
            .filter(|&k| self.slots[k].detached.is_none())
    }
    // Read final parent links, not the old depth of a moved kept branch. Only
    // paths read by admission or a scheduled pass get a current memo.
    fn depths(&self, k: Key) -> [u16; 2] {
        let m = &self.slots[k];
        let (epoch, depths) = m.depths.get();
        if epoch == self.topology {
            return depths;
        }
        let depths = m.parent.map_or([0, 0], |p| {
            let [d, rank] = self.depths(p);
            [d + 1, rank + u16::from(m.slot.is_some())]
        });
        m.depths.set((self.topology, depths));
        depths
    }
    fn depth(&self, k: Key) -> usize {
        usize::from(self.depths(k)[0])
    }
    fn attached_count(&self) -> usize {
        self.slots.len() - self.detached.len()
    }
    fn layout_parent(&self, k: Key) -> Option<Key> {
        let m = &self.slots[k];
        m.parent.filter(|_| m.slot.is_none())
    }
    fn parent_shape(&self, k: Key) -> Option<Shape> {
        self.layout_parent(k).map(|p| self.slots[p].shape)
    }
    fn float_side(&self, k: Key) -> Option<Alignment> {
        self.attrs[k].float_side()
    }
    // Floats and atomic inline boxes take the same intrinsic offer. Only
    // floats exclude subsequent lines; only text spans supply fragments.
    fn intrinsic_prose_box(&self, k: Key) -> bool {
        match self.parent_shape(k) {
            Some(Shape::Paragraph) => !self.is_span(k),
            Some(Shape::TextColumn) => self.float_side(k).is_some(),
            _ => false,
        }
    }
    fn is_span(&self, owner: Key) -> bool {
        self.float_side(owner).is_none() && self.span_source(owner).is_some()
    }
    /// Source of the words for a non-floating paragraph child.
    fn span_source(&self, owner: Key) -> Option<Key> {
        match self.slots[owner].shape {
            Shape::Text => Some(owner),
            Shape::El => self
                .children(owner)
                .first()
                .copied()
                .filter(|&c| self.slots[c].shape == Shape::Text),
            _ => None,
        }
    }
    /// Only text continuations bypass ordinary block layout and painting.
    fn inline_host(&self, k: Key) -> Option<Key> {
        let p = self.layout_parent(k)?;
        if self.slots[p].shape == Shape::Paragraph {
            return self.is_span(k).then_some(p);
        }
        (self.slots[k].shape == Shape::Text
            && self.slots[p].shape == Shape::El
            && self.float_side(p).is_none()
            && self.parent_shape(p) == Some(Shape::Paragraph))
        .then(|| self.slots[p].parent.unwrap())
    }
    fn alignment(&self, k: Key, axis: usize) -> Alignment {
        self.attrs[k].align[axis]
            .or_else(|| {
                self.layout_parent(k)
                    .filter(|&p| self.slots[p].shape == Shape::El)
                    .and_then(|p| self.attrs[p].align[axis])
            })
            .unwrap_or_default()
    }
    fn order(&self, k: Key) -> Edges<'_, Key> {
        if let Some(v) = &self.attrs.version {
            v.get(k).expect("declared owner").children.edges()
        } else {
            self.orders.get(self.slots[k].children)
        }
    }
    fn children(&self, k: Key) -> &[Key] {
        self.order(k).children()
    }
    fn nearby(&self, k: Key) -> impl DoubleEndedIterator<Item = (Slot, Key)> + '_ {
        self.order(k).nearby()
    }
    fn owned(&self, k: Key) -> &[Key] {
        self.order(k).keys
    }
    fn raw(&self, key: Key) -> &[u8] {
        if let Some(v) = &self.attrs.version {
            &v.get(key).expect("declared owner").block.raw
        } else {
            self.bytes
                .get(&self.attrs.blocks[self.attrs.local_key(key).unwrap()].raw)
        }
    }
    fn text(&self, key: Key) -> &str {
        std::str::from_utf8(self.attrs[key].leaf.text().get(self.raw(key)))
            .expect("validated UTF-8")
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
impl Rect {
    fn contains(self, x: f32, y: f32) -> bool {
        self.width > 0.
            && self.height > 0.
            && x >= self.x
            && x <= self.x + self.width
            && y >= self.y
            && y <= self.y + self.height
    }
    fn intersection(self, b: Self) -> Option<Self> {
        let (x, y) = (self.x.max(b.x), self.y.max(b.y));
        let (w, h) = (
            (self.x + self.width).min(b.x + b.width) - x,
            (self.y + self.height).min(b.y + b.height) - y,
        );
        (w > 0. && h > 0.).then_some(Self {
            x,
            y,
            width: w,
            height: h,
        })
    }
}
/// Completed retained passes, not estimates of work beneath a clean root.
#[derive(Default)]
pub(crate) struct LayoutWork {
    pub measures: u64,
    pub placements: u64,
    pub reused_measure: bool,
    pub reused_placement: bool,
}
#[derive(Default)]
pub struct Tree {
    hover_epoch: u64,
    workspace: Option<storage::Workspace>,
    elements: Elements,
    root: Option<Key>,
    layers: Layers,
    wire: wire::Scratch,
    input_budget: crate::raster_assets::InputBudget,
    output: paint::Output,
    budget: Budget,
}
impl Tree {
    pub fn with_headroom(percent: u16) -> Self {
        Self {
            budget: Budget(usize::from(percent)),
            ..Self::default()
        }
    }
    pub fn frames(&self) -> impl Iterator<Item = (u64, Rect)> + '_ {
        self.resolve_frames();
        self.elements
            .slots
            .iter()
            .filter(|(_, n)| n.detached.is_none() && !n.private())
            .filter_map(|(k, n)| Some((n.id, self.layers.frames.get(k)?.get())))
    }
    pub(crate) fn layout_entries(&self) -> [usize; 3] {
        [
            self.layers.frames.len(),
            self.layers.runs.len(),
            self.layers.parts.len(),
        ]
    }
    pub(crate) fn refresh(&mut self, width: f32, height: f32, scale: f32) -> Result<(), String> {
        self.layout(width, height, scale)?;
        self.collect_output();
        Ok(())
    }
    pub(crate) fn layout(&mut self, width: f32, height: f32, scale: f32) -> Result<(), String> {
        self.layout_with_work(width, height, scale, None)
    }
    /// Time viewport offers through the last Place pass, not invalidation or paint.
    /// Finish the remaining passes normally so the next layout sees real retained state.
    #[cfg(feature = "layout-timing")]
    pub fn timed_layout(&mut self, width: f32, height: f32) -> Result<std::time::Duration, String> {
        self.layers.layout_time = std::time::Duration::ZERO;
        self.layout(width, height, 1.)?;
        Ok(self.layers.layout_time)
    }
    /// Separate end-to-end control for the native comparison (no sealing or raster).
    #[cfg(feature = "layout-timing")]
    pub fn bench_collect(&mut self, width: f32, height: f32) -> Result<(), String> {
        self.refresh(width, height, 1.)
    }
    pub(crate) fn layout_with_work(
        &mut self,
        width: f32,
        height: f32,
        scale: f32,
        work: Option<&mut LayoutWork>,
    ) -> Result<(), String> {
        if ![width, height, scale].into_iter().all(f32::is_finite)
            || width < 0.
            || height < 0.
            || scale <= 0.
        {
            return Err("invalid layout viewport or scale".into());
        }
        if self.output.fits.has_drafts()
            && (!self.elements.touched.is_empty()
                || self.layers.prepared_scale != scale
                || self.layers.viewport.width != width
                || self.layers.viewport.height != height)
        {
            self.output.cancel_fits(&mut self.elements);
        }
        if self.layers.prepared_scale != scale {
            self.prepare_display(scale)?;
            self.layers.exits.invalidate();
        }
        // A resize can race commit. Natural row bounds must use the active
        // display's strikes, not the metrics admitted by an earlier writer.
        let nested = self.root.is_some_and(|k| {
            self.layers.scale_declarations
                > usize::from(self.elements.attrs.authored(k).layout_scale.is_some())
        });
        self.elements.sample_domain = (scale, nested);
        self.ensure_recording_aperture(height, scale)?;
        self.elements.fit_length_curves([width, height]);
        self.layers
            .invalidate_changes(&mut self.elements, self.root, &mut self.output);
        self.layers.recompute(
            &mut self.elements,
            self.root,
            width,
            height,
            &mut self.output,
            work,
        )?;
        self.layers.bounds.context_dirty = false;
        Ok(())
    }
}
/// Keep the native writer and its accepted version alive between benchmark edits.
/// Publication and installation are deliberately separate from both timers.
#[cfg(feature = "layout-timing")]
pub struct BenchPublisher(Box<Publisher>);

#[cfg(feature = "layout-timing")]
impl BenchPublisher {
    pub fn session() -> (Tree, Self) {
        let writer = Publisher::with_storage(0, Default::default());
        (Tree::for_session(0), Self(Box::new(writer)))
    }

    pub fn apply(&mut self, tree: &mut Tree, wire: &[u8]) -> Result<(), String> {
        self.0
            .apply_with_frame(wire, 1., None, Default::default())?
            .install_with_display(tree, std::time::Instant::now(), |_| None);
        self.0.collected();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::{background_fixture, image_fixture};
#[cfg(all(
    test,
    target_os = "linux",
    feature = "drm",
    any(feature = "opengl", feature = "vulkan")
))]
pub(crate) use tests::{drm_scene, text_phase::check_text_phase};
