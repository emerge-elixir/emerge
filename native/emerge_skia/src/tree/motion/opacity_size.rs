//! A regular paint clock doesn't restart just because the authored size changes.
//! Keep one effective pose and one active-list entry. Only the size run reads
//! a displayed scalar; the regular table keeps its own presentation boundary.
use super::*;

impl Track {
    pub(super) fn opacity_size(&self) -> Option<(&Arc<size::Run>, f64, bool)> {
        let Property::OpacitySize(_, run, value, done) = &self.property else {
            return None;
        };
        Some((run, *value, *done))
    }

    pub(super) fn sample_opacity_size(
        &mut self,
        at: Instant,
        pos: Sample,
        done: bool,
        change: &mut changes::Change,
    ) -> (bool, Option<layers::Pass>) {
        let Property::OpacitySize(spec, ref run, previous, _) = self.property else {
            unreachable!()
        };
        let MotionEffect::OpacitySize(i) = self.source.attrs.motion_effect else {
            unreachable!()
        };
        let (size, size_done) = run.sample(at);
        let mut next = self.pose.clone();
        let ink = pos.apply(&mut next, &self.source.raw, Some(spec));
        let size = size.value().unwrap();
        let extent = previous != size;
        let pass = next
            .shared_opacity_axis()
            .map(|axis| [layers::Pass::Flow, layers::Pass::Place][axis]);
        if pass.is_none() {
            fields::Field::ALL[i as usize].write(size, &mut next);
        }
        if ink || extent {
            self.remember(change);
            self.pose = next;
        }
        self.current = pos;
        self.terminal = done;
        let Property::OpacitySize(_, _, old, boundary) = &mut self.property else {
            unreachable!()
        };
        *old = size;
        *boundary = size_done;
        (ink || extent, pass.filter(|_| extent))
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
        // Flow/Place will resolve the goal at the actual offer, not at bind.
        if source.attrs.shared_opacity_axis().is_some() {
            let (run, value) = self.tracks.get(&k)?.axis_run(i)?;
            return Some((f, run.clone(), value));
        }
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
            if pose.shared_opacity_axis().is_none() {
                field.write(value, pose);
            }
            let done = value == run.to;
            Self::OpacitySize(spec, run, value, done)
        } else {
            Self::Regular(spec)
        }
    }
}
