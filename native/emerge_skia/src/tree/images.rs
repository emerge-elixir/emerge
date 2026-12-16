//! Sparse subscriptions. Rebinding queues at most one job per artwork site.
//! A completion publishes a whole immutable source (pixels *and* dimensions).
use super::*;
use crate::raster_assets::{Input, Pictures, Request, Source};
use std::time::{Duration, Instant};

// The live actor arms each subscription once, even if it is queued behind a
// slow open. Neither a detached snapshot nor a sealed drawing reads a clock.
const INDICATOR_DELAY: Duration = Duration::from_millis(100);

// Independent subscriptions even when the same file supplies both paints.
// Only the foreground supplies intrinsic dimensions and an SVG expectation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Site {
    Background(Key),
    Foreground(Key),
}
impl Site {
    pub fn both(k: Key) -> [Self; 2] {
        [Self::Background(k), Self::Foreground(k)]
    }
    pub fn owner(self) -> Key {
        match self {
            Self::Background(k) | Self::Foreground(k) => k,
        }
    }
    fn source(self, a: &Attrs) -> (decoration::Bytes, bool) {
        match self {
            Self::Background(_) => (a.backdrop, false),
            Self::Foreground(_) => (a.leaf.image(), a.svg_expected),
        }
    }
    pub(super) fn present(self, a: &Attrs) -> bool {
        self.source(a).0.len != 0
    }
    pub(super) fn invalidate(self, e: &mut Elements, old: Source) {
        let c = &mut e.slots[self.owner()].change;
        match self {
            Self::Foreground(_) => {
                c.image.get_or_insert(old);
            }
            Self::Background(_) => c.backdrop_changed = true,
        }
    }
}
#[derive(Clone, Copy, Default)]
enum BackgroundRequest {
    #[default]
    Unchanged,
    Replace,
    Preload,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Requests {
    foreground: bool,
    background: BackgroundRequest,
}
impl Requests {
    pub fn between(old: Option<(&Attrs, &[u8])>, a: &Attrs, raw: &[u8]) -> Self {
        Self {
            foreground: a.leaf.image().len != 0
                && old.is_none_or(|(b, prev)| {
                    b.svg_expected != a.svg_expected
                        || b.leaf.image().differs(prev, a.leaf.image(), raw)
                }),
            background: if a.backdrop.len == 0
                || old.is_some_and(|(b, prev)| !b.backdrop.differs(prev, a.backdrop, raw))
            {
                BackgroundRequest::Unchanged
            } else if a.file_exit() && a.backdrop_mix == 255 {
                BackgroundRequest::Preload
            } else {
                BackgroundRequest::Replace
            },
        }
    }
    pub fn submit(self, images: &mut Images, k: Key) {
        if !matches!(self.background, BackgroundRequest::Unchanged) {
            // A replacement may keep displaying the old picture, but an unseen
            // destination must never borrow another file while its open is pending.
            if matches!(self.background, BackgroundRequest::Preload) {
                images.remove_site(Site::Background(k));
            }
            images.request(Site::Background(k));
        }
        if self.foreground {
            images.request(Site::Foreground(k));
        }
    }
}
#[derive(Clone, Copy)]
struct Open {
    key: Site,
    show_at: Option<Instant>,
}

// Animation, input and media turns don't re-scan stalled opens.
#[derive(Default)]
enum Indicators {
    #[default]
    Changed,
    Scheduled(Option<Instant>),
}

#[derive(Default)]
struct Binding {
    source: Source,
    generation: u64,
    queued: Option<usize>,
}
#[derive(Default)]
pub(super) struct Images {
    slots: HashMap<Site, Binding>,
    queue: Vec<Open>,
    opening: Option<Open>,
    indicators: Indicators,
    generation: u64,
    pub active: usize,
}
impl Images {
    pub fn bound(&self, k: Site) -> bool {
        self.slots.contains_key(&k)
    }
    pub fn inherit(&mut self, old: &mut Self, version: &declaration::Records) {
        self.generation = old.generation;
        version.each(|k, r| {
            for k in Site::both(k) {
                if !k.present(&r.block.attrs) {
                    continue;
                }
                let Some(mut b) = old.slots.remove(&k) else {
                    continue;
                };
                if let Some(i) = b.queued {
                    b.queued = Some(self.queue.len());
                    self.queue.push(old.queue[i]);
                } else if old.opening.is_some_and(|job| job.key == k) {
                    self.opening = old.opening;
                }
                self.slots.insert(k, b);
            }
        });
    }
    pub fn reserve(&mut self, active: usize, budget: Budget) -> Result<(), String> {
        if active != 0 {
            // Half occupancy permits in-place rehash on subscription turnover.
            self.slots
                .try_reserve((2 * active).saturating_sub(self.slots.len()))
                .map_err(pool::capacity_error)?;
            // The commit cancels removed subscriptions before inserting new ones.
            if active > self.queue.capacity() {
                pool::reserve(&mut self.queue, budget.capacity(active))?;
            }
        }
        Ok(())
    }
    pub fn freeze(&mut self, k: Site, source: &Source) -> Option<Source> {
        if self
            .slots
            .get(&k)
            .is_some_and(|b| b.generation == 0 && &b.source == source)
        {
            return None;
        }
        let old = self.remove_site(k);
        self.slots.insert(
            k,
            Binding {
                source: source.clone(),
                ..Binding::default()
            },
        );
        old
    }
    pub fn request(&mut self, k: Site) {
        self.cancel_open(k);
        self.generation += 1;
        let b = self.slots.entry(k).or_default();
        b.generation = self.generation;
        let job = Open {
            key: k,
            show_at: None,
        };
        if let Some(i) = b.queued {
            self.queue[i] = job;
        } else {
            b.queued = Some(self.queue.len());
            self.queue.push(job);
        }
    }
    fn cancel_open(&mut self, k: Site) {
        self.indicators = Indicators::Changed;
        if self.opening.is_some_and(|job| job.key == k) {
            self.opening = None;
        }
    }
    fn dequeue(&mut self, i: usize) {
        self.queue.swap_remove(i);
        if let Some(moved) = self.queue.get(i) {
            self.slots.get_mut(&moved.key).unwrap().queued = Some(i);
        }
    }
    pub fn remove(&mut self, k: Key) {
        for site in Site::both(k) {
            self.remove_site(site);
        }
    }
    pub fn remove_site(&mut self, k: Site) -> Option<Source> {
        let binding = self.slots.remove(&k)?;
        self.cancel_open(k);
        if let Some(i) = binding.queued {
            self.dequeue(i);
        }
        Some(binding.source)
    }
    pub fn source(&self, k: Key) -> &Source {
        self.source_at(Site::Foreground(k))
    }
    pub fn source_at(&self, site: Site) -> &Source {
        &self.slots[&site].source
    }
}
impl Elements {
    // Resolve the same source that install/style selection subscribed to,
    // even while a solid keyframe hides it until the entrance releases.
    fn subscribed_art(&self, site: Site) -> (&[u8], bool) {
        let k = site.owner();
        let a = self.attrs.selected(k).expect("subscribed declaration");
        let (src, svg) = site.source(a);
        (src.get(self.raw(k)), svg)
    }
    pub fn withdraw_site(&mut self, site: Site) {
        if let Some(old) = self.images.remove_site(site) {
            site.invalidate(self, old);
        }
    }
    pub fn withdraw_art(&mut self, k: Key) {
        for site in Site::both(k) {
            self.withdraw_site(site);
        }
    }
}
pub(crate) enum Ticket {
    Open(Site, u64),
    Fit(paint::fits::Job),
}
impl Tree {
    /// Drain ready replies before this call: completion wins on the deadline.
    /// Visit only outstanding opens, never the tree or resident pictures.
    pub(crate) fn sample_indicators(&mut self, now: Instant) -> (bool, Option<Instant>) {
        let e = &mut self.elements;
        if let Indicators::Scheduled(next) = e.images.indicators
            && next.is_none_or(|at| at > now)
        {
            return (false, next);
        }
        let mut next = None;
        let mut changed = false;
        // The single worker may have popped one more open from the queue.
        for i in 0..=e.images.queue.len() {
            let Some(job) = e.images.queue.get_mut(i).or(e.images.opening.as_mut()) else {
                continue;
            };
            let k = job.key;
            let source = &mut e.images.slots.get_mut(&k).unwrap().source;
            if !matches!(source, Source::Pending | Source::Loading) {
                continue; // keep the bound picture during replacement
            }
            let deadline = *job.show_at.get_or_insert(now + INDICATOR_DELAY);
            let target = if now < deadline {
                next = Some(next.map_or(deadline, |at: Instant| at.min(deadline)));
                Source::Pending
            } else {
                Source::Loading
            };
            if *source != target {
                let old = std::mem::replace(source, target);
                k.invalidate(e, old);
                e.touch(k.owner());
                changed = true;
            }
        }
        e.images.indicators = Indicators::Scheduled(next);
        (changed, next)
    }
    // A settings refresh is not a declaration edit. Reissue file tickets
    // without unbinding their current sources or touching frozen readers.
    pub(crate) fn refresh_images(&mut self) -> bool {
        let e = &mut self.elements;
        if e.images.active == 0 {
            return false;
        }
        let previous = e.images.generation;
        for (k, slot) in e.slots.iter() {
            if slot.private() || slot.detached.is_some() {
                continue;
            }
            for site in Site::both(k) {
                if e.images.bound(site) && matches!(e.subscribed_art(site).0.first(), Some(1 | 2)) {
                    e.images.request(site);
                }
            }
        }
        // Only unsealed fit work needs another layout turn. A new open
        // otherwise schedules its own invalidation when the result binds.
        if e.images.generation != previous && self.output.fits.waiting() {
            self.output.cancel_fits(e);
            return true;
        }
        false
    }
    pub(crate) fn needs_images(&self) -> bool {
        !self.elements.images.queue.is_empty()
    }
    /// Publish already-authorized logical snapshots and owned content without
    /// scheduling I/O. A warm remount cannot race the display's first frame.
    pub(crate) fn bind_ready_pictures(&mut self, pictures: &Pictures) -> bool {
        let mut changed = false;
        for i in (0..self.elements.images.queue.len()).rev() {
            let e = &mut self.elements;
            let k = e.images.queue[i].key;
            let (raw, _) = e.subscribed_art(k);
            let art = match raw[0] {
                1 => {
                    pictures.named(std::str::from_utf8(&raw[3..]).expect("validated logical name"))
                }
                4 => pictures.known(raw[1..].try_into().unwrap()),
                // An absolute file must pass the configured policy before sharing.
                _ => None,
            };
            if let Some(art) = art {
                e.images.dequeue(i);
                let b = e.images.slots.get_mut(&k).unwrap();
                b.queued = None;
                let ticket = Ticket::Open(k, b.generation);
                changed |= self.complete_image(&ticket, Source::Picture(art));
            }
        }
        changed
    }
    pub(crate) fn waiting_for_pixels(&self) -> bool {
        self.output.fits.waiting()
    }
    pub(crate) fn next_image(&mut self) -> Option<(Ticket, Request)> {
        let e = &mut self.elements;
        let Some(job) = e.images.queue.pop() else {
            return self
                .output
                .fits
                .next()
                .map(|(job, r)| (Ticket::Fit(job), r));
        };
        let k = job.key;
        e.images.opening = Some(job);
        let b = e.images.slots.get_mut(&k).unwrap();
        b.queued = None;
        let ticket = Ticket::Open(k, b.generation);
        let (raw, svg_expected) = e.subscribed_art(k);
        let input = match raw[0] {
            4 => {
                let id = raw[1..].try_into().unwrap();
                let data = if let Some(v) = &e.attrs.version {
                    v.get(k.owner())
                        .unwrap()
                        .block
                        .media
                        .as_ref()
                        .expect("declared media")
                } else {
                    e.media.get(&id)
                };
                Input::Bytes(id, data.clone())
            }
            tag => {
                let name = std::str::from_utf8(&raw[3..])
                    .expect("validated filename")
                    .to_owned();
                if tag == 1 {
                    Input::Logical(name)
                } else {
                    Input::Runtime(name)
                }
            }
        };
        Some((ticket, Request::Open(input, svg_expected)))
    }
    pub(crate) fn complete_image(&mut self, ticket: &Ticket, source: Source) -> bool {
        let e = &mut self.elements;
        let (k, generation) = match ticket {
            Ticket::Open(k, generation) => (*k, *generation),
            Ticket::Fit(job) => {
                return match self.output.fits.complete(job, source) {
                    Ok(ready) => ready,
                    Err(record) => {
                        // A metadata-valid file can still fail pixel decode. Only
                        // the visible, still-bound occurrences read that failure.
                        for k in self.output.fits.users(&record) {
                            if let Some(b) = e.images.slots.get_mut(&k)
                                && matches!(&b.source, Source::Sized(r) if r == &record)
                            {
                                let old = std::mem::replace(&mut b.source, Source::Failed);
                                k.invalidate(e, old);
                                e.touch(k.owner());
                            }
                        }
                        self.output.cancel_fits(e);
                        true
                    }
                };
            }
        };
        if e.images
            .slots
            .get(&k)
            .is_none_or(|b| b.generation != generation)
        {
            return false;
        }
        e.images.cancel_open(k);
        let b = e.images.slots.get_mut(&k).unwrap();
        if b.source == source {
            return false;
        }
        // Keep the actual bound image during a replacement. Never infer the
        // next file's dimensions from the last frame or a partially read file.
        let old = std::mem::replace(&mut b.source, source);
        k.invalidate(e, old);
        e.touch(k.owner());
        self.output.cancel_fits(e);
        true
    }
}
impl Images {
    pub(super) fn base_bytes<const FUNDED: bool>(images: u128) -> u128 {
        if images == 0 {
            0
        } else {
            base_price::hash::<FUNDED, Site, Binding>(2 * images)
                + base_price::array::<FUNDED, Open>(images)
        }
    }
}
