//! Installed geometry for exits and fill-entrance width handoffs. A scene owns immutable rows, not actor tracks. An
//! unchanged bank is constant time to seal. Between membership changes, each
//! writable bank catches up only the occurrences changed since it was sealed.
use super::*;
mod receipts;
use receipts::{Receipts, Table};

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
// Only Row exits have descendant receipts. Ordinary pulses update the owner's
// pose without walking its children. Each pinned reader owns immutable records
// and style masks, not a document root, input path or second layout tree.
pub(in crate::tree) const ROW_MEMBERS: usize = 16;
#[derive(Clone)]
pub(in crate::tree) struct Member {
    pub key: Key,
    pub record: Arc<declaration::Record>,
    pub mask: u8,
}
impl PartialEq for Member {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.mask == other.mask && Arc::ptr_eq(&self.record, &other.record)
    }
}
type Members = arrayvec::ArrayVec<Member, ROW_MEMBERS>;
fn collect(k: Key, e: &Elements, out: &mut Members) {
    let r = e.attrs.version.as_ref().unwrap().public(k).unwrap();
    out.push(Member {
        key: k,
        record: r.clone(),
        mask: e.attrs.active.get(&k).copied().unwrap_or(0),
    });
    for &child in r.children.edges().children() {
        collect(child, e, out);
    }
}
#[derive(Default, Clone)]
pub(crate) struct Frame {
    poses: Table<Pose>,
    rows: Table<Members>,
    // Also pins the scene workspace when admission takes just the installed
    // receipts and the display drops the scene on another thread.
    _workspace: Option<Arc<std::sync::Mutex<storage::Grant>>>,
}
impl Frame {
    pub(crate) fn width(&self, k: Key) -> Option<f64> {
        self.get(k).map(|p| p.length(0))
    }
    pub(in crate::tree) fn get(&self, k: Key) -> Option<Pose> {
        self.poses.get(k).copied()
    }
    pub(in crate::tree) fn members(&self, k: Key) -> Option<&[Member]> {
        self.rows.get(k).map(|m| m.as_slice())
    }
}
#[derive(Default)]
pub(in crate::tree) struct Bank {
    poses: Receipts<Pose>,
    rows: Receipts<Members>,
}
impl Bank {
    pub fn credit(exits: usize, rows: usize) -> u128 {
        Receipts::<Pose>::credit(exits) + Receipts::<Members>::credit(rows)
    }
    pub fn reserve(&mut self, exits: usize, rows: usize) -> Result<(), String> {
        self.poses.reserve(exits)?;
        self.rows.reserve(rows)
    }
    pub fn changed(&mut self, k: Key) {
        self.poses.changed(k)
    }
    pub fn invalidate(&mut self) {
        self.poses.invalidate()
    }
    pub fn bind(&mut self, k: Key, enabled: bool, row: bool) {
        self.poses.bind(k, enabled);
        self.rows.bind(k, row)
    }
    pub fn changed_branch(&mut self, k: Key, v: &declaration::Records) {
        if !self.rows.is_empty() {
            for k in std::iter::successors(Some(k), |&k| v.get(k).and_then(|r| r.parent))
                .take(ROW_MEMBERS)
            {
                if self.rows.tracks(k) {
                    self.rows.changed(k);
                    break;
                }
            }
        }
    }
    pub fn frame(
        &mut self,
        e: &Elements,
        frames: &SecondaryMap<Key, Rect>,
        workspace: Option<Arc<std::sync::Mutex<storage::Grant>>>,
    ) -> Option<Frame> {
        Some(Frame {
            poses: self.poses.frame(|k| Pose::at(k, e, frames))?,
            rows: self.rows.frame(|k| {
                let mut out = Members::new();
                collect(k, e, &mut out);
                out
            })?,
            _workspace: workspace,
        })
    }
}
