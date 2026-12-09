//! Incoming prose edges, including moves of closed El → Text branches. Size
//! feedback is checked when folding the final group (Subtree::with_layout),
//! including resident ancestors outside an attrs-only patch target.
use super::*;

impl Batch {
    pub(super) fn declaration<'a>(&'a self, e: &'a Elements, id: u64) -> (Shape, &'a Attrs) {
        let edit = self.get(id);
        let shape = edit.map_or_else(|| e.slots[e.ids[&id]].shape, |s| s.shape);
        let attrs = edit
            .and_then(|s| s.attrs.map(|i| &self.definitions[i].attrs))
            .unwrap_or_else(|| &e.attrs[e.ids[&id]]);
        (shape, attrs)
    }
    fn layout_children<'a>(&'a self, e: &'a Elements, id: u64) -> impl Iterator<Item = u64> + 'a {
        let (wire, resident): (&[u64], &[Key]) = match self.get(id).and_then(|s| s.order) {
            Some(order) => (self.orders.get(order).children(), &[]),
            None => (&[], e.children(e.ids[&id])),
        };
        wire.iter()
            .copied()
            .chain(resident.iter().map(|c| e.slots[*c].id))
    }
    fn site_parent(&self, e: &Elements, id: u64) -> Option<u64> {
        self.get(id).map_or_else(
            || e.layout_parent(e.ids[&id]).map(|p| e.slots[p].id),
            |s| s.parent.filter(|_| s.slot.is_none()),
        )
    }
    fn inline_text(&self, e: &Elements, id: u64) -> bool {
        let inline = |id| {
            let (_, a) = self.declaration(e, id);
            a.float_side().is_none()
                && self
                    .site_parent(e, id)
                    .is_some_and(|p| self.declaration(e, p).0 == Shape::Paragraph)
        };
        inline(id)
            || self
                .site_parent(e, id)
                .is_some_and(|p| self.declaration(e, p).0 == Shape::El && inline(p))
    }
    // A closed El can move (or switch float side) without naming its Text.
    // No other unvisited descendant changes whether it supplies prose.
    pub(in crate::tree::wire) fn paragraph_words(&self, e: &Elements, old: usize) -> usize {
        let (removed, added) = self.entries.iter().fold((0, 0), |(removed, added), s| {
            let before = e.live(s.id).map_or(0, |k| match e.slots[k].shape {
                Shape::Text if e.inline_host(k).is_some() => usize::from(e.attrs[k].words.max(1)),
                Shape::El if e.inline_host(k).is_some() => e
                    .children(k)
                    .first()
                    .filter(|&&c| {
                        e.slots[c].shape == Shape::Text && self.get(e.slots[c].id).is_none()
                    })
                    .map_or(0, |c| usize::from(e.attrs[*c].words.max(1))),
                _ => 0,
            });
            let next = if !s.attached {
                0
            } else {
                match s.shape {
                    Shape::Text if self.inline_text(e, s.id) => {
                        usize::from(self.declaration(e, s.id).1.words.max(1))
                    }
                    Shape::El => self
                        .layout_children(e, s.id)
                        .filter(|c| {
                            self.get(*c).is_none()
                                && e.slots[e.ids[c]].shape == Shape::Text
                                && self.inline_text(e, *c)
                        })
                        .map(|c| usize::from(e.attrs[e.ids[&c]].words.max(1)))
                        .sum(),
                    _ => 0,
                }
            };
            (removed + before, added + next)
        });
        old - removed + added
    }
    fn check_slider_slots(&self, e: &Elements, id: u64) -> Result<()> {
        if self.layout_children(e, id).take(2).any(|c| {
            let a = self.declaration(e, c).1;
            a.sizing.width != Length::Auto && a.declared_axes[0] != DeclaredAxis::SampledAuto
        }) {
            Err("slider owns track widths".into())
        } else {
            Ok(())
        }
    }
    fn check_text_site(&self, e: &Elements, id: u64) -> Result<()> {
        let (shape, a) = self.declaration(e, id);
        if shape == Shape::Multiline || !a.multiline || self.inline_text(e, id) {
            Ok(())
        } else {
            Err("multiline text is not in the first slice".into())
        }
    }
    fn accordion_body(&self, e: &Elements, c: u64) -> bool {
        let natural = |a: &Attrs| {
            matches!(a.sizing.height, Length::Auto | Length::Content)
                && a.layout_scale.is_none()
                && a.rotation == Rotation::default()
                && !a.animation.sampled()
                && !a.states.any()
                && !a.scroll.port()
                && !a.wide_label_metrics()
                && a.decor.border == [0.; 4]
                && a.sizing
                    .padding
                    .into_iter()
                    .chain(a.sizing.spacing)
                    .all(|n| n <= scale::LABEL_METRIC_LIMIT)
        };
        let (shape, a) = self.declaration(e, c);
        if !natural(a) {
            return false;
        }
        match shape {
            Shape::Empty => a.sizing.padding == [0.; 4],
            Shape::Paragraph if a.sizing.width == Length::Fill => {
                let mut kids = self.layout_children(e, c);
                kids.next().is_some_and(|id| {
                    let (shape, t) = self.declaration(e, id);
                    shape == Shape::Text
                        && natural(t)
                        && !t.multiline
                        && t.float_side().is_none()
                        && t.sizing.padding == [0.; 4]
                        && matches!(t.sizing.width, Length::Auto | Length::Content)
                }) && kids.next().is_none()
            }
            _ => false,
        }
    }
    // Walk only an admitted Row's bounded ordinary branch (including on a
    // sparse descendant replacement). No editor, art, second clock or font
    // variant may be kept alive as a private visual.
    fn exit_member(&self, e: &Elements, id: u64, room: &mut usize) -> bool {
        if *room == 0 {
            return false;
        }
        *room -= 1;
        let (kind, a) = self.declaration(e, id);
        let edit = self.get(id);
        let stats = edit.map_or_else(|| e.slots[e.ids[&id]].stats, |s| s.stats);
        matches!(
            kind,
            Shape::El | Shape::Row | Shape::Text | Shape::Empty | Shape::Paragraph
        ) && stats.mounts == 0
            && !stats.mounted_enter
            && !a.animation.sampled()
            && !a.animation.has_exit()
            && !a.possible_art()
            && !a.states.fonts.any()
            && a.layout_scale.is_none()
            && !a.scroll.tracked()
            && self.layout_children(e, id).all(|c| {
                (kind != Shape::Paragraph || self.declaration(e, c).0 == Shape::Text)
                    && self.exit_member(e, c, room)
            })
    }
    fn check_exit_site(&self, e: &Elements, id: u64) -> Result<()> {
        let (shape, a) = self.declaration(e, id);
        if !self.live || !a.animation.has_exit() {
            return Ok(());
        }
        let plain = |a: &Attrs| {
            !a.states.any() && !a.scroll.tracked() && a.layout_scale.is_none() && !a.has_art()
        };
        let stats = self
            .get(id)
            .map_or_else(|| e.slots[e.ids[&id]].stats, |s| s.stats);
        let host = self
            .get(id)
            .map_or_else(
                || e.slots[e.ids[&id]].parent.map(|p| e.slots[p].id),
                |s| s.parent,
            )
            .is_some_and(|p| {
                matches!(
                    self.declaration(e, p).0,
                    Shape::El | Shape::Row | Shape::Column
                )
            });
        let axes = a.exit_axes();
        let row = shape == Shape::Row;
        let mut room = motion::exit::ROW_MEMBERS - 1;
        if row
            && (stats.direct > 8
                || !self
                    .layout_children(e, id)
                    .all(|c| self.exit_member(e, c, &mut room)))
        {
            return Err(
                "unsupported live exit: Row requires at most eight children and sixteen ordinary passive visual members"
                    .into(),
            );
        }
        if !host
            || stats.mounts != 0
            || !plain(a)
            || a.exit_offset() == 0
            || !a.bounded_pixel_axes(axes | a.change_pixel_axes() | stats.enter_axes())
            || axes != 0 && a.rotation != Rotation::default()
            || a.animation.sampled()
                && a.motion_effect != MotionEffect::Enter
                && !a.animation.follows()
                && !a.exit_captures_change()
            || a.offset.iter().any(|x| x.abs() > ENTER_OFFSET_LIMIT)
            || !row
                && !self.layout_children(e, id).all(|c| {
                    let (kind, a) = self.declaration(e, c);
                    matches!(kind, Shape::Text | Shape::Empty) && plain(a) && !a.animation.sampled()
                })
        {
            return Err(
                "unsupported live exit: expected a plain El card or a bounded Row in an El, Row or Column"
                    .into(),
            );
        }
        Ok(())
    }
    // A fixed card's interior has one independent, static font/layout domain.
    // Keep ports, other clocks and Nearby out of the projected group.
    fn card_labels(&self, e: &Elements, id: u64) -> bool {
        let plain = |id, shape| {
            let (kind, a) = self.declaration(e, id);
            let stats = self
                .get(id)
                .map_or_else(|| e.slots[e.ids[&id]].stats, |s| s.stats);
            kind == shape
                && !stats.mounted_enter
                && stats.mounts == 0
                && !a.animation.sampled()
                && !a.animation.has_exit()
                && !a.scroll.tracked()
                && !a.possible_art()
                && a.layout_scale.is_none()
                && !a.states.any()
        };
        let mut kids = self.layout_children(e, id);
        let Some(col) = kids.next() else { return false };
        if kids.next().is_some() || !plain(col, Shape::Column) {
            return false;
        }
        let mut labels = self.layout_children(e, col).peekable();
        labels.peek().is_some()
            && labels.enumerate().all(|(i, id)| {
                if i >= 8 || !plain(id, Shape::El) || self.declaration(e, id).1.font_size.is_none()
                {
                    return false;
                }
                let mut leaves = self.layout_children(e, id);
                leaves.next().is_some_and(|t| plain(t, Shape::Text)) && leaves.next().is_none()
            })
    }
    fn check_content_site(&self, e: &Elements, id: u64) -> Result<()> {
        self.check_exit_site(e, id)?;
        let (_, owner) = self.declaration(e, id);
        let captured = self.get(id).map_or_else(
            || e.slots[e.ids[&id]].stats.fill_enter(),
            |s| s.stats.fill_enter(),
        );
        if (owner.has_fill_enter() || captured)
            && !self
                .site_parent(e, id)
                .is_some_and(|p| self.declaration(e, p).0 == Shape::Row)
        {
            return Err("fill entrance requires an ordinary Row allocation".into());
        }
        if owner.animation.0 & AnimationDecl::SCALE != 0 {
            let stats = self
                .get(id)
                .map_or_else(|| e.slots[e.ids[&id]].stats, |s| s.stats);
            let card = owner.card_basis(&stats).is_some()
                && !stats.mounted_enter
                && self
                    .site_parent(e, id)
                    .is_some_and(|p| self.declaration(e, p).0 == Shape::WrappedRow)
                && self.card_labels(e, id);
            if stats.mounts != 0
                || self.inline_text(e, id)
                || !card
                    && !self.layout_children(e, id).all(|c| {
                        self.declaration(e, c).0 == Shape::Empty
                            && self.get(c).and_then(|s| s.attrs).map_or_else(
                                || e.raw(e.ids[&c]).len() == 2,
                                |i| self.definitions[i].bare,
                            )
                    })
            {
                return Err(
                    "animated layout scale requires a drawable leaf or a fixed scale-and-turn label card in a wrapped row"
                        .into(),
                );
            }
        }
        // A natural key needs an extent that does not read the dimension
        // being animated. Width uses intrinsic demand; a paragraph height is
        // fitted at its real, independent width. Never project a second tree.
        if owner.motion_effect.natural_key() {
            let i = owner.motion_effect.keyframe_axis().unwrap();
            if self.inline_text(e, id)
                || !self.layout_children(e, id).all(|c| {
                    let (kind, a) = self.declaration(e, c);
                    let l = [a.sizing.width, a.sizing.height][i];
                    if i == 1 && self.accordion_body(e, c) {
                        return true;
                    }
                    !a.animation.sampled()
                        && !a.states.any()
                        && a.rotation == Rotation::default()
                        && a.layout_scale.is_none()
                        && !a.wide_label_metrics()
                        && (matches!(kind, Shape::El | Shape::Text | Shape::Empty)
                            && matches!(l,Length::Px(v) if v<=CHANGE_WIDTH_LIMIT)
                            || matches!(kind, Shape::Text | Shape::Empty)
                                && matches!(l, Length::Auto | Length::Content)
                                && !a.multiline)
                })
            {
                return Err(
                    "content keyframes require an independent ordinary child extent".into(),
                );
            }
        }
        if owner.loop_axis().is_some()
            && owner
                .direct_offer_axis(|| self.site_parent(e, id).map(|p| self.declaration(e, p).0))
                .is_some()
        {
            let stats = self
                .get(id)
                .map_or_else(|| e.slots[e.ids[&id]].stats, |s| s.stats);
            if stats.mounts == 0
                && self.layout_children(e, id).all(|c| {
                    self.declaration(e, c).0 == Shape::Empty
                        && !self.declaration(e, c).1.animation.sampled()
                })
            {
                return Ok(());
            }
            return Err("a cross-axis loop needs an ordinary leaf El".into());
        }
        match owner.allocation_effect() {
            MotionEffect::ShareWidth | MotionEffect::RowKeyframes(_) => {
                if !self
                    .site_parent(e, id)
                    .is_some_and(|p| self.declaration(e, p).0 == Shape::Row)
                {
                    return Err("fill-width change requires an ordinary Row allocation".into());
                }
                return Ok(());
            }
            MotionEffect::ShareHeight | MotionEffect::ColumnKeyframes(_) => {
                if !self
                    .site_parent(e, id)
                    .is_some_and(|p| self.declaration(e, p).0 == Shape::Column)
                {
                    return Err("fill-height change requires an ordinary Column allocation".into());
                }
                return Ok(());
            }
            MotionEffect::ContentHeight => {
                let ordinary = self.site_parent(e, id).is_some_and(|p| {
                    self.declaration(e, p).0 == Shape::Column
                        && (self.root == Some(p) || self.site_parent(e, p).is_some())
                });
                let body = self.layout_children(e, id).next();
                if owner.sizing.padding != [0.; 4]
                    || !ordinary
                    || !body.is_some_and(|c| self.accordion_body(e, c))
                {
                    return Err("content height change requires an unpadded El in an ordinary Column, with none or a fill-width single-text paragraph".into());
                }
                return Ok(());
            }
            MotionEffect::ContentWidth => (),
            _ => return Ok(()),
        }
        let in_row = self
            .site_parent(e, id)
            .is_some_and(|p| self.declaration(e, p).0 == Shape::Row);
        let text = self.layout_children(e, id).next().is_some_and(|child| {
            let (shape, a) = self.declaration(e, child);
            shape == Shape::Text
                && !a.multiline
                && !a.states.any()
                && a.rotation == Rotation::default()
                && !a.wide_label_metrics()
                && a.layout_scale.is_none()
                && (a.declared_axes[0] == DeclaredAxis::Content
                    || (a.declared_axes[0] == DeclaredAxis::Pixel
                        && matches!(a.sizing.width,Length::Px(x) if x<=CHANGE_WIDTH_LIMIT)))
                && a.sizing.padding == [0.; 4]
        });
        if !(in_row || self.root == Some(id)) || !text || owner.sizing.padding != [0.; 4] {
            return Err("content width change requires an unpadded El with one unpadded single-line Text in a Row or at the root".into());
        }
        Ok(())
    }
    pub(super) fn check_layout_sites(&self, e: &Elements, outside: Option<Key>) -> Result<()> {
        // Most edited rails are covered by the slider order below. An attrs-only
        // patch may instead target a rail directly, outside its parent's record.
        if let Some(p) = outside.filter(|&p| e.slots[p].shape == Shape::Slider) {
            self.check_slider_slots(e, e.slots[p].id)?;
        }
        for p in
            std::iter::successors(outside, |&k| e.layout_parent(k)).take(motion::exit::ROW_MEMBERS)
        {
            if e.slots[p].shape == Shape::Row && e.attrs.authored(p).animation.has_exit() {
                self.check_exit_site(e, e.slots[p].id)?;
            }
            if e.attrs.authored(p).motion_effect == MotionEffect::ScaleTurn {
                self.check_content_site(e, e.slots[p].id)?;
            }
        }
        if let Some(p) = outside.filter(|&p| e.slots[p].shape == Shape::El) {
            self.check_content_site(e, e.slots[p].id)?;
        }
        if let Some(p) = outside
            .filter(|&p| e.slots[p].shape == Shape::Paragraph)
            .and_then(|p| e.layout_parent(p))
        {
            self.check_content_site(e, e.slots[p].id)?;
        }
        // An inline El owns its panel(s); its ordinary Text only supplies
        // fragments. Check that source even on a closed move into prose.
        for s in &self.entries {
            if s.shape == Shape::Slider && s.order.is_some() {
                self.check_slider_slots(e, s.id)?;
            }
            if s.stats.mounts == 0 || !self.inline_text(e, s.id) {
                continue;
            }
            let mut ordinary = self.layout_children(e, s.id);
            if s.shape != Shape::El
                || !ordinary.next().is_some_and(|id| {
                    self.declaration(e, id).0 == Shape::Text
                        && self
                            .get(id)
                            .map_or_else(|| e.slots[e.ids[&id]].stats, |s| s.stats)
                            .mounts
                            == 0
                })
                || ordinary.next().is_some()
            {
                return Err("Nearby needs an inline El owner, not a paragraph continuation on Text or an unsupported span".into());
            }
        }
        for &i in &self.post {
            let s = &self.entries[i];
            if s.shape == Shape::Row && self.declaration(e, s.id).1.animation.has_exit() {
                self.check_exit_site(e, s.id)?;
            }
            if s.shape == Shape::Text {
                self.check_text_site(e, s.id)?;
            }
            if s.shape == Shape::El {
                self.check_content_site(e, s.id)?;
                if self.declaration(e, s.id).1.scroll.port() && self.inline_text(e, s.id) {
                    return Err(
                        "scrollbars require a block container, not a paragraph continuation".into(),
                    );
                }
                if self.declaration(e, s.id).1.possible_art() && self.inline_text(e, s.id) {
                    return Err("file backgrounds require a block box, not a paragraph span".into());
                }
                for c in self.layout_children(e, s.id) {
                    self.check_text_site(e, c)?;
                }
            }
        }
        Ok(())
    }
}
