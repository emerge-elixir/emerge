//! A regular paint clock doesn't restart just because the authored size changes.
//! A paired literal axis or field group shares one pose and active-list entry.
//! Each changed field reads its own installed scalar; regular rows share a phase.
use super::*;

impl Track {
    pub(super) fn paint_size(&self) -> Option<(&Arc<size::Run>, f64, bool)> {
        let Property::PaintSize(_, run, value, done) = &self.property else {
            return None;
        };
        Some((run, *value, *done))
    }

    fn set_reflow_size(&mut self, i: usize, value: f64, done: bool) {
        let Property::PaintSize(_, _, previous, boundary) = &mut self.property else {
            unreachable!()
        };
        *previous = value;
        *boundary = done;
        fields::Field::ALL[i].write(value, &mut self.pose);
    }
    pub(super) fn sample_paint_size(
        &mut self,
        at: Instant,
        pos: Sample,
        done: bool,
        masked: u8,
        change: &mut changes::Change,
    ) -> bool {
        let Property::PaintSize(spec, ref run, previous, _) = self.property else {
            unreachable!()
        };
        let MotionEffect::PaintSize(i, _) = self.source.attrs.motion_effect else {
            unreachable!()
        };
        if self.pose.reflow_change().is_some() {
            let (size, size_done) = if self.source.attrs.sizing.axis(i as usize) == Length::Content
            {
                run.natural(at, self.intrinsic_operand.get().map_or(previous, f64::from))
            } else {
                run.sample(at)
            };
            let value = size.value().unwrap();
            let changed = pos != self.current || value != previous;
            if changed {
                self.remember(change);
            }
            self.current = pos;
            self.terminal = done;
            self.set_reflow_size(i as usize, value, size_done);
            return changed;
        }
        let (size, size_done) = run.sample(at);
        let ink = pos != self.current
            && pos.apply_selected(&mut self.pose, &self.source, Some(spec), masked);
        let size = size.value().unwrap();
        let extent = previous != size;
        fields::Field::ALL[i as usize].write(size, &mut self.pose);
        if ink || extent {
            self.remember(change);
            // remember reads the prior row and size, not the mutated pose.
        }
        self.current = pos;
        self.terminal = done;
        let Property::PaintSize(_, _, old, boundary) = &mut self.property else {
            unreachable!()
        };
        *old = size;
        *boundary = size_done;
        ink || extent
    }
}

pub(super) enum Paired {
    Dimension(fields::Field, Arc<size::Run>, f64),
    Group(Box<fields::Group>),
}
impl Motion {
    pub(in crate::tree) fn reflow_operand(&mut self, k: Key, i: usize, n: f32) {
        let t = self.tracks.get_mut(&k).unwrap();
        t.intrinsic_operand.set(Some(n));
        let (run, _) = t.axis_run(i).unwrap();
        let (size, done) = run.natural(self.sampled_at.unwrap_or(t.start), f64::from(n));
        if matches!(t.property, Property::ChangeSize(_)) {
            t.current = size;
            t.terminal = done;
            fields::Field::ALL[i].write(size.value().unwrap(), &mut t.pose);
        } else {
            t.set_reflow_size(i, size.value().unwrap(), done);
        }
    }
    // Invalidation can refer to an older publication. Use the already parsed
    // row table on ordinary ticks, never a new spec to interpret old bytes.
    pub(in crate::tree) fn restore_paint(
        &self,
        k: Key,
        base: &Arc<declaration::Block>,
        pos: f64,
        prior: &mut Attrs,
        masked: u8,
    ) -> bool {
        let current = self.tracks.get(&k).filter(|t| Arc::ptr_eq(&t.source, base));
        let spec = current
            .and_then(|t| t.property.spec())
            .unwrap_or_else(|| Spec::from_attrs(&base.attrs, &base.raw));
        Sample::Value(pos).apply_selected(prior, base, Some(spec), masked);
        current.is_none_or(|t| t.current != Sample::Value(pos))
    }
    pub(super) fn paired_changes(&self, k: Key, source: &declaration::Block) -> Option<Paired> {
        if let MotionEffect::ChangeGroup(mask, Some(_)) = source.attrs.motion_effect {
            return Some(Paired::Group(self.change_group(k, source, mask)));
        }
        let MotionEffect::PaintSize(i, _) = source.attrs.motion_effect else {
            return None;
        };
        let i = usize::from(i);
        let f = fields::Field::ALL[i];
        if source.attrs.reflow_change().is_some() {
            let goal = match source.attrs.sizing.axis(i) {
                Length::Content => None,
                Length::Px(v) => Some(v),
                _ => unreachable!(),
            };
            let (r, value) = self.run_toward(k, i, goal, Self::timing(source)[i].unwrap());
            return Some(Paired::Dimension(f, r, value));
        }
        // Curve fitting resolves the joint goal at the actual offer, not at bind.
        if source.attrs.shared_paint_axis().is_some() {
            let (run, value) = self.tracks.get(&k)?.axis_run(i)?;
            return Some(Paired::Dimension(f, run.clone(), value));
        }
        let (run, value) = self.run(
            k,
            i,
            f.target(&source.attrs, &source.raw),
            Self::timing(source)[i].unwrap(),
        );
        Some(Paired::Dimension(f, run, value))
    }
}
impl Property {
    pub(super) fn regular(spec: Spec, changes: Option<Paired>, pose: &mut Attrs) -> Self {
        match changes {
            Some(Paired::Dimension(field, run, value)) => {
                field.write(value, pose);
                let done = value == run.to;
                Self::PaintSize(spec, run, value, done)
            }
            Some(Paired::Group(g)) => {
                g.write(pose);
                Self::ChangeGroup(Some(spec), g)
            }
            None => Self::Regular(spec),
        }
    }
}
