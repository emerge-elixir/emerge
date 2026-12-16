//! Stage only changed resource domains. Named records are already in parent-first
//! order. A closed branch is inspected only when moving or rescaling it really
//! changes its inputs. Nothing here enqueues a calculation or changes a mount.
use super::*;
use scale::Inputs;
use text::{StrikeDelta, StrikeKey};

// Fresh edits are addressed by wire ID before they acquire a slot. A
// private visual has no wire name, even if its old name was just reused.
#[derive(Clone, Copy)]
enum Site {
    Wire(u64, Inputs),
    Private(Key, Inputs),
}
impl Site {
    fn resident(self, e: &Elements) -> Key {
        match self {
            Self::Wire(id, _) => e.ids[&id],
            Self::Private(k, _) => k,
        }
    }
    fn with_inputs(self, next: Inputs) -> Self {
        match self {
            Self::Wire(id, _) => Self::Wire(id, next),
            Self::Private(k, _) => Self::Private(k, next),
        }
    }
}
#[derive(Clone, Copy)]
struct FontContext<'a> {
    strikes: &'a text::Strikes,
    rows: Option<&'a stream::Rows>,
    fresh_fonts: bool,
}
#[derive(Default)]
pub(super) struct Domains {
    fonts: Option<text::FontDemand>,
    committed: bool,
    readers: Vec<text::Read>,
    stack: Vec<Site>,
    changed: Vec<Site>,
    deltas: Vec<StrikeDelta>,
    added: Vec<StrikeKey>,
}
impl Domains {
    fn font_change(
        &mut self,
        strikes: &text::Strikes,
        old: text::StyleFonts,
        next: text::StyleFonts,
    ) -> Result<()> {
        if old != next {
            let f = self.fonts.get_or_insert_with(|| strikes.font_demand());
            f.update(old, false)?;
            f.update(next, true)?;
        }
        Ok(())
    }
    pub(super) fn reserve(&mut self, n: usize) -> Result<()> {
        pool::reserve(&mut self.stack, n)?;
        pool::reserve(&mut self.changed, n)?;
        pool::reserve(&mut self.deltas, 2 * n)?;
        pool::reserve(&mut self.added, n)
    }
    pub(super) fn reserve_readers(&mut self, n: usize) -> Result<()> {
        pool::reserve(&mut self.readers, n)
    }
    pub(super) fn clear(&mut self) {
        self.committed = false;
        self.readers.clear();
        self.fonts = None;
        self.stack.clear();
        self.changed.clear();
        self.deltas.clear();
        self.added.clear();
    }
}
impl Batch {
    // Published declarations are already validated. Only display rebasing
    // walks the live layout tree; its edit, order and lookup stacks stay empty.
    pub(in crate::tree::wire) fn reserve_display(&mut self, n: usize) -> Result<()> {
        self.domains.reserve(n)
    }
    pub(in crate::tree::wire) fn display_bytes<const FUNDED: bool>(n: u128) -> u128 {
        use base_price::array;
        2 * array::<FUNDED, Site>(n)
            + array::<FUNDED, StrikeDelta>(2 * n)
            + array::<FUNDED, StrikeKey>(n)
    }
    pub(in crate::tree::wire) fn rebase(&mut self, root: Option<u64>) {
        self.reset();
        self.root = root;
    }
    pub(in crate::tree::wire) fn prepare_domains(
        &mut self,
        e: &Elements,
        strikes: &mut std::sync::Arc<text::Strikes>,
        display: f32,
        declarations: usize,
        fresh_fonts: bool,
        rows: Option<&stream::Rows>,
    ) -> Result<text::Pending> {
        let base = Inputs::display(display);
        if let Some(root) = self.root {
            let attrs = self
                .get(root)
                .and_then(|s| s.attrs.map(|i| &self.definitions[i].attrs))
                .unwrap_or_else(|| e.attrs.authored(e.ids[&root]));
            let nested = declarations > usize::from(attrs.layout_scale.is_some());
            let fonts = FontContext {
                strikes,
                rows,
                fresh_fonts,
            };
            self.walk_domains(e, root, base, nested, fonts)?;
            for j in 0..self.post.len() {
                let edit = &self.entries[self.post[j]];
                if edit.inputs.is_none() {
                    let parent = edit.parent.map_or(base, |id| {
                        self.get(id)
                            .and_then(|s| s.inputs)
                            .unwrap_or_else(|| e.slots[e.ids[&id]].admitted)
                    });
                    self.walk_domains(e, edit.id, parent, nested, fonts)?;
                }
            }
        }
        for s in self
            .entries
            .iter()
            .filter(|s| !s.attached && s.shape.uses_glyphs())
        {
            let old = e.slots[e.ids[&s.id]].admitted;
            self.domains.deltas.push((Some(old.into()), None));
        }
        if strikes.styled() || self.domains.fonts.is_some() {
            for s in self.entries.iter().filter(|s| !s.attached) {
                let k = e.ids[&s.id];
                let old = e
                    .attrs
                    .authored(k)
                    .states
                    .fonts
                    .at(e.slots[k].admitted.scale);
                self.domains.font_change(strikes, old, Default::default())?;
            }
        }
        let d = &mut self.domains;
        let style_change = d
            .fonts
            .take()
            .or_else(|| (strikes.styled() && !d.deltas.is_empty()).then(|| strikes.font_demand()));
        let mut pending = text::Pending::default();
        let Some(rows) = rows else {
            d.committed =
                text::Strikes::prepare_full(strikes, style_change, &d.deltas, &mut d.added)?;
            return Ok(pending);
        };
        let styled = style_change.is_some() || strikes.styled();
        let styles = if let Some(fonts) = style_change {
            let base = d.deltas.len();
            let keys = strikes.plan_styles(&fonts, &mut d.deltas)?;
            d.readers
                .try_reserve(d.deltas.len() - base)
                .map_err(pool::capacity_error)?;
            d.readers.extend(
                d.deltas[base..]
                    .iter()
                    .filter_map(|&(_, k)| k)
                    .map(|k| text::Read(k, text::ReadSource::Full)),
            );
            Some((fonts, keys))
        } else {
            None
        };
        // The publisher owns this candidate; the accepted version survives rejection.
        text::Strikes::admit_readers(
            strikes,
            &mut d.readers,
            |r| match r {
                text::ReadSource::Full => None,
                text::ReadSource::Retained(k) => Some(e.text(k)),
                text::ReadSource::Wire(i) => {
                    let a = &self.definitions[i];
                    Some(
                        std::str::from_utf8(a.attrs.leaf.text().get(rows.raw(&a.range)))
                            .expect("validated UTF-8"),
                    )
                }
            },
            &d.deltas,
            styled,
            &mut d.added,
            &mut pending,
        )?;
        if !d.deltas.is_empty() || styles.is_some() {
            let s = std::sync::Arc::make_mut(strikes);
            s.reserve_history()?;
            s.commit(&d.deltas);
            if let Some((fonts, keys)) = styles {
                s.set_styles(fonts, keys);
            }
        }
        d.committed = true;
        Ok(pending)
    }
    fn walk_domains(
        &mut self,
        e: &Elements,
        root: u64,
        inherited: Inputs,
        nested: bool,
        fonts: FontContext<'_>,
    ) -> Result<()> {
        let FontContext {
            strikes,
            fresh_fonts,
            rows,
        } = fonts;
        self.domains.stack.push(Site::Wire(root, inherited));
        while let Some(site) = self.domains.stack.pop() {
            let (i, old, parent) = match site {
                Site::Wire(id, parent) => (self.position(id), e.live(id), parent),
                Site::Private(k, parent) => (None, Some(k), parent),
            };
            let old_inputs = old.map(|k| e.slots[k].admitted);
            let s = i.map(|i| &self.entries[i]);
            let a = s
                .and_then(|s| s.attrs.map(|i| &self.definitions[i].attrs))
                .unwrap_or_else(|| e.attrs.authored(site.resident(e)));
            let shape = s.map_or_else(|| e.slots[old.unwrap()].shape, |s| s.shape);
            let ordinary = s.map_or_else(
                || e.slots[old.unwrap()].slot.is_none(),
                |s| s.slot.is_none(),
            );
            let next = parent.ordinary(ordinary).child(
                a,
                shape,
                nested,
                s.map_or_else(|| &e.slots[old.unwrap()].stats, |s| &s.stats),
            )?;
            // Keep resource keys based on the frozen declaration, not the
            // current tick. The private pose additionally bounds destinations
            // from a newer policy that may never have been displayed.
            if let Site::Private(k, _) = site
                && !scale::pixels(
                    e.attrs[k].largest_length_px,
                    next.scale.max(next.upper_scale),
                )
                .is_finite()
            {
                return Err("exit geometry exceeds device range".into());
            }
            if e.attrs.version.is_some()
                && a.animation.has_exit()
                && !scale::pixels(ENTER_OFFSET_LIMIT, next.scale).is_finite()
            {
                return Err("exit translation exceeds device range".into());
            }
            if s.map_or_else(
                || e.slots[old.unwrap()].stats.mounted_enter,
                |s| s.stats.mounted_enter,
            ) && !scale::pixels(ENTER_OFFSET_LIMIT, next.scale).is_finite()
            {
                return Err("captured enter translation exceeds device range".into());
            }
            if let Some(rows) = rows
                && shape.uses_glyphs()
            {
                let key = StrikeKey::from(next);
                let new_font = fresh_fonts || old_inputs.map(StrikeKey::from) != Some(key);
                if (new_font || s.is_some_and(|s| s.attrs.is_some())) && !strikes.dense(key) {
                    let source = if shape == Shape::Text {
                        if let Some(i) = s.and_then(|s| s.attrs) {
                            (new_font
                                || old.is_none_or(|k| {
                                    e.attrs[k].leaf.text().differs(
                                        e.raw(k),
                                        a.leaf.text(),
                                        rows.raw(&self.definitions[i].range),
                                    )
                                }))
                            .then_some(text::ReadSource::Wire(i))
                        } else {
                            Some(text::ReadSource::Retained(old.expect("retained glyphs")))
                        }
                    } else {
                        Some(text::ReadSource::Full)
                    };
                    if let Some(source) = source {
                        self.domains
                            .readers
                            .try_reserve(1)
                            .map_err(pool::capacity_error)?;
                        self.domains.readers.push(text::Read(key, source));
                    }
                }
            }
            let order = s.and_then(|s| s.order);
            if let Some(i) = i {
                self.entries[i].inputs = Some(next);
            }
            if a.states.fonts.any() || strikes.styled() {
                let prev = old
                    .filter(|_| !fresh_fonts)
                    .map(|k| {
                        e.attrs
                            .authored(k)
                            .states
                            .fonts
                            .at(e.slots[k].admitted.scale)
                    })
                    .unwrap_or_default();
                self.domains
                    .font_change(strikes, prev, a.states.fonts.at(next.scale))?;
            }
            if old_inputs != Some(next) {
                self.domains.changed.push(site.with_inputs(next))
            } else if !fresh_fonts {
                continue;
            }
            if shape.uses_glyphs() {
                let delta = (
                    old_inputs.filter(|_| !fresh_fonts).map(StrikeKey::from),
                    Some(next.into()),
                );
                if delta.0 != delta.1 {
                    self.domains.deltas.push(delta);
                }
            }
            if let Some(order) = order {
                self.domains.stack.extend(
                    self.orders
                        .get(order)
                        .keys
                        .iter()
                        .map(|&id| Site::Wire(id, next)),
                );
            } else {
                self.domains
                    .stack
                    .extend(e.owned(old.unwrap()).iter().map(|&k| {
                        if e.slots[k].private() {
                            Site::Private(k, next)
                        } else {
                            Site::Wire(e.slots[k].id, next)
                        }
                    }));
            }
        }
        Ok(())
    }
    pub(in crate::tree::wire) fn changed_input_bound(&self) -> usize {
        self.domains.changed.len()
    }
    pub(in crate::tree::wire) fn changed_inputs(&self) -> impl Iterator<Item = (u64, Inputs)> + '_ {
        self.domains.changed.iter().filter_map(|s| match *s {
            Site::Wire(id, next) => Some((id, next)),
            Site::Private(..) => None,
        })
    }
    pub(in crate::tree::wire) fn commit_strikes(
        &self,
        strikes: &mut std::sync::Arc<text::Strikes>,
    ) {
        if !self.domains.committed && !self.domains.deltas.is_empty() {
            std::sync::Arc::make_mut(strikes).commit(&self.domains.deltas);
        }
    }
    pub(in crate::tree::wire) fn publish_domains(&self, e: &mut Elements, l: &mut Layers) {
        self.commit_strikes(&mut l.text.strikes);
        for &s in &self.domains.changed {
            let (k, next) = match s {
                Site::Wire(id, next) => (e.ids[&id], next),
                Site::Private(k, next) => (k, next),
            };
            e.slots[k].admitted = next;
        }
    }
}
