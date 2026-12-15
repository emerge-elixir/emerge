//! Tab stops are declarations, not visible hit rectangles. Pack their boxes in
//! unscrolled port space. A controller replacement can refresh port receipts
//! without reopening tab order; ordinary native scrolling shares both banks.
use super::*;
use skia_safe::Matrix;

#[derive(Clone, Copy)]
pub(crate) struct Stop {
    pub key: Attachment,
    pub id: u64,
    pub actions: Actions,
    pub parent: Option<Attachment>,
    pub bounds: Rect, // in the nearest port's axes
}
#[derive(Clone, Copy)]
pub(crate) struct Enclosure {
    key: Attachment,
    id: u64,
    frame: Rect,
    pub viewport: Rect,
    pub parent: Option<Attachment>,
    to_parent: Matrix,
}
impl Enclosure {
    pub fn outward(self, r: Rect) -> Rect {
        mapped(self.to_parent, r)
    }
}
fn mapped(m: Matrix, r: Rect) -> Rect {
    let b = m.map_rect(sk(r)).0;
    Rect {
        x: b.left,
        y: b.top,
        width: b.width(),
        height: b.height(),
    }
}
#[derive(Clone, Copy)]
struct HoverLink {
    parent: Option<Attachment>,
    styled: bool,
    leave: bool,
}
type SliderStop = (usize, Arc<slider::Endpoint>, [f64; 2]);
#[derive(Default)]
struct Order {
    stops: Vec<Stop>,
    bound: HashMap<Attachment, Arc<key_bindings::Index>>,
    has_soft: bool,
    editors: Vec<(usize, Arc<editor::Endpoint>)>,
    sliders: Vec<SliderStop>,
    hover: HashMap<Attachment, HoverLink>,
    by_key: HashMap<Attachment, usize>,
    ports: Vec<Enclosure>,
    by_port: HashMap<Attachment, usize>,
    autofocus: Option<(u64, Attachment)>,
}
#[derive(Clone)]
pub(crate) struct Navigation {
    order: Arc<Order>,
    pub(super) lines: Option<Arc<editor_line::Lines>>,
    values: Option<Arc<values::Values>>,
    // Same ordinals as order.ports; no lookup or pose copying to refresh these.
    views: Arc<Views>,
}
impl Navigation {
    pub fn hover_chain(&self, leaf: Attachment) -> impl Iterator<Item = Attachment> + '_ {
        std::iter::successors(Some(leaf), |key| self.order.hover.get(key)?.parent)
    }
    pub fn listens_for_leave(&self, key: Attachment) -> bool {
        self.order.hover.get(&key).is_some_and(|l| l.leave)
    }
    pub fn styled_chain(&self, leaf: Attachment) -> impl Iterator<Item = Attachment> + '_ {
        self.hover_chain(leaf)
            .filter(|k| self.order.hover.get(k).is_some_and(|l| l.styled))
    }
    pub fn same_order(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.order, &other.order)
    }
    pub fn same_receipts(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.views, &other.views)
    }
    pub fn autofocus(&self) -> Option<(u64, Attachment)> {
        self.order.autofocus
    }
    pub fn enclosure(&self, key: Attachment) -> Option<(Enclosure, ScrollHit)> {
        let &i = self.order.by_port.get(&key)?;
        let p = self.order.ports[i];
        Some((
            p,
            ScrollHit::unprojected(key, p.id, self.views.0[i], p.frame),
        ))
    }
    pub fn pick(
        &self,
        key: Attachment,
        xy: [f64; 2],
        word: bool,
        extend: bool,
    ) -> Option<editor::Pick> {
        self.lines
            .as_ref()?
            .pick(key, xy, word, extend, self.values.as_deref())
    }
    pub fn navigate(
        &self,
        key: Attachment,
        m: editor::Motion,
        extend: bool,
        inbox: &editor::Inbox,
    ) -> bool {
        let Some((field, lines)) = self.editor(key).zip(self.lines.as_ref()) else {
            return false;
        };
        inbox.navigate(key, field, extend, |text, rev, cursor, predicted| {
            lines.target(key, m, text, rev, cursor, predicted)
        })
    }
    pub fn bindings(&self, key: Attachment) -> key_bindings::Bindings<'_> {
        self.order
            .bound
            .get(&key)
            .map(|i| key_bindings::Bindings::from_index(i))
            .unwrap_or_default()
    }
    pub fn has_virtual_keys(&self) -> bool {
        self.order.has_soft
    }
    pub fn virtual_key(&self, key: Attachment) -> Option<&key_bindings::VirtualKey<Box<str>>> {
        self.order.bound.get(&key)?.soft.as_ref()
    }
    pub fn slider(&self, key: Attachment) -> Option<(&Arc<slider::Endpoint>, [f64; 2])> {
        let idx = self.order.by_key.get(&key)?;
        let s = &self.order.sliders[self.order.sliders.binary_search_by_key(idx, |v| v.0).ok()?];
        Some((&s.1, s.2))
    }
    pub fn editor(&self, key: Attachment) -> Option<&Arc<editor::Endpoint>> {
        let i = self.order.by_key.get(&key)?;
        let j = self.order.editors.binary_search_by_key(i, |v| v.0).ok()?;
        Some(&self.order.editors[j].1)
    }
    pub fn get(&self, key: Attachment) -> Option<Stop> {
        self.order.by_key.get(&key).map(|&i| self.order.stops[i])
    }
    pub fn tab(&self, current: Option<Attachment>, back: bool) -> Option<Stop> {
        let stops = &self.order.stops;
        if stops.is_empty() {
            return None;
        }
        let i = current.and_then(|k| self.order.by_key.get(&k).copied());
        let next = if back {
            i.unwrap_or(0).checked_sub(1).unwrap_or(stops.len() - 1)
        } else {
            i.map_or(0, |i| (i + 1) % stops.len())
        };
        Some(stops[next])
    }
}
impl Order {
    // Hover ancestry follows ownership, even across a scroll or Nearby edge.
    // No geometry here: a pose change must not rebuild this index by itself.
    fn visit_hover(&mut self, e: &Elements, k: Key, parent: Option<Attachment>, inside: bool) {
        let m = &e.slots[k];
        if m.private() || m.stats.hit.mouse_mask() & Actions::HOVER_PATH == 0 && !inside {
            return;
        }
        let actions = e.attrs[k].actions;
        let key = Attachment(k, m.attachment);
        let styled = actions.has(Actions::STYLE_OVER);
        let tracks = actions.has(Actions::HOVER_PATH);
        if tracks || inside && actions.any() {
            self.hover.insert(
                key,
                HoverLink {
                    parent,
                    styled,
                    leave: actions.has(Actions::MOUSE_LEAVE),
                },
            );
        }
        let parent = if tracks { Some(key) } else { parent };
        let inside = inside || styled;
        if m.stats.hit.hover_children() || inside && m.stats.has_row_targets() {
            for (_, child) in e.order(k).owned() {
                self.visit_hover(e, child, parent, inside);
            }
        }
    }
    fn visit(
        &mut self,
        e: &Elements,
        l: &Layers,
        k: Key,
        parent: Option<Attachment>,
        matrix: Matrix,
    ) {
        let m = &e.slots[k];
        if m.private() || m.stats.stops.is_empty() {
            return;
        }
        let a = &e.attrs[k];
        let ctx = l.paint[k]; // stable, NOT the current visible projection
        let f = ctx.frame;
        let matrix = if a.posed() {
            let local = a.pose.matrix(f);
            if local.invert().is_none() {
                return;
            } // same usable plane as hit packing
            matrix * local
        } else {
            matrix
        };
        let bounds = mapped(matrix, f);
        if !ctx.zoom.is_finite() || ctx.zoom == 0. || !matrix.is_finite() || !sk(bounds).is_finite()
        {
            return;
        }
        let key = Attachment(k, m.attachment);
        if a.actions.has(Actions::KEYS | Actions::VIRTUAL)
            && let Some(index) = e
                .attrs
                .version
                .as_ref()
                .and_then(|v| v.get(k)?.block.bindings.as_ref())
        {
            self.has_soft |= index.soft.is_some();
            self.bound.insert(key, index.clone());
        }
        if a.actions.focusable() && f.width > 0. && f.height > 0. {
            if m.shape.editor()
                && let Some(field) = e.editors.get(&k)
            {
                self.editors.push((self.stops.len(), field.input.clone()));
            }
            if m.shape == Shape::Slider
                && let Some(v) = e.sliders.get(&k)
            {
                self.sliders.push((
                    self.stops.len(),
                    v.input.clone(),
                    l.slider_track(e, k, ctx.scale),
                ));
            }
            self.by_key.insert(key, self.stops.len());
            self.stops.push(Stop {
                key,
                id: m.id,
                actions: a.actions,
                bounds,
                parent,
            });
            let mount = if a.autofocus {
                e.attrs
                    .version
                    .as_ref()
                    .and_then(|v| v.get(k))
                    .map_or(0, |r| r.autofocus_mount)
            } else {
                0
            };
            if mount > self.autofocus.map_or(0, |(v, _)| v) {
                self.autofocus = Some((mount, key));
            }
        }
        let port = a.scroll.port();
        if port {
            self.by_port.insert(key, self.ports.len());
            self.ports.push(Enclosure {
                key,
                id: m.id,
                frame: f,
                viewport: a.decor.inner_rect(f, ctx.scale),
                parent,
                to_parent: matrix,
            });
        }
        if m.stats.stops.children() != 0 {
            for (slot, c) in e.order(k).owned() {
                if port && slot.is_none() {
                    self.visit(e, l, c, Some(key), Matrix::new_identity());
                } else {
                    self.visit(e, l, c, parent, matrix);
                }
            }
        }
    }
}
impl buffers::Packed<6> for Order {
    fn capacities(&self) -> [usize; 6] {
        [
            self.stops.capacity().min(self.by_key.capacity()),
            self.ports.capacity().min(self.by_port.capacity()),
            self.editors.capacity(),
            self.bound.capacity(),
            self.sliders.capacity(),
            self.hover.capacity(),
        ]
    }
    fn reserve(
        &mut self,
        [stops, ports, editors, bound, sliders, hover]: [usize; 6],
    ) -> Result<(), String> {
        self.hover
            .try_reserve(hover.saturating_sub(self.hover.len()))
            .map_err(pool::capacity_error)?;
        pool::reserve(&mut self.sliders, sliders)?;
        self.bound
            .try_reserve(bound.saturating_sub(self.bound.len()))
            .map_err(pool::capacity_error)?;
        pool::reserve(&mut self.editors, editors)?;
        pool::reserve(&mut self.stops, stops)?;
        pool::reserve(&mut self.ports, ports)?;
        self.by_key
            .try_reserve(stops.saturating_sub(self.by_key.len()))
            .map_err(pool::capacity_error)?;
        self.by_port
            .try_reserve(ports.saturating_sub(self.by_port.len()))
            .map_err(pool::capacity_error)
    }
    fn clear(&mut self) {
        self.stops.clear();
        self.sliders.clear();
        self.editors.clear();
        self.bound.clear();
        self.has_soft = false;
        self.hover.clear();
        self.by_key.clear();
        self.ports.clear();
        self.by_port.clear();
        self.autofocus = None;
    }
}
#[derive(Default)]
struct Views(Vec<scroll::View>);
impl buffers::Packed<1> for Views {
    fn capacities(&self) -> [usize; 1] {
        [self.0.capacity()]
    }
    fn reserve(&mut self, [ports]: [usize; 1]) -> Result<(), String> {
        pool::reserve(&mut self.0, ports)
    }
    fn clear(&mut self) {
        self.0.clear();
    }
}
pub(super) struct Bank {
    order: Buffers<Order, 6>,
    lines: Option<editor_line::Bank>,
    views: Buffers<Views, 1>,
}
impl Bank {
    pub fn available(&self, l: &Layers) -> bool {
        (!(l.editor_lines_changed || l.navigation_changed)
            || self.lines.as_ref().is_none_or(|b| b.available()))
            && (!l.navigation_changed || self.order.available())
            && (!(l.navigation_changed || l.focus_ports_changed) || self.views.available())
    }
    pub fn prepare(&mut self, e: &Elements, l: &mut Layers, root: Key) {
        debug_assert!(self.available(l));
        if (std::mem::take(&mut l.editor_lines_changed) || l.navigation_changed)
            && let Some(lines) = &mut self.lines
        {
            lines.publish(e, l);
        }
        if l.navigation_changed {
            self.order.build.visit_hover(e, root, None, false);
            self.order
                .build
                .visit(e, l, root, None, Matrix::new_identity());
            self.order.publish();
            l.navigation_changed = false;
            l.focus_ports_changed = true;
        }
        if std::mem::take(&mut l.focus_ports_changed) {
            self.views.build.0.extend(
                self.order
                    .current()
                    .ports
                    .iter()
                    .map(|p| l.scroll.view(p.key.0)),
            );
            self.views.publish();
        }
    }
    pub fn snapshot(&self, values: Option<Arc<values::Values>>) -> Navigation {
        Navigation {
            values,
            order: self.order.current().clone(),
            lines: self.lines.as_ref().map(|b| b.current().clone()),
            views: self.views.current().clone(),
        }
    }
}
pub(in crate::tree) fn hover_credit(n: usize, readers: usize) -> u128 {
    (readers + 1) as u128 * base_price::hash::<true, Attachment, HoverLink>(n as u128)
}
pub(in crate::tree) fn slider_credit(n: usize, readers: usize) -> u128 {
    (readers + 1) as u128 * base_price::array::<true, SliderStop>(n as u128)
        + base_price::hash::<true, Key, slider::Mounted>(n as u128)
}
pub(in crate::tree) fn bound_stop_credit(n: usize, readers: usize) -> u128 {
    (readers + 1) as u128
        * base_price::hash::<true, Attachment, Arc<key_bindings::Index>>(n as u128)
}
impl Output {
    fn navigation_bank(&mut self) -> &mut Bank {
        self.navigation.get_or_insert_with(|| Bank {
            order: Buffers::new(self.hits.readers()),
            lines: None,
            views: Buffers::new(self.hits.readers()),
        })
    }
    pub(in crate::tree) fn reserve_hover(&mut self, n: usize, b: Budget) -> Result<(), String> {
        if n != 0 {
            self.navigation_bank()
                .order
                .reserve([0, 0, 0, 0, 0, n], b)?;
        }
        Ok(())
    }
    pub(in crate::tree) fn reserve_slider_stops(&mut self, n: usize) -> Result<(), String> {
        if n > 0 {
            self.navigation
                .as_mut()
                .expect("slider stops")
                .order
                .reserve([0, 0, 0, 0, n, 0], Budget(0))?;
        }
        Ok(())
    }
    pub(in crate::tree) fn reserve_bound_stops(&mut self, n: usize) -> Result<(), String> {
        if n != 0 {
            self.navigation
                .as_mut()
                .expect("bound stops")
                .order
                .reserve([0, 0, 0, n, 0, 0], Budget(0))?;
        }
        Ok(())
    }
    pub(in crate::tree) fn reserve_editor_stops(
        &mut self,
        single: usize,
        multi: usize,
    ) -> Result<(), String> {
        let n = single + multi;
        if n > 0 {
            let bank = self.navigation.as_mut().expect("editor focus stops");
            bank.order.reserve([0, 0, n, 0, 0, 0], Budget(0))?;
            bank.lines = Some(editor_line::Bank::new(self.hits.readers(), single, multi)?);
        }
        Ok(())
    }
    pub(in crate::tree) fn reserve_navigation(
        &mut self,
        stops: usize,
        ports: usize,
        b: Budget,
    ) -> Result<(), String> {
        if stops > 0 {
            let bank = self.navigation_bank();
            bank.order.reserve([stops, ports, 0, 0, 0, 0], b)?;
            bank.views.reserve([ports], b)?;
        }
        Ok(())
    }
}
