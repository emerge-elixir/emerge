//! A cut ends public ownership immediately. A departing visual can outlive
//! that edit. Keep just its immutable records and original allocator slots,
//! not a preceding Records root (which would pin unrelated media and pages).
use super::*;

use crate::tree::declaration::DepartingBranch as Branch;
use base_price::{array, hash};
fn credit(n: u128) -> Result<usize> {
    usize::try_from(n).map_err(|_| storage::LIMIT.into())
}

// A node is prepared before commit, then moved onto the writer's pending
// list without allocating. The consumer owns the other Arc to this branch;
// neither scene readers nor public IDs participate in allocator retirement.
#[derive(Default)]
pub(super) struct Holds(Option<Box<Link>>);
struct Link {
    branch: Arc<Branch>,
    next: Holds,
}
impl Drop for Holds {
    fn drop(&mut self) {
        while let Some(mut head) = self.0.take() {
            self.0 = head.next.0.take();
        }
    }
}
impl Holds {
    pub(super) fn commit(&mut self, mut staged: Self, e: &mut Elements) {
        while let Some(mut link) = staged.0.take() {
            for k in link.branch.keys() {
                e.withdraw_name(k);
            }
            staged.0 = link.next.0.take();
            link.next.0 = self.0.take();
            self.0 = Some(link);
        }
    }
    pub(super) fn collect(&mut self, e: &mut Elements) {
        let mut cursor = &mut self.0;
        while let Some(link) = cursor.as_ref() {
            if Arc::strong_count(&link.branch) == 1 {
                let mut link = cursor.take().unwrap();
                for k in link.branch.keys() {
                    let m = e.remove_mount(k);
                    e.free_indices.push(m.index);
                }
                *cursor = link.next.0.take();
            } else {
                cursor = &mut cursor.as_mut().unwrap().next.0;
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Departure {
    pub(super) holds: Holds,
    pub(super) branches: Vec<Arc<Branch>>,
    pub(super) evicted: Option<Arc<[Key]>>,
    pub(super) members: usize,
}
impl Departure {
    pub(super) fn prepare(
        b: &Batch,
        e: &Elements,
        q: &mut storage::Allowance,
        shown: impl FnOnce() -> Result<ExitFrame>,
    ) -> Result<Self> {
        let roots = b.removal_roots().iter().filter(|s| s.ghost);
        if roots.clone().next().is_none() {
            return Ok(Self::default());
        }
        let frame = shown()?;
        if !roots.clone().any(|s| frame.get(e.ids[&s.id]).is_some()) {
            return Ok(Self::default());
        }
        let sites = b.removal_roots();
        let _scratch = q.reserve(credit(hash::<true, (Option<Key>, bool), usize>(
            sites.len() as u128,
        ))?)?;
        let mut earlier = HashMap::<(Option<Key>, bool), usize>::with_capacity(sites.len());
        let roots = sites.iter().filter_map(|s| {
            let k = e.ids[&s.id];
            let m = &e.slots[k];
            let removed = earlier.entry((m.parent, m.slot.is_some())).or_default();
            let ordinal = usize::from(s.old_ordinal).saturating_sub(*removed);
            *removed += 1;
            s.ghost
                .then(|| {
                    frame
                        .member(k)
                        .and_then(|_| frame.get(k))
                        .map(|from| (k, ordinal, s.old_ordinal, from))
                })
                .flatten()
        });
        let records = e.attrs.version.as_ref().unwrap();
        let mut holds = Holds::default();
        let mut members = 0;
        let branches = roots
            .map(|(root, ordinal, sequence, from)| {
                let shown = frame.member(root).expect("installed exit record");
                let n = shown.record.stats.count;
                // Includes the consumer handle, writer link and the writer's
                // private slot, which is not part of the public occurrence count.
                let grant = q.reserve(
                    size_of::<Link>()
                        + size_of::<Branch>()
                        + 160
                        + n * (size_of::<(Key, Arc<Record>)>() + size_of::<Mount>() + 128),
                )?;
                let r = records.get(root).unwrap();
                let mut capture = Capture {
                    batch: b,
                    e,
                    frame: &frame,
                    entries: Vec::with_capacity(n),
                    loans: Vec::new(),
                    quota: q,
                };
                let role = e.slots[root]
                    .parent
                    .filter(|&p| e.slots[p].shape == Shape::Slider && e.slots[root].slot.is_none())
                    .map(|_| usize::from(sequence));
                let inherited = frame
                    .inherited(root)
                    .filter(|_| r.block.attrs.exit_inks.has(regular::Material::Font));
                capture.branch(root, role, inherited)?;
                let from = from.for_cut(&r.block, r.stats.enter_axes(), &capture.entries[0].1)?;
                let loans = capture.loans.into_boxed_slice();
                let entries = capture.entries.into_boxed_slice();
                let owned = (!loans.is_empty()).then(|| {
                    entries
                        .iter()
                        .map(|&(k, _)| k)
                        .filter(|k| !e.slots[*k].private())
                        .collect()
                });
                members += entries.len();
                let branch = Arc::new(Branch {
                    policy: r.block.clone(),
                    _loans: loans,
                    owned,
                    ordinal,
                    cut: (e.topology, sequence),
                    from,
                    done: Default::default(),
                    members: entries,
                    _grant: grant,
                });
                holds.0 = Some(Box::new(Link {
                    branch: branch.clone(),
                    next: Holds(holds.0.take()),
                }));
                Ok(branch)
            })
            .collect::<Result<Vec<_>>>()?;
        let _scratch = q.reserve(credit(hash::<true, Key, ()>(2 * members as u128))?)?;
        let private: std::collections::HashSet<_> =
            branches.iter().flat_map(|b| b.keys()).collect();
        let evicted = Some(b.removed_keys(e).filter(|k| !private.contains(k)).collect());
        Ok(Self {
            holds,
            branches,
            evicted,
            members,
        })
    }
}

// Consume the installed preorder once. A reused name, an already retired
// generation or a child claimed on a different edge cannot be resurrected.
struct Capture<'a> {
    batch: &'a Batch,
    frame: &'a ExitFrame,
    e: &'a Elements,
    entries: Vec<(Key, Arc<Record>)>,
    loans: Vec<Arc<Branch>>,
    quota: &'a mut storage::Allowance,
}
impl Capture<'_> {
    fn kept(&self, k: Key, parent: Key) -> bool {
        self.frame.member(k).is_some_and(|v| {
            self.e.slots.get(k).is_some_and(|m| {
                ((v.private && m.private())
                    || (m.id == v.record.id && self.batch.get(m.id).is_some_and(|s| s.ghost)))
                    && m.parent == Some(parent)
                    && m.slot == v.record.slot
            })
        })
    }
    fn branch(
        &mut self,
        k: Key,
        slider_role: Option<usize>,
        inherited: Option<&motion::exit::Inherited>,
    ) -> Result<Subtree> {
        let m = self.frame.member(k).unwrap();
        let r = &m.record;
        let i = self.entries.len();
        self.entries.push((k, r.clone()));
        let edges = r.children.edges();
        let stats = edges
            .owned()
            .filter_map(|(slot, c)| self.kept(c, k).then_some((slot, c)))
            .count();
        let order = if stats == edges.keys.len() {
            r.children.clone()
        } else {
            let near = edges.nearby().filter(|&(_, c)| self.kept(c, k)).count();
            // Borrow only membership inputs, not the quota, while streaming old order.
            let grant = self.quota.reserve(
                size_of::<Order>() + 160 + stats * size_of::<Key>() + near * size_of::<Slot>(),
            )?;
            let keys = edges
                .keys
                .iter()
                .copied()
                .filter(|&c| self.kept(c, k))
                .collect();
            let tags = edges
                .nearby()
                .filter_map(|(slot, c)| self.kept(c, k).then_some(slot))
                .collect();
            Arc::new(Order {
                keys,
                tags,
                _grant: grant,
            })
        };
        let stats = order
            .edges()
            .owned()
            .try_fold(Subtree::default(), |s, (slot, c)| {
                let role = (r.shape == Shape::Slider && slot.is_none()).then(|| {
                    self.frame
                        .member(c)
                        .and_then(|m| m.record.frozen.as_ref()?.look.slider_role)
                        .unwrap_or_else(|| {
                            edges
                                .children()
                                .iter()
                                .take_while(|&&key| key != c)
                                .filter(|&&key| self.frame.member(key).is_some_and(|m| !m.private))
                                .count()
                        })
                });
                self.branch(c, role, None)
                    .map(|child| s.including(slot, child))
            })?;
        let loan = m
            .loan
            .as_ref()
            .map(|loan| loan.upgrade().expect("resident private branch"));
        let plain;
        let visual = match self.frame.visual(k) {
            None if inherited.is_some() => {
                plain = motion::exit::Visual::default();
                Some(&plain)
            }
            v => v,
        };
        let block = if let Some(v) = visual {
            v.freeze(
                r,
                m.mask,
                self.frame.values.as_ref().and_then(|values| values.get(k)),
                loan.as_ref().map(|branch| branch.policy.as_ref()),
                inherited,
                self.quota,
            )?
        } else {
            r.block.clone()
        };
        if let Some(loan) = loan {
            self.loans.push(loan);
        }
        let stats = stats.with_layout(r.shape, &block.attrs)?;
        if slider_role.is_some()
            || visual.is_some()
            || !Arc::ptr_eq(&order, &r.children)
            || stats != r.stats
            || m.mask != 0
        {
            let mut next = revise(r, order, stats, r.inputs, m.mask, self.quota)?;
            let copy = Arc::get_mut(&mut next).unwrap();
            copy.block = block;
            let mut look = visual.map(|v| v.look.clone()).unwrap_or_default();
            look.slider_role = slider_role;
            if look != motion::exit::Look::default() {
                copy.frozen = Some(Arc::new(motion::exit::Frozen {
                    look,
                    grant: self.quota.reserve(size_of::<motion::exit::Frozen>() + 64)?,
                }));
            }
            self.entries[i].1 = next;
        }
        Ok(stats)
    }
}

impl Holds {
    pub(super) fn branches(&self) -> impl Iterator<Item = &Arc<Branch>> + Clone {
        std::iter::successors(self.0.as_deref(), |l| l.next.0.as_deref()).map(|l| &l.branch)
    }
}

/// Produce the visual version for the actor, not a second authored tree.
/// Most records (including the departing leaves) travel by Arc. Only records
/// with changed orders, inherited inputs or ancestor summaries need rewriting.
pub(super) fn project<'a>(
    groups: impl Iterator<Item = &'a Arc<Branch>> + Clone,
    public: impl Fn(Key) -> Option<&'a Arc<Record>>,
    t: &mut Totals,
    strikes: &mut Arc<text::Strikes>,
    quota: &mut storage::Allowance,
) -> Result<Option<Arc<declaration::Projected>>> {
    // Snapshot completion once. A terminal installation may race this proof;
    // its revision must use one consistent set for demand, orders and clocks.
    let count = groups.clone().count();
    let branch_room = array::<true, Arc<Branch>>(count as u128);
    let handle_grant = quota.reserve(credit(branch_room)?)?;
    let mut branches = Vec::with_capacity(count);
    branches.extend(
        groups
            .filter(|b| b.done.get().is_none() && public(b.host()).is_some())
            .cloned(),
    );
    t.dynamic += branches.len(); // running exits inside another owner also need installed pose receipts
    let nodes = branches.iter().map(|b| b.members.len()).sum::<usize>();
    if nodes == 0 {
        return Ok(None);
    }
    let mut paths = 0usize;
    for b in &branches {
        let mut p = Some(b.host());
        while let Some(k) = p {
            paths += 1;
            p = public(k).expect("attached ancestor").parent;
        }
    }
    // Map slots, changed paths, edge insertions, inherited domains and strike
    // scratch. The potentially wide replacement orders have individual grants.
    let n = nodes as u128;
    let p = paths as u128;
    let g = branches.len() as u128;
    let backing = hash::<true, Key, Arc<Record>>(n + p)
        + array::<true, Arc<std::sync::OnceLock<std::time::Instant>>>(2 * g)
        + 128;
    let grant = quota.reserve(credit(backing)?)?;
    // Distinct host lists grow geometrically, at most four initial cells
    // per host plus twice the total insertions. Sorting distinct ancestors
    // is in place; sort ties on an explicit sequence for the ghost order.
    let _scratch = quota.reserve(credit(
        hash::<true, Key, Vec<&Branch>>(g)
            + array::<true, (usize, Key)>(p)
            + g * array::<true, &Branch>(6)
            + array::<true, text::StrikeDelta>(2 * n)
            + array::<true, text::StrikeKey>(n),
    )?)?;
    let mut map = HashMap::<Key, Arc<Record>>::with_capacity(nodes + paths);
    let mut hosts = HashMap::<Key, Vec<&Branch>>::with_capacity(branches.len());
    let mut ancestors = Vec::with_capacity(paths);
    let mut deltas = Vec::with_capacity(nodes);
    let mut fonts = strikes.font_demand();
    let mut style_fonts = false;
    for b in &branches {
        let host = b.host();
        hosts.entry(host).or_default().push(b);
        let mark = ancestors.len();
        let mut p = Some(host);
        while let Some(k) = p {
            ancestors.push((0usize, k));
            p = public(k).unwrap().parent;
        }
        for (i, p) in ancestors[mark..].iter_mut().rev().enumerate() {
            p.0 = i;
        }
        // The current policy may introduce a transform not present in the
        // installed declaration. Reserve its private plane even at identity.
        if b.policy.attrs.exit_transforms != 0 && !b.members[0].1.block.attrs.priced_pose() {
            t.poses += 1;
        }
        // A square, solid root may need a material for its first rounded
        // sample, even without any swatches. Price the shared slot only once.
        let swatches = b.from.swatch_bytes();
        if b.policy.attrs.radius_exit() || swatches.is_some() {
            t.materials += usize::from(!b.members[0].1.block.attrs.priced_material());
            t.material_bytes += swatches.unwrap_or_default();
        }
        for (k, r) in &b.members {
            let a = &r.block.attrs;
            t.count(r.shape, a, &r.block.raw, &r.stats, true);
            if r.shape == Shape::TextInput {
                t.frozen_single += 1;
                t.frozen_bytes = t
                    .frozen_bytes
                    .checked_add(a.leaf.text().get(&r.block.raw).len())
                    .ok_or(storage::LIMIT)?;
            }

            let parent = r.parent.unwrap();
            let parent = map.get(&parent).or_else(|| public(parent)).unwrap();
            if r.shape == Shape::Text
                && r.slot.is_none()
                && ((parent.shape == Shape::Paragraph && a.float_side().is_none())
                    || (parent.shape == Shape::El
                        && parent.slot.is_none()
                        && parent.block.attrs.float_side().is_none()
                        && parent
                            .parent
                            .and_then(|k| map.get(&k).or_else(|| public(k)))
                            .is_some_and(|p| p.shape == Shape::Paragraph)))
            {
                t.words += usize::from(a.words.max(1));
            }
            let inputs = parent.inputs.ordinary(r.slot.is_none()).child(
                a,
                r.shape,
                t.scales != 0,
                &r.stats,
            )?;
            if *k == b.root() {
                if !scale::pixels(ENTER_OFFSET_LIMIT, inputs.scale).is_finite() {
                    return Err("exit translation exceeds device range".into());
                }
                // A new destination may never have been admitted at the
                // scale of the frozen root or its new ancestor path.
                let policy = &b.policy.attrs;
                let upper = inputs.upper_scale.max(inputs.scale);
                if policy.radius_exit()
                    && !scale::pixels(policy.largest_length_px, upper).is_finite()
                {
                    return Err("exit corner radius exceeds device range".into());
                }
                if policy.exit_inks.has(regular::Material::Shadows)
                    && !scale::pixels(4. * policy.decor.max_shadow.max(a.decor.max_shadow), upper)
                        .is_finite()
                {
                    return Err("exit shadow exceeds device range".into());
                }
            }
            if a.states.fonts.any() {
                fonts.update(a.states.fonts.at(inputs.scale), true)?;
                style_fonts = true;
            }
            if r.shape.uses_glyphs() {
                deltas.push((None, Some(inputs.into())));
            }
            let next = if r.inputs == inputs {
                r.clone()
            } else {
                revise(
                    r,
                    r.children.clone(),
                    r.stats,
                    inputs,
                    r.frozen_style,
                    quota,
                )?
            };
            map.insert(*k, next);
        }
    }
    ancestors.sort_unstable_by(|a, b| b.cmp(a));
    ancestors.dedup();
    for (_, k) in ancestors {
        let r = public(k).unwrap();
        let order = if let Some(mut inserts) = hosts.remove(&k) {
            // Former index counts public edges only; never let a newly mounted
            // child of the same name displace its predecessor at that index.
            inserts.sort_unstable_by_key(|b| (b.members[0].1.slot.is_some(), b.ordinal, b.cut));
            let edges = r.children.edges();
            let n = edges.keys.len() + inserts.len();
            let near = edges.tags.len()
                + inserts
                    .iter()
                    .filter(|b| b.members[0].1.slot.is_some())
                    .count();
            let mut add = inserts.into_iter().peekable();
            let mut live = edges.owned().peekable();
            let mut ordinal = [0; 2];
            let merged = std::iter::from_fn(|| {
                let side = live.peek().map(|(slot, _)| slot.is_some());
                if let Some(b) = add.peek()
                    && {
                        let near = b.members[0].1.slot.is_some();
                        side.is_none_or(|s| {
                            (s && !near) || s == near && ordinal[s as usize] >= b.ordinal
                        })
                    }
                {
                    let b = add.next().unwrap();
                    return Some((b.members[0].1.slot, b.root()));
                }
                let (slot, k) = live.next()?;
                ordinal[slot.is_some() as usize] += 1;
                Some((slot, k))
            });
            make_order(merged, n, near, quota)?
        } else {
            r.children.clone()
        };
        let stats = summarize(r, &order, |c| {
            map.get(&c).or_else(|| public(c)).unwrap().stats
        })?;
        if r.stats != stats || !Arc::ptr_eq(&r.children, &order) {
            map.insert(k, revise(r, order, stats, r.inputs, r.frozen_style, quota)?);
        }
    }
    if !deltas.is_empty() {
        if style_fonts || strikes.styled() {
            *strikes = Arc::new(strikes.with_fonts(fonts, &deltas)?);
        } else {
            let s = Arc::make_mut(strikes);
            s.prepare(&deltas, &mut Vec::new())?;
            s.commit(&deltas);
        }
    }
    branches.sort_unstable_by_key(|b| b.root());
    Ok(Some(Arc::new(declaration::Projected {
        _handles: handle_grant,
        branches,
        records: map,
        _grant: grant,
    })))
}
fn make_order(
    edges: impl Iterator<Item = (Option<Slot>, Key)>,
    n: usize,
    near: usize,
    q: &mut storage::Allowance,
) -> Result<Arc<Order>> {
    let grant =
        q.reserve(size_of::<Order>() + 160 + n * size_of::<Key>() + near * size_of::<Slot>())?;
    let (keys, tags) = edges.fold(
        (Vec::with_capacity(n), Vec::with_capacity(near)),
        |(mut keys, mut tags), (slot, k)| {
            keys.push(k);
            if let Some(s) = slot {
                tags.push(s);
            }
            (keys, tags)
        },
    );
    Ok(Arc::new(Order {
        keys: keys.into(),
        tags: tags.into(),
        _grant: grant,
    }))
}
fn summarize(r: &Record, order: &Order, stats: impl Fn(Key) -> Subtree) -> Result<Subtree> {
    Subtree {
        mounted_enter: r.stats.mounted_enter,
        enter_geometry: r.stats.enter_geometry,
        ..Subtree::over(order.edges().owned().map(|(s, c)| (s, stats(c))))
    }
    .with_layout(r.shape, &r.block.attrs)
}
fn revise(
    r: &Record,
    children: Arc<Order>,
    stats: Subtree,
    inputs: scale::Inputs,
    frozen_style: u8,
    q: &mut storage::Allowance,
) -> Result<Arc<Record>> {
    Ok(Arc::new(Record {
        _grant: q.reserve(size_of::<Record>() + 32)?,
        frozen_style,
        frozen: r.frozen.clone(),
        id: r.id,
        shape: r.shape,
        index: r.index,
        autofocus_mount: r.autofocus_mount,
        parent: r.parent,
        slot: r.slot,
        block: r.block.clone(),
        children,
        stats,
        inputs,
    }))
}
