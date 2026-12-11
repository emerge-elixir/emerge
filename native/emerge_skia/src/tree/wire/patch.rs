use super::{batch::Batch, *};

// Occupied storage includes detached slots and the first inputs replaced since
// recompute. Live declarations alone are subject to the wire limits.
struct Demand {
    replacement: Option<paint::Parts>,
    resident: usize,
    live: usize,
    live_bytes: usize,
    raw: usize,
    edges: usize,
    tags: usize,
    clip_nearby: usize,
    scrolls: usize,
    hover: usize,
    texts: usize,
    scales: usize,
    prose_hosts: usize,
    images: usize,
    groups: usize,
    poses: usize,
    words: usize,
    materials: usize,
    material_bytes: usize,
    rules: usize,
    multiline_glyphs: usize,
    new_glyphs: usize,
    new_ids: usize,
    sizes: text::Sizes,
}
impl Demand {
    fn new(t: &Tree) -> Self {
        let e = &t.elements;
        Self {
            replacement: None,
            resident: e.slots.len(),
            live: e.attached_count(),
            live_bytes: e.live_bytes,
            raw: e.bytes.len(),
            edges: e.orders.keys.len(),
            tags: e.orders.tags.len(),
            clip_nearby: t.output.clip_nearby,
            scrolls: t.output.scrolls,
            hover: t.output.hover,
            texts: t.layers.text_count,
            scales: t.layers.scale_declarations,
            prose_hosts: t.layers.paragraphs.hosts,
            images: e.images.active,
            groups: t.output.groups,
            poses: t.output.poses,
            words: t.layers.paragraphs.words,
            materials: t.output.materials,
            material_bytes: t.output.material_bytes,
            rules: t.output.rules,
            multiline_glyphs: t.output.multiline_glyphs,
            new_glyphs: 0,
            new_ids: 0,
            sizes: t.layers.text.sizes,
        }
    }
    fn discard(&mut self, e: &Elements, k: Key) {
        let m = &e.slots[k];
        self.resident -= 1;
        for s in [Some(m.children), m.change.order].into_iter().flatten() {
            let edges = e.orders.get(s);
            self.edges -= edges.keys.len();
            self.tags -= edges.tags.len();
        }
    }
}
fn set_bound(
    l: &mut Layers,
    undo: &mut Vec<(usize, capacity::Bound)>,
    i: usize,
    old: usize,
    next: usize,
    dirty: bool,
) {
    undo.push((i, l.bounds.leaf(i)));
    l.bounds.set(i, old, next, dirty);
}
impl Tree {
    pub(in crate::tree) fn prepare_display(&mut self, display: f32) -> Result<()> {
        let mut b = self.wire.patch.take().unwrap_or_default();
        b.rebase(self.root.map(|k| self.elements.slots[k].id));
        let l = &mut self.layers;
        let result = (|| {
            // Live admission reserves two full glyph generations: the last measured
            // runs plus every replacement. Scale changes neither glyph counts nor
            // owners. Only detached layout uses the incremental peak proof.
            if self.workspace.is_none() && l.text_count != 0 {
                l.text
                    .ensure(l.bounds.context_peak(), l.owners, self.budget)?;
            }
            let scales = l.scale_declarations;
            let n = self
                .root
                .map_or(0, |k| self.elements.slots[k].stats.text_readers.sampled());
            // Validate a prospective display's sampled-strike room before
            // replacing the live table. Keep the ordinary fitting path in-place.
            let mut staged = (n != 0).then(|| l.text.strikes.clone());
            let strikes = staged.as_mut().unwrap_or(&mut l.text.strikes);
            b.prepare_domains(&self.elements, strikes, display, scales, false, None)?;
            if let Some(strikes) = staged {
                strikes.check_sample_room(n)?;
                l.text.install_strikes(strikes);
            }
            b.publish_domains(&mut self.elements, l);
            l.prepared_scale = display;
            Ok(())
        })();
        self.wire.patch = Some(b);
        result
    }
    pub fn patch(&mut self, bytes: &[u8]) -> Result<()> {
        self.patch_staged(&Staged::new(bytes, &self.input_budget)?)
    }
    pub(crate) fn patch_staged(&mut self, edit: &Staged<'_>) -> Result<()> {
        let scale = if self.layers.prepared_scale > 0. {
            self.layers.prepared_scale
        } else {
            1.
        };
        self.apply(edit, scale)
    }
    pub(super) fn apply(&mut self, edit: &Staged<'_>, scale: f32) -> Result<()> {
        let bytes = edit.bytes.as_ref();
        if bytes.is_empty() {
            return Ok(());
        }
        // Move the reusable scratch out only to split its borrow from the tree;
        // neither patch bytes nor a tree clone survives this synchronous call.
        let mut b = self.wire.patch.take().unwrap_or_default();
        b.catalog = self.layers.text.strikes.catalog.clone();
        let result = b
            .validate(&self.elements, self.root, bytes, self.budget)
            .and_then(|()| {
                if b.entries.is_empty() {
                    return Ok(());
                }
                let media = edit.changes(&self.elements, &b)?;
                let dirty = self.layers.bounds.context_dirty;
                match self.admit(&mut b, bytes, scale, media.bytes()) {
                    Ok(d) => {
                        self.layers.prepared_scale = scale;
                        edit.commit(media, &mut self.elements);
                        self.commit(&mut b, bytes, d);
                        Ok(())
                    }
                    Err(err) => {
                        for (i, old) in b.undo.drain(..).rev() {
                            self.layers.bounds.replace(i, old);
                        }
                        self.layers.bounds.context_dirty = dirty;
                        Err(err)
                    }
                }
            });
        if result.is_ok() {
            self.wire.table = bytes[4] == 11;
        }
        self.wire.patch = Some(b);
        result
    }
    fn admit(
        &mut self,
        b: &mut Batch,
        bytes: &[u8],
        scale: f32,
        media_bytes: usize,
    ) -> Result<Demand> {
        let mut d = Demand::new(self);
        let e = &self.elements;
        let l = &mut self.layers;
        // Withdraw old declarations first: all 64 font sizes may be replaced in one batch.
        for s in &b.entries {
            if let Some(&k) = e.ids.get(&s.id)
                && e.slots[k].detached.is_none()
            {
                d.live -= 1;
                d.live_bytes -= e.raw(k).len();
                if e.slots[k].shape == Shape::Multiline {
                    d.multiline_glyphs -= usize::from(e.attrs[k].glyph_count);
                }
                d.texts -= usize::from(e.slots[k].shape.uses_glyphs());
                d.prose_hosts -= usize::from(e.slots[k].shape.has_prose_sites());
                d.images -= usize::from(e.attrs[k].possible_art())
                    + usize::from(e.slots[k].shape == Shape::Video);
                d.clip_nearby -= usize::from(e.attrs[k].clip_nearby);
                d.hover -= usize::from(e.attrs[k].actions.has(interaction::Actions::HOVER_PATH));
                d.scrolls -= usize::from(e.attrs[k].scroll.tracked());
                d.groups -= usize::from(e.attrs[k].priced_group());
                d.poses -= usize::from(e.attrs[k].priced_pose());
                d.materials -= usize::from(e.attrs[k].priced_material());
                d.material_bytes -= e.attrs[k].priced_bytes();
                d.rules -= usize::from(e.attrs[k].priced_rules());
                d.scales -= usize::from(e.attrs[k].layout_scale.is_some());
                for size in e.attrs[k].declared_font_sizes() {
                    d.sizes.remove(size);
                }
            }
        }
        for s in &mut b.entries {
            let mut existing = e.ids.get(&s.id).copied();
            let old_glyphs = existing
                .and_then(|k| l.runs.get(k))
                .map_or(0, |r| l.text.glyphs.get(&r.span).len());
            if !s.attached {
                if let Some(k) = existing {
                    set_bound(l, &mut b.undo, e.slots[k].index, old_glyphs, 0, false);
                }
                continue;
            }
            if let Some(k) = existing
                && e.slots[k].shape != s.shape
            {
                b.victims.push(k);
                d.discard(e, k);
                set_bound(l, &mut b.undo, e.slots[k].index, 0, 0, false);
                existing = None;
            }
            if let Some(k) = existing
                && let Some(i) = s.attrs
                && e.raw(k) == &bytes[b.definitions[i].range.clone()]
            {
                s.attrs = None;
            }
            if let Some(i) = s.attrs {
                let def = &mut b.definitions[i];
                if def.owners == 0 {
                    d.raw += def.range.len();
                }
                def.owners += 1;
            }
            let input = s.attrs.map(|i| {
                let def = &b.definitions[i];
                (&def.attrs, &def.range)
            });
            let (a, len) = input.map_or_else(
                || {
                    let k = existing.unwrap();
                    (&e.attrs[k], e.raw(k).len())
                },
                |(a, r)| (a, r.len()),
            );
            s.request_image = a.has_art()
                && (s.inserted
                    || existing.is_none_or(|k| {
                        input.is_some_and(|(a, r)| {
                            e.attrs[k].svg_expected != a.svg_expected
                                || e.attrs[k].image_src.differs(
                                    e.raw(k),
                                    a.image_src,
                                    &bytes[r.clone()],
                                )
                        })
                    }));
            d.live += 1;
            d.live_bytes += len;
            if s.shape == Shape::Multiline {
                d.multiline_glyphs += usize::from(a.glyph_count);
            }
            d.texts += usize::from(s.shape.uses_glyphs());
            d.prose_hosts += usize::from(s.shape.has_prose_sites());
            d.images += usize::from(a.possible_art()) + usize::from(s.shape == Shape::Video);
            d.clip_nearby += usize::from(a.clip_nearby);
            d.hover += usize::from(a.actions.has(interaction::Actions::HOVER_PATH));
            d.scrolls += usize::from(a.scroll.tracked());
            d.groups += usize::from(a.priced_group());
            d.poses += usize::from(a.priced_pose());
            d.materials += usize::from(a.priced_material());
            d.material_bytes += a.priced_bytes();
            d.rules += usize::from(a.priced_rules());
            d.scales += usize::from(a.layout_scale.is_some());
            for size in a.declared_font_sizes() {
                d.sizes.add(size)?;
            }
            if let Some(k) = existing {
                let m = &e.slots[k];
                if s.inserted
                    || m.parent.map(|p| e.slots.get(p).map(|m| m.id)) != s.parent.map(Some)
                {
                    l.bounds.context_dirty = true;
                }
                if let Some((a, _)) = input
                    && (a.family != e.attrs[k].family
                        || a.weight != e.attrs[k].weight
                        || a.italic != e.attrs[k].italic
                        || a.font_size != e.attrs[k].font_size
                        || a.font_spacing != e.attrs[k].font_spacing
                        || a.layout_scale != e.attrs[k].layout_scale)
                {
                    l.bounds.context_dirty = true;
                }
                if let Some(span) = s.order {
                    if m.change.cold || m.change.order.is_some() {
                        d.edges -= e.owned(k).len();
                        d.tags -= e.order(k).tags.len();
                    }
                    let order = b.orders.get(span);
                    d.edges += order.keys.len();
                    d.tags += order.tags.len();
                }
                if s.inserted
                    || (s.shape.uses_glyphs()
                        && input.is_some_and(|(a, r)| {
                            e.text(k).as_bytes() != a.leaf.text().get(&bytes[r.clone()])
                        }))
                {
                    set_bound(
                        l,
                        &mut b.undo,
                        m.index,
                        old_glyphs,
                        usize::from(a.glyph_count),
                        true,
                    );
                }
            } else {
                d.resident += 1;
                d.new_ids += 1;
                let order = b.orders.get(s.order.unwrap());
                d.edges += order.keys.len();
                d.tags += order.tags.len();
                d.new_glyphs += usize::from(a.glyph_count);
            }
        }
        let tree = b.root_stats(e);
        if d.live > 1_000_000
            || media_bytes.saturating_add(
                d.live_bytes + 18 * d.live + 8 * d.live.saturating_sub(1) + tree.mounts + 25,
            ) > MAX_BYTES
        {
            return Err("patched declarations exceed storage limit".into());
        }
        l.bounds.context_dirty |= l.prepared_scale != scale || d.scales != l.scale_declarations;
        // Reclaim only under pressure; never scan unrelated attached mounts.
        if d.resident > l.owners
            || d.raw > e.bytes.capacity()
            || d.edges > e.orders.keys.capacity()
            || d.tags > e.orders.tags.capacity()
            || l.bounds.peak() + d.new_glyphs > l.text.glyphs.capacity()
        {
            let start = b.victims.len();
            // At most one victim per old slot, including incompatible generations above.
            pool::reserve(&mut b.victims, e.slots.len())?;
            for &k in &e.detached {
                if b.get(e.slots[k].id).is_none_or(|s| !s.attached) {
                    b.victims.push(k);
                }
            }
            for s in &b.entries {
                if !s.attached
                    && let Some(&k) = e.ids.get(&s.id)
                    && e.slots[k].detached.is_none()
                {
                    b.victims.push(k);
                }
            }
            pool::reserve(&mut b.undo, b.entries.len() + b.victims.len() - start)?;
            for &k in &b.victims[start..] {
                d.discard(e, k);
                set_bound(l, &mut b.undo, e.slots[k].index, 0, 0, false);
            }
        }
        let initial = e.slots.is_empty();
        let mut peak = l.bounds.peak() + d.new_glyphs;
        if initial {
            peak += b
                .entries
                .iter()
                .filter_map(|s| {
                    s.attrs
                        .map(|i| usize::from(b.definitions[i].attrs.glyph_count))
                })
                .max()
                .unwrap_or(0);
        }
        let desired = l.bounds.desired() + d.new_glyphs;
        self.reserve_owners(d.resident)?;
        // Removing keys may leave hash tombstones, not insertion capacity.
        self.elements
            .ids
            .try_reserve(d.new_ids)
            .map_err(pool::capacity_error)?;
        b.reserve(self.layers.owners)?;
        let blocks = &mut self.elements.attrs.blocks;
        let added = b.definitions.iter().filter(|d| d.owners != 0).count();
        // Old definitions (including journal owners) may still be shared.
        // Bound overlap by assuming none are released before the new batch.
        let bound = blocks.len() + if initial { 2 * added } else { added };
        if bound > blocks.capacity() {
            blocks
                .try_reserve(self.budget.capacity(bound) - blocks.len())
                .map_err(pool::capacity_error)?;
        }
        self.elements
            .bytes
            .ensure(if initial { 2 * d.raw } else { d.raw }, bound, self.budget)?;
        self.elements.orders.ensure(
            if initial { 2 * d.edges } else { d.edges },
            if initial { 2 * d.tags } else { d.tags },
            2 * d.resident,
            self.budget,
        )?;
        self.layers.text.ensure(peak, d.resident, self.budget)?;
        d.words = if d.prose_hosts > 0 {
            b.paragraph_words(&self.elements, d.words)
        } else {
            0
        };
        let words = d.words;
        self.layers.reserve_ranks(
            self.elements.slots.capacity(),
            self.budget.capacity(tree.mounts),
        )?;
        let sites = paint::Sites::for_tree(d.live, d.scrolls, d.images, tree);
        let hits = paint::HitDemand::new(
            tree,
            sites,
            words,
            self.layers.scroll.exhaustive(),
            (self.layers.viewport.height > 0.).then_some(self.layers.viewport.height),
            scale,
        );
        self.layers.reserve_projection(
            d.scrolls,
            self.elements.slots.capacity(),
            hits.ordinals != 0,
        )?;
        let markers = sites.markers();
        self.output.reserve_scrolls(sites, hits, self.budget)?;
        self.output
            .reserve_navigation(tree.stops.total() as usize, d.scrolls, self.budget)?;
        self.output
            .reserve_hover(tree.hover_links(d.hover), self.budget)?;
        self.output.fits.reserve(d.images, self.budget)?;
        self.output.reserve_poses(
            d.poses * (1 + usize::from(tree.escapes != 0)) + 2 * d.scrolls,
            self.budget,
        )?;
        self.output
            .reserve_bands(tree.escapes, d.groups, self.budget)?;
        self.elements
            .images
            .reserve(self.elements.slots.capacity(), d.images, self.budget)?;
        if d.prose_hosts > 0 {
            self.layers.paragraphs.reserve(
                self.elements.slots.capacity(),
                d.resident,
                words,
                self.budget,
            )?;
        }
        self.output.reserve_materials(
            self.elements.slots.capacity(),
            d.materials,
            d.material_bytes,
            words,
            paint::extra_clip_masks(d.clip_nearby, d.scrolls),
            self.budget,
        )?;
        let drawing = (!self.layers.scroll.exhaustive() && !self.output.requires_full_draw())
            .then(|| {
                tree.window_draw_demand(
                    (self.layers.viewport.height > 0.).then_some(self.layers.viewport.height),
                    scale,
                )
            })
            .flatten();
        self.output.reserve_for(
            d.live,
            drawing
                .is_none()
                .then_some((desired, d.multiline_glyphs * multiline::BAND_POINTS)),
            words,
            d.materials
                + markers
                + d.images
                + 4 * d.scrolls
                + tree.extra_commands()?
                + 2 * d.groups
                + if d.groups > 0 { 2 * words } else { 0 }
                + if d.rules > 0 { 2 * d.texts } else { 0 },
            d.groups + 3 * tree.mounts + d.scrolls + markers,
            self.budget,
        )?;
        if d.scrolls != 0 {
            self.output
                .reserve_recordings(sites, hits, drawing, self.budget)?;
        }
        let compact = drawing.is_some() && (initial || self.layers.parts.compact());
        d.replacement =
            (compact != self.layers.parts.compact()).then(|| paint::Parts::new(compact));
        d.replacement
            .as_mut()
            .unwrap_or(&mut self.layers.parts)
            .reserve(self.elements.slots.capacity())?;
        b.prepare_domains(
            &self.elements,
            &mut self.layers.text.strikes,
            scale,
            d.scales,
            false,
            None,
        )?;
        Ok(d)
    }
    fn commit(&mut self, b: &mut Batch, bytes: &[u8], d: Demand) {
        let e = &mut self.elements;
        let changed_site = b.entries.iter().any(|s| {
            s.attached
                && e.ids.get(&s.id).is_some_and(|&k| {
                    let m = &e.slots[k];
                    s.inserted
                        || m.parent.map(|p| e.slots[p].id) != s.parent
                        || m.slot.is_some() != s.slot.is_some()
                })
        });
        if changed_site {
            e.topology += 1;
        }
        // Pressure eviction can reclaim every old mount before the detach loop.
        self.layers.navigation_changed |= b
            .removal_roots()
            .iter()
            .any(|s| s.stats.affects_navigation(self.layers.has_hover_styles));
        for &k in &b.victims {
            self.layers.evict(k);
            self.output.forget_material(k);
            e.evict(k);
        }
        // Claim final keys (including forward references) and make all reclaimed
        // spans available before installing any larger declaration or child order.
        for s in &b.entries {
            if !s.attached {
                if let Some(&k) = e.ids.get(&s.id) {
                    self.layers.drop_recordings(k);
                    self.output.forget_material(k);
                    if s.ghost {
                        e.privatize(k);
                    }
                    e.detach(k);
                }
                continue;
            }
            let k = if let Some(&k) = e.ids.get(&s.id) {
                if s.inserted {
                    e.uncache(k);
                    e.slots[k].change.reattached = true;
                    e.slots[k].attachment += 1;
                }
                k
            } else {
                let index = e.free_indices.pop().unwrap_or(e.slots.len());
                let k = e.slots.insert(Mount::new(s.id, s.shape, index));
                e.ids.insert(s.id, k);
                self.layers.bounds.set(
                    index,
                    0,
                    usize::from(b.definitions[s.attrs.unwrap()].attrs.glyph_count),
                    true,
                );
                k
            };
            if let Some(i) = s.attrs {
                if !b.definitions[i].attrs.has_art() {
                    e.withdraw_art(k);
                }
                e.replace_bytes(k);
            }
            if s.order.is_some() {
                e.slots[k].change.membership |= s.membership;
                e.replace_order(k);
            }
            if s.attrs.is_some() || s.order.is_some() || s.inserted {
                e.touch(k);
            }
        }
        for s in &mut b.entries {
            if !s.attached {
                continue;
            }
            let k = e.ids[&s.id];
            if s.request_image {
                e.images.request(k);
            }
            let parent = s.parent.map(|id| e.ids[&id]);
            let m = &mut e.slots[k];
            let moved = !s.inserted && (m.parent, m.slot) != (parent, s.slot);
            if moved {
                m.change.old_parent.get_or_insert((m.parent, m.slot));
            }
            m.parent = parent;
            m.slot = s.slot;
            let old = m.stats.own;
            let readers_changed = old.height_reader != s.stats.own.height_reader
                || old.late_nonfill() != s.stats.own.late_nonfill();
            if readers_changed {
                m.change.layout_before.get_or_insert(old);
            }
            m.stats = s.stats;
            if moved || readers_changed {
                e.touch(k);
            }
            if let Some(i) = s.attrs.take() {
                let d = &mut b.definitions[i];
                let id = *d.local.get_or_insert_with(|| {
                    e.attrs.blocks.insert(declaration::LocalBlock {
                        attrs: std::mem::take(&mut d.attrs),
                        raw: e.bytes.insert(&bytes[d.range.clone()]),
                        refs: 0,
                    })
                });
                e.attrs.blocks[id].refs += 1;
                e.attrs.insert(k, id);
            }
            if let Some(order) = s.order {
                let cs = b.orders.get(order);
                e.slots[k].children = e.orders.insert(
                    cs.keys.len(),
                    cs.keys.iter().map(|id| e.ids[id]),
                    cs.tags.len(),
                    cs.tags.iter().copied(),
                );
            }
        }
        self.output.cancel_fits(e);
        self.root = b.root.map(|id| e.ids[&id]);
        let expand = self.layers.parts.compact() && d.replacement.is_some();
        if let Some(funded) = d.replacement {
            self.layers.parts.replace(funded);
        }
        if expand {
            // A feature transition, not a fitting sparse edit. The old row
            // slots have no child hit summaries; seed the newly funded side.
            if let Some(k) = self.root {
                self.layers.scroll.forget_order(e, k);
            }
            for (k, _) in e.slots.iter().filter(|(_, m)| m.detached.is_none()) {
                self.layers
                    .invalidate_composition(k, e.depth(k), paint::Outputs::Hit);
            }
        }
        e.live_bytes = d.live_bytes;
        self.layers.text_count = d.texts;
        self.layers.paragraphs.hosts = d.prose_hosts;
        self.layers.paragraphs.words = d.words;
        self.output.materials = d.materials;
        self.output.material_bytes = d.material_bytes;
        self.output.rules = d.rules;
        self.output.multiline_glyphs = d.multiline_glyphs;
        self.output.groups = d.groups;
        self.output.clip_nearby = d.clip_nearby;
        self.output.scrolls = d.scrolls;
        self.layers.has_hover_styles = self.root.is_some_and(|k| {
            e.slots[k].stats.hit.mouse_mask() & interaction::Actions::STYLE_OVER != 0
        });
        self.output.hover = d.hover;
        self.output.poses = d.poses;
        e.images.active = d.images;
        self.layers.scale_declarations = d.scales;
        self.layers.text.sizes = d.sizes;
        b.publish_domains(e, &mut self.layers);
    }
}
