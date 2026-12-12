//! Only rounded boundaries need more than the intersected device rectangle.
//! The prepared side owns its clip chain: no candidate references a live mount.
use super::*;
use skia_safe::{Canvas, ClipOp, RRect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::tree) struct Rounded {
    pub rect: Rect,
    pub radii: [f32; 4],
}
impl Rounded {
    pub fn new(rect: Rect, radii: [f32; 4]) -> Option<Self> {
        let cap = rect.width.min(rect.height).max(0.) * 0.5;
        let radii = radii.map(|r| r.clamp(0., cap));
        radii
            .iter()
            .any(|&r| r > 0.)
            .then_some(Self { rect, radii })
    }
    pub fn contains(self, x: f32, y: f32) -> bool {
        let r = self.rect;
        let sides = [x - r.x, r.x + r.width - x, y - r.y, r.y + r.height - y];
        if sides.iter().any(|v| *v < 0.) {
            return false;
        }
        [(0, 2), (1, 2), (1, 3), (0, 3)]
            .into_iter()
            .zip(self.radii)
            .all(|((ix, iy), radius)| {
                let dx = (radius - sides[ix]).max(0.);
                let dy = (radius - sides[iy]).max(0.);
                dx * dx + dy * dy <= radius * radius
            })
    }
    pub(super) fn apply(self, canvas: &Canvas, bleed: (f32, f32)) {
        let rr = RRect::new_rect_radii(
            sk(self.rect).with_outset(bleed),
            &self.radii.map(|v| Point::new(v + bleed.0, v + bleed.1)),
        );
        canvas.clip_rrect(rr, ClipOp::Intersect, true);
    }
}
impl crate::tree::decoration::Decor {
    pub(in crate::tree) fn radii(self, scale: f32) -> [f32; 4] {
        self.radius.map(|v| scale::pixels(v, scale))
    }
    pub(in crate::tree) fn inner_rect(self, r: Rect, scale: f32) -> Rect {
        let [t, ri, b, l] = self.border.map(|v| scale::pixels(v, scale));
        Rect {
            x: r.x + l,
            y: r.y + t,
            width: (r.width - l - ri).max(0.),
            height: (r.height - t - b).max(0.),
        }
    }
    pub(in crate::tree) fn rounded_inner(self, r: Rect, scale: f32) -> Option<Rounded> {
        if self.radius == [0.; 4] {
            return None;
        }
        let [t, ri, b, l] = self.border.map(|v| scale::pixels(v, scale));
        let corners = self.radii(scale);
        let inset = [l.max(t), ri.max(t), ri.max(b), l.max(b)];
        Rounded::new(
            self.inner_rect(r, scale),
            std::array::from_fn(|i| (corners[i] - inset[i]).max(0.)),
        )
    }
}
pub(super) type Mask = u32;
pub(super) const OPEN: Mask = 0;
#[derive(Default, PartialEq)]
pub(super) struct Clips(pub(super) Buffer<(Rounded, Mask)>);
impl Clips {
    pub(super) fn capacity(&self) -> usize {
        self.0.capacity()
    }
    pub fn reserve(&mut self, n: usize, b: Budget) -> Result<(), String> {
        if n > self.0.capacity() {
            pool::reserve(self.0.edit(), b.capacity(n))?;
        }
        Ok(())
    }
    pub fn clear(&mut self) {
        self.0.clear()
    }
    pub fn add(&mut self, parent: Mask, shape: Option<Rounded>) -> Mask {
        match shape {
            Some(r) => {
                self.0.push((r, parent));
                self.0.len() as Mask
            }
            None => parent,
        }
    }
    pub fn one(&self, mask: Mask) -> Option<Rounded> {
        mask.checked_sub(1).map(|i| self.0[i as usize].0)
    }
    pub fn parent(&self, mask: Mask) -> Mask {
        self.0[mask as usize - 1].1
    }
    pub fn contains(&self, mut mask: Mask, stop: Mask, x: f32, y: f32) -> bool {
        while mask != stop {
            let (r, next) = self.0[mask as usize - 1];
            if !r.contains(x, y) {
                return false;
            }
            mask = next;
        }
        true
    }
    pub fn apply(&self, mask: Mask, stop: Mask, canvas: &Canvas, relaxed: u8, pad: (f32, f32)) {
        if mask != stop {
            let (r, prev) = self.0[mask as usize - 1];
            self.apply(prev, stop, canvas, relaxed.saturating_sub(1), pad);
            // Skia multiplies AA coverage on each intersection. Only reuse
            // a clip in this plane, and never across the image bleed boundary.
            let same_bleed = relaxed != 1 || pad == (0., 0.);
            if prev != stop && same_bleed && self.one(prev) == Some(r) {
                return;
            }
            r.apply(canvas, if relaxed != 0 { pad } else { (0., 0.) });
        }
    }
    pub fn within<T>(&self, mask: Mask, stop: Mask, canvas: &Canvas, f: impl FnOnce() -> T) -> T {
        if mask == stop {
            return f();
        }
        canvas.save();
        self.apply(mask, stop, canvas, 0, (0., 0.));
        let result = f();
        canvas.restore();
        result
    }
}

#[cfg(test)]
#[test]
fn repeated_masks_preserve_the_boundary_of_image_bleed() {
    let shape = Rounded::new(
        Rect {
            x: 2.,
            y: 2.5,
            width: 18.,
            height: 9.,
        },
        [4.; 4],
    )
    .unwrap();
    let mut clips = Clips::default();
    let first = clips.add(OPEN, Some(shape));
    let second = clips.add(first, Some(shape));
    let third = clips.add(second, Some(shape));
    let raster = |draw: &dyn Fn(&Canvas)| {
        let mut pixels = [0u8; 24 * 16];
        let info = ImageInfo::new((24, 16), ColorType::Alpha8, AlphaType::Premul, None);
        let mut s = skia_safe::surfaces::wrap_pixels(&info, &mut pixels, 24, None).unwrap();
        draw(s.canvas());
        s.canvas().draw_color(skia_safe::Color::WHITE, None);
        drop(s);
        pixels
    };
    let pad = (0.5, 0.5);
    let mixed = raster(&|canvas| {
        shape.apply(canvas, (0., 0.));
        shape.apply(canvas, pad);
    });
    let render = |mask, relaxed| raster(&|canvas| clips.apply(mask, OPEN, canvas, relaxed, pad));
    assert!(mixed != render(first, 0));
    assert!(mixed != render(first, 1));
    assert!(mixed == render(second, 1));
    assert!(mixed == render(third, 2));
    assert!(render(first, 1) == render(second, 2));
}
