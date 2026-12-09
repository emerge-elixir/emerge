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
#[cfg(all(
    target_os = "linux",
    feature = "wayland",
    any(feature = "opengl", feature = "vulkan")
))]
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
    degrees: f32,
    zoom: f32,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            degrees: 0.,
            zoom: 1.,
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
enum MotionEffect {
    #[default]
    None,
    Alpha,
    ScaleTurn, // fixed size, regular layout scale + turn; leaf keeps the original scale path
    CardTurn,  // effective pose of a qualified fixed card with passive labels
    LiteralPair(u8), // finite goal on a pixel axis
    LiteralLoop(u8), // current pixel charge; never extends a finite deadline
    PaintOnly(bool), // scalar paint transforms; bool prices the opacity group
    Material,
    FontMaterial,
    Enter,
    FillEnter,
    ChangeWidth,
    ChangeGroup(u8),
    OpacitySize(u8), // regular opacity alongside an independently changing literal axis
    ChangeHeight,
    ShareWidth,
    ShareHeight,
    RowKeyframes(bool),
    ColumnKeyframes(bool),
    ContentWidth,
    ContentHeight,
    // Private visual sample only; not a change policy or a clock.
    FrozenReveal,
    // Literal main-axis regular track on the allocating Row or Column itself.
    MainPixels,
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
impl Attrs {
    fn starts_at_natural(&self) -> bool {
        matches!(self.motion_effect, MotionEffect::NaturalParent(_)) && self.shape_at[3] == 2
    }
    fn shared_opacity_axis(&self) -> Option<usize> {
        let MotionEffect::OpacitySize(i) = self.motion_effect else {
            return None;
        };
        let i = usize::from(i);
        [self.sizing.width, self.sizing.height][i]
            .weight()
            .map(|_| i)
    }
    // Layout qualifies the dimension, not the independent paint clock.
    fn allocation_effect(&self) -> MotionEffect {
        match self.motion_effect {
            MotionEffect::OpacitySize(i) if self.shared_opacity_axis().is_some() => {
                [MotionEffect::ShareWidth, MotionEffect::ShareHeight][i as usize]
            }
            MotionEffect::OpacitySize(i) => {
                [MotionEffect::ChangeWidth, MotionEffect::ChangeHeight][i as usize]
            }
            other => other,
        }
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
            || matches!(self, Self::FillEnter | Self::NaturalParent(_))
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
    fn content_pass(self) -> Option<layers::Pass> {
        match self {
            Self::ContentWidth | Self::NaturalParent(0) => Some(layers::Pass::Measure),
            Self::ContentHeight | Self::NaturalParent(1) => Some(layers::Pass::Reflow),
            Self::ViewportHeight | Self::ShareHeight | Self::ColumnKeyframes(_) => {
                Some(layers::Pass::Place)
            }
            Self::ViewportWidth | Self::ShareWidth | Self::RowKeyframes(_) => {
                Some(layers::Pass::Flow)
            }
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
        (self.0 & !(Self::EXIT | Self::FOLLOW | Self::WIDE_GAP | Self::BORDER | Self::SCALE))
            as usize
    }
    fn set_offset(&mut self, offset: usize) {
        const {
            assert!(wire::MAX_BYTES < AnimationDecl::SCALE as usize);
        }
        debug_assert!(offset > 0 && offset <= wire::MAX_BYTES);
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
    // Shape-specific metadata. On an El, slot zero packs the exit offset and
    // two literal exit axis bits; a change
    // group uses slots 1..4 for raw paint angle, zoom and alpha targets.
    shape_at: [u32; 4],
    // Admission also checks operands masked by a tighter bound. This is not a layout input.
    largest_length_px: f64,
    family: Option<Family>,
    weight: Option<text::Weight>,
    italic: Option<bool>,
    text_align: Option<Alignment>,
    font_size: Option<f64>,
    font_spacing: [Option<f64>; 2],
    layout_scale: Option<f64>,
    color: Option<u32>,
    background: Option<u32>,
    image_src: decoration::Bytes,
    svg_expected: bool,
    svg_color: Option<u32>,
    svg_gradient: decoration::Bytes,
    image_fit: ImageFit,
    declared_axes: [DeclaredAxis; 2],
    pose: Pose,          // same signed paint and hit transform for both angle tags
    pose_declared: bool, // reserve a scope even at an authored identity endpoint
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
    text: decoration::Bytes,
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
        self.image_src.len != 0
    }
    fn exit_axes(&self) -> u8 {
        (self.shape_at[0] >> 30) as u8
    }
    fn reveals_size(&self) -> bool {
        self.motion_effect == MotionEffect::FrozenReveal || self.changes_size()
    }
    fn change_pixel_axes(&self) -> u8 {
        match self.motion_effect {
            MotionEffect::ChangeWidth => 1,
            MotionEffect::ChangeHeight => 2,
            MotionEffect::ChangeGroup(mask) => mask & 3,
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
    fn exit_captures_change(&self) -> bool {
        use motion::fields::Field;
        let captured = Field::X.bit()
            | Field::Y.bit()
            | Field::Alpha.bit()
            | Field::Width.bit()
            | Field::Height.bit();
        match self.motion_effect {
            MotionEffect::ChangeGroup(mask) => mask & !captured == 0,
            MotionEffect::ChangeWidth | MotionEffect::ChangeHeight => true,
            _ => false,
        }
    }
    fn exit_offset(&self) -> usize {
        (self.shape_at[0] & 0x3fff_ffff) as usize
    }
    fn posed(&self) -> bool {
        self.pose != Pose::default()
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
    count: usize,
    height: usize,
    direct: usize,
    mounted_constraints: bool,
    reads_anchor_height: bool,
    // Per attachment: the writer must still price a captured enter after an attribute edit.
    mounted_enter: bool,
    enter_geometry: u8,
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
    // instead needs proof of its Row site, even after its declaration is withdrawn.
    const FILL_ENTER: u8 = 8;
    fn fill_enter(&self) -> bool {
        self.enter_geometry & Self::FILL_ENTER != 0
    }
    // If unchanged, even a retired literal entrance can only have released to the original width.
    const UNCHANGED_WIDTH: u8 = 4;
    fn enter_axes(&self) -> u8 {
        self.enter_geometry & 3
    }
    fn unchanged_enter_width(&self) -> bool {
        self.enter_geometry & Self::UNCHANGED_WIDTH != 0
    }
}
impl Default for Subtree {
    fn default() -> Self {
        Self {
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
        owned.fold(Self::default(), |mut s, (slot, c)| {
            s.hit.child(slot, c.hit);
            s.draw.child(c);
            s.count += c.count;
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
            s
        })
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
    fn is_prose_float(&self, k: Key) -> bool {
        self.parent_shape(k).is_some_and(Shape::has_prose_sites) && self.float_side(k).is_some()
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
    /// The paragraph owns a direct non-float and, for an El, its text source.
    fn inline_host(&self, k: Key) -> Option<Key> {
        let p = self.layout_parent(k)?;
        if self.slots[p].shape == Shape::Paragraph {
            return self.float_side(k).is_none().then_some(p);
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
        std::str::from_utf8(self.attrs[key].text.get(self.raw(key))).expect("validated UTF-8")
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
#[derive(Default)]
pub struct Tree {
    hover_epoch: u64,
    workspace: Option<std::sync::Arc<std::sync::Mutex<storage::Grant>>>,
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
        self.elements
            .slots
            .iter()
            .filter(|(_, n)| n.detached.is_none() && !n.private())
            .filter_map(|(k, n)| Some((n.id, *self.layers.frames.get(k)?)))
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
        self.ensure_recording_aperture(height, scale)?;
        self.layers
            .invalidate_changes(&mut self.elements, self.root, &mut self.output);
        self.layers.recompute(
            &mut self.elements,
            self.root,
            width,
            height,
            &mut self.output,
        );
        self.layers.bounds.context_dirty = false;
        Ok(())
    }
}
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::image_fixture;
