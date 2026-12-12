//! Sparse subscriptions. Rebinding queues at most one job per occurrence.
//! A completion publishes a whole immutable source (pixels *and* dimensions).
use super::*;
use crate::raster_assets::{Input, Pictures, Request, Source};

#[derive(Default)]
struct Binding {
    source: Source,
    generation: u64,
    queued: Option<usize>,
}
#[derive(Default)]
pub(super) struct Images {
    slots: SecondaryMap<Key, Binding>,
    queue: Vec<Key>,
    generation: u64,
    pub active: usize,
}
impl Images {
    pub fn bound(&self, k: Key) -> bool {
        self.slots.contains_key(k)
    }
    pub fn inherit(&mut self, old: &mut Self, version: &declaration::Records) {
        self.generation = old.generation;
        version.each(|k, r| {
            if r.block.attrs.has_art()
                && let Some(mut b) = old.slots.remove(k)
            {
                if b.queued.is_some() {
                    b.queued = Some(self.queue.len());
                    self.queue.push(k);
                }
                self.slots.insert(k, b);
            }
        });
    }
    pub fn reserve(&mut self, keys: usize, active: usize, budget: Budget) -> Result<(), String> {
        if active != 0 {
            self.slots
                .try_set_capacity(keys)
                .map_err(pool::capacity_error)?;
            // The commit cancels removed subscriptions before inserting new ones.
            if active > self.queue.capacity() {
                pool::reserve(&mut self.queue, budget.capacity(active))?;
            }
        }
        Ok(())
    }
    pub fn freeze(&mut self, k: Key, source: &Source) -> Option<Source> {
        if self
            .slots
            .get(k)
            .is_some_and(|b| b.generation == 0 && &b.source == source)
        {
            return None;
        }
        let old = self.remove(k);
        self.slots.insert(
            k,
            Binding {
                source: source.clone(),
                ..Binding::default()
            },
        );
        old
    }
    pub fn request(&mut self, k: Key) {
        self.generation += 1;
        let b = self.slots.entry(k).unwrap().or_default();
        b.generation = self.generation;
        if b.queued.is_none() {
            b.queued = Some(self.queue.len());
            self.queue.push(k);
        }
    }
    pub fn remove(&mut self, k: Key) -> Option<Source> {
        let binding = self.slots.remove(k)?;
        if let Some(i) = binding.queued {
            self.queue.swap_remove(i);
            if let Some(&moved) = self.queue.get(i) {
                self.slots[moved].queued = Some(i);
            }
        }
        Some(binding.source)
    }
    pub fn source(&self, k: Key) -> &Source {
        &self.slots[k].source
    }
}
impl Elements {
    pub fn withdraw_art(&mut self, k: Key) {
        if let Some(old) = self.images.remove(k) {
            // A -> color -> A can fold before compute, but the final A has a
            // fresh subscription. Compare its bound pixels with the first A.
            self.slots[k].change.image.get_or_insert(old);
        }
    }
}
pub(crate) enum Ticket {
    Open(Key, u64),
    Fit(paint::fits::Job),
}
impl Tree {
    // A settings refresh is not a declaration edit. Reissue file tickets
    // without unbinding their current sources or touching frozen readers.
    pub(crate) fn refresh_images(&mut self) -> bool {
        let e = &mut self.elements;
        if e.images.active == 0 {
            return false;
        }
        let previous = e.images.generation;
        for (k, slot) in e.slots.iter() {
            if !slot.private()
                && slot.detached.is_none()
                && e.images.bound(k)
                && matches!(e.attrs[k].image_src.get(e.raw(k)).first(), Some(1 | 2))
            {
                e.images.request(k);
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
            let k = e.images.queue[i];
            let raw = e.attrs[k].image_src.get(e.raw(k));
            let art = match raw[0] {
                1 => {
                    pictures.named(std::str::from_utf8(&raw[3..]).expect("validated logical name"))
                }
                4 => pictures.known(raw[1..].try_into().unwrap()),
                // An absolute file must pass the configured policy before sharing.
                _ => None,
            };
            if let Some(art) = art {
                e.images.queue.swap_remove(i);
                if let Some(&moved) = e.images.queue.get(i) {
                    e.images.slots[moved].queued = Some(i);
                }
                let b = &mut e.images.slots[k];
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
        let Some(k) = e.images.queue.pop() else {
            return self
                .output
                .fits
                .next()
                .map(|(job, r)| (Ticket::Fit(job), r));
        };
        let b = &mut e.images.slots[k];
        b.queued = None;
        let ticket = Ticket::Open(k, b.generation);
        let a = &e.attrs[k];
        let raw = a.image_src.get(e.raw(k));
        let input = match raw[0] {
            4 => {
                let id = raw[1..].try_into().unwrap();
                let data = if let Some(v) = &e.attrs.version {
                    v.get(k)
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
        Some((ticket, Request::Open(input, a.svg_expected)))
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
                            if let Some(b) = e.images.slots.get_mut(k)
                                && matches!(&b.source, Source::Sized(r) if r == &record)
                            {
                                let old = std::mem::replace(&mut b.source, Source::Failed);
                                e.slots[k].change.image.get_or_insert(old);
                                e.touch(k);
                            }
                        }
                        self.output.cancel_fits(e);
                        true
                    }
                };
            }
        };
        let Some(b) = e.images.slots.get_mut(k) else {
            return false;
        };
        if b.generation != generation || b.source == source {
            return false;
        }
        // Keep the actual bound image during a replacement. Never infer the
        // next file's dimensions from the last frame or a partially read file.
        let old = std::mem::replace(&mut b.source, source);
        e.slots[k].change.image.get_or_insert(old);
        e.touch(k);
        self.output.cancel_fits(e);
        true
    }
}
impl Images {
    pub(super) fn base_bytes<const FUNDED: bool>(keys: u128, images: u128) -> u128 {
        if images == 0 {
            0
        } else {
            base_price::secondary::<FUNDED, Binding>(keys)
                + base_price::array::<FUNDED, Key>(images)
        }
    }
}
