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
    pub const HANDOFF: u8 = (1 << Self::ALL.len()) - 1;
    pub const fn bit(self) -> u8 {
        1 << self as usize
    }
    pub fn of(mask: u8) -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(move |f| mask & f.bit() != 0)
    }
    // Keep exact authored scalars even when the displayed pose is quantized.
    pub(in crate::tree) fn raw_slot(self) -> Option<usize> {
        match self {
            Self::Alpha => Some(0),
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
            Self::Turn => a.pose.angle(),
            Self::Alpha | Self::Zoom => {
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
            Self::Turn => a.pose.set_angle(v),
            Self::Zoom => set(&mut a.pose.zoom, v as f32),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Component {
    Scalar(Field),
    Inset(u8),
}
impl Component {
    fn write(self, v: f64, a: &mut Attrs, masked: u8) -> bool {
        match self {
            Self::Scalar(Field::Alpha) if masked & wire::states::OPACITY != 0 => false,
            Self::Scalar(f) => f.write(v, a),
            Self::Inset(i) => std::mem::replace(&mut a.sizing.padding[i as usize], v) != v,
        }
    }
}
#[derive(Debug, Default)]
pub(in crate::tree) struct Snapshot {
    members: arrayvec::ArrayVec<(Component, f64), 7>,
    pub(in crate::tree) paint_position: Option<f64>,
}
impl Snapshot {
    pub fn apply(&self, a: &mut Attrs, masked: u8) {
        for &(f, v) in &self.members {
            f.write(v, a, masked);
        }
    }
}
struct Member {
    field: Component,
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
        Self::components(fields.map(|(f, r, v)| (Component::Scalar(f), r, v)))
    }
    pub(super) fn padding(
        old: Option<&Self>,
        target: [f64; 4],
        timing: wire::AxisTiming,
    ) -> Box<Self> {
        // A retarget replaces the whole vector from its installed presentation.
        let same = old.is_some_and(|g| g.members.iter().zip(target).all(|(m, v)| m.run.to == v));
        Self::components(target.into_iter().enumerate().map(|(i, to)| {
            let before = old.map(|g| &g.members[i]);
            let (run, v) = if let Some(m) = before
                && same
            {
                (m.run.clone(), m.value)
            } else {
                size::Run::retarget(before.map(|m| &m.run), Some(to), timing)
            };
            (Component::Inset(i as u8), run, v)
        }))
    }
    fn components(fields: impl Iterator<Item = (Component, Arc<size::Run>, f64)>) -> Box<Self> {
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
                let Component::Scalar(f) = m.field else {
                    return false;
                };
                mask & f.bit() != 0 && m.run.to == f.target(&source.attrs, &source.raw)
            })
    }
    pub(super) fn write(&self, pose: &mut Attrs) {
        for m in &self.members {
            m.field.write(m.value, pose, 0);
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
            .find(|m| m.field == Component::Scalar(field))
            .map(|m| (&m.run, m.value))
    }
    // The allocator supplies this member's first target after the other
    // fields are bound. Reoffers replace only its own run and receipt.
    pub(super) fn set_share(&mut self, i: usize, run: Arc<size::Run>, value: f64, done: bool) {
        let field = Component::Scalar(Field::ALL[i]);
        let next = Member {
            field,
            run,
            value,
            done,
        };
        if let Some(old) = self.members.iter_mut().find(|m| m.field == field) {
            *old = next;
        } else {
            self.members.push(next);
        }
    }
    pub(super) fn install_sources(&mut self, at: Instant) {
        for member in &mut self.members {
            member.value = member.run.install_source(at);
            member.done = member.run.finished();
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
        masked: u8,
    ) -> (bool, arrayvec::ArrayVec<(f64, bool), 7>) {
        let mut dirty = false;
        let samples = self
            .members
            .iter()
            .map(|m| {
                let (v, done) = m.run.sample(at);
                let v = v.value().unwrap();
                dirty |= m.field.write(v, pose, masked);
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
