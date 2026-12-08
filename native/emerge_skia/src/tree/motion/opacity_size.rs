//! A regular paint clock doesn't restart just because the authored size changes.
//! Keep one effective pose and one active-list entry. Only the size run reads
//! a displayed scalar; the regular table keeps its own presentation boundary.
use super::*;

impl Track {
    pub(super) fn opacity_size(&self) -> Option<(&Arc<size::Run>, f64, bool)> {
        let Property::OpacitySize(_, run, done) = &self.property else {
            return None;
        };
        let MotionEffect::OpacitySize(i) = self.source.attrs.motion_effect else {
            unreachable!()
        };
        Some((
            run,
            fields::Field::ALL[i as usize].target(&self.pose, &self.source.raw),
            *done,
        ))
    }

    pub(super) fn sample_opacity_size(
        &mut self,
        at: Instant,
        pos: Sample,
        done: bool,
        change: &mut changes::Change,
    ) -> bool {
        let Property::OpacitySize(spec, ref run, _) = self.property else {
            unreachable!()
        };
        let MotionEffect::OpacitySize(i) = self.source.attrs.motion_effect else {
            unreachable!()
        };
        let (size, size_done) = run.sample(at);
        let mut next = self.pose.clone();
        let ink = pos.apply(&mut next, &self.source.raw, Some(spec));
        let extent = fields::Field::ALL[i as usize].write(size.value().unwrap(), &mut next);
        if ink || extent {
            self.remember(change);
            self.pose = next;
        }
        self.current = pos;
        self.terminal = done;
        let Property::OpacitySize(_, _, old) = &mut self.property else {
            unreachable!()
        };
        *old = size_done;
        ink || extent
    }
}

type Dimension = (fields::Field, Arc<size::Run>, f64);
impl Motion {
    pub(super) fn paired_dimension(
        &self,
        k: Key,
        source: &declaration::Block,
    ) -> Option<Dimension> {
        let MotionEffect::OpacitySize(i) = source.attrs.motion_effect else {
            return None;
        };
        let i = usize::from(i);
        let f = fields::Field::ALL[i];
        let (run, value) = self.run(
            k,
            i,
            f.target(&source.attrs, &source.raw),
            Self::timing(source)[i].unwrap(),
        );
        Some((f, run, value))
    }
}
impl Property {
    pub(super) fn regular(spec: Spec, size: Option<Dimension>, pose: &mut Attrs) -> Self {
        if let Some((field, run, value)) = size {
            field.write(value, pose);
            let done = value == run.to;
            Self::OpacitySize(spec, run, done)
        } else {
            Self::Regular(spec)
        }
    }
}
