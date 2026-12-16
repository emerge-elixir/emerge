//! Layout reserves the AABB of the unrotated border box. The coefficients
//! apply to lengths only; paint uses the signed angle about the same center.
use super::*;
mod operands;
use operands::Operands;

// A first-key snapshot can qualify a parent's reflow declaration, but
// unlike a running curve it does not require that parent to own a clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Driver {
    #[default]
    None,
    Snapshot,
    Live,
}

/// Declaration-only facts on the edge. A natural paragraph height needs its
/// local width first; that width need not depend on its parent's split.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Dependencies {
    driver: Driver,
    weighted: bool,
    weighted_loop: bool,
    pub projected_pair: bool,
    boxes: u8,
    pub height_reader: bool,
    row_widths: u8,
    pub reflows_height: bool,
    // These depend on this node's *incoming* height. A fixed-height wrapper
    // cuts the path, unlike `height_reader` which also marks interior work.
    column: u8, // projected offer, changing height share and incompatible peer
    pub fit_after_share: bool,
    // Ordinary-edge facts. Saturate passive participation at two; admission never
    // needs to rescan a closed order to decide if a moving pool is bounded.
    pool: u8,
    roles: u8, // four direct leaf classes on each linear axis
    operands: Operands,
    edge: u8, // late nonfill and ordinary finite literal width/height peers
    cell: u8, // constraint path, fixed inner leaf and non-natural-fill edges
}
impl Dependencies {
    pub fn drives_reflow(self, parent: &Attrs) -> bool {
        match self.driver {
            Driver::None => false,
            Driver::Live => true,
            Driver::Snapshot => {
                matches!(parent.motion_effect, MotionEffect::ReflowParent(_))
                    || parent.motion_effect == MotionEffect::ContentWidth
                        && !self.operands.measures_at_height()
            }
        }
    }
    pub fn width_sensitive_fit(self) -> bool {
        self.operands.width_sensitive()
    }
    pub fn constrained_measure(self) -> bool {
        self.cell & 1 != 0
    }
    fn fixed_leaf(self) -> bool {
        self.cell & 2 != 0
    }
    pub fn width_sensitive_slot(self) -> bool {
        self.cell & 128 != 0
    }
    fn roles(self, i: usize) -> u8 {
        (self.roles >> (4 * i)) & 15
    }
    pub(super) fn upward(self, i: usize) -> bool {
        self.roles(i) == 3
    }
    pub(super) fn passive_fills(self, axis: u8) -> bool {
        self.cell & (4 << axis) == 0
    }
    pub fn late_nonfill(self) -> bool {
        self.edge & 1 != 0
    }
    const PIXEL_GOAL: u8 = 8;
    const TWO_PIXEL_GOALS: u8 = 16;
    pub fn returning_pair(self, axis: usize) -> bool {
        self.multiple(axis) && self.edge & Self::PIXEL_GOAL != 0
    }
    pub fn literal_pair(self, axis: usize) -> bool {
        self.edge & (2 << axis) != 0
    }
    // Marks the direct edges that can participate in a feedback pool.
    const LOOP_LEAF: u8 = 32;
    pub(super) fn has_loop_leaf(self) -> bool {
        self.edge & Self::LOOP_LEAF != 0
    }
    const FORWARD_LEAF: u8 = 64;
    const OPACITY_SHARE: u8 = 128;
    const MULTIPLE_LOOPS: u8 = 32; // cell: more than one direct loop edge
    pub fn feedback(self, axis: usize) -> bool {
        self.multiple(axis)
            && self.edge & (Self::LOOP_LEAF | Self::FORWARD_LEAF)
                == (Self::LOOP_LEAF | Self::FORWARD_LEAF)
    }
    const PACKED_SHARE: u8 = 1; // Column share read while deriving content width
    const PASSIVE: u8 = 2;
    const MANY_PASSIVE: u8 = 4;
    const NONEMPTY: u8 = 8;
    const COMPLEX_CELL: u8 = 16;
    const FILL_ENTER: u8 = 64;
    const RESTART: u8 = 32;
    const TURN: u8 = 128; // pool: three-key px / fill / px
    const FORWARD: u8 = 8; // column byte: once-only px / fill companion (either axis)
    pub fn adjacent_pool(self, axis: usize) -> bool {
        self.multiple(axis) && self.pool & Self::TURN != 0
    }

    pub fn restart_pool(self, axis: usize) -> bool {
        self.multiple(axis) && self.pool & Self::RESTART != 0
    }
    fn packed_share(self) -> bool {
        self.pool & Self::PACKED_SHARE != 0
    }
    const PROJECTS: u8 = 1;
    const CHANGE_HEIGHT: u8 = 2;
    const HEIGHT_PEER: u8 = 4;
    fn projects_offer(self) -> bool {
        self.column & Self::PROJECTS != 0
    }
    pub fn regular_height(self) -> bool {
        self.column & Self::REGULAR != 0
    }
    pub fn changes_height(self) -> bool {
        self.column & Self::CHANGE_HEIGHT != 0
    }
    const REGULAR: u8 = 16;
    const MULTIPLE: u8 = 32;
    const SOLO: u8 = 128;
    pub fn multiple(self, axis: usize) -> bool {
        [self.row_widths, self.column][axis] & Self::MULTIPLE != 0
    }
    fn competing(self, axis: usize) -> bool {
        let flags = [self.row_widths, self.column][axis];
        flags & Self::CHANGE_PX != 0 || self.multiple(axis) && flags & Self::SOLO != 0
    }
    const CHANGE_PX: u8 = 64;
    pub fn regular_width(self) -> bool {
        self.row_widths & Self::REGULAR != 0
    }
    const FILL: u8 = 1;
    const CHANGE_FILL: u8 = 2;
    const DYNAMIC_PEER: u8 = 4;
    const INVALID_WRAP_PEER: u8 = 8; // direct child has no independent wrap endpoint
    pub fn changes_fill(self) -> bool {
        self.row_widths & Self::CHANGE_FILL != 0
    }

    pub fn union(self, child: Self) -> Self {
        Self {
            driver: self.driver.max(child.driver),
            weighted: self.weighted || child.weighted,
            projected_pair: self.projected_pair || child.projected_pair,
            weighted_loop: self.weighted_loop || child.weighted_loop,
            boxes: self.boxes.saturating_add(child.boxes),
            height_reader: self.height_reader || child.height_reader,
            row_widths: self.row_widths
                | child.row_widths
                | if self.regular_width() && child.regular_width() {
                    Self::MULTIPLE
                } else {
                    0
                },
            reflows_height: self.reflows_height || child.reflows_height,
            column: self.column
                | child.column
                | if self.regular_height() && child.regular_height() {
                    Self::MULTIPLE
                } else {
                    0
                },
            fit_after_share: self.fit_after_share || child.fit_after_share,
            pool: self.pool
                | child.pool
                | (u8::from(self.pool & child.pool & Self::PASSIVE != 0) * Self::MANY_PASSIVE),
            roles: self.roles | child.roles,
            operands: self.operands.union(child.operands),
            edge: self.edge
                | child.edge
                | if self.edge & child.edge & Self::PIXEL_GOAL != 0 {
                    Self::TWO_PIXEL_GOALS
                } else {
                    0
                },
            cell: self.cell
                | child.cell
                | (u8::from(self.edge & child.edge & Self::LOOP_LEAF != 0) * Self::MULTIPLE_LOOPS),
        }
    }
}
impl Subtree {
    // One direct, explicitly sized child with no clock of its own or a
    // px-to-fill loop. No other branch can affect this natural endpoint.
    pub fn unary_natural(&self, axis: usize) -> bool {
        self.direct == 1
            && self.mounts == 0
            && self.children.cell & 16 == 0
            && matches!(self.children.roles(axis), 1 | 4)
    }
    pub fn mixed_wrap(&self) -> bool {
        self.children.regular_width() && self.children.multiple(0) && self.children.has_loop_leaf()
    }
    pub fn single_forecast_line(&self, a: &Attrs) -> bool {
        self.direct <= 33 && a.sizing.spacing[0] == 0. && self.children.roles(0) == 9
    }
    pub fn loop_pair(&self, axis: usize) -> bool {
        self.direct == 3
            && self.mounts == 0
            && self.children.roles(axis) == 9
            && self.children.cell & (16 | Dependencies::MULTIPLE_LOOPS)
                == Dependencies::MULTIPLE_LOOPS
    }
    pub fn finite_pool(&self, axis: usize) -> bool {
        (3..=33).contains(&self.direct)
            && self.mounts == 0
            && matches!(self.children.roles(axis), 9 | 13)
            && self.children.cell & (16 | Dependencies::MULTIPLE_LOOPS) == 0
    }
    pub fn loop_children(&self, axis: usize) -> bool {
        (2..=32).contains(&self.direct)
            && self.mounts == 0
            && self.children.cell & 16 == 0
            && self.children.roles(axis) == 1
    }
    fn accepts_enter_successor(&mut self, a: &Attrs) -> bool {
        if !a.animation.sampled()
            || a.motion_effect == MotionEffect::Enter
            || a.mixed_fill_axis().is_some()
            || self
                .captured_mixed_fill()
                .is_some_and(|i| a.size_alpha_change(i))
            || self.fill_enter() && (a.has_fill_enter() || a.allows_deferred_width())
        {
            return true;
        }
        let Some(fields) = a.deferred_fields() else {
            return a.animation.follows();
        };
        if !a.covers_change(self.enter_fields(), fields) {
            return false;
        }
        if a.animation.follows() {
            // Withdrawing regular paint cannot revoke this mount's accepted size handoff.
            self.enter_geometry |= Self::PAIRED_ENTER;
            return true;
        }
        self.enter_geometry & Self::PAIRED_ENTER != 0 && !a.animation.has_exit()
            || self.mounts == 0 && self.children.pool & Dependencies::NONEMPTY == 0
    }
    pub fn with_layout(mut self, shape: Shape, a: &Attrs) -> Result<Self, String> {
        if self.enter_geometry & Self::ENTER_CONTENT != 0
            && (a.sizing.height != Length::Content
                || a.sizing.width != Length::Fill
                || a.rotation != Rotation::default()
                || a.layout_scale.is_some()
                || a.states.any()
                || a.animation.sampled() && !a.content_enter())
        {
            return Err(
                "a captured content entrance requires a plain fill-width, content-height Column"
                    .into(),
            );
        }
        let fill_enter = self.fill_enter() || a.has_fill_enter();
        let fade = self.captured_mixed_fill().or(a.mixed_fill_axis());
        let scaled = (self.enter_geometry | a.enter_geometry) & Self::ENTER_SCALE != 0;
        let paint = scaled
            && matches!(a.motion_effect, MotionEffect::PaintOnly(_))
            && a.animation.follows();
        if let Some(i) = fade
            && (self.mounts != 0
                || self.children.pool & Dependencies::NONEMPTY != 0
                || !matches!(a.sizing.axis(i), Length::Fill | Length::Px(_))
                || a.mixed_fill_axis().is_some_and(|axis| axis != i)
                || scaled
                    && (a.sizing.axis(i) != Length::Fill
                        || !a.bounded_pixel_axes(1 << (1 - i))
                        || a.changes())
                || a.animation.sampled()
                    && a.mixed_fill_axis().is_none()
                    && !a.size_alpha_change(i)
                    && !paint
                || a.states.any()
                || a.animation.has_exit()
                || a.rotation != Rotation::default()
                || a.layout_scale.is_some()
                || a.scroll.port())
        {
            return Err("a captured fill/opacity handoff requires an independent fill cell on the same axis".into());
        }
        if fill_enter
            && (self.mounts != 0
                || self.children.pool & Dependencies::NONEMPTY != 0
                || a.exit_axes() != 0
                || a.animation.sampled() && !a.has_fill_enter() && !a.allows_deferred_width()
                || a.states.any()
                || a.scroll.port()
                || a.rotation != Rotation::default()
                || a.layout_scale.is_some()
                || !(a.sizing.width == Length::Fill
                    || matches!(a.sizing.width,Length::Px(v) if v<=wire::CHANGE_WIDTH_LIMIT)))
        {
            return Err(
                "fill entrance requires an independent El leaf and no competing animation".into(),
            );
        }
        let captured = self.enter_fields();
        let layout = self.enter_geometry & Self::ENTER_LAYOUT;
        let opposite = match a.motion_effect {
            MotionEffect::LayoutTransform(true) => captured == motion::fields::Field::Zoom.bit(),
            MotionEffect::LayoutTransform(false) => captured == motion::fields::Field::Turn.bit(),
            _ => false,
        };
        if matches!(a.motion_effect, MotionEffect::LayoutTransform(_))
            && self.mounted_enter
            && !opposite
        {
            return Err("a layout successor requires the matching paint entrance".into());
        }
        if layout != 0
            && fade.is_none()
            && (self.mounts != 0
                || self.children.pool & Dependencies::NONEMPTY != 0
                || !a.bounded_pixel_axes(3)
                || a.states.any()
                || a.animation.has_exit()
                || a.scroll.port()
                || a.layout_scale.is_some()
                || a.rotation != Rotation::default()
                || (a.animation.sampled()
                    && !matches!(
                        a.motion_effect,
                        MotionEffect::Enter | MotionEffect::PaintOnly(_)
                    )))
        {
            return Err("captured layout transform requires an independent pixel El".into());
        }

        if self.mounted_enter
            && (a.states.any()
                && (!shape.paints_box() || a.animation.has_exit() || !a.states.lifecycle_ink)
                || !opposite
                    && captured & motion::fields::Field::Turn.bit() != 0
                    && a.rotation != Rotation::default()
                || !opposite
                    && captured & motion::fields::Field::Zoom.bit() != 0
                    && a.layout_scale.is_some()
                || !self.accepts_enter_successor(a))
        {
            return Err("combining a captured enter with regular/change animation or interaction overrides is unsupported".into());
        }
        if self.enter_axes() != 0
            && (a.rotation != Rotation::default()
                || a.animation.has_exit() && !a.bounded_pixel_axes(self.enter_axes())
                || a.scroll.port()
                || (0..2).any(|i| {
                    self.enter_axes() & (1 << i) != 0 && a.declared_axes[i] != DeclaredAxis::Pixel
                }))
        {
            return Err("captured pixel entrance needs independent pixel axes".into());
        }
        self.text_readers.owner(
            shape.uses_glyphs(),
            a.animation.0 & AnimationDecl::SCALE != 0 || a.motion_effect.samples_font_size(),
        );
        self.hit.owner(shape, a, self.mounted_enter);
        self.draw.owner(shape, a, self.mounted_enter);
        self.stops
            .set_own(a.actions.focusable() || a.actions.has(interaction::Actions::VIRTUAL));
        self.group_runs = self.child_group_runs
            + if self.mounted_enter || a.priced_group() {
                self.escapes
            } else {
                0
            };
        let kids = self.children;
        if shape == Shape::Row
            && a.motion_effect == MotionEffect::ContentWidth
            && !kids.drives_reflow(a)
            && !kids.operands.measures_at_height()
        {
            return Err("content width Row requires independent measured children".into());
        }
        if shape == Shape::Column
            && a.motion_effect == MotionEffect::ContentHeight
            && !kids.operands.fits()
        {
            return Err(
                "content height Column requires children fitted at an independent width".into(),
            );
        }
        if kids.weighted_loop
            && (kids.multiple(0)
                || kids.multiple(1)
                || matches!(a.motion_effect, MotionEffect::NaturalParent(_)))
            && !(matches!(shape, Shape::Row | Shape::Column)
                && self.loop_pair(usize::from(shape == Shape::Column)))
        {
            return Err(
                "a shared weighted loop requires a second looping peer and one finite owner".into(),
            );
        }
        let upward = matches!(a.motion_effect,MotionEffect::NaturalParent(i) if a.shape_at[3]==1 && (kids.upward(i as usize) || self.loop_children(i as usize) || self.unary_natural(i as usize) && kids.roles(i as usize)==1));
        if let MotionEffect::NaturalParent(axis) = a.motion_effect
            && (self.mounts != 0
                || !(a.shape_at[3] == 1
                    && !a.space_evenly
                    && a.sizing.spacing == [0.; 2]
                    && (self.unary_natural(usize::from(axis))
                        || self.loop_children(usize::from(axis)))
                    || self.direct == 1
                        && a.shape_at[3] == 1
                        && kids.literal_pair(usize::from(axis))
                        && kids.has_loop_leaf()
                    || self.direct == 2
                        && !a.space_evenly
                        && a.sizing.spacing == [0.; 2]
                        && (kids.passive_fills(axis)
                            || upward
                            || a.shape_at[3] == 1 && kids.roles(axis as usize) == 6)))
        {
            return Err("content parent requires one ordinary looping pixel leaf, two independent fill cells or a qualified direct loop pool".into());
        }
        if kids.edge & Dependencies::OPACITY_SHARE != 0 && self.direct > RESET_POOL_LIMIT {
            return Err("disjoint fill change supports at most eight allocation peers".into());
        }
        if a.motion_effect.viewport_axis().is_some()
            && (self.mounts != 0
                || kids.pool & Dependencies::COMPLEX_CELL != 0
                || kids.height_reader)
        {
            return Err("viewport length keys require independent ordinary El leaves".into());
        }
        if a.motion_effect.moving_main()
            && (kids.regular_width() || kids.regular_height())
            && kids.pool & Dependencies::MANY_PASSIVE != 0
        {
            return Err("moving regular length pool supports at most one passive peer".into());
        }
        if (kids.restart_pool(0) || kids.restart_pool(1))
            && (self.direct > RESET_POOL_LIMIT || a.animation.sampled())
        {
            return Err("repeating fill starts require a stationary pool with at most eight direct children".into());
        }
        let b = a.sizing;
        let pair_length = [b.width, b.height][usize::from(shape == Shape::Column)];
        let stationary = !a.animation.sampled()
            && !a.states.any()
            && !a.scroll.port()
            && a.rotation == Rotation::default()
            && a.layout_scale.is_none();
        let fixed_cells = self.mounts == 0
            && kids.roles(1) == 4
            && (shape == Shape::Slider || kids.roles(0) == 4);
        let driver = match a.reflow_driver() {
            Some(_) if a.animation.sampled() => Driver::Live,
            Some(_) if fixed_cells => Driver::Snapshot,
            _ => Driver::None,
        };
        if !fixed_cells
            && (driver == Driver::Live || a.reflow_change().is_some() && shape != Shape::Row)
        {
            return Err("a reflow change requires fixed pixel cells".into());
        }
        if kids.driver == Driver::Live && (shape != Shape::Row || self.direct != 1) {
            return Err("a reflow change needs an independent pixel Row".into());
        }

        if kids.weighted {
            let i = usize::from(shape == Shape::Column);
            if !stationary
                || !matches!(shape, Shape::Row | Shape::Column)
                || !matches!(b.axis(i),Length::Px(v) if v<=wire::CHANGE_WIDTH_LIMIT)
                || self.direct != 2
                || kids.roles(i) != 10
                || self.mounts != 0
                || a.space_evenly
            {
                return Err(
                    "a weighted linear parent requires a fixed outer lane and one passive fill"
                        .into(),
                );
            }
        }
        let paired = matches!(a.motion_effect, MotionEffect::BoxKeys(_));

        if paired
            && shape == Shape::El
            && (self.mounted_enter || self.mounts != 0 || kids.pool & Dependencies::NONEMPTY != 0)
        {
            return Err("paired dimension keys require a leaf El".into());
        }
        if kids.boxes != 0 || paired && shape != Shape::El {
            let axis = usize::from(shape == Shape::Column);
            if !matches!(shape, Shape::Row | Shape::Column)
                || !(paired
                    || stationary
                        && [b.width, b.height]
                            .iter()
                            .all(|l| matches!(l,Length::Px(v) if *v<=wire::CHANGE_WIDTH_LIMIT)))
                || kids.boxes != 1
                || !matches!(
                    (self.direct, kids.roles(axis), kids.roles(1 - axis)),
                    (1, 8, 8) | (2, 10, 10)
                )
                || self.mounts != 0
                || a.space_evenly
                || a.main_spacing(axis).charge() != 0.
            {
                return Err("paired dimensions require one moving cell and at most one passive fill in an independent Row or Column".into());
            }
        }
        let i = usize::from(shape == Shape::Column);
        let projected_pair = (kids.projected_pair || a.motion_effect == MotionEffect::MainPixels)
            && self.direct == 2
            && self.mounts == 0
            && kids.roles(i) == 9
            && kids.feedback(i)
            && matches!(shape, Shape::Row | Shape::Column)
            && (stationary || a.motion_effect == MotionEffect::MainPixels)
            && !a.space_evenly
            && matches!(pair_length,Length::Px(v) if v<=wire::CHANGE_WIDTH_LIMIT);
        if kids.projected_pair && !projected_pair {
            return Err(
                "projected feedback requires a finite and looping pair in a pixel lane".into(),
            );
        }
        let plain_pair = self.direct == 2 && stationary;

        let multi_forward = stationary
            && (self.finite_pool(usize::from(shape == Shape::Column))
                || self.loop_pair(usize::from(shape == Shape::Column)))
            && matches!(shape, Shape::Row | Shape::Column)
            && !a.space_evenly;
        let fixed_pair =
            plain_pair && matches!(pair_length,Length::Px(v) if v<=wire::CHANGE_WIDTH_LIMIT);
        // A fill pair still requires an independent offer at this site. Inputs
        // propagates no such offer along an ordinary distributing axis.
        let wrap_forecast = shape == Shape::WrappedRow
            && stationary
            && !a.space_evenly
            && self.mounts == 0
            && self.mixed_wrap()
            && kids.row_widths & Dependencies::INVALID_WRAP_PEER == 0
            && kids.cell & Dependencies::MULTIPLE_LOOPS == 0;
        let forecast_pair = (projected_pair
            || wrap_forecast
            || matches!(shape, Shape::Row | Shape::Column) && (plain_pair || multi_forward))
            && (matches!(pair_length,Length::Px(v) if v<=wire::CHANGE_WIDTH_LIMIT)
                || pair_length == Length::Fill);
        if kids.cell & 16 != 0
            && shape != Shape::Slider
            && !upward
            && !(fixed_pair
                && matches!(shape, Shape::Row | Shape::Column)
                && kids.upward(usize::from(shape == Shape::Column)))
        {
            return Err(
                "an omitted loop dimension requires a qualified natural or fixed pair".into(),
            );
        }
        let forward_pair = fixed_pair && kids.column & Dependencies::FORWARD != 0;
        if (kids.returning_pair(0) || kids.returning_pair(1))
            && !(forward_pair || fixed_pair && kids.edge & Dependencies::TWO_PIXEL_GOALS != 0)
        {
            return Err(
                "fill-to-pixel pairs require a stationary pixel pool with two finite partners"
                    .into(),
            );
        }
        if (kids.adjacent_pool(0) || kids.adjacent_pool(1)) && !forward_pair {
            return Err("adjacent length keys require a fixed linear pair with one once-only pixel-to-fill peer".into());
        }
        if kids.pool & Dependencies::FILL_ENTER != 0
            && (kids.multiple(0) || kids.multiple(1) || kids.edge & Dependencies::PIXEL_GOAL != 0)
        {
            if !forward_pair
                || kids.edge & Dependencies::FORWARD_LEAF == 0
                || !kids.multiple(usize::from(shape == Shape::Column))
            {
                return Err(
                    "a fill/opacity handoff requires a fixed pair with one pixel-to-fill sibling"
                        .into(),
                );
            }
        } else if kids.pool & Dependencies::FILL_ENTER != 0
            && (shape != Shape::Row
                || !matches!(b.width,Length::Px(v) if v<=wire::CHANGE_WIDTH_LIMIT)
                || self.direct > 8
                || a.animation.sampled()
                || a.states.any()
                || a.rotation != Rotation::default()
                || a.layout_scale.is_some()
                || a.scroll.port())
        {
            return Err(
                "fill entrance requires a stationary pixel Row with at most eight participants"
                    .into(),
            );
        }
        for (axis, pool, change) in [
            (
                0,
                kids.regular_width() && shape == Shape::Row,
                kids.changes_fill(),
            ),
            (
                1,
                kids.regular_height() && shape == Shape::Column,
                kids.changes_height(),
            ),
        ] {
            if kids.literal_pair(axis) && (change || pool) && (change || !forward_pair) {
                return Err("finite literal peer requires a stationary pixel pool and one pixel-to-fill sibling".into());
            }
        }
        let height_pool = !projected_pair && kids.regular_height() && shape != Shape::Row;
        if height_pool
            && (kids.changes_height()
                || kids.competing(1) && !upward && !(forecast_pair && kids.feedback(1)))
        {
            return Err("regular fill height requires passive allocation peers".into());
        }
        if !upward
            && (kids.changes_height() || height_pool)
            && (shape != Shape::Column
                || kids.height_reader
                || kids.column & Dependencies::HEIGHT_PEER != 0
                || !(matches!(b.height,Length::Px(v) if v<=wire::CHANGE_WIDTH_LIMIT)
                    || (kids.regular_height() || stationary) && b.height == Length::Fill)
                || a.animation.sampled()
                    && !(kids.regular_height() && a.motion_effect.moving_main()))
        {
            return Err("fill-height change requires a fixed-height or viewport-root fill Column with independent pixel or fill peers".into());
        }
        // Cross-width loops in a Column do not share a split or a deadline.
        // Each candidate is checked at its incoming site in batch + domains.
        let width_pool = !projected_pair
            && kids.regular_width()
            && !matches!(shape, Shape::Column | Shape::Slider);
        if width_pool
            && (kids.changes_fill()
                || kids.competing(0)
                    && !upward
                    && !(forecast_pair && (kids.feedback(0) || wrap_forecast)))
        {
            return Err("regular fill width requires passive allocation peers".into());
        }
        // Active cells have zero minima. Passive minima and charges must
        // be available before ordinary line assignment.
        let wrapped_forward = shape == Shape::WrappedRow
            && stationary
            && !a.space_evenly
            && (matches!(b.width,Length::Px(v) if v <= wire::CHANGE_WIDTH_LIMIT)
                || b.width == Length::Fill)
            && kids.row_widths & Dependencies::INVALID_WRAP_PEER == 0
            && self.mounts == 0;
        if !upward
            && !wrapped_forward
            && (kids.changes_fill() || width_pool)
            && (shape != Shape::Row
                || kids.row_widths & Dependencies::DYNAMIC_PEER != 0
                || !(matches!(b.width,Length::Px(v) if v <= wire::CHANGE_WIDTH_LIMIT)
                    || (kids.regular_width() || stationary) && b.width == Length::Fill)
                || a.animation.sampled()
                    && !(kids.regular_width() && a.motion_effect.moving_main()))
        {
            return Err(
                "fill-width change requires a fixed-width or viewport-root fill Row with unrotated pixel or fill peers"
                    .into(),
            );
        }
        let local_reflows = !matches!(b.height, Length::Px(_))
            && match shape {
                Shape::Multiline
                | Shape::WrappedRow
                | Shape::WrappedColumn
                | Shape::Paragraph
                | Shape::TextColumn => true,
                Shape::Slider | Shape::El | Shape::Row | Shape::Column => kids.reflows_height,
                Shape::Image => b.height_from_width(),
                Shape::Video | Shape::TextInput | Shape::Text | Shape::Empty => false,
            };
        // A private branch is admitted once. An upright first frame can
        // need a wrapped or parent-offered height to split a Row later.
        let mixes = a.rotation.mixes_axes() || a.transforms.has(Transforms::REFLOW_TURN);
        let projects_height = shape.projects_height_when(&b, mixes);
        let late_turn = mixes && local_reflows && !b.height.independent_fill();
        let pack = shape.measures_packed_width(b.width) && b.height.limits_column_height();
        // Multiple cards can change columns. One card can change packed width
        // only if it projects its incoming share, not merely because something
        // inside it reads a height (e.g. an inline turn inside a paragraph).
        let variable = |l: Length| l.natural_bounds().floor != l.natural_bounds().cap;
        let packed_share = b.height.weight().is_some()
            && variable(b.height)
            && (!b.width.definite() || b.width.reads_fill_content())
            && ((pack && (self.direct > 1 || kids.projects_offer()))
                || ((shape.passes_cross_height() || shape == Shape::Column)
                    && kids.packed_share()));
        let auto_fill = matches!(shape, Shape::Column | Shape::TextColumn)
            && b.width == Length::Auto
            && kids.row_widths & Dependencies::FILL != 0;
        let reads_width =
            b.width.weight().is_some() || (shape.wrap_width() && !b.width.definite()) || auto_fill;
        if shape == Shape::Column
            && (!b.width.definite() || b.width.reads_fill_content())
            && b.height.definite()
            && kids.packed_share()
            && kids.width_sensitive_slot()
        {
            return Err("WrappedColumn packed width is needed before its height is assigned; a Column share depends on that same width".into());
        }
        let constrained_measure = kids.constrained_measure()
            || (shape.allots_width() && kids.late_nonfill())
            || pack
            || (kids.height_reader && (shape == Shape::Column || shape.passes_cross_height()));
        // Needing a width to measure a height is not the same as needing
        // *this offer*. A filling El over a fixed-width paragraph is an
        // independent height slot. A WrappedRow can also read width through
        // membership, without a single width-sensitive child.
        let slot_reads_width = match shape {
            Shape::Multiline => true,
            Shape::Paragraph | Shape::TextColumn => self.direct != 0,
            Shape::WrappedRow => self.direct > 1 || kids.width_sensitive_fit(),
            Shape::Slider => kids.reflows_height, // either rail may reflow at its imposed width
            Shape::El | Shape::Row | Shape::WrappedColumn => kids.width_sensitive_fit(),
            Shape::Column => kids.width_sensitive_slot(),
            Shape::Image => b.height_from_width(),
            Shape::Video | Shape::TextInput | Shape::Empty | Shape::Text => false,
        };
        let width_sensitive_fit = reads_width
            && variable(b.width)
            && ((!matches!(b.height, Length::Px(_)) && slot_reads_width) || mixes);
        let share = b.height.weight().is_some() && variable(b.height);
        let passes_height = shape.passes_cross_height() || shape.allots_height();
        let projects_offer = share
            && (projects_height
                || packed_share
                || (passes_height && !matches!(b.width, Length::Px(_)) && kids.projects_offer()));
        // E.g. the Image consumes some of a Row's width; its filling prose
        // peer cannot be measured before the height that sizes that Image.
        let fit_after_share = share
            && passes_height
            && (kids.fit_after_share
                || (kids.projects_offer()
                    && slot_reads_width
                    && (shape.allots_width() || !matches!(b.width, Length::Px(_)))));
        let leaf = !self.mounted_enter
            && self.mounts == 0
            && kids.pool & Dependencies::NONEMPTY == 0
            && a.exit_axes() == 0
            && !a.states.any()
            && !a.scroll.port();
        let paint_only = leaf && matches!(a.motion_effect, MotionEffect::PaintOnly(_));
        let literal = match a.motion_effect.literal_axis() {
            Some(axis) if leaf => 2u8 << axis,
            _ => 0,
        };
        let dynamic_peer = |axis: usize, length: Length, allow: bool| {
            self.enter_axes() & (1 << axis) != 0
                || shape != Shape::El
                || !(matches!(length, Length::Px(_)) || length.independent_fill())
                || matches!(
                    a.declared_axes[axis],
                    DeclaredAxis::BoundContent | DeclaredAxis::FillContent
                )
                || a.rotation != Rotation::default()
                || a.layout_scale.is_some()
                || a.animation.sampled() && !allow && !paint_only && literal & (2 << axis) == 0
        };
        // A literal box contributes a fixed endpoint to either split, just
        // like a single pixel change. It still competes with regular pools.
        let pixel_box =
            a.motion_effect == MotionEffect::ChangeGroup(3, None) && a.change_pixel_axes() == 3;
        let width_peer = dynamic_peer(
            0,
            b.width,
            fade == Some(0)
                || pixel_box
                || matches!(
                    a.allocation_effect(),
                    MotionEffect::ChangeWidth
                        | MotionEffect::FillEnter
                        | MotionEffect::ShareWidth
                        | MotionEffect::RowKeyframes(_)
                ),
        );
        let height_peer = dynamic_peer(
            1,
            b.height,
            fade == Some(1)
                || pixel_box
                || matches!(
                    a.allocation_effect(),
                    MotionEffect::ChangeHeight
                        | MotionEffect::ShareHeight
                        | MotionEffect::ColumnKeyframes(_)
                ),
        );
        let solo = |axis| {
            u8::from(
                a.motion_effect.keyframe_axis() == Some(axis)
                    && matches!(a.shape_at[2], 0 | LOOP_FORWARD | WEIGHTED_LOOP),
            ) * Dependencies::SOLO
        };
        let plain_geometry =
            a.rotation == Rotation::default() && a.layout_scale.is_none() && !a.scroll.port();
        let empty_leaf =
            shape == Shape::Empty && self.count == 1 && plain_geometry && !a.animation.sampled();
        let simple_cell =
            shape == Shape::El && plain_geometry && kids.pool & Dependencies::NONEMPTY == 0;
        let stationary_slot = stationary && !self.mounted_enter && self.mounts == 0;
        let plain = stationary_slot && shape == Shape::El && a.exit_axes() == 0;
        let fixed_box = [b.width, b.height]
            .iter()
            .all(|l| matches!(l,Length::Px(v) if *v<=wire::ENTER_OFFSET_LIMIT));
        let passive = plain
            && a.align
                .iter()
                .all(|v| v.is_none_or(|x| x == Alignment::Start))
            && self.direct == 1
            && kids.fixed_leaf()
            && b.padding == [0.; 4]
            && a.decor.border == [0.; 4];
        let no_inset = b.padding == [0.; 4] && a.decor.border == [0.; 4];
        let bare = empty_leaf
            && no_inset
            && [b.width, b.height]
                .iter()
                .all(|l| matches!(l, Length::Auto | Length::Content));
        let empty_slot = simple_cell
            && leaf
            && no_inset
            && kids.cell & 64 == 0
            && a.align
                .iter()
                .all(|x| x.is_none_or(|v| v == Alignment::Start));
        // Four independent bits: loop, plain fill, plain pixel, finite forward.
        // An ineligible edge poisons every projection instead of resembling
        // a finite owner once unioned with a looping sibling.
        let projected =
            a.cross_keys() || a.motion_effect.keyframe_axis().is_some() && !plain_geometry;
        let role = |i: usize| match [b.width, b.height][i] {
            _ if projected && leaf && no_inset && a.motion_effect.keyframe_axis() == Some(i) => {
                if a.cross_keys() { 1 } else { 8 }
            }

            _ if a.weighted_parent() && a.motion_effect.viewport_axis() == Some(i) => 8,
            _ if empty_slot && matches!(a.motion_effect, MotionEffect::BoxKeys(_)) => 8,
            Length::Fill if empty_slot && a.feedback_loop(i) => 1,
            Length::Fill if empty_slot && plain => 2,
            Length::Px(v) if empty_slot && plain && v <= wire::ENTER_OFFSET_LIMIT => 4,
            Length::Fill
                if empty_slot
                    && a.motion_effect.keyframe_axis() == Some(i)
                    && a.shape_at[2] == PIXEL_TO_FILL =>
            {
                8
            }
            _ => 15,
        };
        let operands = Operands::edge(shape, a, &self, width_sensitive_fit);
        let width_role = role(0);
        let wrap_peer = matches!(width_role, 2 | 4 | 8)
            || operands.wrap_slot()
            || empty_slot
                && a.motion_effect.keyframe_axis() == Some(0)
                && matches!(a.shape_at[2], LOOP_FORWARD | PIXEL_TO_WEIGHT);
        self.own = Dependencies {
            projected_pair: projected,
            driver,
            weighted: a.weighted_parent(),
            weighted_loop: a.motion_effect.keyframe_axis().is_some()
                && a.shape_at[2] == WEIGHTED_LOOP,
            boxes: u8::from(matches!(a.motion_effect, MotionEffect::BoxKeys(_))),
            row_widths: (u8::from(fill_enter) * Dependencies::REGULAR)
                | (u8::from(fill_enter && b.width != Length::Fill) * Dependencies::SOLO)
                | (u8::from(!wrap_peer) * Dependencies::INVALID_WRAP_PEER)
                | solo(0)
                | (u8::from(a.allocation_effect() == MotionEffect::ShareWidth)
                    * Dependencies::CHANGE_FILL)
                | (u8::from(
                    fade == Some(0) || matches!(a.motion_effect, MotionEffect::RowKeyframes(_)),
                ) * Dependencies::REGULAR)
                | (u8::from(
                    pixel_box || !fill_enter && a.allocation_effect() == MotionEffect::ChangeWidth,
                ) * Dependencies::CHANGE_PX)
                | (u8::from(width_peer) * Dependencies::DYNAMIC_PEER)
                | (u8::from(b.width.weight().is_some()) * Dependencies::FILL),
            column: solo(1)
                | (u8::from(
                    a.motion_effect.keyframe_axis().is_some() && a.shape_at[2] == PIXEL_TO_FILL,
                ) * Dependencies::FORWARD)
                | (u8::from(projects_offer) * Dependencies::PROJECTS)
                | (u8::from(
                    fade == Some(1) || matches!(a.motion_effect, MotionEffect::ColumnKeyframes(_)),
                ) * Dependencies::REGULAR)
                | (u8::from(pixel_box || a.allocation_effect() == MotionEffect::ChangeHeight)
                    * Dependencies::CHANGE_PX)
                | (u8::from(a.allocation_effect() == MotionEffect::ShareHeight)
                    * Dependencies::CHANGE_HEIGHT)
                | (u8::from(height_peer) * Dependencies::HEIGHT_PEER),
            fit_after_share,
            reflows_height: local_reflows
                || (mixes && (!matches!(b.width, Length::Px(_)) || b.height.weight().is_some())),
            pool: (u8::from(
                a.motion_effect.keyframe_axis().is_some() && a.shape_at[2] == FILL_TURN,
            ) * Dependencies::TURN)
                | (u8::from(fill_enter || fade.is_some()) * Dependencies::FILL_ENTER)
                | (u8::from(
                    a.motion_effect.keyframe_axis().is_some() && a.shape_at[2] == RESTART_FILL,
                ) * Dependencies::RESTART)
                | (u8::from(!empty_leaf) * Dependencies::NONEMPTY)
                | (u8::from(!simple_cell) * Dependencies::COMPLEX_CELL)
                | (u8::from(packed_share) * Dependencies::PACKED_SHARE)
                | (u8::from(a.motion_effect.keyframe_axis().is_none()) * Dependencies::PASSIVE),
            operands,
            roles: width_role | (role(1) << 4),
            edge: u8::from(late_turn && b.width.weight().is_none() && !fit_after_share)
                | (u8::from(a.shared_paint_axis().is_some()) * Dependencies::OPACITY_SHARE)
                | literal
                | (u8::from(
                    leaf && plain_geometry
                        && matches!(a.motion_effect, MotionEffect::LiteralLoop(_)),
                ) * Dependencies::LOOP_LEAF)
                | if leaf && a.motion_effect.keyframe_axis().is_some() {
                    match a.shape_at[2] {
                        LOOP_FORWARD | WEIGHTED_LOOP | CROSS_LOOP => Dependencies::LOOP_LEAF,
                        PIXEL_TO_FILL => Dependencies::FORWARD_LEAF,
                        _ => 0,
                    }
                } else {
                    0
                }
                | if fade.is_some() && !scaled && a.animation.follows()
                    || a.motion_effect.keyframe_axis().is_some() && a.shape_at[2] == FILL_TO_PIXEL
                {
                    Dependencies::PIXEL_GOAL
                } else {
                    0
                },
            cell: u8::from(constrained_measure)
                | (u8::from(leaf && plain && fixed_box) << 1)
                | (u8::from(!passive || b.width != Length::Fill) << 2)
                | (u8::from(!passive || b.height != Length::Fill) << 3)
                | (u8::from(
                    a.loop_axis()
                        .is_some_and(|i| a.declared_axes[i] == DeclaredAxis::SampledAuto),
                ) << 4)
                | (u8::from(!b.height.independent_fill() && width_sensitive_fit) << 7)
                | (u8::from(!bare) << 6),
            height_reader: kids.height_reader || projects_height || packed_share,
        };
        self.reads_anchor_height = self.own.height_reader && share;
        Ok(self)
    }
}

impl Elements {
    pub(super) fn reads_column_share(&self, k: Key, column: BoxStyle) -> bool {
        let m = &self.slots[k];
        m.shape.reads_group_height(&self.attrs[k], column)
            || (m.stats.children.height_reader && self.attrs[k].sizing.height.weight().is_some())
    }
    // A fixed outer width alone doesn't prove that a paragraph *inside* the
    // card has its final width. A filling wrapper may pass its pending share
    // to an Image that consumes width beside that paragraph.
    pub(super) fn fit_reads_height_offer(&self, k: Key) -> bool {
        let m = &self.slots[k];
        let b = self.attrs[k].sizing;
        m.stats.own.fit_after_share
            || (m.stats.own.projects_offer() && !matches!(b.width, Length::Px(_)))
    }
    pub(super) fn measures_at_width(&self, p: Key, k: Key) -> bool {
        let m = &self.slots[p];
        (m.shape.allots_width() && self.slots[k].stats.own.late_nonfill())
            || (m.shape == Shape::WrappedColumn
                && (m.shape.measures_packed_width(self.attrs[p].sizing.width)
                    || m.stats.children.height_reader)
                && self.slots[k].stats.own.reflows_height)
            || (m.shape.passes_cross_height()
                && m.stats.children.height_reader
                && self.slots[k].stats.own.reflows_height)
            || (m.shape == Shape::Column
                && m.stats.children.height_reader
                && !self.slots[k].shape.independent_height_slot(&self.attrs[k]))
    }
    pub(super) fn is_row_charge(&self, k: Key) -> bool {
        let m = &self.slots[k];
        m.stats.own.late_nonfill() && self.parent_shape(k).is_some_and(Shape::allots_width)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rotation {
    cos: f32,
    sin: f32,
}
impl Default for Rotation {
    fn default() -> Self {
        Self { cos: 1., sin: 0. }
    }
}
impl Rotation {
    pub fn snapped(angle: f64) -> f32 {
        let d = (angle % 360.) as f32;
        let nearest = (d / 90.).round() * 90.;
        if (d - nearest).abs() <= 0.0001 {
            nearest % 360.
        } else {
            d
        }
    }
    pub fn degrees(angle: f64) -> Self {
        let d = Self::snapped(angle);
        if d % 180. == 0. {
            Self::default()
        } else if d % 90. == 0. {
            Self { cos: 0., sin: 1. }
        } else {
            let (s, c) = d.to_radians().sin_cos();
            Self {
                cos: c.abs(),
                sin: s.abs(),
            }
        }
    }
    pub fn mixes_axes(self) -> bool {
        self.sin != 0.
    }
    pub fn swaps_axes(self) -> bool {
        self.cos == 0.
    }
    pub fn projects_box(self) -> bool {
        self != Self::default()
    }
    pub fn extent(self, w: f32, h: f32) -> (f32, f32) {
        if !self.projects_box() {
            (w, h)
        } else if self.swaps_axes() && self.sin == 1. {
            (h, w)
        } else {
            (
                (self.cos * w + self.sin * h).min(f32::MAX),
                (self.sin * w + self.cos * h).min(f32::MAX),
            )
        }
    }
    /// Project in place about the same center used by the signed paint pose.
    pub fn about_center(self, local: Rect) -> Rect {
        let slot = self.slot(local);
        Rect {
            x: coordinate(local.x + (local.width - slot.width) * 0.5),
            y: coordinate(local.y + (local.height - slot.height) * 0.5),
            ..slot
        }
    }
    pub fn slot(self, local: Rect) -> Rect {
        let (width, height) = self.extent(local.width, local.height);
        Rect {
            width,
            height,
            ..local
        }
    }
}
