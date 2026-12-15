//! Apply live edits against the last *accepted* declaration. A publication is
//! a pinned root and changed keys, never a wire message for layout to reapply.
use super::{batch::Batch, *};
mod base;
mod departing;
use crate::tree::declaration::{Block, Mounts, Order, Pages, Record, Records};
use base::{BaseRoom, FlatRoom};
use smallvec::SmallVec;
use std::sync::Arc;

#[derive(Default, Clone, Copy)]
struct Totals {
    nodes: usize,
    raw: usize,
    glyphs: usize,
    editors: usize,
    // Live fields can all grow; frozen fields have an exact immutable size.
    frozen_single: usize,
    frozen_bytes: usize,
    sliders: usize,
    styled: usize,
    animations: usize,
    distribution: usize,
    video_room: usize,
    exits: usize,
    exit_members: usize,
    dynamic: usize,
    changes: usize,
    field_sets: usize,
    multiline: usize,
    bound: usize,
    hover: usize,
    texts: usize,
    images: usize,
    groups: usize,
    clip_nearby: usize,
    scrolls: usize,
    had_scroll_callback: bool,
    poses: usize,
    hosts: usize,
    words: usize,
    materials: usize,
    material_bytes: usize,
    rules: usize,
    scales: usize,
    sizes: text::Sizes,
}
impl Totals {
    fn count(&mut self, shape: Shape, a: &Attrs, raw: &[u8], stats: &Subtree, add: bool) {
        let count = |n: &mut usize, v: usize| if add { *n += v } else { *n -= v };
        count(&mut self.nodes, 1);
        count(
            &mut self.dynamic,
            usize::from(motion::exit::Visual::needed(a, shape, stats)),
        );
        count(
            &mut self.exit_members,
            if a.animation.has_exit() {
                stats.count
            } else {
                0
            },
        );
        count(
            &mut self.exits,
            usize::from(a.animation.has_exit() || stats.captures_fill()),
        );
        count(
            &mut self.field_sets,
            usize::from(matches!(
                a.motion_effect,
                MotionEffect::ChangeGroup(..) | MotionEffect::ChangePadding
            )),
        );
        count(&mut self.styled, usize::from(a.states.any()));
        count(
            &mut self.changes,
            match a.motion_effect {
                MotionEffect::ChangeGroup(m, _) => m.count_ones() as usize,
                MotionEffect::ChangePadding => 4,
                _ => usize::from(a.changes_size() || a.starts_at_natural()),
            },
        );
        count(
            &mut self.animations,
            usize::from(stats.mounted_enter || a.animation.sampled() || a.animation.has_exit()),
        );
        count(
            &mut self.distribution,
            2 * usize::from(matches!(a.motion_effect, MotionEffect::NaturalParent(_))),
        );
        count(&mut self.raw, raw.len());
        if shape == Shape::Video {
            // Per reader: target string, occurrence and hash-table entries.
            count(&mut self.video_room, a.leaf.video_target(raw).len() + 512);
        }
        count(
            &mut self.bound,
            usize::from(
                a.actions
                    .has(interaction::Actions::KEYS | interaction::Actions::VIRTUAL),
            ),
        );
        count(
            &mut self.hover,
            usize::from(a.actions.has(interaction::Actions::HOVER_PATH)),
        );
        count(&mut self.sliders, usize::from(shape == Shape::Slider));
        count(&mut self.editors, usize::from(shape.editor()));
        count(&mut self.multiline, usize::from(shape == Shape::Multiline));
        if !shape.editor() {
            count(&mut self.glyphs, usize::from(a.glyph_count));
        }
        count(&mut self.texts, usize::from(shape.uses_glyphs()));
        count(
            &mut self.images,
            usize::from(a.possible_art()) + usize::from(shape == Shape::Video),
        );
        count(&mut self.hosts, usize::from(shape.has_prose_sites()));
        count(&mut self.clip_nearby, usize::from(a.clip_nearby));
        count(&mut self.scrolls, usize::from(a.scroll.tracked()));
        self.had_scroll_callback |= add && a.scroll.emit;
        count(
            &mut self.groups,
            usize::from(stats.mounted_enter || a.animation.has_exit() || a.priced_group()),
        );
        // Removing tag 66 does not withdraw the mounted transform or its hit plane.
        count(
            &mut self.poses,
            usize::from(
                a.priced_pose()
                    || stats.enter_fields()
                        & (motion::fields::Field::Turn.bit() | motion::fields::Field::Zoom.bit())
                        != 0,
            ),
        );
        count(&mut self.materials, usize::from(a.priced_material()));
        count(&mut self.material_bytes, a.priced_bytes());
        count(&mut self.scales, usize::from(a.layout_scale.is_some()));
        count(&mut self.rules, usize::from(a.priced_rules()));
    }
}
// A workspace is sent only on growth. Its arrays are provisioned against the
// declaration, not borrowed from a computing tree. In steady state a turn
// carries no computed stores. Two glyph generations can overlap in measure.
const DIMENSIONS: usize = 37;
#[derive(Clone, Copy)]
struct Capacity {
    // Already reserved by the writer for old and staged generational keys.
    // Unlike the payload dimensions below this extent includes headroom (and
    // any SlotMap growth rounding). It may be larger than live occupancy.
    key_slots: usize,
    dimensions: [usize; DIMENSIONS],
    // Qualified host and no accepted scroll callbacks whose echo queue
    // could survive a workspace replacement. This can change without growth.
    fixed_window: bool,
    framed: bool,
    // None retains whole-order recordings. Switching policies replaces the
    // workspace: an older scene can still own the previous grant and pages.
    window: Option<paint::DrawDemand>,
}
impl Default for Capacity {
    fn default() -> Self {
        Self {
            key_slots: 0,
            dimensions: [0; DIMENSIONS],
            fixed_window: false,
            framed: false,
            window: None,
        }
    }
}
impl Capacity {
    fn for_tree(
        t: Totals,
        keys: usize,
        tree: Subtree,
        framed: Option<Subtree>,
        height: Option<f32>,
        scale: f32,
    ) -> Result<Self> {
        let sites = paint::Sites::for_tree(t.nodes, t.scrolls, t.images, tree);
        let port = framed.unwrap_or(tree);
        let mut hits = paint::HitDemand::new(port, sites, t.words, false, height, scale);
        if framed.is_some() {
            hits.flat += paint::HEADER_NODES;
        }
        let window = port.window_draw_demand(height, scale);
        let single = t.editors - t.multiline;
        let live = single - t.frozen_single;
        let value_bytes = live
            .checked_mul(editor::LIMIT)
            .and_then(|b| b.checked_add(t.frozen_bytes))
            .ok_or(storage::LIMIT)?;
        Ok(Self {
            key_slots: keys,
            framed: framed.is_some() && window.is_some(),
            fixed_window: cfg!(all(
                target_arch = "x86_64",
                target_os = "linux",
                target_env = "gnu"
            )) && !t.had_scroll_callback
                && window.is_some(),
            dimensions: [
                t.nodes,
                t.glyphs
                    .checked_add(
                        t.multiline
                            .checked_mul(editor::LIMIT)
                            .ok_or(storage::LIMIT)?,
                    )
                    .and_then(|g| {
                        g.checked_add(live.checked_mul(editor::INLINE)?)?
                            .checked_add(
                                t.frozen_bytes
                                    .min(t.frozen_single.checked_mul(editor::INLINE)?),
                            )
                    })
                    .ok_or(storage::LIMIT)?,
                t.words,
                t.images,
                t.materials,
                t.material_bytes,
                t.groups,
                t.poses * (1 + usize::from(tree.escapes != 0)),
                tree.escapes,
                tree.mounts,
                paint::extra_clip_masks(t.clip_nearby, t.scrolls),
                t.scrolls,
                tree.stops.total() as usize,
                t.materials + 3 * t.editors + 2 * t.multiline
                    + 4 * t.scrolls
                    + tree.extra_commands()?
                    + t.images
                    + 2 * t.groups
                    + if t.groups != 0 { 2 * t.words } else { 0 }
                    // Window programs already fund both rules per visible text;
                    // only the exhaustive flat/recording path needs this extent.
                    + if window.is_none() && t.rules != 0 { 2 * t.texts } else { 0 },
                hits.flat,
                hits.scratch,
                hits.frozen,
                hits.ordinals,
                hits.members,
                sites.instances,
                sites.hit_instances,
                single,
                t.bound,
                t.multiline,
                t.sliders,
                tree.hover_links(t.hover),
                t.styled.min(interaction::styles::MAX_ACTIVE),
                t.animations,
                t.changes,
                t.exits,
                t.field_sets,
                t.exit_members.min(t.nodes),
                t.dynamic.min(t.exit_members),
                tree.text_readers.sampled() as usize,
                t.distribution,
                t.video_room,
                value_bytes,
            ],
            window,
        })
    }
    fn grow(&self, need: Self, b: Budget) -> Option<Self> {
        let drawing = need
            .window
            .map(|d| self.window.unwrap_or_default().grow(d, b));
        (need.key_slots > self.key_slots
            || need.framed != self.framed
            || need.fixed_window != self.fixed_window
            || drawing != self.window
            || need
                .dimensions
                .iter()
                .zip(self.dimensions)
                .any(|(&n, old)| n > old))
        .then(|| Self {
            key_slots: self.key_slots.max(need.key_slots),
            fixed_window: need.fixed_window,
            framed: need.framed,
            dimensions: std::array::from_fn(|i| {
                if need.dimensions[i] > self.dimensions[i] {
                    b.capacity(need.dimensions[i])
                } else {
                    self.dimensions[i]
                }
            }),
            window: drawing,
        })
    }
    fn provision(self, quota: &storage::Quota, catalog: &text::Catalog) -> Result<Box<Tree>> {
        let keys = self.key_slots;
        let [
            owners,
            glyphs,
            words,
            images,
            materials,
            bytes,
            groups,
            poses,
            escapes,
            mounts,
            clip_nearby,
            scrolls,
            stops,
            extra,
            flat,
            scratch,
            frozen,
            ordinals,
            members,
            instances,
            hit_instances,
            single,
            bound,
            multi,
            sliders,
            hover,
            styled,
            animations,
            changes,
            exits,
            field_sets,
            exit_members,
            dynamic,
            sampled_texts,
            distribution,
            _video_room,
            value_bytes,
        ] = self.dimensions;
        let editors = single + multi;
        let hits = paint::HitDemand {
            flat,
            scratch,
            frozen,
            ordinals,
            members,
        };
        // Conservative byte credits, including the builder, five readers,
        // secondary-map slots, glyph overlap and paragraph/clip scratch.
        // Keep the credit pinned with any sealed readers after a growth.
        let units: [usize; 1 + DIMENSIONS] = [
            4096 + 32 * usize::from(mounts != 0)
                + (640
                    + size_of::<paint::ProjectionSlot>()
                    + usize::from(ordinals != 0) * (size_of::<paint::Local>() + 8))
                    * usize::from(scrolls != 0),
            4096 - paint::HitDemand::bank_unit(SESSION_READERS),
            160,
            8192,
            1536,
            4096,
            6,
            128,
            2048,
            128,
            320,
            1024,
            8192 + 2048 * usize::from(stops != 0), // stationary planes, focus links and views
            1024,                                  // stops and their attachment-to-ordinal lookup
            1536,
            paint::HitDemand::bank_unit(SESSION_READERS),
            0,
            0,
            0,
            0,
            0,    // local scratch, frozen payload and ordinal nodes are charged below
            0,    // hit-side binding owners are charged with recording
            2048, // editor map and installed navigation handles
            0,    // bound-stop vectors priced below on both funding paths
            2048, // multiline editor map and installed navigation handles
            0,    // slider map and navigation handles priced on both paths
            0,    // sparse hover links priced below
            0,    // active state masks priced below
            0,    // sparse animation owners priced below
            0,    // presentation receipts priced below
            0,    // sparse multi-field change sets priced below
            0,    // installed exit sources priced below
            0,    // displayed subtree receipts
            0,    // dynamic visual receipts
            0,    // sampled text metrics, charged below
            0,    // passive allocation fields, charged below
            SESSION_READERS + 3, // draw builders, pinned poses and installed membership
            0,    // packed single-line value images charged below
        ];
        let legacy = std::iter::once(keys)
            .chain(self.dimensions)
            .zip(units)
            .try_fold(
                65536 + paint::covered_frame_bytes(SESSION_READERS),
                |s, (n, u)| s.checked_add(n.checked_mul(u)?),
            )
            .ok_or("live workspace exceeds storage limit")?;
        let sites = paint::Sites {
            owners,
            ports: scrolls,
            instances,
            hit_instances,
            images,
            escapes,
        };
        let markers = sites.markers();
        let extra = extra + markers;
        let band_points = multi * editor::LIMIT * multiline::BAND_POINTS;
        let draw = [
            2 * owners + 5 * words + extra,
            glyphs,
            glyphs + band_points,
            2 * materials + words + clip_nearby,
            materials,
            bytes,
            poses + 2 * scrolls,
            scrolls,
        ];
        let hit = [
            flat,
            2 * materials + 2 * words + clip_nearby,
            poses + 2 * scrolls,
            scrolls,
        ];
        let mut flat_room = FlatRoom::new(
            draw,
            hit,
            owners + words.min(owners) + groups + 3 * mounts + scrolls + markers,
            self.window.is_some(),
            materials != 0 || clip_nearby != 0,
        );
        if self.framed {
            flat_room.draw[..3].copy_from_slice(&[
                4 + 4 * paint::HEADER_NODES,
                paint::HEADER_GLYPHS,
                paint::HEADER_GLYPHS,
            ]);
        }
        // Only promote the audited fixed base: one ordinary port and no
        // variable callback history (including any inherited from an old tree).
        // Dimensions retain their maximum; first feature use replaces the grant.
        let typed = self.fixed_window
            && [
                words,
                images,
                materials,
                bytes,
                groups,
                editors,
                poses,
                escapes,
                mounts,
                if self.framed { 0 } else { stops },
                instances,
                ordinals,
            ]
            .into_iter()
            .all(|n| n == 0);
        let base_room = BaseRoom {
            framed: self.framed,
            turnover: typed,
            compact_rows: self.window.is_some(),
            keys,
            sites,
            glyph_peak: 2 * glyphs,
            words,
            mounts,
            groups,
            stops,
            complex_hits: ordinals != 0,
            flat: flat_room,
        };
        let room = paint::DrawRoom::workspace(sites, hits, self.window, draw, SESSION_READERS);
        let recording =
            paint::recording_charge(sites, hits, room, draw, hit, SESSION_READERS, Budget(0))?;
        let charge = if typed {
            usize::try_from(
                base_room
                    .price::<true>()
                    .into_iter()
                    .map(|(_, n)| n)
                    .sum::<u128>(),
            )
            .map_err(|_| storage::LIMIT)?
        } else {
            legacy
        };
        let charge = charge
            .checked_add(
                usize::try_from(
                    paint::editor_bank_credit(single, multi, SESSION_READERS)
                        + paint::values::Bank::credit(single, value_bytes)
                        + base_price::array::<true, skia_safe::Point>(band_points as u128)
                            * (SESSION_READERS + 1) as u128
                        + interaction::styles::credit(styled)
                        + text::Strikes::sample_credit(sampled_texts, SESSION_READERS, catalog)
                        + motion::Motion::credit(animations, distribution)
                        + motion::size::Bank::credit(changes, field_sets)
                        + motion::exit::Bank::credit(exits, exit_members, dynamic, multi)
                        + paint::hover_credit(hover, SESSION_READERS)
                        + paint::slider_credit(sliders, SESSION_READERS)
                        + paint::bound_stop_credit(bound, SESSION_READERS),
                )
                .map_err(|_| storage::LIMIT)?,
            )
            .ok_or(storage::LIMIT)?;
        #[cfg(any(test, feature = "bench-diagnostics"))]
        if std::env::var_os("ROWS_BASE_PRICE").is_some() {
            if single != 0 {
                eprintln!(
                    "editors: single={single} multi={multi} glyphs={glyphs} pens={} values={} exits={}",
                    paint::editor_bank_credit(single, multi, SESSION_READERS),
                    paint::values::Bank::credit(single, value_bytes),
                    motion::exit::Bank::credit(exits, exit_members, dynamic, multi)
                );
            }
            let stores = base_room.price::<false>();
            let base: u128 = stores.iter().map(|(_, n)| n).sum();
            eprintln!(
                "workspace stores: {stores:?}; cold {base}, legacy {legacy}, charged base {charge} (typed={typed}), recording {recording}"
            );
        }
        let grant = quota.reserve(charge.checked_add(recording).ok_or(storage::LIMIT)?)?;
        let mut t = Tree::for_session(0);
        let workspace = Arc::new(std::sync::Mutex::new(grant));
        t.layers
            .text
            .samples
            .reserve(sampled_texts, &workspace, catalog)?;
        t.workspace = Some(workspace);
        base_room.reserve(&mut t)?;
        t.elements.attrs.motion.reserve(animations, distribution)?;
        t.layers.exits.reserve(exits, exit_members, dynamic)?;
        t.elements.attrs.motion.sizes = motion::size::Bank::provision(changes)?;
        t.elements
            .editors
            .try_reserve(editors)
            .map_err(pool::capacity_error)?;
        t.layers.values = paint::values::Bank::new(single, value_bytes)?;
        t.output.reserve_editor_stops(single, multi)?;
        t.elements
            .sliders
            .try_reserve(sliders)
            .map_err(pool::capacity_error)?;
        t.elements
            .attrs
            .active
            .try_reserve(2 * styled)
            .map_err(pool::capacity_error)?;
        t.output.reserve_hover(hover, Budget(0))?;
        t.output.reserve_slider_stops(sliders)?;
        t.output.reserve_bound_stops(bound)?;
        if scrolls != 0 {
            t.output
                .reserve_workspace_recordings(sites, hits, room, self.window.is_none())?;
        }
        Ok(Box::new(t))
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ArtChange {
    Keep,
    Request,
    Withdraw,
}
#[derive(Clone, Copy)]
struct Change {
    key: Key,
    art: ArtChange,
    membership: bool,
}
// The root prefix of removed has a parallel ordinal in its old ordinary or
// Nearby order. Parent generation and Nearby tag are in the retiring mount,
// not in the replacement's order. No old version needs to travel in the edit.
type RootSlots = SmallVec<[u16; 4]>;
type FormerEdge = (Attachment, Option<Slot>, u16);
pub(crate) struct Publication {
    generation: u64,
    _descriptors: storage::Grant,
    version: Records,
    root: Option<Key>,
    changes: SmallVec<[Change; 4]>,
    fields: Vec<(u64, editor::Mounted)>,
    sliders: Vec<(u64, slider::Mounted)>,
    removed: Arc<[Key]>,
    root_slots: RootSlots,
    projection: Option<Arc<declaration::Projected>>,
    workspace: Option<Box<Tree>>,
    totals: Totals,
    scale: f32,
    strikes: Arc<text::Strikes>,
}
pub(crate) struct Publisher {
    exit_ends: Vec<Arc<std::sync::OnceLock<std::time::Instant>>>,
    held: departing::Holds,
    shelf: Option<editor::Shelf>,
    elements: Elements,
    root: Option<Key>,
    batch: Batch,
    totals: Totals,
    capacity: Capacity,
    strikes: Arc<text::Strikes>,
    budget: Budget,
    pages: Pages,
    storage: storage::Storage,
}
/// Work supplied by the provisioner. Only the NIF writes the draft directory.
/// Its base stays pinned so removing an entry cannot reclaim a subtree here.
pub(crate) struct Draft {
    metrics: text::Pending,
    exit_ends: Vec<Arc<std::sync::OnceLock<std::time::Instant>>>,
    held: departing::Holds,
    evicted: Option<Arc<[Key]>>,
    shelf: Option<editor::Shelf>,
    publication: Option<Publication>,
    withdrawals: SmallVec<[Arc<Block>; 4]>,
    _withdrawals: storage::Grant,
    resident_limit: usize,
    version: Records,
    pages: Pages,
    writes: SmallVec<[(Key, Arc<Record>); 4]>,
    cursor: usize,
    inserted: Vec<Key>,
    removed: Arc<[Key]>,
    media: media::Changes,
    defs: media::Definitions,
    growth: Option<Capacity>,
    root: Option<Key>,
    totals: Totals,
    strikes: Arc<text::Strikes>,
}
impl Draft {
    pub fn apply_slice(&mut self) -> bool {
        const RECORDS: usize = 32;
        let end = self.removed.len() + self.writes.len();
        for i in self.cursor..(self.cursor + RECORDS).min(end) {
            if i < self.removed.len() {
                self.version.set(self.removed[i], None, &mut self.pages);
            } else {
                let (k, r) = &self.writes[i - self.removed.len()];
                self.version.set(*k, Some(r.clone()), &mut self.pages);
            }
        }
        self.cursor = (self.cursor + RECORDS).min(end);
        self.cursor == end
    }
    pub fn check_extent(&self) -> Result<()> {
        if self.version.extent > self.resident_limit {
            Err(storage::LIMIT.into())
        } else {
            Ok(())
        }
    }
    pub fn publish(&mut self) -> Publication {
        debug_assert_eq!(self.cursor, self.removed.len() + self.writes.len());
        let mut p = self.publication.take().expect("single commit");
        self.metrics.publish(&self.strikes);
        p.version = self.version.clone();
        p.version.projected = p.projection.take();
        p
    }
}
impl Publisher {
    #[cfg(test)]
    pub fn new(percent: u16) -> Self {
        Self::with_storage(percent, Default::default())
    }
    pub fn with_storage(percent: u16, storage: storage::Storage) -> Self {
        let mut batch = Batch::default();
        batch.live = true;
        Self {
            held: Default::default(),
            exit_ends: Vec::new(),
            storage,
            shelf: None,
            elements: Elements {
                attrs: declaration::Attributes::versioned(),
                ..Default::default()
            },
            root: None,
            batch,
            totals: Totals::default(),
            capacity: Default::default(),
            strikes: Default::default(),
            pages: Default::default(),
            budget: Budget(percent.into()),
        }
    }
    pub(crate) fn set_fonts(&mut self, catalog: text::Catalog) {
        // A cancelled first proof may have warmed a strike under the old registration.
        debug_assert!(self.root.is_none());
        self.batch.catalog = catalog.clone();
        self.strikes = text::Strikes::for_catalog(catalog);
    }
    pub(crate) fn fonts(&self) -> &text::Catalog {
        &self.strikes.catalog
    }
    pub(crate) fn has_root(&self) -> bool {
        self.root.is_some()
    }
    /// A font notice is not an authored edit. Reuse its occurrence keys, orders,
    /// input routes and revision; only a successfully proven draft can publish.
    pub(crate) fn prepare_fonts(
        &mut self,
        catalog: text::Catalog,
        scale: f32,
        height: Option<f32>,
    ) -> Result<Draft> {
        let rows = stream::Stream::bounded(0, &self.storage)?.finish()?;
        // Drop the exceptional whole-tree scratch at the end of this proof;
        // don't enlarge the ordinary sparse writer's persistent buffers.
        let normal = std::mem::take(&mut self.batch);
        self.batch.live = true;
        self.batch.catalog = catalog;
        let result = self.stage(rows, scale, height, || Ok(Default::default()));
        self.batch = normal;
        result
    }
    pub fn trim_if_pressured(&mut self) {
        if self.storage.trim_pages() {
            self.pages.trim();
        }
    }
    pub fn has_finished_exit(&self) -> bool {
        self.exit_ends.iter().any(|e| e.get().is_some())
    }
    pub fn cleanup(&mut self, scale: f32, height: Option<f32>) -> Result<Draft> {
        self.prepare_at(
            stream::Stream::bounded(0, &self.storage)?.finish()?,
            scale,
            height,
        )
    }
    pub fn collected(&mut self) {
        self.held.collect(&mut self.elements);
        self.pages.reclaim();
    }
    #[cfg(test)]
    pub fn prepare(&mut self, rows: stream::Rows, scale: f32) -> Result<Draft> {
        self.prepare_at(rows, scale, None)
    }
    pub fn prepare_at(
        &mut self,
        rows: stream::Rows,
        scale: f32,
        height: Option<f32>,
    ) -> Result<Draft> {
        self.prepare_with_frame(rows, scale, height, || Ok(Default::default()))
    }
    pub fn prepare_with_frame(
        &mut self,
        rows: stream::Rows,
        scale: f32,
        height: Option<f32>,
        shown: impl FnOnce() -> Result<ExitFrame>,
    ) -> Result<Draft> {
        let result = self.stage(rows, scale, height, shown);
        // Retire this proof in its own turn, even on refusal. A fitting edit
        // after a large upload must not have to clear the upload's workset.
        self.batch.reset();
        result
    }
    fn stage(
        &mut self,
        mut rows: stream::Rows,
        scale: f32,
        height: Option<f32>,
        shown: impl FnOnce() -> Result<ExitFrame>,
    ) -> Result<Draft> {
        // Reserve identity before staging. Cancellation does not consume it.
        let generation = self
            .elements
            .topology
            .checked_add(1)
            .ok_or("publication generation exhausted")?;
        self.held.collect(&mut self.elements);
        let b = &mut self.batch;
        let e = &mut self.elements;
        rows.validate(b, e, self.root, self.budget)?;
        let font_notice = !self.strikes.catalog.same(&b.catalog);
        // Ordinary edits stay sparse. Only an explicit font notice walks the
        // retained declaration, and only a newly known name can change ordinals.
        let _font_scratch = if font_notice {
            Some(rows.rebind_fonts(
                b,
                e,
                self.budget,
                b.catalog.family_count() != self.strikes.catalog.family_count(),
            )?)
        } else {
            None
        };
        let media = media::Changes::for_batch(e, b, |r| rows.raw(r), &rows.defs)?;
        if media.extent > self.storage.media.single_limit() {
            return Err(storage::LIMIT.into());
        }
        let departing = departing::Departure::prepare(b, e, &mut rows.document, shown)?;
        let mut t = self.totals;
        // Withdraw first: a batch may replace every one of the 64 font sizes.
        for s in &b.entries {
            if let Some(k) = e.live(s.id) {
                let a = &e.attrs[k];
                t.count(s.shape, a, e.raw(k), &e.slots[k].stats, false);
                for n in a.declared_font_sizes() {
                    t.sizes.remove(n);
                }
            }
        }
        let mut new = 0;
        for s in b.entries.iter_mut().filter(|s| s.attached) {
            let old = e.live(s.id);
            new += usize::from(old.is_none());
            if !font_notice
                && s.attrs
                    .as_ref()
                    .zip(old)
                    .is_some_and(|(&i, k)| e.raw(k) == rows.raw(&b.definitions[i].range))
            {
                s.attrs = None;
            }
            let (a, raw) = s.attrs.map_or_else(
                || {
                    let k = old.expect("kept input");
                    (&e.attrs[k], e.raw(k))
                },
                |i| {
                    let d = &mut b.definitions[i];
                    d.owners += 1;
                    (&d.attrs, rows.raw(&d.range))
                },
            );
            s.request_image = a.has_art()
                && old.is_none_or(|k| {
                    e.attrs[k].svg_expected != a.svg_expected
                        || e.attrs[k].image_src.differs(e.raw(k), a.image_src, raw)
                });
            t.count(s.shape, a, raw, &s.stats, true);
            for n in a.declared_font_sizes() {
                t.sizes.add(n)?;
            }
        }
        let tree = b.root_stats(e);
        check_declarations(t.nodes, t.raw, tree.mounts, media.bytes())?;
        t.words = if t.hosts != 0 {
            b.paragraph_words(e, t.words)
        } else {
            0
        };
        // Reserve fresh generational keys without removing any accepted key.
        // Abandoning a draft just returns these unpublished reservations.
        let overlap = e.slots.len() + new;
        if self.budget.capacity(overlap) > (256usize << 20) / (size_of::<Mount>() + 128) {
            return Err("live occurrence index exceeds storage limit".into());
        }
        if overlap > e.slots.capacity() {
            e.slots
                .try_reserve(self.budget.capacity(overlap) - e.slots.len())
                .map_err(pool::capacity_error)?;
        }
        e.ids.try_reserve(new).map_err(pool::capacity_error)?;
        pool::reserve(&mut e.free_indices, e.slots.capacity())?;
        // A refused/cancelled growth can leave spare allocation on the writer.
        // If no new keys will be issued, the accepted extent is still a proof
        // for every attachment in this edit (including sparse survivors).
        let mut strikes = if font_notice {
            text::Strikes::for_catalog(b.catalog.clone())
        } else {
            self.strikes.clone()
        };
        text::Strikes::with_images(&mut strikes, media.extent);
        let frame = tree.framed_candidate().then(|| b.framed_children(e));
        // Window admission promises fitting row substitutions with arbitrary
        // future glyphs, including rows that have never been visible. A cold
        // scaler query can allocate even for one id: keep these readers dense.
        let row_program =
            tree.prices_draw_window() || frame.is_some_and(|kids| tree.framed_rows(kids).is_some());
        let metrics = b.prepare_domains(
            e,
            &mut strikes,
            scale,
            t.scales,
            font_notice,
            (!row_program && !font_notice).then_some(&rows),
        )?;
        b.commit_strikes(&mut strikes);
        strikes.check_sample_room(tree.text_readers.sampled())?;
        if media.extent + strikes.media_credit() > self.storage.media.single_limit() {
            return Err(storage::LIMIT.into());
        }
        let framed = frame.and_then(|kids| tree.framed_port(kids, strikes.line_heights(), scale));
        // SlotMap 1.1 consumes its free list before appending. The largest
        // ever occupied length (including cancelled inserts) bounds every
        // possible old index. Do not copy its allocator doubling into each
        // layout map on disjoint list replacement.
        let keys = if new == 0 {
            self.capacity.key_slots
        } else if framed.is_some() {
            let needed = e.slots.issued.max(overlap);
            if needed > self.capacity.key_slots {
                needed.max(self.budget.capacity(t.nodes))
            } else {
                self.capacity.key_slots
            }
        } else {
            e.slots.capacity()
        };
        let resident = e.slots.len() - e.ids.len() + departing.members;
        let provision = |visual: Totals, stats: Subtree, framed| -> Result<_> {
            let demand = Capacity::for_tree(visual, keys, stats, framed, height, scale)?;
            let growth = self
                .capacity
                .grow(demand, self.budget)
                .or_else(|| font_notice.then_some(self.capacity));
            Ok((
                growth,
                growth
                    .map(|c| c.provision(&self.storage.workspace, &b.catalog))
                    .transpose()?,
            ))
        };
        let plain_workspace = (resident == 0)
            .then(|| provision(t, tree, framed))
            .transpose()?;
        const RECORD: usize = size_of::<Record>() + 32;
        // Keep document admission conservative: include logical raw bytes
        // even when a short payload fits inside Block.
        const BLOCK: usize = size_of::<Block>() + 48;
        let order_size = |edges: Edges<'_, u64>| {
            size_of::<Order>() + 64 + size_of_val(edges.keys) + edges.tags.len()
        };
        let touched = b.entries.len() + b.changed_input_bound();
        let shelf = match &self.shelf {
            Some(s) => Some(s.clone()),
            None if t.editors != 0 => Some(editor::Shelf::new(&mut rows.document)?),
            None => None,
        };
        let resident_limit = self
            .storage
            .document
            .single_limit()
            .saturating_sub(usize::from(shelf.is_some()) * editor::Shelf::CHARGE)
            .checked_sub(
                t.editors
                    .checked_mul(editor::RESIDENT)
                    .and_then(|n| n.checked_add(t.multiline.checked_mul(multiline::CACHE_BYTES)?))
                    .and_then(|n| n.checked_add(t.sliders.checked_mul(slider::RESIDENT)?))
                    .ok_or(storage::LIMIT)?,
            )
            .ok_or(storage::LIMIT)?;
        let roots = b.removal_roots();
        let slot_bytes = if roots.len() > 4 {
            32 + size_of::<u16>() * roots.len()
        } else {
            0
        };
        let descriptors = rows
            .document
            .reserve(256 + touched * 96 + size_of::<RootSlots>() + slot_bytes)?;
        let mut root_slots = RootSlots::with_capacity(roots.len());
        root_slots.extend(roots.iter().map(|s| s.old_ordinal));
        let (blocks_extent, metadata_extent) =
            b.definitions
                .iter()
                .filter(|d| d.owners != 0)
                .fold((0, 0), |(blocks, meta), d| {
                    (
                        blocks
                            + BLOCK
                            + rows.raw(&d.range).len()
                            + regular::Code::credit(&d.attrs, rows.raw(&d.range))
                            + d.keys.credit()
                            + d.attrs.states.credit(),
                        meta + d.attrs.states.metadata_credit(),
                    )
                });
        let orders_extent = b
            .entries
            .iter()
            .filter(|s| s.attached)
            .filter_map(|s| s.order)
            .map(|o| order_size(b.orders.get(o)))
            .sum::<usize>();
        let mut backing = rows
            .document
            .reserve(RECORD * touched + orders_extent + blocks_extent)?;
        let blocks: SmallVec<[_; 4]> = b
            .definitions
            .iter_mut()
            .map(|d| {
                (d.owners != 0).then(|| {
                    let raw = rows.take(&d.range);
                    let attrs = std::mem::take(&mut d.attrs);
                    let media = attrs
                        .image_src
                        .get(&raw)
                        .strip_prefix(&[4])
                        .and_then(|v| v.try_into().ok())
                        .map(|id| {
                            rows.defs
                                .get(id)
                                .or_else(|| e.media.find(id))
                                .expect("proven media")
                                .clone()
                        });
                    attrs
                        .states
                        .compile(&attrs, &raw, d.shape, &mut backing, &b.catalog);
                    let bindings = d.keys.compile(&raw, &mut backing);
                    let raw = regular::Code::new(&attrs, raw);
                    Arc::new(Block {
                        _grant: backing.split(BLOCK + raw.retained_bytes()),
                        bindings,
                        raw,
                        attrs,

                        media,
                        owners: d.owners.into(),
                    })
                })
            })
            .collect();
        // Prepare new text storage privately, before staging any live keys. Only
        // the installing tree can tell an echoed callback from a replacement.
        let fields = if t.editors == 0 {
            Vec::new()
        } else {
            b.entries
                .iter()
                .filter(|s| s.attached && s.shape.editor())
                .filter_map(|s| {
                    let d = blocks[s.attrs?].as_ref().unwrap();
                    let value = d.attrs.leaf.text().get(&d.raw);
                    if e.live(s.id).is_some_and(|k| e.text(k).as_bytes() == value) {
                        return None;
                    }
                    Some((
                        s.id,
                        s.inserted,
                        s.shape == Shape::Multiline,
                        std::str::from_utf8(value).expect("validated UTF-8"),
                    ))
                })
                .map(|(id, fresh, multi, value)| {
                    editor::Mounted::prepare(
                        value,
                        fresh,
                        multi,
                        shelf.as_ref().unwrap(),
                        &mut rows.document,
                    )
                    .map(|field| (id, field))
                })
                .collect::<Result<Vec<_>>>()?
        };
        let sliders = if t.sliders == 0 {
            Vec::new()
        } else {
            b.entries
                .iter()
                .filter(|s| s.attached && s.shape == Shape::Slider)
                .filter_map(|s| {
                    let block = blocks[s.attrs?].as_ref().unwrap();
                    let next = block
                        .attrs
                        .slider_params(&block.raw)
                        .expect("validated slider");
                    let old = e
                        .live(s.id)
                        .map(|k| e.attrs[k].slider_params(e.raw(k)).expect("accepted slider"));
                    (old != Some(next)).then_some((
                        s.id,
                        next,
                        old.is_none_or(|(r, _)| r != next.0),
                    ))
                })
                .map(|(id, (r, v), fresh)| {
                    slider::Mounted::prepare(r, v, fresh, &mut rows.document).map(|m| (id, m))
                })
                .collect::<Result<Vec<_>>>()?
        };
        let mut version = e.attrs.version.as_ref().unwrap().clone();
        // New definitions are private to this draft. An old block can only
        // lose owners. Price its final release once, independently of other
        // pinned roots; apply the decrements only after a successful commit.
        let old_blocks = b
            .entries
            .iter()
            .filter(|s| !s.attached || s.attrs.is_some())
            .filter_map(|s| version.get(e.live(s.id)?))
            .map(|r| &r.block);
        let n = old_blocks.clone().count();
        let withdrawal_grant = rows.document.reserve(n * size_of::<Arc<Block>>())?;
        let mut withdrawals = SmallVec::<[Arc<Block>; 4]>::with_capacity(n);
        withdrawals.extend(old_blocks.cloned());
        withdrawals.sort_unstable_by_key(Arc::as_ptr);
        version.extent += blocks_extent + metadata_extent;
        for group in withdrawals.chunk_by(Arc::ptr_eq) {
            let block = &group[0];
            if group.len() == block.owners.load(std::sync::atomic::Ordering::Relaxed) {
                version.extent -= block._grant.bytes()
                    + block.attrs.states.metadata_credit()
                    + block.attrs.states.credit()
                    + block.bindings.as_ref().map_or(0, |keys| keys.grant.bytes());
            }
        }
        let removed: Arc<[_]> = if root_slots.is_empty() {
            Arc::default()
        } else {
            b.removed_keys(e).collect()
        };
        let high = e.slots.len() + e.free_indices.len();
        let indices = departing
            .evicted
            .as_ref()
            .unwrap_or(&removed)
            .iter()
            .rev()
            .map(|&k| e.slots[k].index)
            .chain(e.free_indices.iter().rev().copied())
            .chain(high..)
            .take(new)
            .collect::<Vec<_>>();
        let inserted: Vec<Key> = b
            .entries
            .iter()
            .filter(|s| s.attached && s.inserted)
            .zip(indices)
            .map(|(s, index)| {
                let k = e.slots.insert(Mount::new(s.id, s.shape, index));
                e.ids.insert(s.id, k);
                k
            })
            .collect();
        // Kept siblings visited to prove a wide order aren't writes. Small
        // journals travel inline; fresh mounts provide a lower bound for
        // bulk uploads. All actual changes, including inherited inputs,
        // are still covered by the touched-record grant above.
        let mut writes = SmallVec::<[(Key, Arc<Record>); 4]>::with_capacity(new);
        let mut changes = SmallVec::with_capacity(new);
        let mut save = |k, r, art, membership| {
            if writes.len() == writes.capacity() {
                // Bound spill/slack by the same upper extent used for the
                // descriptors. Never size a sparse journal by root width.
                let more = writes.len().min(touched - writes.len());
                writes.reserve_exact(more);
                changes.reserve_exact(more);
            }
            writes.push((k, Arc::new(r)));
            changes.push(Change {
                key: k,
                art,
                membership,
            });
        };
        for s in b.entries.iter_mut().filter(|s| s.attached) {
            let k = e.ids[&s.id];
            let m = &e.slots[k];
            let old = version.get(k);
            let parent = s.parent.map(|p| e.ids[&p]);
            let inputs = s.inputs.unwrap_or(m.admitted);
            if s.attrs.is_none()
                && s.order.is_none()
                && old.is_some_and(|r| {
                    r.parent == parent
                        && r.slot == s.slot
                        && r.stats == s.stats
                        && r.inputs == inputs
                })
            {
                continue;
            }
            let block = s.attrs.take().map_or_else(
                || old.unwrap().block.clone(),
                |i| blocks[i].as_ref().unwrap().clone(),
            );
            let children = s.order.map_or_else(
                || old.unwrap().children.clone(),
                |order| {
                    let edges = b.orders.get(order);
                    Arc::new(Order {
                        keys: edges.keys.iter().map(|id| e.ids[id]).collect(),
                        tags: edges.tags.into(),
                        _grant: backing.split(order_size(edges)),
                    })
                },
            );
            let art = if s.request_image {
                ArtChange::Request
            } else if !block.attrs.has_art() && old.is_some_and(|r| r.block.attrs.has_art()) {
                ArtChange::Withdraw
            } else {
                ArtChange::Keep
            };
            let r = Record {
                _grant: backing.split(RECORD),
                frozen_style: 0,
                frozen: None,
                id: s.id,
                autofocus_mount: old.map_or_else(
                    || {
                        if block.attrs.autofocus && block.attrs.actions.focusable() {
                            generation
                        } else {
                            0
                        }
                    },
                    |r| r.autofocus_mount,
                ),
                shape: s.shape,
                parent,
                slot: s.slot,
                stats: s.stats,
                inputs,
                index: m.index,
                block,
                children,
            };
            save(k, r, art, s.membership);
        }
        for (id, inputs) in b.changed_inputs().filter(|(id, _)| b.get(*id).is_none()) {
            let k = e.ids[&id];
            let old = version.get(k).unwrap();
            let r = Record {
                _grant: backing.split(RECORD),
                frozen_style: 0,
                frozen: None,
                id,
                shape: old.shape,
                autofocus_mount: old.autofocus_mount,
                parent: old.parent,
                slot: old.slot,
                stats: old.stats,
                index: old.index,
                block: old.block.clone(),
                children: old.children.clone(),
                inputs,
            };
            save(k, r, ArtChange::Keep, false);
        }
        let root = b.root.map(|id| e.ids[&id]);
        #[cfg(feature = "bench-diagnostics")]
        if std::env::var_os("ROWS_LISTENER_LEDGER").is_some() {
            // Bound input fields across retained record versions, definition
            // scratch and shared blocks. Count each allocation site once per
            // draft, not each Arc reference. Even keeping all three drafts'
            // records/blocks alive cannot exceed their cumulative production.
            let records: usize = writes
                .iter()
                .map(|(_, r)| r.stats.listener_summary_bytes() + size_of_val(&r.autofocus_mount))
                .sum();
            let a = Attrs::default();
            let flags =
                size_of_val(&a.actions) + size_of_val(&a.autofocus) + size_of_val(&a.scroll.emit);
            let blocks: usize = blocks
                .iter()
                .flatten()
                .map(|b| flags + b.raw.capacity())
                .sum(); // even non-listener raw bytes
            let defs = b.definitions.capacity() * flags;
            eprintln!("listener_draft records={records} blocks={blocks} definitions={defs}");
        }
        let mut visual = t;
        let mut visual_strikes = strikes.clone();
        let build = || -> Result<_> {
            if let Some(pair) = plain_workspace {
                return Ok((None, pair));
            }
            writes.sort_unstable_by_key(|(k, _)| *k);
            let public = |k: Key| {
                let m = e.slots.get(k)?;
                if m.private() || b.get(m.id).is_some_and(|s| !s.attached) {
                    return None;
                }
                writes
                    .binary_search_by_key(&k, |(key, _)| *key)
                    .ok()
                    .map(|i| &writes[i].1)
                    .or_else(|| version.get(k))
            };
            let groups = self.held.branches().chain(departing.branches.iter());
            let projection = departing::project(
                groups,
                public,
                &mut visual,
                &mut visual_strikes,
                &mut rows.document,
            )?;
            if media.extent + visual_strikes.media_credit() > self.storage.media.single_limit() {
                return Err(storage::LIMIT.into());
            }
            let stats = root
                .and_then(|k| projection.as_ref()?.records.get(&k))
                .map_or(tree, |r| r.stats);
            if stats.height > MAX_DEPTH {
                return Err(format!("visual tree depth exceeds {MAX_DEPTH}"));
            }
            visual_strikes.check_sample_room(stats.text_readers.sampled())?;
            let mut demand = visual;
            demand.nodes = demand.nodes.max(t.nodes + resident);
            Ok((projection, provision(demand, stats, None)?))
        };
        let (projection, (growth, workspace)) = match build() {
            Ok(v) => v,
            Err(e2) => {
                for k in inserted {
                    e.remove_mount(k);
                }
                return Err(e2);
            }
        };
        let resident_limit =
            resident_limit.saturating_sub(projection.as_ref().map_or(0, |v| v.resident_extent()));
        let exit_ends = projection
            .iter()
            .flat_map(|p| p.branches.iter().map(|b| b.done.clone()))
            .collect();
        let publication = Some(Publication {
            generation,
            _descriptors: descriptors,
            projection,
            root,
            version: Records::default(),
            changes,
            fields,
            sliders,
            removed: removed.clone(),
            root_slots,
            workspace,
            totals: visual,
            scale,
            strikes: visual_strikes,
        });
        if let Err(error) = self.pages.reserve(
            removed
                .iter()
                .copied()
                .chain(writes.iter().map(|(k, _)| *k)),
            &mut rows.document,
        ) {
            for k in inserted {
                e.remove_mount(k);
            }
            return Err(error);
        }
        let pages = std::mem::take(&mut self.pages);
        Ok(Draft {
            metrics,
            exit_ends,
            held: departing.holds,
            evicted: departing.evicted,
            shelf,
            publication,
            withdrawals,
            _withdrawals: withdrawal_grant,
            resident_limit,
            version,
            pages,
            writes,
            cursor: 0,
            inserted,
            removed,
            media,
            defs: rows.defs,
            growth,
            root,
            totals: t,
            strikes,
        })
    }
    /// Maintain only the writer's lookup and capacity proofs here. The NIF
    /// already applied the declaration; no consumer ever reapplies the wire.
    pub fn release(&mut self, d: Draft, committed: bool) {
        let e = &mut self.elements;
        self.pages = d.pages;
        if !committed {
            // There may never be another collection after a cancellation.
            // Drop private reserves before announcing credit, not on the next edit.
            self.pages.trim();
            for k in d.inserted {
                e.remove_mount(k);
            }
            return;
        }
        for group in d.withdrawals.chunk_by(Arc::ptr_eq) {
            group[0]
                .owners
                .fetch_sub(group.len(), std::sync::atomic::Ordering::Relaxed);
        }
        self.exit_ends = d.exit_ends;
        self.held.commit(d.held, e);
        for &k in d.evicted.as_ref().unwrap_or(&d.removed).iter() {
            let m = e.remove_mount(k);
            e.free_indices.push(m.index);
        }
        e.free_indices
            .truncate(e.free_indices.len().saturating_sub(d.inserted.len()));
        e.topology += 1;
        for (k, r) in d.writes {
            let m = &mut e.slots[k];
            m.parent = r.parent;
            m.slot = r.slot;
            m.admitted = r.inputs;
            m.stats = r.stats;
        }
        d.media.install(&d.defs, e);
        e.attrs.version = Some(d.version);
        self.root = d.root;
        self.totals = d.totals;
        self.shelf = d.shelf;
        self.batch.catalog = d.strikes.catalog.clone();
        self.strikes = d.strikes;
        if let Some(g) = d.growth {
            self.capacity = g;
        }
        #[cfg(feature = "bench-diagnostics")]
        if std::env::var_os("ROWS_LISTENER_LEDGER").is_some() {
            let slots = self.listener_slots();
            let bytes: usize = slots.iter().map(|(n, stride)| n * stride).sum();
            eprintln!(
                "committed listener slots (writer mounts, writer edits, current immutable records): {slots:?}"
            );
            eprintln!("listener_writer nodes={} bytes={bytes}", self.totals.nodes);
        }
    }
    #[cfg(test)]
    pub(in crate::tree) fn set_test_generation(&mut self, n: u64) {
        self.elements.topology = n;
    }
    #[cfg(any(test, feature = "bench-diagnostics"))]
    pub(in crate::tree) fn listener_slots(&self) -> [(usize, usize); 3] {
        let stride = Subtree::default().listener_summary_bytes();
        [
            (self.elements.slots.capacity(), stride),
            (self.batch.entries.capacity(), stride),
            (self.totals.nodes, stride),
        ]
    }
    #[cfg(test)]
    pub fn apply(&mut self, wire: &[u8], scale: f32) -> Result<Publication> {
        self.apply_at(wire, scale, None)
    }
    #[cfg(test)]
    pub fn apply_at(
        &mut self,
        wire: &[u8],
        scale: f32,
        height: Option<f32>,
    ) -> Result<Publication> {
        self.apply_with_frame(wire, scale, height, Default::default())
    }
    #[cfg(test)]
    pub(in crate::tree) fn apply_with_frame(
        &mut self,
        wire: &[u8],
        scale: f32,
        height: Option<f32>,
        frame: ExitFrame,
    ) -> Result<Publication> {
        let mut stream = stream::Stream::bounded(wire.len(), &self.storage)?;
        for (i, part) in wire.chunks(stream::CHUNK).enumerate() {
            stream.push(i * stream::CHUNK, part)?;
        }
        let mut d = self.prepare_with_frame(stream.finish()?, scale, height, || Ok(frame))?;
        while !d.apply_slice() {}
        if let Err(e) = d.check_extent() {
            self.release(d, false);
            return Err(e);
        }
        let p = d.publish();
        self.release(d, true);
        Ok(p)
    }
}
impl Publication {
    // Only the old accepted tree identifies these occurrences. None is a
    // viewport retirement, never a site at which to retain a visual.
    pub(in crate::tree) fn departures<'a>(
        &'a self,
        e: &'a Elements,
    ) -> impl Iterator<Item = (Key, Option<FormerEdge>)> + 'a {
        self.removed
            .iter()
            .zip(&self.root_slots)
            .filter_map(|(&k, &index)| {
                let m = e.slots.get(k)?;
                Some((
                    k,
                    m.parent
                        .map(|p| (Attachment(p, e.slots[p].attachment), m.slot, index)),
                ))
            })
    }
    #[cfg(any(test, feature = "bench-diagnostics"))]
    pub(in crate::tree) fn listener_handoff(&self, installed: &Tree) -> [usize; 2] {
        // Sample before inheriting or dropping any arrays. A scene pin or a
        // second handle to a grant is not a second set of layout slots.
        let bytes = |tree: &Tree| {
            tree.listener_slots()
                .iter()
                .map(|(n, stride)| n * stride)
                .sum()
        };
        [bytes(installed), self.workspace.as_deref().map_or(0, bytes)]
    }
    #[cfg(test)]
    pub fn install(self, t: &mut Tree) {
        self.install_at(t, std::time::Instant::now());
    }
    #[cfg(test)]
    pub(in crate::tree) fn install_at(self, t: &mut Tree, at: std::time::Instant) {
        self.install_with_display(t, at, |_| None);
    }
    pub(crate) fn install_with_display(
        self,
        t: &mut Tree,
        at: std::time::Instant,
        displayed_width: impl Fn(Key) -> Option<f64>,
    ) {
        #[cfg(feature = "bench-diagnostics")]
        if t.root.is_some() && std::env::var_os("ROWS_LISTENER_LEDGER").is_some() {
            let [old, new] = self.listener_handoff(t);
            eprintln!(
                "listener_handoff nodes={} old={old} new={new}",
                self.totals.nodes
            );
        }
        let previous = t.elements.attrs.version.clone().unwrap_or_default();
        let lost_navigation = self.departures(&t.elements).any(|(k, _)| {
            t.elements.slots[k]
                .stats
                .affects_navigation(t.layers.has_hover_styles)
        });
        let rebuild = self.workspace.is_some();
        if let Some(mut workspace) = self.workspace {
            let e = &mut t.elements;
            for &k in e.attrs.active.keys() {
                if e.attrs.authored(k).states.art {
                    e.images.remove(k);
                }
            }
            workspace
                .elements
                .images
                .inherit(&mut t.elements.images, &self.version);
            workspace
                .layers
                .scroll
                .inherit(&mut t.layers.scroll, &self.version);
            workspace.elements.sliders.extend(
                t.elements
                    .sliders
                    .drain()
                    .filter(|(k, _)| self.version.public(*k).is_some()),
            );
            workspace.elements.editor_focus = t
                .elements
                .editor_focus
                .filter(|a| self.version.public(a.0).is_some());
            workspace.elements.editors.extend(
                t.elements
                    .editors
                    .drain()
                    .filter(|(k, _)| self.version.public(*k).is_some())
                    .map(|(k, mut v)| {
                        if let Some(c) = &mut v.wrap {
                            c.get_mut().basis = None;
                        }
                        (k, v)
                    }),
            );
            workspace
                .elements
                .attrs
                .motion
                .inherit(&mut t.elements.attrs.motion, &self.version);
            workspace.output.fits.advance_from(&t.output.fits);
            *t = *workspace;
        }
        let e = &mut t.elements;
        // The old branch summary covers descendants, including a listener on a
        // paintless child. Never substitute the surviving parent's new summary.
        t.layers.navigation_changed |= lost_navigation;
        for &k in self.removed.iter() {
            if self.version.get(k).is_some() {
                if e.slots.contains_key(k) {
                    e.privatize(k);
                    e.attrs.motion.withdraw(k, &mut e.slots[k].change);
                }
            } else if e.slots.contains_key(k) {
                t.layers.exits.bind(k, false, false);
                t.layers.evict(k);
                t.output.forget_material(k);
                e.evict(k);
            }
        }
        if let Some(p) = &previous.projected {
            for b in &p.branches {
                let k = b.root();
                if self
                    .version
                    .projected
                    .as_ref()
                    .is_some_and(|p| p.branch(k).is_none() && p.records.contains_key(&k))
                {
                    if e.slots.contains_key(k) {
                        e.privatize(k);
                        e.attrs.motion.withdraw(k, &mut e.slots[k].change);
                    } else {
                        e.attrs.motion.remove(k);
                    }
                }
            }
            for k in p
                .records
                .keys()
                .copied()
                .filter(|k| self.version.get(*k).is_none())
            {
                if e.slots.contains_key(k) {
                    t.layers.exits.bind(k, false, false);
                    t.layers.evict(k);
                    t.output.forget_material(k);
                    e.evict(k);
                }
            }
        }
        let old = e
            .attrs
            .version
            .replace(self.version.clone())
            .unwrap_or_default();
        e.topology = self.generation;
        e.attrs.motion.generation = self.generation;
        // Backgrounds can disappear without detaching their hosts. Withdraw
        // subscriptions before adding any new ones within the reserved count.
        if !rebuild && e.images.active != 0 {
            for c in self.changes.iter() {
                if (c.art == ArtChange::Withdraw
                    || !e.attrs.active.is_empty() && e.attrs.active.contains_key(&c.key))
                    && !self
                        .version
                        .get(c.key)
                        .unwrap()
                        .block
                        .styled(e.attrs.active.get(&c.key).copied().unwrap_or(0))
                        .has_art()
                {
                    e.withdraw_art(c.key);
                }
            }
        }
        // Withdraw before adding: replacements may reuse the entire admitted bank.
        if !rebuild && e.attrs.motion.has_tracks() {
            for c in self.changes.iter() {
                if self
                    .version
                    .get(c.key)
                    .is_some_and(|r| !r.stats.mounted_enter && !r.block.attrs.animation.sampled())
                    && e.slots.contains_key(c.key)
                {
                    e.attrs.motion.withdraw(c.key, &mut e.slots[c.key].change);
                }
            }
        }
        let mut bind = |c: Change| {
            let k = c.key;
            let r = self.version.get(k).unwrap();
            let private = self.version.projected.is_some() && self.version.public(k).is_none();
            t.layers.exits.bind(
                k,
                !private && (r.block.attrs.animation.has_exit() || r.stats.captures_fill()),
                !private && r.block.attrs.animation.has_exit(),
            );
            t.layers.exits.changed_branch(k, &old, &self.version);
            if !e.slots.contains_key(k) {
                let id = if private { 0 } else { r.id };
                e.slots.cache(k, Mount::new(id, r.shape, r.index));
                if !private {
                    e.ids.insert(id, k);
                }
            }
            let m = &mut e.slots[k];
            if !private {
                e.attrs.motion.bind(
                    k,
                    &r.block,
                    &mut m.change,
                    at,
                    r.stats.mounted_enter && previous.get(k).is_none(),
                    || {
                        if r.block.attrs.motion_effect == MotionEffect::ChangeWidth {
                            previous.get(k).and_then(|r| {
                                if r.stats.fill_enter() {
                                    displayed_width(k).map(Length::Px)
                                } else {
                                    r.stats
                                        .unchanged_enter_width()
                                        .then_some(r.block.attrs.sizing.width)
                                }
                            })
                        } else {
                            None
                        }
                    },
                );
            }
            if (m.parent, m.slot) != (r.parent, r.slot) {
                m.change.old_parent.get_or_insert((m.parent, m.slot));
            }
            if !m.change.cold && m.change.before.is_none() {
                m.change.style_before = e.attrs.active.get(&k).copied().unwrap_or(0);
                m.change.before = old.get(k).cloned();
            }
            m.parent = r.parent;
            m.slot = r.slot;
            m.stats = r.stats;
            m.admitted = r.inputs;
            m.change.membership |= c.membership;
            let active = e.attrs.active.get(&k).copied().unwrap_or(0);
            if active != 0 {
                e.attrs.motion.select_colors(k, active);
            }
            let request = if active != 0
                && let Some(prev) = old.get(k)
            {
                let a = prev.block.styled(active);
                let b = r.block.styled(active);
                b.has_art()
                    && (a.svg_expected != b.svg_expected
                        || a.image_src
                            .differs(&prev.block.raw, b.image_src, &r.block.raw))
            } else {
                c.art == ArtChange::Request
            };
            if private {
                if let Some(source) = r.frozen.as_ref().and_then(|f| f.look.image.as_ref())
                    && let Some(old) = e.images.freeze(k, source)
                {
                    e.slots[k].change.image.get_or_insert(old);
                }
            } else if request || rebuild && r.block.attrs.has_art() && !e.images.bound(k) {
                e.images.request(k);
            }
            e.touch(k);
        };
        if rebuild {
            self.version.each(|key, _| {
                bind(Change {
                    key,
                    art: ArtChange::Keep,
                    membership: false,
                })
            });
        }
        if !rebuild {
            for p in [previous.projected.as_ref(), self.version.projected.as_ref()]
                .into_iter()
                .flatten()
            {
                for &key in p.records.keys().filter(|k| self.version.get(**k).is_some()) {
                    bind(Change {
                        key,
                        art: ArtChange::Keep,
                        membership: true,
                    });
                }
            }
        }
        self.changes.iter().copied().for_each(bind);
        if let Some(p) = &self.version.projected {
            for b in &p.branches {
                let k = b.root();
                let prior = e.attrs[k].clone();
                let r = self.version.get(k).unwrap();
                e.attrs.motion.bind_exit(
                    k,
                    (&b.policy, r.block.styled(r.frozen_style)),
                    b.from,
                    &b.done,
                    &mut e.slots[k].change,
                    at,
                );
                if prior.offset != e.attrs[k].offset
                    || prior.opacity != e.attrs[k].opacity
                    || prior.sizing != e.attrs[k].sizing
                    || prior.reveals_size() != e.attrs[k].reveals_size()
                {
                    t.layers.invalidate_attrs(e, k, &prior, &r.block.raw);
                }
                e.touch(k);
            }
        }
        for (id, mut slider) in self.sliders {
            let k = e.ids[&id];
            if e.sliders
                .get(&k)
                .is_none_or(|old| slider.replaces(old, std::time::Instant::now()))
            {
                e.sliders.insert(k, slider);
                t.layers.navigation_changed = true;
            }
        }
        for (id, mut field) in self.fields {
            let k = e.ids[&id];
            if e.editors
                .get(&k)
                .is_none_or(|old| field.replaces(old, std::time::Instant::now()))
            {
                e.editors.insert(k, field);
                t.layers.navigation_changed = true;
                t.layers.text_changed(k, e);
            }
        }
        if t.layers.parts.is_framed() {
            let port = e.children(self.root.expect("funded frame"))[1];
            t.layers.parts.rebind_frame(e, port);
        }
        // A display resize may have rebased the prior turn to a different
        // scale. Restore this version's proofs before preparing another epoch.
        if !rebuild && t.layers.prepared_scale != self.scale {
            t.layers.exits.invalidate();
            self.version.each(|k, r| e.slots[k].admitted = r.inputs);
        }
        t.output.cancel_fits(e);
        t.output.scrolls = self.totals.scrolls;
        t.layers.has_hover_styles = self.root.is_some_and(|k| {
            e.slots[k].stats.hit.mouse_mask() & interaction::Actions::STYLE_OVER != 0
        });
        t.root = self.root;
        t.layers.prepared_scale = self.scale;
        t.layers.text.install_strikes(self.strikes);
        t.layers.text.sizes = self.totals.sizes;
        t.layers.scale_declarations = self.totals.scales;
        t.layers.text_count = self.totals.texts;
        t.layers.paragraphs.hosts = self.totals.hosts;
        t.layers.paragraphs.words = self.totals.words;
        e.images.active = self.totals.images;
    }
}

#[cfg(test)]
mod hit_pricing {
    use super::*;

    #[test]
    #[ignore = "set ROWS_BASE_PRICE=1 and ROWS_WIRE to a saved full upload"]
    fn profile_base_workspace_wire() {
        let wire = std::fs::read(std::env::var_os("ROWS_WIRE").expect("ROWS_WIRE")).unwrap();
        assert!(std::env::var_os("ROWS_BASE_PRICE").is_some());
        match Publisher::new(80).apply_at(&wire, 1., Some(176.)) {
            Ok(_) => eprintln!("accepted"),
            Err(e) if e == storage::LIMIT => eprintln!("refused"),
            Err(e) => panic!("{e}"),
        }
    }

    // Price the unchanged public benchmark wire even when a different part
    // of the workspace prevents installing it. No workspace/reader created.
    #[test]
    #[ignore = "set ROWS_WIRE to the bench/clickable_rows_memory.exs 20k full upload"]
    fn price_clickable_rows_wire() {
        let wire = std::fs::read(std::env::var_os("ROWS_WIRE").expect("ROWS_WIRE")).unwrap();
        let mut batch = Batch::default();
        let e = Elements::default();
        let b = Budget(80);
        batch.validate(&e, None, &wire, b).unwrap();
        if wire[4] == 11 {
            assert_eq!(batch.definitions.len(), 20_003);
            assert_eq!(
                batch
                    .definitions
                    .iter()
                    .filter(|d| d.shape == Shape::Row)
                    .count(),
                1
            );
        }
        eprintln!(
            "staged records={}/{} x {} B, definitions={}/{} x {} B; mount={} B, change={} B (includes neither raw bytes nor orders/workspace)",
            batch.entries.len(),
            batch.entries.capacity(),
            size_of::<batch::Edit>(),
            batch.definitions.len(),
            batch.definitions.capacity(),
            size_of::<batch::Definition>(),
            size_of::<Mount>(),
            size_of::<changes::Change>()
        );
        let root = batch.root_stats(&e);
        let mut t = Totals::default();
        for s in &batch.entries {
            let d = &batch.definitions[s.attrs.unwrap()];
            t.count(s.shape, &d.attrs, &wire[d.range.clone()], &s.stats, true);
        }
        assert_eq!((t.nodes, t.scrolls, t.hosts), (60_001, 1, 0));
        let sites = paint::Sites::new(t.nodes, t.scrolls, t.images, root.escapes);
        let hit = paint::HitDemand::new(root, sites, t.words, false, None, 1.);
        let draw = root.window_draw_demand(None, 1.).unwrap();
        assert_eq!(
            (
                draw.records,
                draw.saved.commands,
                draw.saved.ids,
                draw.saved.positions,
                draw.nodes,
                (
                    draw.compiler.commands,
                    draw.compiler.ids,
                    draw.compiler.positions
                ),
                draw.intervals
            ),
            (24, 96, 120, 120, 146, (4, 15, 15), [1, 4])
        );
        assert_eq!(
            (
                hit.flat,
                hit.scratch,
                hit.frozen,
                hit.ordinals,
                hit.members,
                sites.instances
            ),
            (4, 2, 0, 0, 7, 0)
        );
        eprintln!(
            "20k flat item backing: {} B; compiler item backing: {} B; selected-member page credits: {} B",
            b.capacity(hit.flat) * paint::HitDemand::bank_unit(SESSION_READERS),
            b.capacity(hit.scratch) * paint::HitDemand::bank_unit(0),
            paint::member_credits(b.capacity(hit.members), 5, Budget(0))
        );
    }
}
