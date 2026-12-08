//! Installed geometry for exits and fill-entrance width handoffs. A scene owns immutable rows, not actor tracks. An
//! unchanged bank is constant time to seal. Between membership changes, each
//! writable bank catches up only the occurrences changed since it was sealed.
use super::*;

#[derive(Clone, Copy, PartialEq)]
pub(in crate::tree) struct Pose {
    device: [f32; 2],
    scale: f32,
    opacity: Option<u8>,
    extent: [f32; 2],
    held: u8,
    reveal: bool,
    ink: [Option<u32>; 2],
}
impl Pose {
    fn at(k: Key, e: &Elements, frames: &SecondaryMap<Key, Rect>) -> Self {
        let a = &e.attrs[k];
        let scale = e.slots[k].admitted.scale;
        let (held, channels) = e
            .attrs
            .motion
            .tracks
            .get(&k)
            .map_or((0, [false; 2]), |t| match &t.property {
                Property::Regular(s) => s.cut_channels(&t.source.raw),
                Property::Enter(_, captured, _) if captured.attrs.has_fill_enter() => {
                    (0, [false; 2])
                }
                Property::Enter(s, captured, _) if !t.terminal => s.cut_channels(&captured.raw),
                Property::Enter(..) if t.source.attrs.animation.follows() => {
                    Spec::from_attrs(&t.source.attrs, &t.source.raw).cut_channels(&t.source.raw)
                }
                _ => (t.source.attrs.change_pixel_axes(), [false; 2]),
            });
        // A later declaration may own size even when this frame only had a
        // paint exit. Never substitute authored dimensions for a missing slot.
        let extent = frames.get(k).map_or([-1.; 2], |f| [f.width, f.height]);
        Self {
            extent,
            held,
            reveal: a.reveals_size(),
            ink: [
                a.background.filter(|_| channels[0]),
                a.color.filter(|_| channels[1]),
            ],
            device: a.offset.map(|x| scale::pixels(x, scale)),
            scale,
            opacity: a.opacity,
        }
    }
    pub fn offset(self) -> [f64; 2] {
        self.device.map(|x| {
            (f64::from(x) / f64::from(self.scale))
                .clamp(-wire::ENTER_OFFSET_LIMIT, wire::ENTER_OFFSET_LIMIT)
        })
    }
    pub fn length(self, i: usize) -> f64 {
        f64::from(self.extent[i]) / f64::from(self.scale)
    }
    pub fn for_cut(self, b: &declaration::Block, enter: u8) -> Result<Self, String> {
        let a = &b.attrs;
        let regular = if a.animation.follows() {
            Spec::from_attrs(a, &b.raw).cut_channels(&b.raw).0
        } else {
            0
        };
        let axes = self.held | a.exit_axes() | a.change_pixel_axes() | enter | regular;
        if !a.bounded_pixel_axes(axes) {
            return Err("departing size requires bounded literal axes".into());
        }
        if (0..2).any(|i| {
            axes & (1 << i) != 0 && !(0. ..=wire::ENTER_OFFSET_LIMIT).contains(&self.length(i))
        }) {
            return Err("installed exit extent exceeds pixel range".into());
        }
        Ok(Self { held: axes, ..self })
    }
    pub fn apply(self, a: &mut Attrs) {
        if self.held != 0 {
            a.motion_effect = if self.reveal {
                MotionEffect::FrozenReveal
            } else {
                MotionEffect::None
            };
        }
        if self.held & 1 != 0 {
            a.sizing.width = Length::Px(self.length(0));
            a.line_floor = None;
        }
        if self.held & 2 != 0 {
            a.sizing.height = Length::Px(self.length(1));
            a.height_floor = None;
        }
        if let Some(bg) = self.ink[0] {
            a.background = Some(bg);
            a.decor.background_gradient = Default::default();
        }
        if let Some(fg) = self.ink[1] {
            a.color = Some(fg);
            a.font_gradient = Default::default();
        }
        a.offset = self.offset();
        a.opacity = self.opacity;
    }
    pub fn alpha(self) -> f64 {
        f64::from(self.opacity.unwrap_or(255)) / 255.
    }
}
type Row = (Key, Pose);
#[derive(Clone, Default)]
pub(crate) struct Frame(Option<Arc<Vec<Row>>>);
impl Frame {
    pub(crate) fn width(&self, k: Key) -> Option<f64> {
        self.get(k).map(|p| p.length(0))
    }
    pub(in crate::tree) fn get(&self, k: Key) -> Option<Pose> {
        let rows = self.0.as_ref()?;
        Some(rows[rows.binary_search_by_key(&k, |r| r.0).ok()?].1)
    }
}
struct Slot {
    rows: Arc<Vec<Row>>,
    changed: Vec<Key>,
    rebuild: bool,
}
#[derive(Default)]
pub(in crate::tree) struct Bank {
    owners: HashMap<Key, u8>,
    slots: Vec<Slot>,
    latest: usize,
}
impl Bank {
    pub fn credit(n: usize) -> u128 {
        if n == 0 {
            return 0;
        }
        let s = SESSION_READERS as u128;
        base_price::hash::<true, Key, u8>(2 * n as u128)
            + base_price::array::<true, Slot>(s)
            + s * (base_price::array::<true, Row>(n as u128)
                + base_price::array::<true, Key>(n as u128)
                + base_price::allocation::<true>(
                    (size_of::<Vec<Row>>() + 2 * size_of::<usize>()) as u128,
                ))
    }
    pub fn reserve(&mut self, n: usize) -> Result<(), String> {
        const {
            assert!(SESSION_READERS <= u8::BITS as usize);
        }
        if n != 0 {
            self.owners
                .try_reserve(2 * n)
                .map_err(pool::capacity_error)?;
            pool::reserve(&mut self.slots, SESSION_READERS)?;
            for _ in 0..SESSION_READERS {
                let mut rows = Vec::new();
                let mut changed = Vec::new();
                pool::reserve(&mut rows, n)?;
                pool::reserve(&mut changed, n)?;
                self.slots.push(Slot {
                    rows: Arc::new(rows),
                    changed,
                    rebuild: true,
                });
            }
        }
        Ok(())
    }
    pub fn invalidate(&mut self) {
        for s in &mut self.slots {
            s.rebuild = true;
        }
    }
    pub fn changed(&mut self, k: Key) {
        if let Some(mask) = self.owners.get_mut(&k) {
            for (i, slot) in self.slots.iter_mut().enumerate() {
                if !slot.rebuild && *mask & (1 << i) == 0 {
                    slot.changed.push(k);
                    *mask |= 1 << i;
                }
            }
        }
    }
    pub fn bind(&mut self, k: Key, enabled: bool) {
        if enabled {
            if let std::collections::hash_map::Entry::Vacant(entry) = self.owners.entry(k) {
                entry.insert(0);
                self.invalidate();
            } else {
                self.changed(k);
            }
        } else if self.owners.remove(&k).is_some() {
            self.invalidate();
        }
    }
    pub fn frame(&mut self, e: &Elements, frames: &SecondaryMap<Key, Rect>) -> Option<Frame> {
        if self.owners.is_empty() {
            return Some(Frame::default());
        }
        let last = &self.slots[self.latest];
        if !last.rebuild && last.changed.is_empty() {
            return Some(Frame(Some(last.rows.clone())));
        }
        let Some(i) = self
            .slots
            .iter()
            .position(|v| Arc::strong_count(&v.rows) == 1)
        else {
            let same = if last.rebuild {
                self.owners.len() == last.rows.len()
                    && last
                        .rows
                        .iter()
                        .all(|(k, p)| self.owners.contains_key(k) && Pose::at(*k, e, frames) == *p)
            } else {
                last.changed.iter().all(|&k| {
                    let j = last.rows.binary_search_by_key(&k, |r| r.0).unwrap();
                    last.rows[j].1 == Pose::at(k, e, frames)
                })
            };
            return same.then(|| Frame(Some(last.rows.clone())));
        };
        let s = &mut self.slots[i];
        let rows = Arc::get_mut(&mut s.rows).unwrap();
        if s.rebuild {
            rows.clear();
            rows.extend(self.owners.iter_mut().map(|(&k, mask)| {
                *mask &= !(1 << i);
                (k, Pose::at(k, e, frames))
            }));
            rows.sort_unstable_by_key(|r| r.0);
            s.changed.clear();
            s.rebuild = false;
        } else {
            for k in s.changed.drain(..) {
                let j = rows.binary_search_by_key(&k, |r| r.0).unwrap();
                rows[j].1 = Pose::at(k, e, frames);
                *self.owners.get_mut(&k).unwrap() &= !(1 << i);
            }
        }
        self.latest = i;
        Some(Frame(Some(s.rows.clone())))
    }
}
