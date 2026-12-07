//! The old order identifies departing branches; the complete replacement proof
//! identifies survivors. A disappearing descendant is not another vacated slot.
use super::*;

// Ranges in the existing edit arena. A font notice can append other, attached
// entries; do not assume that everything after `roots` is a removal.
#[derive(Default)]
pub(super) struct Cuts {
    roots: Range<usize>,
    end: usize,
}

#[derive(Clone, Copy)]
enum Departure {
    Root(usize),
    Descendant { ghost: bool },
}

impl Batch {
    pub(in crate::tree::wire) fn removal_roots(&self) -> &[Edit] {
        &self.entries[self.cuts.roots.clone()]
    }
    pub(in crate::tree::wire) fn removed_keys<'a>(
        &'a self,
        e: &'a Elements,
    ) -> impl Iterator<Item = Key> + 'a {
        self.entries[self.cuts.roots.start..self.cuts.end]
            .iter()
            .map(|s| e.ids[&s.id])
    }
    // Record a root or a descendant exactly once. A moved branch, including
    // a closed one whose interior the wire omitted, stops this walk here.
    fn retire(&mut self, e: &Elements, k: Key, departure: Departure, b: Budget) -> Result<()> {
        let id = e.slots[k].id;
        if self.position(id).is_none() {
            let i = self.old(e, k, b)?;
            self.entries[i].attached = false;
            // Only a removal *root* chooses a policy. Descendants that really
            // leave inherit that decision; a moved, claimed child stops the walk.
            match departure {
                Departure::Root(ordinal) => {
                    self.entries[i].old_ordinal =
                        ordinal.try_into().expect("validated u16 edge count");
                    self.entries[i].ghost =
                        e.slots[k].parent.is_some() && e.attrs.authored(k).animation.has_exit();
                }
                Departure::Descendant { ghost } => self.entries[i].ghost = ghost,
            }
        }
        Ok(())
    }
    pub(super) fn retire_missing(
        &mut self,
        e: &Elements,
        splice: Option<(Key, usize)>,
        reordered: bool,
        b: Budget,
    ) -> Result<()> {
        if !reordered && splice.is_none() {
            return Ok(());
        }
        let start = self.entries.len();
        if let Some((k, ordinal)) = splice {
            self.retire(e, k, Departure::Root(ordinal), b)?;
        }
        if reordered {
            for j in 0..self.post.len() {
                let s = &self.entries[self.post[j]];
                // No old edges to cut for a new owner or an unchanged order.
                if s.order.is_none() || s.inserted {
                    continue;
                }
                let order = e.order(e.ids[&s.id]);
                for (index, &k) in order.children().iter().enumerate() {
                    self.retire(e, k, Departure::Root(index), b)?;
                }
                for (index, (_, k)) in order.nearby().enumerate() {
                    self.retire(e, k, Departure::Root(index), b)?;
                }
            }
        }
        let end = self.entries.len();
        // Expand in the arena itself; no full-size displaced-key stack. All
        // roots precede descendants and keep their old relative edge order.
        let mut cursor = start;
        while cursor < self.entries.len() {
            let k = e.ids[&self.entries[cursor].id];
            let ghost = self.entries[cursor].ghost;
            for &child in e.owned(k) {
                self.retire(e, child, Departure::Descendant { ghost }, b)?;
            }
            cursor += 1;
        }
        self.cuts = Cuts {
            roots: start..end,
            end: cursor,
        };
        Ok(())
    }
}
