//! A proof in input coordinates, not opaque ink. Only the flat sibling
//! scheduler produces these bindings; capture never consults the proof.
use super::*;

// Closed edges, like Rect::contains. Keep endpoints (not x + a recomputed
// width): subtraction must not round a hole away at a fractional edge.
#[derive(Clone, Copy, Default)]
struct Bounds {
    l: f32,
    t: f32,
    r: f32,
    b: f32,
}
impl Bounds {
    fn of(r: Rect) -> Option<Self> {
        let v = Self {
            l: r.x,
            t: r.y,
            r: r.x + r.width,
            b: r.y + r.height,
        };
        (r.width > 0. && r.height > 0. && [v.l, v.t, v.r, v.b].into_iter().all(f32::is_finite))
            .then_some(v)
    }
    fn intersects(self, b: Self) -> bool {
        self.l <= b.r && b.l <= self.r && self.t <= b.b && b.t <= self.b
    }
    fn minus(self, b: Self) -> impl Iterator<Item = Self> {
        let mid = Self {
            t: self.t.max(b.t),
            b: self.b.min(b.b),
            ..self
        };
        [
            Self {
                b: b.t.next_down(),
                ..self
            },
            Self {
                t: b.b.next_up(),
                ..self
            },
            Self {
                r: b.l.next_down(),
                ..mid
            },
            Self {
                l: b.r.next_up(),
                ..mid
            },
        ]
        .into_iter()
        .filter(|v| v.l <= v.r && v.t <= v.b)
    }
}
const STRIPS: usize = 8;
#[derive(Clone, Default)]
pub(super) struct Remaining {
    areas: [Bounds; STRIPS],
    n: usize,
}
impl Remaining {
    pub fn new(view: Rect) -> Option<Self> {
        let mut s = Self::default();
        s.push(Bounds::of(view)?)?;
        Some(s)
    }
    fn push(&mut self, r: Bounds) -> Option<()> {
        *self.areas.get_mut(self.n)? = r;
        self.n += 1;
        Some(())
    }
    // Unknown or partial coverage retains the site. On overflow commit none
    // of this subtraction, so the remaining space is always a superset.
    fn hidden(&mut self, rect: Rect, solid: bool) -> bool {
        let Some(area) = Bounds::of(rect) else {
            return false;
        };
        let remaining = &self.areas[..self.n];
        if !remaining.iter().any(|r| r.intersects(area)) {
            return true;
        }
        if solid {
            let mut next = Self::default();
            for &r in remaining {
                if r.intersects(area) {
                    for part in r.minus(area) {
                        if next.push(part).is_none() {
                            return false;
                        }
                    }
                } else if next.push(r).is_none() {
                    return false;
                }
            }
            *self = next;
        }
        false
    }
    pub fn omit(&mut self, e: &Elements, l: &Layers, k: Key, covered: &mut Covered) -> bool {
        let p = &l.parts.at(k);
        let ctx = &l.paint[k];
        // One ordinary site, no child pass or separate chrome. Unknown
        // geometry never contributes cover. All candidates share the same
        // ancestor masks, stationary plane, and enclosing wheel ancestry.
        if ctx.content.is_some()
            || l.projection(k).is_some()
            || ctx.bars
            || ctx.scrollport
            || e.attrs[k].posed()
            || e.slots[k].shape == Shape::Paragraph
            || p.side(1).port.children != 0
        {
            return false;
        }
        let Some(site) = p.pointer.site else {
            return false;
        };
        if !self.hidden(site.rect, e.attrs[k].decor.radius == [0.; 4]) {
            return false;
        }
        covered.save(FlatBinding {
            key: Attachment(k, site.generation),
            id: e.slots[k].id,
            origin: site.origin,
            scale: site.scale,
            actions: site.actions,
        })
    }
}

#[derive(Clone, Copy)]
struct FlatBinding {
    key: Attachment,
    id: u64,
    origin: [f32; 2],
    scale: f32,
    actions: Actions,
}
// Bounded per flat frame, never per declared owner. If full, emit the
// ordinary spatial entry instead. No allocation, and no search at emission.
#[derive(Default)]
pub(super) struct Covered {
    entries: [Option<FlatBinding>; 16],
    len: usize,
}
impl Covered {
    fn save(&mut self, b: FlatBinding) -> bool {
        let Some(slot) = self.entries.get_mut(self.len) else {
            return false;
        };
        *slot = Some(b);
        self.len += 1;
        true
    }
    pub fn clear(&mut self) {
        self.len = 0
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    pub fn get(&self, key: Attachment, x: f32, y: f32) -> Option<Listener> {
        let b = self.entries[..self.len]
            .iter()
            .flatten()
            .find(|b| b.key == key)?;
        Some(Listener {
            key,
            id: b.id,
            actions: b.actions,
            local: local_point(x, y, b.origin, b.scale),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect {
            x,
            y,
            width: w,
            height: h,
        }
    }

    #[test]
    fn subtracts_closed_hit_edges_without_sealing_a_hole() {
        let mut r = Remaining::new(rect(0., 0., 100., 100.)).unwrap();
        let all = rect(1.25, 2.5, 50., 30.);
        assert!(!r.hidden(rect(1.25, 2.5, 24., 30.), true));
        assert!(!r.hidden(rect(26.25, 2.5, 25., 30.), true));
        assert!(!r.hidden(all, false)); // non-solid proof must not fill the gap
        assert!(!r.hidden(rect(25.25, 2.5, 1., 30.), true));
        assert!(r.hidden(all, false));
        assert!(!r.hidden(rect(51.25_f32.next_up(), 2.5, 1., 30.), false));
        assert!(!r.hidden(rect(1.25, 32.5_f32.next_up(), 50., 1.), false));
        assert!(r.hidden(rect(150., 150., 3., 3.), false));
    }

    #[test]
    fn strip_overflow_keeps_the_previous_proof_intact() {
        let mut r = Remaining::new(rect(0., 0., 100., 100.)).unwrap();
        for i in 1..=STRIPS {
            let stripe = rect(i as f32 * 2., 0., 1., 100.);
            assert!(!r.hidden(stripe, true));
            assert_eq!(r.hidden(stripe, false), i < STRIPS);
        }
        assert!(r.hidden(rect(2., 0., 1., 100.), false));
        assert!(!r.hidden(rect(1., 0., 0.5, 100.), false));
    }
}
