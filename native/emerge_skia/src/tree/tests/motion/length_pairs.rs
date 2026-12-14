//! The same fixed lane, changing only the owner and endpoint spellings.
use super::*;

#[derive(Clone, Copy, Debug)]
enum Owner {
    Regular,
    Enter,
    Change,
    Exit,
}
use Owner::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Endpoint {
    Pixel,
    Natural,
    Fill,
    Triple,
    OtherPixel,
}
use Endpoint::*;
const PAIRS: [Endpoint; 4] = [Pixel, Natural, Fill, Triple];
impl Endpoint {
    fn size(self) -> f64 {
        match self {
            Pixel => 40.,
            OtherPixel => 120.,
            Natural => 80.,
            Fill => 300.,
            Triple => 450.,
        }
    }
}

#[derive(Debug)]
struct Pair {
    axis: u8,
    from: Endpoint,
    to: Endpoint,
    owner: Owner,
    scale: f32,
}
impl Pair {
    fn key(&self, n: Endpoint) -> Bytes {
        match n {
            Pixel | OtherPixel => px(self.axis, n.size()),
            Natural => vec![self.axis, 1],
            Fill => vec![self.axis, 0],
            Triple => [vec![self.axis], number(3, 3.)].concat(),
        }
    }
    fn card(&self, n: Endpoint) -> Bytes {
        let axis = self.axis;
        let policy = match self.owner {
            Change => sidebar::policy(if axis == 1 { "width" } else { "height" }, 1000., "linear"),
            owner => {
                let mut spec = keyframes(
                    &[block(&[self.key(self.from)]), block(&[self.key(self.to)])],
                    1000.,
                    "linear",
                    &[0],
                );
                match owner {
                    Enter => spec[0] = 66,
                    Exit => spec[0] = 67,
                    _ => (),
                }
                spec
            }
        };
        block(&[
            self.key(n),
            px(3 - axis, 12.),
            color([255, 0, 0]),
            vec![40, 1],
            policy,
        ])
    }
    fn doc(&self, red: Bytes) -> Bytes {
        let axis = self.axis;
        let natural = self.from == Natural || self.to == Natural;
        let rows = [
            node(
                1,
                if axis == 1 { 1 } else { 3 },
                block(&[px(axis, 600.), px(3 - axis, 12.)]),
                &[2, 3],
            ),
            node(2, 4, red, if natural { &[4] } else { &[] }),
            node(
                3,
                4,
                block(&[
                    vec![axis, 0],
                    px(3 - axis, 12.),
                    color([0, 0, 255]),
                    vec![40, 1],
                ]),
                &[],
            ),
        ];
        let child = || {
            node(
                4,
                4,
                block(&[px(axis, Natural.size()), px(3 - axis, 12.)]),
                &[],
            )
        };
        upload(
            &rows
                .into_iter()
                .chain(natural.then(child))
                .collect::<Vec<_>>(),
        )
    }
    fn draw(&self, t: &mut Tree, now: Instant) -> paint::Scene {
        t.sample_motion(now);
        let (w, h) = if self.axis == 1 {
            (600., 12.)
        } else {
            (12., 600.)
        };
        t.refresh(w * self.scale, h * self.scale, self.scale)
            .unwrap();
        t.seal().unwrap()
    }
    fn check(&self) -> Result<(), String> {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        let n = if matches!(self.owner, Change | Exit) {
            self.from
        } else {
            self.to
        };
        p.apply(&self.doc(self.card(n)), self.scale)?
            .install_at(&mut t, start);
        if matches!(self.owner, Change | Exit) {
            let first = self.draw(&mut t, start);
            first.size_frame.observe(start);
            t.motion_endpoints().observe(start);
            if matches!(self.owner, Change) {
                p.apply(&set(2, 4, self.card(self.to)), self.scale)?
                    .install_at(&mut t, start);
            } else {
                p.apply_with_frame(
                    &patch(2, 0, &[]),
                    self.scale,
                    None,
                    first.exit_frame.clone(),
                )?
                .install_at(&mut t, start);
            }
        }
        let width =
            |step| self.from.size() + (self.to.size() - self.from.size()) * f64::from(step) / 4.;
        let frame = |t: &mut Tree, step: u64| {
            let now = start + Duration::from_millis(250 * step);
            let s = self.draw(t, now);
            self.compare(&s, width(step as u32));
            s.size_frame.observe(now);
            t.motion_endpoints().observe(now);
            s
        };
        let pin = frame(&mut t, 0);
        for step in 1..=4 {
            drop(frame(&mut t, step));
        }
        self.compare(&pin, width(0));
        Ok(())
    }
    fn compare(&self, s: &paint::Scene, width: f64) {
        let mut plain = Tree::default();
        let red = block(&[
            px(self.axis, width),
            px(3 - self.axis, 12.),
            color([255, 0, 0]),
            vec![40, 1],
        ]);
        plain.upload_scaled(&self.doc(red), self.scale).unwrap();
        let reference = self.draw(&mut plain, Instant::now());
        assert!(
            s.rasterize().unwrap() == reference.rasterize().unwrap(),
            "{self:?} {width}"
        );
        for i in 0..(600. * self.scale) as u32 {
            let u = i as f32 + 0.5;
            let (x, y) = if self.axis == 1 { (u, 2.) } else { (2., u) };
            let hit = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, x, y)
                    .map(|(_, id, x, y)| (id, x, y))
            };
            let expected = hit(&reference).filter(|p| p.0 == 3 || !matches!(self.owner, Exit));
            assert_eq!(hit(s), expected, "{self:?} {width} {i}");
        }
    }
}
#[test]
fn each_admitted_length_pair_replays_its_lane_and_routes_for_the_owning_clock() {
    for scale in [0.5, 1., 2.] {
        for axis in [1, 2] {
            for owner in [Regular, Enter, Change, Exit] {
                for from in PAIRS {
                    for to in PAIRS
                        .into_iter()
                        .chain((from == Pixel).then_some(OtherPixel))
                    {
                        let p = Pair {
                            axis,
                            owner,
                            from,
                            to,
                            scale,
                        };
                        let admitted = match owner {
                            Regular => true,
                            Enter => {
                                from == Pixel
                                    && (matches!(to, Pixel | OtherPixel) || axis == 1 && to == Fill)
                            }
                            Change => from != Natural && to != Natural,
                            Exit => from == Pixel && matches!(to, Pixel | OtherPixel),
                        };
                        let result = p.check();
                        assert_eq!(result.is_ok(), admitted, "{p:?} {result:?}");
                    }
                }
            }
        }
    }
}
