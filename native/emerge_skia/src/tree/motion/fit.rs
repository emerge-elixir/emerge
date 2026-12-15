//! Fit independently offered dimensions into effective attributes before
//! invalidation. The endpoint solver owns sibling division, never placement.
use super::*;
use changes::WrapFit;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Request {
    ParentBox(Key),
    CellBox(Key),
    Natural(Key, usize),
    Offer(Key, usize),
    Pool(Key, usize),
    Change(Key, usize),
}
pub(super) type Member = (Request, Key);
impl Track {
    fn curve_axis(&self) -> Option<usize> {
        if let Property::Enter(s, _, _) = &self.property
            && s.fill_scalar
        {
            return self.pose.motion_effect.keyframe_axis();
        }
        if self.fill_entrance() && self.pose.motion_effect == MotionEffect::RowKeyframes(false) {
            return Some(0);
        }
        if !matches!(
            self.property,
            Property::Regular(_) | Property::NaturalStart(..)
        ) {
            return None;
        }
        let effect = self.source.attrs.motion_effect;
        match effect {
            MotionEffect::ReflowDriver(a) | MotionEffect::NaturalParent(a) => Some(a as usize),
            _ => effect.viewport_axis().or(effect.keyframe_axis()),
        }
    }
    pub(super) fn fitted(&self) -> Option<(usize, f64)> {
        let i = self.curve_axis()?;
        match self.pose.sizing.axis(i) {
            Length::Px(v) => Some((i, v)),
            _ => None,
        }
    }
}
impl Elements {
    fn fit_box(&mut self, k: Key, viewport: [f32; 2]) {
        let t = &self.attrs.motion.tracks[&k];
        let MotionEffect::BoxKeys(goal) = t.source.attrs.motion_effect else {
            unreachable!()
        };
        let scale = self.layout_scale(k);
        let start = t.source.attrs.pixel_keys().map(|n| scale::pixels(n, scale));
        let to = if self.slots[k].shape == Shape::El {
            let p = self.layout_parent(k).expect("validated linear parent");
            let main = usize::from(self.slots[p].shape == Shape::Column);
            let mut room = std::array::from_fn(|i| {
                self.curve_inner(p, i, viewport)
                    .expect("paired parent offer")
            });
            room[main] = shapes::FillShares::endpoint_split(
                self,
                p,
                room[main],
                main,
                self.layout_scale(p),
                |_| Length::Fill,
            )
            .unwrap()
            .share(1.);
            room
        } else if goal == BoxGoal::Fill {
            viewport
        } else {
            // Passive fill has no natural extent. The moving child contributes
            // its first keys, not a forecast or its last sampled box.
            let child = self
                .children(k)
                .iter()
                .copied()
                .find(|&c| {
                    matches!(
                        self.attrs.authored(c).motion_effect,
                        MotionEffect::BoxKeys(_)
                    )
                })
                .unwrap();
            self.attrs
                .authored(child)
                .pixel_keys()
                .map(|n| scale::pixels(n, self.layout_scale(child)))
        };
        let spec = t.property.spec().unwrap();
        let phase = t.current.value().unwrap();
        let old = t.pose.pixel_keys();
        for i in 0..2 {
            let value = spec.pool_sample_since(phase, [start[i], to[i]], 0.);
            if f64::from(value) / f64::from(scale) != old[i] && self.slots[k].change.prior.empty() {
                self.slots[k].change.prior = changes::Prior::BoxSize(old);
            }
            self.install_length(k, i, value);
        }
    }
    // Admission propagates independent offers only through fixed dimensions
    // and unary/cross fill. Never substitute a viewport for an unknown offer.
    fn curve_offer(&self, k: Key, axis: usize, viewport: [f32; 2]) -> Option<f32> {
        let Some(p) = self.layout_parent(k) else {
            return self.slots[k].parent.is_none().then_some(viewport[axis]);
        };
        self.curve_inner(p, axis, viewport)
    }
    fn curve_inner(&self, k: Key, i: usize, viewport: [f32; 2]) -> Option<f32> {
        let b = self.attrs[k].sizing;
        let s = self.layout_scale(k);
        let outer = match b.axis(i) {
            Length::Px(px) => scale::pixels(px, s),
            Length::Fill => self.curve_offer(k, i, viewport)?,
            _ => return None,
        };
        Some(self.curve_room(k, i, outer, s))
    }
    fn curve_room(&self, k: Key, i: usize, outer: f32, s: f32) -> f32 {
        let pad = self.attrs[k].sizing.padding;
        let (a, b) = if i == 0 {
            (pad[3], pad[1])
        } else {
            (pad[0], pad[2])
        };
        (outer - (scale::pixels(a, s) + scale::pixels(b, s))).max(0.)
    }
    pub(in crate::tree) fn prior_length(&mut self, k: Key, i: usize, l: Length) {
        if self.slots[k].change.prior.empty() {
            if let Length::Px(v) = l {
                self.slots[k].change.prior = changes::Prior::Length(i as u8, v);
            } else {
                self.slots[k].change.prior = changes::Prior::Authored;
            }
        }
        self.touch(k);
    }
    pub(in crate::tree) fn install_length(&mut self, k: Key, i: usize, device: f32) {
        let v = f64::from(device) / f64::from(self.layout_scale(k));
        let t = self.attrs.motion.tracks.get_mut(&k).unwrap();
        let old = t.pose.sizing.axis(i);
        if old != Length::Px(v) {
            fields::Field::ALL[i].write(v, &mut t.pose);
            self.prior_length(k, i, old);
        }
    }
    // A natural endpoint is an operand, not this owner's effective extent.
    // Refresh it when ordinary child measurement (or width-dependent reflow)
    // supplies a different value. This runs before the owner consumes its attrs.
    pub(in crate::tree) fn measured_length_operand(
        &mut self,
        k: Key,
        i: usize,
        content: f32,
        vp: Rect,
    ) {
        let t = self
            .attrs
            .motion
            .tracks
            .get_mut(&k)
            .expect("regular content owner");
        if t.intrinsic_operand.replace(Some(content)) == Some(content) {
            return;
        }
        t.allocation = None;
        let p = self.layout_parent(k).unwrap();
        let inner = self
            .curve_inner(p, i, [vp.width, vp.height])
            .expect("independent pool offer");
        // A content key has a single active owner in its admitted pool.
        shapes::FillShares::prepare_regular(self, p, inner, i, k, |_, _| content);
        let scale = self.layout_scale(k);
        let n = self.attrs.motion.allocation_charge(k, scale).unwrap();
        let t = self.attrs.motion.tracks.get_mut(&k).unwrap();
        fields::Field::ALL[i].write(f64::from(n) / f64::from(scale), &mut t.pose);
    }
    fn retire_distributed_fields(&mut self) {
        // Withdraw borrowed fields before fitting changed memberships. A passive
        // cell owns neither the clock nor a receipt. Do not retain old aliases.
        let mut dist = std::mem::take(&mut self.attrs.motion.distributed);
        dist.retain(|&c, (p, i, a)| {
            let keep = self
                .slots
                .get(c)
                .is_some_and(|s| !s.private() && s.parent == Some(*p) && s.slot.is_none())
                && self.attrs.motion.tracks.get(p).is_some_and(|t| {
                    t.source.attrs.motion_effect == MotionEffect::NaturalParent(*i as u8)
                        && self.slots[*p].stats.children.passive_fills(*i as u8)
                });
            if !keep && self.slots.get(c).is_some_and(|s| !s.private()) {
                self.prior_length(c, *i, a.sizing.axis(*i));
            }
            keep
        });
        self.attrs.motion.distributed = dist;
    }
    fn index_length_curves(&self, jobs: &mut Vec<Member>) {
        jobs.clear();
        jobs.extend(self.attrs.motion.tracks.iter().filter_map(|(&k, t)| {
            if self.slots[k].private() {
                return None;
            }
            let a = &t.source.attrs;
            if matches!(a.motion_effect, MotionEffect::BoxKeys(_)) {
                return Some((
                    if self.slots[k].shape == Shape::El {
                        Request::CellBox(k)
                    } else {
                        Request::ParentBox(k)
                    },
                    k,
                ));
            }
            if let Some(i) = a.reflow_driver() {
                return Some((Request::Offer(k, i), k));
            }
            if let Some(i) = a.shared_change_axis() {
                return self.layout_parent(k).map(|p| (Request::Change(p, i), k));
            }
            let i = t.curve_axis()?;
            // Slider Flow owns the rail extent. Its regular clock still samples
            // and retires, but there is no sibling allocation to fit.
            if i == 0 && self.parent_shape(k) == Some(Shape::Slider) {
                return None;
            }
            let request = if matches!(a.motion_effect, MotionEffect::NaturalParent(_)) {
                Some(Request::Natural(k, i))
            } else if a.direct_offer_axis(|| self.parent_shape(k)).is_some() {
                Some(Request::Offer(k, i))
            } else {
                self.layout_parent(k).map(|p| Request::Pool(p, i))
            }?;
            Some((request, k))
        }));
        // A newly declared fill change has no clock until its joint goal is known.
        if self.attrs.version.is_some() && self.attrs.motion.sizes.funded() {
            jobs.extend(self.touched.iter().filter_map(|&k| {
                if self.slots[k].private() || self.attrs.motion.tracks.contains_key(&k) {
                    return None;
                }
                let i = self.attrs.authored(k).shared_change_axis()?;
                self.layout_parent(k).map(|p| (Request::Change(p, i), k))
            }));
        }
        jobs.sort_unstable();
    }
    fn fit_natural_curve(&mut self, k: Key, i: usize) {
        let stats = self.slots[k].stats;
        let passive = stats.direct == 2 && stats.children.passive_fills(i as u8);
        // A passive fill cell contributes its independent fixed child;
        // a looping dimension contributes the first pixel key, not a
        // previous sample. All other admitted leaves have a literal
        // charge (an empty fill has zero intrinsic extent).
        let extent = |e: &Self, c| {
            let leaf = if passive { e.children(c)[0] } else { c };
            let a = &e.attrs[leaf];
            let s = e.layout_scale(leaf);
            if a.loop_axis() == Some(i) || a.motion_effect.literal_axis() == Some(i) {
                e.attrs.motion.first_pixel(leaf, s)
            } else {
                a.sizing.axis(i).resolve(0., || s)
            }
        };
        let natural = self.children(k).iter().map(|&c| extent(self, c)).sum();
        let n = self
            .attrs
            .motion
            .natural_parent(k, natural, self.layout_scale(k));
        self.install_length(k, i, n);
        if passive {
            let u = self.attrs.motion.distribution(k);
            for ix in 0..2 {
                let c = self.children(k)[ix];
                let basis = extent(self, c);
                let v = match u {
                    0. => basis,
                    1. => n / 2.,
                    u => basis + (n / 2. - basis) * u,
                };
                let v = f64::from(v) / f64::from(self.layout_scale(c));
                let old = self.attrs[c].sizing.axis(i);
                if old != Length::Px(v) {
                    self.prior_length(c, i, old);
                }
                let mut a = self.attrs.authored(c).clone();
                fields::Field::ALL[i].write(v, &mut a);
                self.attrs.motion.distributed.insert(c, (k, i, a));
            }
        }
    }
    // Only on a publication: inspect its existing journal, not every child of
    // every wrapping pool. Membership, gaps and authored charges can change a
    // goal line; a paint edit or a child's sampled width cannot.
    // A qualified mixed forecast has zero gaps and zero goal minima: its
    // allocation is exactly one linear pool even when the displayed cells wrap.
    pub(in crate::tree) fn partitions_wrap(&self, p: Key) -> bool {
        let m = &self.slots[p];
        m.shape == Shape::WrappedRow
            && m.stats.children.regular_width()
            && !(m.stats.mixed_wrap() && m.stats.single_forecast_line(self.attrs.authored(p)))
    }
    fn invalidate_wrap_operands(&mut self) {
        let Some(v) = &self.attrs.version else { return };
        for &k in &self.touched {
            let m = &self.slots[k];
            if self.partitions_wrap(k) {
                let changed = m.change.cold
                    || m.change.before.as_ref().is_some_and(|old| {
                        let r = v.get(k).unwrap();
                        !Arc::ptr_eq(&old.children, &r.children)
                            || old.block.attrs.sizing.spacing[0] != r.block.attrs.sizing.spacing[0]
                    });
                if changed {
                    self.slots[k].change.wrap_operand = WrapFit::Partition;
                }
            } else if let Some(p) = self.layout_parent(k)
                && self.partitions_wrap(p)
            {
                let changed = m.change.before.as_ref().is_some_and(|old| {
                    let a = self.attrs.authored(k);
                    !old.block.attrs.sizing.width.same_split(
                        &old.block.raw,
                        a.sizing.width,
                        &v.get(k).unwrap().block.raw,
                    ) || old.block.attrs.motion_effect.keyframe_axis()
                        != a.motion_effect.keyframe_axis()
                });
                if changed {
                    self.slots[p].change.wrap_operand = WrapFit::Partition;
                }
            }
        }
    }
    fn fit_pool(&mut self, p: Key, i: usize, inner: f32, members: &[Member]) {
        let basis = (
            self.topology,
            inner.to_bits(),
            self.layout_scale(p).to_bits(),
        );
        if self.partitions_wrap(p) {
            if self.slots[p].change.wrap_operand == WrapFit::Partition
                || members.iter().any(|&(_, c)| {
                    self.attrs
                        .motion
                        .wrap_basis(c)
                        .is_none_or(|b| (b.1, b.2) != (basis.1, basis.2))
                })
            {
                // Refit once at parent Measure, after *all* independent content
                // charges (including new labels or a new binding) are available.
                self.slots[p].change.wrap_operand = WrapFit::Partition;
                self.touch(p);
            } else if members.iter().any(|&(_, c)| {
                self.attrs.motion.forecast_region(c).is_some()
                    && self.attrs.motion.allocation(c).is_none()
            }) {
                self.slots[p].change.wrap_operand = WrapFit::Forecast;
                self.touch(p);
            } else {
                self.write_wrap_samples(members, |e, c, old| e.prior_length(c, 0, old));
            }
            return;
        }
        // A cycle boundary on any owner invalidates the interval. Freeze
        // the whole group's current charges before changing any of them.
        if self.slots[p].stats.children.projected_pair {
            for &(_, k) in members {
                let t = &self.attrs.motion.tracks[&k];
                if !t.pose.cross_keys() {
                    continue;
                }
                let spec = t.property.spec().unwrap();
                let s = self.layout_scale(k);
                let from = t.source.attrs.pixel_keys()[1 - i];
                let to = spec.cross_end(&t.source.raw);
                let n = spec.pool_sample_since(
                    t.current.value().unwrap(),
                    [from, to].map(|v| scale::pixels(v, s)),
                    0.,
                );
                self.attrs
                    .motion
                    .tracks
                    .get_mut(&k)
                    .unwrap()
                    .remember(&mut self.slots[k].change);
                self.install_length(k, 1 - i, n);
            }
        }
        let owner = members
            .iter()
            .map(|&(_, c)| c)
            .find(|&c| self.attrs.motion.allocation(c) != Some(basis))
            .unwrap_or(members[0].1);
        shapes::FillShares::prepare_regular(self, p, inner, i, owner, |e, c| {
            e.attrs
                .motion
                .tracks
                .get(&c)
                .and_then(|t| t.intrinsic_operand.get())
                .unwrap_or_else(|| e.attrs[c].sizing.axis(i).resolve(0., || e.layout_scale(c)))
        });
        for &(_, c) in members {
            let n = self
                .attrs
                .motion
                .allocation_charge(
                    c,
                    if self.slots[c].stats.enter_geometry & Subtree::ENTER_SCALE != 0 {
                        self.layout_scale(p)
                    } else {
                        self.layout_scale(c)
                    },
                )
                .expect("fitted owner");
            self.install_length(c, i, n);
        }
    }
    fn write_wrap_samples(
        &mut self,
        members: &[Member],
        mut changed: impl FnMut(&mut Self, Key, Length),
    ) {
        let m = &self.attrs.motion;
        // At joint release return actual fill minima, not rounded pixel shares.
        let release = members.iter().all(|&(_, c)| {
            let t = &m.tracks[&c];
            t.source.attrs.loop_axis() == Some(0) || t.terminal && !t.holding_at(m.sampled_at)
        });
        for &(_, c) in members {
            let width = if release && self.attrs.authored(c).loop_axis() != Some(0) {
                self.attrs.motion.pool_lengths(c)[1]
            } else {
                let scale = self.layout_scale(c);
                let charge = self
                    .attrs
                    .motion
                    .allocation_charge(c, scale)
                    .expect("fitted wrap owner");
                Length::Px(f64::from(charge) / f64::from(scale))
            };
            let track = self.attrs.motion.tracks.get_mut(&c).unwrap();
            let old = std::mem::replace(&mut track.pose.sizing.width, width);
            if old != width {
                changed(self, c, old);
            }
        }
    }
    pub(in crate::tree) fn refit_wrap(&mut self, p: Key, layers: &mut Layers) -> bool {
        let work = std::mem::take(&mut self.slots[p].change.wrap_operand);
        if !self.partitions_wrap(p) {
            return false;
        }
        let jobs = std::mem::take(&mut self.attrs.motion.fits);
        let request = Request::Pool(p, 0);
        let start = jobs.partition_point(|j| j.0 < request);
        let rest = &jobs[start..];
        let members = &rest[..rest.partition_point(|j| j.0 == request)];
        let mut changed = false;
        if !members.is_empty() {
            let vp = layers.viewport;
            let inner = self
                .curve_inner(p, 0, [vp.width, vp.height])
                .expect("independent wrap offer");
            let basis = (
                self.topology,
                inner.to_bits(),
                self.layout_scale(p).to_bits(),
            );
            let measured = |c| layers.measured_wrap_width(c);
            if self.slots[p].stats.mixed_wrap() {
                let owners = members.iter().map(|&(_, c)| c);
                let peer = owners
                    .clone()
                    .find(|&c| self.attrs.authored(c).loop_axis() == Some(0))
                    .expect("one loop in a mixed pool");
                let region = (work == WrapFit::Forecast)
                    .then(|| self.attrs.motion.forecast_region(peer).unwrap());
                shapes::FillShares::wrapped_forecast(
                    self,
                    p,
                    peer,
                    owners.filter(|&c| c != peer),
                    basis,
                    region,
                    measured,
                );
            } else {
                shapes::FillShares::wrapped_forward(self, p, basis, measured);
            }
            self.write_wrap_samples(members, |e, c, _| {
                // Only empty El owners change width here. Flow reads the
                // split even when releasing to fill leaves measured width zero.
                changed = true;
                layers.exits.visual_changed(c);
                layers.enqueue(layers::Pass::Measure, c, e);
                layers.enqueue(layers::Pass::Flow, c, e);
            });
            if changed {
                layers.enqueue(layers::Pass::Measure, p, self);
                layers.enqueue(layers::Pass::Flow, p, self);
            }
        }
        self.attrs.motion.fits = jobs;
        changed
    }
    pub(in crate::tree) fn fit_length_curves(&mut self, viewport: [f32; 2]) {
        let view = [viewport[0], viewport[1], self.sample_domain.0].map(f32::to_bits);
        let rebuild = self.attrs.motion.fit_topology != Some(self.topology);
        if !rebuild
            && (self.attrs.motion.fits.is_empty()
                || view == self.attrs.motion.fit_view
                    && !self.touched.iter().any(|&k| {
                        !matches!(self.attrs[k].motion_effect, MotionEffect::PaintOnly(_))
                    }))
        {
            return;
        }
        let prior = std::mem::replace(&mut self.attrs.motion.fit_view, view);
        let mut jobs = std::mem::take(&mut self.attrs.motion.fits);
        if rebuild {
            self.retire_distributed_fields();
            self.index_length_curves(&mut jobs);
            for &(_, k) in &jobs {
                self.reconcile_pair(k);
            }
            let has_wrap_pool = jobs.iter().any(
                |(request, _)| matches!(request, Request::Pool(p, 0) if self.partitions_wrap(*p)),
            );
            if has_wrap_pool {
                self.invalidate_wrap_operands();
            }
        }
        for members in jobs.chunk_by(|a, b| a.0 == b.0) {
            match members[0].0 {
                Request::ParentBox(k) | Request::CellBox(k) => self.fit_box(k, viewport),
                Request::Natural(k, i) => {
                    self.fit_natural_curve(k, i);
                }
                Request::Offer(k, i) => {
                    if let Some(offer) = self.curve_offer(k, i, viewport) {
                        let n = if self.attrs.authored(k).weighted_parent() {
                            let p = self.layout_parent(k).unwrap();
                            let t = &self.attrs.motion.tracks[&k];
                            let spec = t.property.spec().unwrap();
                            let phase = t.current.value().unwrap();
                            let ends = spec
                                .pool_lengths(&t.source.raw, t.source.attrs.shape_at[3], phase)
                                .map(|key| {
                                    shapes::FillShares::endpoint_split(
                                        self,
                                        p,
                                        offer,
                                        i,
                                        self.layout_scale(p),
                                        |c| if c == k { key } else { Length::Fill },
                                    )
                                    .unwrap()
                                    .share(key.weight().unwrap())
                                });
                            spec.pool_sample_since(phase, ends, 0.)
                        } else {
                            self.attrs
                                .motion
                                .viewport_extent(k, offer, self.layout_scale(k))
                        };

                        self.install_length(k, i, n);
                    }
                }
                Request::Change(p, i) => {
                    if let Some(room) = self.curve_inner(p, i, viewport) {
                        let resized = self.attrs[p].sizing.axis(i) == Length::Fill
                            && prior[2] != 0
                            && (prior[i], prior[2]) != (view[i], view[2]);
                        // A simultaneous publication may also change the goal.
                        // Price it once at the previous offer to separate the two.
                        let previous = (resized && rebuild).then(|| {
                            let s = f32::from_bits(prior[2]);
                            (self.curve_room(p, i, f32::from_bits(prior[i]), s), s)
                        });
                        shapes::FillShares::prepare_change(self, p, room, i, resized, previous);
                    }
                }
                Request::Pool(p, i) => {
                    let Some(inner) = self.curve_inner(p, i, viewport) else {
                        continue;
                    };

                    self.fit_pool(p, i, inner, members);
                }
            }
        }
        self.attrs.motion.fits = jobs;
        self.attrs.motion.fit_topology = Some(self.topology);
    }
}

impl Attrs {
    pub(super) fn pixel_keys(&self) -> [f64; 2] {
        let (Length::Px(w), Length::Px(h)) = (self.sizing.width, self.sizing.height) else {
            unreachable!("paired pixel keys")
        };
        [w, h]
    }
    fn shared_change_axis(&self) -> Option<usize> {
        match self.allocation_effect() {
            MotionEffect::ShareWidth => Some(0),
            MotionEffect::ShareHeight => Some(1),
            _ => None,
        }
    }
}
