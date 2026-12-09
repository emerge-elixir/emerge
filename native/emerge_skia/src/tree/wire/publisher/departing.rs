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
                .then(|| frame.get(k).map(|from| (k, ordinal, s.old_ordinal, from)))
                .flatten()
        });
        let records = e.attrs.version.as_ref().unwrap();
        let mut holds = Holds::default();
        let mut members = 0;
        let branches = roots
            .map(|(root, ordinal, sequence, from)| {
                // El exits are flat. Row receipts also preserve nested order,
                // declarations and the displayed state of passive controls.
                // A leaf claimed by a new parent is not part of this visual.
                let children = e.children(root);
                let departing = children
                    .iter()
                    .copied()
                    .filter(|k| b.get(e.slots[*k].id).is_some_and(|s| s.ghost));
                let displayed = frame.members(root);
                let n = displayed.map_or_else(|| 1 + departing.clone().count(), <[_]>::len);
                // Includes the consumer handle, writer link and the writer's
                // private slot, which is not part of the public occurrence count.
                let grant = q.reserve(
                    size_of::<Link>()
                        + size_of::<Branch>()
                        + 160
                        + n * (size_of::<(Key, Arc<Record>)>() + size_of::<Mount>() + 128),
                )?;
                let r = records.get(root).unwrap();
                let from = from.for_cut(&r.block, r.stats.enter_axes())?;
                let entries: Box<[(Key, Arc<Record>)]> = if let Some(displayed) = displayed {
                    let mut capture = Capture {
                        batch: b,
                        e,
                        entries: Vec::with_capacity(n),
                        quota: q,
                    };
                    capture.branch(&mut displayed.iter(), true, Some(r))?;
                    capture.entries.into_boxed_slice()
                } else {
                    let captured = if n == 1 + children.len() {
                        r.clone()
                    } else {
                        let order = make_order(departing.clone().map(|k| (None, k)), n - 1, 0, q)?;
                        let stats = summarize(r, &order, |c| records.get(c).unwrap().stats)?;
                        revise(r, order, stats, r.inputs, r.frozen_style, q)?
                    };
                    std::iter::once((root, captured))
                        .chain(departing.map(|k| (k, records.get(k).unwrap().clone())))
                        .collect()
                };
                members += entries.len();
                let branch = Arc::new(Branch {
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
    e: &'a Elements,
    entries: Vec<(Key, Arc<Record>)>,
    quota: &'a mut storage::Allowance,
}
impl Capture<'_> {
    fn branch(
        &mut self,
        rows: &mut std::slice::Iter<motion::exit::Member>,
        attached: bool,
        root: Option<&Arc<Record>>,
    ) -> Result<Option<(Key, Subtree)>> {
        let member = rows.next().expect("displayed preorder");
        let k = member.key;
        let shown = &member.record;
        let keep = attached
            && self.e.slots.get(k).is_some_and(|m| {
                m.id == shown.id
                    && (root.is_some() || m.parent == shown.parent)
                    && self.batch.get(m.id).is_some_and(|s| s.ghost)
            });
        let i = self.entries.len();
        let r = root.unwrap_or(shown);
        if keep {
            self.entries.push((k, r.clone()));
        }
        let children = shown
            .children
            .edges()
            .children()
            .iter()
            .map(|_| self.branch(rows, keep, None))
            .filter_map(Result::transpose)
            .collect::<Result<arrayvec::ArrayVec<_, { motion::exit::ROW_MEMBERS }>>>()?;
        if !keep {
            return Ok(None);
        }
        let same = r
            .children
            .edges()
            .keys
            .iter()
            .copied()
            .eq(children.iter().map(|&(k, _)| k));
        let order = if same {
            r.children.clone()
        } else {
            make_order(
                children.iter().map(|&(k, _)| (None, k)),
                children.len(),
                0,
                self.quota,
            )?
        };
        let stats = Subtree {
            mounted_enter: r.stats.mounted_enter,
            enter_geometry: r.stats.enter_geometry,
            ..Subtree::over(children.iter().map(|(_, stats)| (None, *stats)))
        }
        .with_layout(r.shape, &r.block.attrs)?;
        if !same || stats != r.stats || member.mask != 0 {
            self.entries[i].1 = revise(r, order, stats, r.inputs, member.mask, self.quota)?;
        }
        Ok(Some((k, stats)))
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
        for (k, r) in &b.members {
            let a = &r.block.attrs;
            // Broader owners need their own resource-domain proof. Never use
            // admission headroom as an implicit grant for a departing editor,
            // port, media source or a font-changing state override.
            if !matches!(
                r.shape,
                Shape::El | Shape::Text | Shape::Empty | Shape::Row | Shape::Paragraph
            ) || a.states.fonts.any()
                || a.possible_art()
                || a.scroll.tracked()
                || a.layout_scale.is_some()
                || a.changes_size() && (*k != b.root() || !a.exit_captures_change())
            {
                return Err("unsupported visual exit subtree".into());
            }
            t.count(r.shape, a, r.block.raw.len(), &r.stats, true);
            if r.shape == Shape::Text
                && r.parent
                    .and_then(|k| map.get(&k))
                    .is_some_and(|p| p.shape == Shape::Paragraph)
            {
                t.words += usize::from(a.words.max(1));
            }
            for n in a.declared_font_sizes() {
                t.sizes.add(n)?;
            }
            let parent = r.parent.unwrap();
            let parent = map.get(&parent).or_else(|| public(parent)).unwrap();
            let inputs = parent.inputs.ordinary(r.slot.is_none()).child(
                a,
                r.shape,
                t.scales != 0,
                &r.stats,
            )?;
            if *k == b.root() && !scale::pixels(ENTER_OFFSET_LIMIT, inputs.scale).is_finite() {
                return Err("exit translation exceeds device range".into());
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
        if strikes.styled() {
            *strikes = Arc::new(strikes.with_fonts(strikes.font_demand(), &deltas)?);
        } else {
            let s = Arc::make_mut(strikes);
            s.prepare(&deltas, &mut Vec::new())?;
            s.commit(&deltas);
        }
    }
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
