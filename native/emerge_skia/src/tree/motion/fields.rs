//! Independent change declarations on one owner. The field mask is immutable
//! metadata; runs, prior samples and displayed receipts exist only for owners.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(in crate::tree) enum Field {
    Width,
    Height,
    X,
    Y,
    Turn,
    Zoom,
    Alpha,
}
impl Field {
    pub const ALL: [Self; 7] = [
        Self::Width,
        Self::Height,
        Self::X,
        Self::Y,
        Self::Turn,
        Self::Zoom,
        Self::Alpha,
    ];
    pub fn named(s: &str) -> Option<Self> {
        Some(match s {
            "width" => Self::Width,
            "height" => Self::Height,
            "move_x" => Self::X,
            "move_y" => Self::Y,
            "rotate" => Self::Turn,
            "scale" => Self::Zoom,
            "alpha" => Self::Alpha,
            _ => return None,
        })
    }
    pub fn tag(self) -> u8 {
        [1, 2, 31, 32, 33, 34, 35][self as usize]
    }
    pub const ALPHA: u8 = Self::Alpha.bit();
    pub const HANDOFF: u8 =
        Self::Width.bit() | Self::Height.bit() | Self::X.bit() | Self::Y.bit() | Self::ALPHA;
    pub const fn bit(self) -> u8 {
        1 << self as usize
    }
    pub fn of(mask: u8) -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(move |f| mask & f.bit() != 0)
    }
    // Only these targets require exact wire scalars. Keep the entrance offset
    // (slot 1) and captured fields (slot 3) free on a width/opacity handoff.
    pub(in crate::tree) fn raw_slot(self) -> Option<usize> {
        match self {
            Self::Turn => Some(1),
            Self::Alpha => Some(2),
            Self::Zoom => Some(3),
            _ => None,
        }
    }
    pub fn target(self, a: &Attrs, raw: &[u8]) -> f64 {
        match self {
            Self::Width | Self::Height => match [a.sizing.width, a.sizing.height][self as usize] {
                Length::Px(v) => v,
                _ => unreachable!(),
            },
            Self::X | Self::Y => a.offset[self as usize - 2],
            _ => {
                let at = a.shape_at[self.raw_slot().unwrap()] as usize;
                f64::from_be_bytes(raw[at..at + 8].try_into().unwrap())
            }
        }
    }
    pub fn write(self, v: f64, a: &mut Attrs) -> bool {
        fn set<T: PartialEq>(slot: &mut T, value: T) -> bool {
            let changed = *slot != value;
            *slot = value;
            changed
        }
        match self {
            Self::Width => set(&mut a.sizing.width, Length::Px(v)),
            Self::Height => set(&mut a.sizing.height, Length::Px(v)),
            Self::X | Self::Y => set(&mut a.offset[self as usize - 2], v),
            Self::Alpha => set(&mut a.opacity, decoration::opacity(v)),
            Self::Turn => set(&mut a.pose.degrees, (v % 360.) as f32),
            Self::Zoom => set(&mut a.pose.zoom, v as f32),
        }
    }
}
#[derive(Debug, Default)]
pub(in crate::tree) struct Snapshot {
    members: arrayvec::ArrayVec<(Field, f64), 7>,
    pub(in crate::tree) paint_position: Option<f64>,
}
impl Snapshot {
    pub fn apply(&self, a: &mut Attrs) {
        for &(f, v) in &self.members {
            f.write(v, a);
        }
    }
}
struct Member {
    field: Field,
    run: Arc<size::Run>,
    value: f64,
    done: bool,
}
pub(in crate::tree) struct Group {
    members: arrayvec::ArrayVec<Member, 7>,
    prior: Arc<Snapshot>,
}
impl Group {
    pub(super) fn new(fields: impl Iterator<Item = (Field, Arc<size::Run>, f64)>) -> Box<Self> {
        Box::new(Self {
            members: fields
                .map(|(field, run, value)| {
                    let done = value == run.to;
                    Member {
                        field,
                        run,
                        value,
                        done,
                    }
                })
                .collect(),
            prior: Default::default(),
        })
    }
    pub(super) fn matches_targets(&self, source: &declaration::Block, mask: u8) -> bool {
        self.members.len() == mask.count_ones() as usize
            && self.members.iter().all(|m| {
                mask & m.field.bit() != 0 && m.run.to == m.field.target(&source.attrs, &source.raw)
            })
    }
    pub(super) fn write(&self, pose: &mut Attrs) {
        for m in &self.members {
            m.field.write(m.value, pose);
        }
    }
    pub(super) fn previous(&mut self, pos: Option<f64>) -> Arc<Snapshot> {
        let saved = Arc::get_mut(&mut self.prior).expect("first prior in mutation interval");
        saved.paint_position = pos;
        saved.members.clear();
        saved
            .members
            .extend(self.members.iter().map(|m| (m.field, m.value)));
        self.prior.clone()
    }
    pub(super) fn get(&self, field: Field) -> Option<(&Arc<size::Run>, f64)> {
        self.members
            .iter()
            .find(|m| m.field == field)
            .map(|m| (&m.run, m.value))
    }
    pub(super) fn install_sources(&self, at: Instant) {
        for member in &self.members {
            member.run.install_source(at);
        }
    }
    pub(super) fn finished(&self) -> bool {
        self.members.iter().all(|m| m.run.finished())
    }
    pub(super) fn receipts(&self) -> impl Iterator<Item = (Arc<size::Run>, f64, bool)> + '_ {
        self.members
            .iter()
            .map(|m| (m.run.clone(), m.value, m.done))
    }
    pub(super) fn samples(
        &self,
        at: Instant,
        pose: &mut Attrs,
    ) -> (bool, arrayvec::ArrayVec<(f64, bool), 7>) {
        let mut dirty = false;
        let samples = self
            .members
            .iter()
            .map(|m| {
                let (v, done) = m.run.sample(at);
                let v = v.value().unwrap();
                dirty |= m.field.write(v, pose);
                (v, done)
            })
            .collect();
        (dirty, samples)
    }
    pub(super) fn advance(&mut self, values: arrayvec::ArrayVec<(f64, bool), 7>) -> bool {
        let mut all = true;
        for (m, (v, done)) in self.members.iter_mut().zip(values) {
            m.value = v;
            m.done = done;
            all &= done;
        }
        all
    }
}
