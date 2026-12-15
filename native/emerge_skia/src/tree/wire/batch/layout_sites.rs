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
    fn inline_owner(&self, e: &Elements, id: u64) -> bool {
        self.declaration(e, id).1.float_side().is_none()
            && self
                .site_parent(e, id)
                .is_some_and(|p| self.declaration(e, p).0 == Shape::Paragraph)
    }
    fn inline_text(&self, e: &Elements, id: u64) -> bool {
        match self.declaration(e, id).0 {
            Shape::Text => {
                self.inline_owner(e, id)
                    || self.site_parent(e, id).is_some_and(|p| {
                        self.declaration(e, p).0 == Shape::El && self.inline_owner(e, p)
                    })
            }
            Shape::El => {
                self.inline_owner(e, id)
                    && self
                        .layout_children(e, id)
                        .next()
                        .is_some_and(|c| self.declaration(e, c).0 == Shape::Text)
            }
            _ => false,
        }
    }
    // A closed El can move (or switch float side) without naming its Text.
    // No other unvisited descendant changes whether it supplies prose.
    pub(in crate::tree::wire) fn paragraph_demand(
        &self,
        e: &Elements,
        old: paragraph::Demand,
    ) -> paragraph::Demand {
        let mut removed = paragraph::Demand::default();
        let mut added = paragraph::Demand::default();
        for s in &self.entries {
            if !matches!(s.shape, Shape::El | Shape::Text) {
                continue;
            }
            if let Some(k) = e.live(s.id)
                && let Some(host) = e.inline_host(k)
            {
                if s.shape == Shape::Text {
                    let p = e.slots[k].parent.unwrap();
                    removed.span(&e.attrs[k], (p != host).then(|| &e.attrs[p]));
                } else if let Some(&c) = e.children(k).first()
                    && self.get(e.slots[c].id).is_none()
                {
                    removed.span(&e.attrs[c], Some(&e.attrs[k]));
                }
            }
            let Some(p) = s.parent.filter(|_| s.attached && s.slot.is_none()) else {
                continue;
            };
            if s.shape == Shape::El {
                if let Some(c) = self.layout_children(e, s.id).next()
                    && self.get(c).is_none()
                    && e.slots[e.ids[&c]].shape == Shape::Text
                    && self.inline_owner(e, s.id)
                {
                    added.span(&e.attrs[e.ids[&c]], Some(self.declaration(e, s.id).1));
                }
            } else {
                let a = self.declaration(e, s.id).1;
                match self.declaration(e, p) {
                    (Shape::Paragraph, _) if a.float_side().is_none() => added.span(a, None),
                    (Shape::El, wrapper)
                        if wrapper.float_side().is_none()
                            && self.site_parent(e, p).is_some_and(|host| {
                                self.declaration(e, host).0 == Shape::Paragraph
                            }) =>
                    {
                        added.span(a, Some(wrapper))
                    }
                    _ => (),
                }
            }
        }
        paragraph::Demand {
            words: old.words - removed.words + added.words,
            hits: old.hits - removed.hits + added.hits,
            decorations: old.decorations - removed.decorations + added.decorations,
        }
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
    fn natural_body(a: &Attrs) -> bool {
        matches!(a.sizing.height, Length::Auto | Length::Content) && Self::plain_body(a)
    }
    fn plain_body(a: &Attrs) -> bool {
        a.layout_scale.is_none()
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
                .all(|n| n.abs() <= scale::LABEL_METRIC_LIMIT)
    }
    fn natural_height_child(&self, e: &Elements, c: u64) -> bool {
        let (shape, a) = self.declaration(e, c);
        if !Self::natural_body(a) {
            return false;
        }
        match shape {
            Shape::Empty => a.sizing.padding == [0.; 4],
            Shape::Paragraph if a.sizing.width == Length::Fill => {
                let mut kids = self.layout_children(e, c);
                kids.next().is_some_and(|id| {
                    let (shape, t) = self.declaration(e, id);
                    shape == Shape::Text
                        && Self::natural_body(t)
                        && !t.multiline
                        && t.float_side().is_none()
                        && t.sizing.padding == [0.; 4]
                        && matches!(t.sizing.width, Length::Auto | Length::Content)
                }) && kids.next().is_none()
            }
            _ => false,
        }
    }
    fn check_exit_site(&self, e: &Elements, id: u64) -> Result<()> {
        let (_, a) = self.declaration(e, id);
        if self.live
            && a.animation.has_exit()
            && (a.exit_offset() == 0
                || !a.content_exit() && !a.bounded_pixel_axes(a.exit_axes())
                || a.exit_axes() != 0 && a.rotation != Rotation::default()
                || a.offset.iter().any(|x| x.abs() > ENTER_OFFSET_LIMIT))
        {
            return Err("unsupported live exit: expected bounded translation/alpha or independent pixel dimensions".into());
        }
        Ok(())
    }
    fn check_content_site(&self, e: &Elements, id: u64) -> Result<()> {
        self.check_exit_site(e, id)?;
        let (shape, owner) = self.declaration(e, id);
        if (owner.reflow_driver().is_some()
            || shape != Shape::Row && owner.reflow_change().is_some())
            && !self
                .site_parent(e, id)
                .is_some_and(|p| self.declaration(e, p).0 == Shape::Row)
        {
            return Err("a reflow change requires an ordinary parent".into());
        }
        if owner.weighted_parent()
            && !self
                .site_parent(e, id)
                .is_some_and(|p| self.declaration(e, p).0 == shape)
        {
            return Err("a weighted parent requires a matching outer lane".into());
        }
        if shape == Shape::El
            && matches!(owner.motion_effect, MotionEffect::BoxKeys(_))
            && !self
                .site_parent(e, id)
                .is_some_and(|p| matches!(self.declaration(e, p).0, Shape::Row | Shape::Column))
        {
            return Err("paired fill keys require an ordinary linear parent".into());
        }
        let returned = self
            .get(id)
            .and_then(|s| s.stats.captured_mixed_fill())
            .or(owner.mixed_fill_axis());
        if let Some(i) = returned
            && !self
                .site_parent(e, id)
                .is_some_and(|p| self.declaration(e, p).0 == [Shape::Row, Shape::Column][i])
        {
            return Err("a fill/opacity handoff requires a matching linear parent".into());
        }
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
        // A natural key needs an extent that does not read the dimension
        // being animated. Width uses intrinsic demand; a paragraph height is
        // fitted at its real, independent width. Never project a second tree.
        if owner.motion_effect.natural_key() {
            let i = owner.motion_effect.keyframe_axis().unwrap();
            if self.inline_text(e, id)
                || !self.layout_children(e, id).all(|c| {
                    let (kind, a) = self.declaration(e, c);
                    let l = [a.sizing.width, a.sizing.height][i];
                    if i == 1 && self.natural_height_child(e, c) {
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
        if owner.motion_effect.keyframe_axis() == Some(0)
            && owner.declared_axes[0] == DeclaredAxis::SampledAuto
        {
            if let Some(parent) = self.site_parent(e, id)
                && self.declaration(e, parent).0 == Shape::Slider
                && self.layout_children(e, parent).take(2).any(|c| c == id)
            {
                return Ok(());
            }
            if owner.shape_at[2] == PIXEL_TO_FILL {
                return Err("regular fill keys require a plain main-axis participant".into());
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
                    .is_some_and(|p| match self.declaration(e, p).0 {
                        Shape::Row => true,
                        Shape::WrappedRow => {
                            owner.motion_effect.keyframe_axis() == Some(0)
                                && matches!(
                                    owner.shape_at[2],
                                    PIXEL_TO_FILL | PIXEL_TO_WEIGHT | LOOP_FORWARD
                                )
                        }
                        _ => false,
                    })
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
                if shape == Shape::Column {
                    return if ordinary
                        && owner.decor.border == [0.; 4]
                        && owner
                            .sizing
                            .padding
                            .iter()
                            .chain(&owner.sizing.spacing)
                            .all(|&n| n.abs() <= scale::LABEL_METRIC_LIMIT)
                    {
                        Ok(())
                    } else {
                        Err("content height Column requires bounded insets and an ordinary Column offer".into())
                    };
                }
                let body = self.layout_children(e, id).next();
                if owner.sizing.padding != [0.; 4]
                    || !ordinary
                    || !body.is_some_and(|c| self.natural_height_child(e, c))
                {
                    return Err("content height change requires an unpadded El in an ordinary Column, with none or a fill-width single-text paragraph".into());
                }
                return Ok(());
            }
            MotionEffect::ContentWidth => (),
            _ => return Ok(()),
        }
        let parent = self.site_parent(e, id).map(|p| self.declaration(e, p).0);
        if shape == Shape::Row {
            return if matches!(parent, Some(Shape::Row | Shape::WrappedRow))
                || self.layout_children(e, id).next().is_some_and(|c| {
                    self.declaration(e, c).1.motion_effect == MotionEffect::ReflowDriver(1)
                }) {
                Ok(())
            } else {
                Err("content width Row requires an ordinary Row or WrappedRow parent".into())
            };
        }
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
        if !(parent == Some(Shape::Row) || self.root == Some(id))
            || !text
            || owner.sizing.padding != [0.; 4]
        {
            return Err("content width change requires an unpadded El with one unpadded single-line Text in a Row or at the root".into());
        }
        Ok(())
    }
    // One ordinary edge, including an attrs-only edit under a resident Row.
    // Withdrawal may replace the driver by plain fill during a pixel change.
    fn check_reflow_lane(&self, e: &Elements, id: u64, stats: &Subtree) -> Result<()> {
        let (_, host) = self.declaration(e, id);
        let parent = matches!(host.motion_effect, MotionEffect::ReflowParent(_));
        if !parent && !stats.children.reflow_driver {
            return Ok(());
        }
        let invalid = "a reflow change needs an independent pixel Row";
        let c = self.layout_children(e, id).next().ok_or(invalid)?;
        let (kind, card) = self.declaration(e, c);
        if stats.direct != 1 {
            return Err(invalid.into());
        }
        let Some(axis) = card.reflow_driver() else {
            let i = host.reflow_change().ok_or(invalid)?;
            if kind.reflow_card(1 - i)
                && matches!(host.sizing.axis(i), Length::Px(_))
                && card.sizing.axis(i) == Length::Content
                && card.sizing.axis(1 - i) == Length::Fill
                && !card.animation.sampled()
            {
                return Ok(());
            }
            return Err(invalid.into());
        };
        let qualified = if card.reflow_change().is_some() {
            !host.animation.sampled()
                && !host.states.any()
                && !host.scroll.port()
                && host.rotation == Rotation::default()
                && host.layout_scale.is_none()
        } else {
            host.reflow_change() == Some(1 - axis)
                || axis == 1 && host.motion_effect == MotionEffect::ContentWidth
        };
        if !qualified || !matches!(host.sizing.axis(axis),Length::Px(v) if v<=CHANGE_WIDTH_LIMIT) {
            return Err(invalid.into());
        }
        Ok(())
    }
    pub(super) fn check_layout_sites(&self, e: &Elements, outside: Option<Key>) -> Result<()> {
        if let Some(p) = outside.filter(|&p| e.slots[p].shape == Shape::Row) {
            let id = e.slots[p].id;
            if self.get(id).is_none() {
                self.check_reflow_lane(e, id, &e.slots[p].stats)?;
            }
        }
        // Most edited rails are covered by the slider order below. An attrs-only
        // patch may instead target a rail directly, outside its parent's record.
        if let Some(p) = outside.filter(|&p| e.slots[p].shape == Shape::Slider) {
            self.check_slider_slots(e, e.slots[p].id)?;
        }
        if let Some(p) = outside.filter(|&p| e.slots[p].shape == Shape::El) {
            self.check_content_site(e, e.slots[p].id)?;
        }
        if let Some(c) = outside.filter(|&p| e.slots[p].shape == Shape::Paragraph)
            && let Some(p) = e.layout_parent(c)
        {
            self.check_content_site(e, e.slots[p].id)?;
        }
        // An inline El owns its panel(s); its ordinary Text only supplies
        // fragments. Check that source even on a closed move into prose.
        for s in &self.entries {
            if s.shape == Shape::Row {
                self.check_reflow_lane(e, s.id, &s.stats)?;
            }
            // Folded ancestors include pools outside a sparse child edit. A
            // viewport offer is not inherited on a move below another root.
            let kids = s.stats.children;
            if Some(s.id) != self.root
                && (s.shape == Shape::Row
                    && kids.changes_fill()
                    && self.declaration(e, s.id).1.sizing.width == Length::Fill
                    || s.shape == Shape::Column
                        && kids.changes_height()
                        && self.declaration(e, s.id).1.sizing.height == Length::Fill)
            {
                return Err("a viewport fill change requires a root Row or Column".into());
            }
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
                return Err(
                    "Nearby needs an inline El owner, not a paragraph continuation on Text".into(),
                );
            }
        }
        for &i in &self.post {
            let s = &self.entries[i];
            if self.declaration(e, s.id).1.animation.has_exit() {
                self.check_exit_site(e, s.id)?;
            }
            if s.shape == Shape::El
                || self.declaration(e, s.id).1.reflow_driver().is_some()
                || self.declaration(e, s.id).1.reflow_change().is_some()
                || self.declaration(e, s.id).1.weighted_parent()
                || s.shape == Shape::Row
                    && self.declaration(e, s.id).1.motion_effect == MotionEffect::ContentWidth
                || s.shape == Shape::Column
                    && self.declaration(e, s.id).1.motion_effect == MotionEffect::ContentHeight
            {
                self.check_content_site(e, s.id)?;
            }
            let a = self.declaration(e, s.id).1;
            if a.possible_backdrop() && self.inline_text(e, s.id) {
                return Err(format!(
                    "{:?} file backgrounds require a block box, not a paragraph span",
                    s.shape
                ));
            }
            if s.shape == Shape::El {
                if a.scroll.port() && self.inline_text(e, s.id) {
                    return Err(
                        "inline el scrollbars require a block container; scroll the paragraph or a surrounding block instead".into(),
                    );
                }
                // Standalone Text can now contain hard breaks. Keep the
                // existing restriction on a single-line editor in this slot.
                for c in self.layout_children(e, s.id) {
                    let (shape, a) = self.declaration(e, c);
                    if shape == Shape::TextInput && a.multiline && !self.inline_text(e, c) {
                        return Err("single-line text input cannot contain line breaks".into());
                    }
                }
            }
        }
        Ok(())
    }
}
