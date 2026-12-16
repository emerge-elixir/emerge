//! Installed geometry for exits and fill-entrance width handoffs. A scene owns immutable rows, not actor tracks. An
//! unchanged bank is constant time to seal. Between membership changes, each
//! writable bank catches up only the occurrences changed since it was sealed.
use super::*;
use wire::regular::Material;
mod receipts;
mod visual;
use receipts::{Receipts, Table};
use visual::Inherited;
pub(in crate::tree) use visual::{Frozen, Look, Visual};

impl declaration::DepartingBranch {
    pub(in crate::tree) fn geometry_bound(&self) -> f64 {
        let policy = &self.policy.attrs;
        let geometry = policy.exit_geometry;
        let length = if geometry.radius() || geometry.spacing() || geometry.typography() {
            policy.largest_length_px
        } else {
            0.
        };
        // Only one animated channel? Its peer comes from the displayed
        // declaration, not necessarily the block that supplied the policy.
        let root = &self.members[0].1;
        let installed = || root.block.styled(root.frozen_style);
        let peer = match (geometry.padding(), geometry.border()) {
            (true, true) => return policy.largest_length_px,
            (false, false) => return length,
            (false, true) => installed().authored_padding(&root.block.raw),
            (true, false) => installed().decor.border,
        };
        length.max(policy.decor.exit_inset(&self.policy.raw) + peer.into_iter().fold(0., f64::max))
    }
}

impl Attrs {
    // A turn may be the exit itself, a stationary declaration, or an
    // interrupted clock absent from the newer, not-yet-displayed policy.
    fn turns_on_exit(&self, installed: &Attrs) -> bool {
        self.exit_geometry.layout_turn() || installed.transforms.has(Transforms::LAYOUT_TURN)
    }
    pub(in crate::tree) fn check_scale_source(&self) -> Result<(), String> {
        if self
            .layout_scale
            .is_some_and(|s| !(1. / 65536. ..=65536.).contains(&s.value()))
        {
            return Err("exit layout scale source outside supported range".into());
        }
        Ok(())
    }
    pub(in crate::tree) fn layout_conflicts_with(
        &self,
        geometry: wire::regular::ExitGeometry,
    ) -> bool {
        geometry.turn() && self.transforms.has(Transforms::LAYOUT_TURN)
            || geometry.zoom() && self.layout_scale.is_some()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Ink {
    Keep,
    Background(u32),
    Swatches {
        bytes: [u16; 4],
        shadows: u32,
        starts_on_file: bool,
    },
}
#[derive(Clone, Copy, PartialEq)]
pub(in crate::tree) struct Pose {
    device: [f32; 2],
    scale: f32,
    opacity: Option<u8>,
    extent: [f32; 2],
    held: u8,
    reveal: bool,
    ink: Ink,
}
impl Pose {
    // Ordinary held axes use the displayed allocation. A rotating box reads
    // exact local pixel operands from the frozen declaration instead.
    const LOCAL_BOX: u8 = 4;
    pub fn local_box(self) -> bool {
        self.held == Self::LOCAL_BOX
    }
    fn at(k: Key, e: &Elements, frames: &SecondaryMap<Key, Rect>) -> Self {
        let a = &e.attrs[k];
        let scale = e.layout_scale(k);
        let held = e
            .attrs
            .motion
            .tracks
            .get(&k)
            .map_or(0, |t| match &t.property {
                Property::Regular(s) => s.cut_axes(&t.source.raw),
                Property::Enter(_, captured, _) if captured.attrs.has_fill_enter() => 0,
                Property::Enter(s, captured, _) if !t.terminal => s.cut_axes(&captured.raw),
                Property::Enter(..) if t.source.attrs.animation.follows() => {
                    Spec::from_attrs(&t.source.attrs, &t.source.raw).cut_axes(&t.source.raw)
                }
                _ => t.source.attrs.change_pixel_axes(),
            });
        // A later declaration may own size even when this frame only had a
        // paint exit. Never substitute authored dimensions for a missing slot.
        let extent = frames.get(k).map_or([-1.; 2], |f| [f.width, f.height]);
        Self {
            extent,
            held,
            reveal: a.reveals_size(),
            // Visual::freeze preserves the installed paint. Only a channel
            // owned by the policy at removal needs a replacement here.
            ink: Ink::Keep,
            device: a.offset.map(|x| scale::pixels(x, scale)),
            scale,
            opacity: a.opacity,
        }
    }
    pub fn offset(self) -> [f64; 2] {
        self.device.map(|x| {
            (f64::from(x) / f64::from(self.scale))
                .clamp(-wire::ENTER_OFFSET_LIMIT, wire::ENTER_OFFSET_LIMIT)
        })
    }
    pub fn length(self, i: usize) -> f64 {
        f64::from(self.extent[i]) / f64::from(self.scale)
    }
    pub fn background(self) -> Option<u32> {
        match self.ink {
            Ink::Background(color) => Some(color),
            _ => None,
        }
    }
    pub fn starts_on_file(self) -> bool {
        matches!(
            self.ink,
            Ink::Swatches {
                starts_on_file: true,
                ..
            }
        )
    }
    pub fn swatch_bytes(self) -> Option<usize> {
        match self.ink {
            Ink::Swatches { bytes, shadows, .. } => {
                Some(bytes.into_iter().map(usize::from).sum::<usize>() + shadows as usize)
            }
            _ => None,
        }
    }
    pub fn for_cut(
        mut self,
        b: &declaration::Block,
        enter: u8,
        root: &declaration::Record,
    ) -> Result<Self, String> {
        let a = &b.attrs;
        // A new policy can arrive before its base is displayed. The frozen
        // root includes the installed interaction mask and any sampled pose.
        let installed = root.block.styled(root.frozen_style);
        if a.exit_geometry.layout_turn() && installed.transforms.has(Transforms::PAINT_TURN) {
            return Err("exit layout rotation conflicts with installed paint rotation".into());
        }
        if installed.layout_conflicts_with(a.exit_geometry) {
            return Err("exit paint transform conflicts with installed layout transform".into());
        }
        if a.exit_inks.compound() {
            if a.exit_inks.has(Material::Svg) && !installed.svg_expected {
                return Err("Svg.color/1 requires svg/2 in the installed frame".into());
            }
            if a.file_exit()
                && (installed.backdrop_fit != a.backdrop_fit
                    || installed
                        .backdrop
                        .differs(&root.block.raw, a.backdrop, &b.raw))
            {
                return Err("exit image destination is not in the installed frame".into());
            }
            self.ink = if a.exit_inks.has(Material::Border)
                || a.exit_inks.has(Material::Font)
                || a.exit_inks.has(Material::Svg)
                || a.exit_inks.has(Material::Shadows)
                || a.gradient_exit()
                || installed.decor.background_gradient.len != 0
            {
                let (bytes, shadows) = Spec::exit_ink_bytes(b, installed, &root.block.raw)?;
                Ink::Swatches {
                    bytes,
                    shadows,
                    starts_on_file: installed.shows_backdrop(),
                }
            } else if installed.shows_backdrop() {
                Ink::Keep
            } else {
                Ink::Background(installed.background.unwrap_or(0))
            };
        }
        // The installed frame measures the rotated footprint, not its local
        // axes. Keep local lengths so content can reflow at the sampled width.
        if a.turns_on_exit(installed) {
            if installed.transforms.has(Transforms::REFLOW_TURN)
                && installed.transforms.turn_fill().is_some()
                && !root.inputs.cross_turn_site
            {
                return Err(
                    "layout rotation exit requires an installed independent cross offer".into(),
                );
            }
            if a.content_exit() {
                return Err("content height exit cannot use an installed layout turn".into());
            }
            // Even a fade can interrupt a regular resize and turn. With no
            // dimension keys the frozen visual already holds the local box.
            self.held = if a.exit_axes() == 0 {
                0
            } else {
                Self::LOCAL_BOX
            };
            return Ok(self);
        }
        let regular = if a.animation.follows() {
            Spec::from_attrs(a, &b.raw).cut_axes(&b.raw)
        } else {
            0
        };
        let axes = self.held | a.exit_axes() | a.change_pixel_axes() | enter | regular;
        if a.exit_axes() == 0 && !a.bounded_pixel_axes(axes) {
            return Ok(Self { held: 0, ..self });
        }
        // A measured list can exceed the literal key limit. Only the installed
        // height is captured, never a new content query on the departing tree.
        let limit = if a.content_exit() && axes == 2 {
            f64::MAX
        } else if a.bounded_pixel_axes(axes) {
            wire::ENTER_OFFSET_LIMIT
        } else {
            return Err("departing size requires bounded literal axes".into());
        };
        if (0..2).any(|i| axes & (1 << i) != 0 && !(0. ..=limit).contains(&self.length(i))) {
            return Err("installed exit extent exceeds pixel range".into());
        }
        Ok(Self { held: axes, ..self })
    }
    pub fn apply(self, a: &mut Attrs) {
        if self.held != 0 && !self.local_box() {
            a.motion_effect = MotionEffect::Frozen {
                reveal: self.reveal,
                font_size: a.motion_effect.samples_font_size(),
                fixed_metrics: a.motion_effect.fixed_metrics(),
            };
        }
        if self.held & 1 != 0 {
            a.sizing.width = Length::Px(self.length(0));
            a.line_floor = None;
        }
        if self.held & 2 != 0 {
            a.sizing.height = Length::Px(self.length(1));
            a.height_floor = None;
        }
        match self.ink {
            Ink::Swatches {
                bytes: [background, border, font, svg],
                shadows,
                ..
            } => {
                if background != 0 {
                    a.background = None;
                    a.decor.background_gradient =
                        decoration::Bytes::exit_swatch(Material::Background, background);
                }
                if border != 0 {
                    a.decor.border_color = None;
                    a.decor.border_gradient =
                        decoration::Bytes::exit_swatch(Material::Border, border);
                }
                if font != 0 {
                    a.color = None;
                    a.font_gradient = decoration::Bytes::exit_swatch(Material::Font, font);
                }
                if shadows != 0 {
                    a.decor.shadows = decoration::Bytes::exit_swatch(Material::Shadows, shadows);
                }
                if svg != 0 {
                    a.svg_color = None;
                    a.svg_gradient = decoration::Bytes::exit_swatch(Material::Svg, svg);
                }
            }
            Ink::Background(bg) => {
                a.background = Some(bg);
                a.decor.background_gradient = Default::default();
            }
            Ink::Keep => (),
        }
        a.offset = self.offset();
        a.opacity = self.opacity;
    }
    pub fn alpha(self) -> f64 {
        f64::from(self.opacity.unwrap_or(255)) / 255.
    }
}
// Pin only records in exit subtrees. Nested exits share member receipts; the
// installed reader never pins the rest of the accepted document or an input map.
#[derive(Clone)]
pub(in crate::tree) struct Member {
    pub record: Arc<declaration::Record>,
    pub loan: Option<std::sync::Weak<declaration::DepartingBranch>>,
    pub private: bool,
    pub mask: u8,
}
impl PartialEq for Member {
    fn eq(&self, other: &Self) -> bool {
        self.private == other.private
            && self.mask == other.mask
            && Arc::ptr_eq(&self.record, &other.record)
    }
}
// Keep inherited sources in the funded installed reader, not on motion tracks.
#[derive(Clone, PartialEq)]
pub(in crate::tree) struct Installed {
    pose: Pose,
    inherited: Option<Inherited>,
    size: scale::ResolvedSize,
    spacing: [f32; 2],
}
impl Installed {
    pub fn at(
        k: Key,
        e: &Elements,
        frames: &SecondaryMap<Key, Rect>,
        paint: &SecondaryMap<Key, paint::PaintContext>,
        size: scale::ResolvedSize,
        spacing: [f32; 2],
    ) -> Self {
        Self {
            pose: Pose::at(k, e, frames),
            inherited: Inherited::at(k, e, paint),
            size,
            spacing,
        }
    }
}
// Only the departing root loses its original inheritance path. Descendants
// continue to inherit from it, including any independently overridden fields.
#[derive(Default)]
pub(in crate::tree) struct Sources<'a> {
    ink: Option<&'a Inherited>,
    metrics: Option<(&'a Installed, wire::regular::ExitGeometry)>,
    scale_upper: f32,
    turn_policy: Option<&'a Attrs>,
}
impl Sources<'_> {
    fn turn_axes(&self, shown: &Attrs) -> Option<u8> {
        self.turn_policy
            .filter(|p| p.turns_on_exit(shown))
            .map(Attrs::exit_axes)
    }
    pub fn needed(&self, shown: &Attrs) -> bool {
        self.ink.is_some() || self.metrics.is_some() || self.turn_axes(shown).is_some()
    }
}
#[derive(Default, Clone)]
pub(crate) struct Frame {
    poses: Table<Installed>,
    members: Table<Member>,
    visuals: Table<Visual>,
    pub(in crate::tree) values: Option<Arc<paint::values::Values>>,
    // Also pins the scene workspace when admission takes just the installed
    // receipts and the display drops the scene on another thread.
    _workspace: Option<Arc<std::sync::Mutex<storage::Grant>>>,
}
impl Frame {
    pub(crate) fn width(&self, k: Key) -> Option<f64> {
        self.get(k).map(|p| p.length(0))
    }
    pub(in crate::tree) fn get(&self, k: Key) -> Option<Pose> {
        self.poses.get(k).map(|p| p.pose)
    }
    pub(in crate::tree) fn sources<'a>(&'a self, k: Key, policy: &'a Attrs) -> Sources<'a> {
        let installed = self.poses.get(k).expect("installed exit root");
        let geometry = policy.exit_geometry;
        Sources {
            scale_upper: policy.exit_scale,
            turn_policy: (geometry.layout_turn()
                || policy.exit_axes() != 0 && !policy.content_exit())
            .then_some(policy),
            ink: installed
                .inherited
                .as_ref()
                .filter(|_| policy.exit_inks.has(Material::Font)),
            metrics: (geometry.typography() || geometry.layout_scale())
                .then_some((installed, geometry)),
        }
    }
    pub(in crate::tree) fn visual(&self, k: Key) -> Option<&Visual> {
        self.visuals.get(k)
    }
    pub(in crate::tree) fn member(&self, k: Key) -> Option<&Member> {
        self.members.get(k)
    }
}
#[derive(Default)]
pub(in crate::tree) struct Bank {
    poses: Receipts<Installed>,
    members: Receipts<Member>,
    visuals: Receipts<Visual>,
    roots: std::collections::HashSet<Key>,
    rebuild: bool,
}
impl Bank {
    pub fn credit(exits: usize, rows: usize, resources: usize, editors: usize) -> u128 {
        Receipts::<Visual>::credit(resources)
            + (SESSION_READERS + 1) as u128
                * editors.min(resources) as u128
                * base_price::allocation::<true>((editor::LIMIT + 32) as u128)
            + Receipts::<Installed>::credit(exits)
            + Receipts::<Member>::credit(rows)
            + base_price::hash::<true, Key, ()>(2 * exits as u128)
    }
    pub fn reserve(&mut self, exits: usize, rows: usize, resources: usize) -> Result<(), String> {
        self.visuals.reserve(resources)?;
        self.poses.reserve(exits)?;
        self.roots
            .try_reserve(2 * exits)
            .map_err(pool::capacity_error)?;
        self.members.reserve(rows)
    }
    pub fn visual_changed(&mut self, k: Key) {
        self.visuals.changed(k)
    }
    pub fn changed(&mut self, k: Key) {
        self.visuals.changed(k);
        self.poses.changed(k)
    }
    pub fn invalidate(&mut self) {
        self.poses.invalidate()
    }
    pub fn bind(&mut self, k: Key, enabled: bool, subtree: bool) {
        self.poses.bind(k, enabled);
        self.rebuild |= if subtree {
            self.roots.insert(k)
        } else {
            self.roots.remove(&k)
        };
    }
    pub fn changed_branch(&mut self, k: Key, old: &declaration::Records, v: &declaration::Records) {
        if self.rebuild || self.roots.is_empty() {
            return;
        }
        if self.members.tracks(k)
            && old.get(k).zip(v.get(k)).is_some_and(|(a, b)| {
                a.parent == b.parent
                    && Arc::ptr_eq(&a.children, &b.children)
                    && Visual::needed(&a.block.attrs, a.shape, &a.stats)
                        == Visual::needed(&b.block.attrs, b.shape, &b.stats)
            })
        {
            self.restyle(k);
            return;
        }
        if self.members.tracks(k)
            || std::iter::successors(Some(k), |&p| v.get(p).and_then(|r| r.parent))
                .any(|p| self.roots.contains(&p))
        {
            self.rebuild = true;
        }
    }
    pub fn restyle(&mut self, k: Key) {
        self.changed(k);
        self.members.changed(k)
    }
    pub fn frame(
        &mut self,
        e: &Elements,
        installed: impl Fn(Key) -> Installed,
        local: &SecondaryMap<Key, Rect>,
        ports: &scroll::Ports,
        workspace: Option<Arc<std::sync::Mutex<storage::Grant>>>,
    ) -> Option<Frame> {
        if std::mem::take(&mut self.rebuild) {
            self.members.clear();
            self.visuals.clear();
            fn visit(
                k: Key,
                v: &declaration::Records,
                roots: &std::collections::HashSet<Key>,
                out: &mut Receipts<Member>,
                dynamic: &mut Receipts<Visual>,
            ) {
                if let Some(r) = v.get(k) {
                    out.register(k);
                    if Visual::needed(&r.block.attrs, r.shape, &r.stats)
                        || v.projected.as_ref().and_then(|p| p.branch(k)).is_some()
                    {
                        dynamic.register(k);
                    }
                    for &c in &r.children.keys {
                        if !roots.contains(&c) {
                            visit(c, v, roots, out, dynamic);
                        }
                    }
                }
            }
            if let Some(v) = &e.attrs.version {
                for &k in &self.roots {
                    visit(k, v, &self.roots, &mut self.members, &mut self.visuals);
                }
            }
        }

        Some(Frame {
            values: None,
            visuals: self.visuals.frame(|k| Visual::at(k, e, ports, local))?,
            poses: self.poses.frame(installed)?,
            members: self.members.frame(|k| {
                let v = e.attrs.version.as_ref().unwrap();
                let r = v.get(k).unwrap();
                let private = e.slots[k].private();
                Member {
                    record: r.clone(),
                    private,
                    loan: if private {
                        v.projected
                            .as_ref()
                            .and_then(|p| p.branch(k))
                            .map(Arc::downgrade)
                    } else {
                        None
                    },
                    mask: r.frozen_style | e.attrs.active.get(&k).copied().unwrap_or(0),
                }
            })?,
            _workspace: workspace,
        })
    }
}
