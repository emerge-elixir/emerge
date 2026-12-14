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
    fn card(&self, n: Endpoint, duration: f64) -> Bytes {
        let axis = self.axis;
        let policy = match self.owner {
            Change => sidebar::policy(
                if axis == 1 { "width" } else { "height" },
                duration,
                "linear",
            ),
            owner => {
                let mut spec = keyframes(
                    &[block(&[self.key(self.from)]), block(&[self.key(self.to)])],
                    duration,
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
        p.apply(&self.doc(self.card(n, 1000.)), self.scale)?
            .install_at(&mut t, start);
        if matches!(self.owner, Change | Exit) {
            let first = self.draw(&mut t, start);
            first.size_frame.observe(start);
            t.motion_endpoints().observe(start);
            if matches!(self.owner, Change) {
                p.apply(&set(2, 4, self.card(self.to, 1000.)), self.scale)?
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
        let red = block(&[
            px(self.axis, width),
            px(3 - self.axis, 12.),
            color([255, 0, 0]),
            vec![40, 1],
        ]);
        self.compare_wire(s, &self.doc(red));
    }
    fn compare_wire(&self, s: &paint::Scene, doc: &[u8]) {
        let mut plain = Tree::default();
        plain.upload_scaled(doc, self.scale).unwrap();
        let reference = self.draw(&mut plain, Instant::now());
        assert!(
            s.rasterize().unwrap() == reference.rasterize().unwrap(),
            "{self:?}"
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
            assert_eq!(hit(s), expected, "{self:?} {i}");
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

impl Pair {
    fn foreign(&self, parent: bool) -> Result<(), String> {
        let axis = self.axis;
        let end = if parent { 2000 } else { 1000 };
        let keys = keyframes(
            &[block(&[px(axis, 200.)]), block(&[self.key(Fill)])],
            2000.,
            "linear",
            &[1],
        );
        let root = if parent {
            block(&[self.key(Fill), px(3 - axis, 12.), keys.clone()])
        } else {
            block(&[px(axis, 600.), px(3 - axis, 12.)])
        };
        let peer = block(
            &[
                self.key(Fill),
                px(3 - axis, 12.),
                color([0, 0, 255]),
                vec![40, 1],
            ]
            .into_iter()
            .chain((!parent).then_some(keys))
            .collect::<Vec<_>>(),
        );
        let n = if matches!(self.owner, Change | Exit) {
            Pixel
        } else {
            Fill
        };
        let doc = upload(&[
            node(1, if axis == 1 { 1 } else { 3 }, root, &[2, 3]),
            node(2, 4, self.card(n, end as f64), &[]),
            node(3, 4, peer, &[]),
        ]);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        p.apply(&doc, self.scale)?.install_at(&mut t, start);
        if matches!(self.owner, Change) {
            let first = self.draw(&mut t, start);
            first.size_frame.observe(start);
            t.motion_endpoints().observe(start);
            p.apply(&set(2, 4, self.card(Fill, end as f64)), self.scale)?
                .install_at(&mut t, start);
        }
        let check = |s: &paint::Scene, a: f64, b: f64| {
            let cell = |v, ink| block(&[px(axis, v), px(3 - axis, 12.), color(ink), vec![40, 1]]);
            let doc = upload(&[
                node(
                    1,
                    if axis == 1 { 1 } else { 3 },
                    block(&[
                        px(axis, if parent { a + b } else { 600. }),
                        px(3 - axis, 12.),
                    ]),
                    &[2, 3],
                ),
                node(2, 4, cell(a, [255, 0, 0]), &[]),
                node(3, 4, cell(b, [0, 0, 255]), &[]),
            ]);
            self.compare_wire(s, &doc);
        };
        let show = |t: &mut Tree, ms, a, b| {
            let s = self.draw(t, at(ms));
            check(&s, a, b);
            s.size_frame.observe(at(ms));
            t.motion_endpoints().observe(at(ms));
            assert!(t.motion_active());
            s
        };
        let (pin, a, b) = if parent {
            show(&mut t, 0, 40., 160.);
            show(&mut t, 500, 67.5, 232.5);
            (show(&mut t, 1750, 245.625, 304.375), 245.625, 304.375)
        } else {
            show(&mut t, 0, 40., 200.);
            show(&mut t, 500, 175., 290.);
            (show(&mut t, 750, 231.25, 305.), 231.25, 305.)
        };
        t.sample_motion(at(end));
        let (w, h) = if axis == 1 { (600., 12.) } else { (12., 600.) };
        assert!(t.layout(w * self.scale, h * self.scale, f32::MAX).is_err());
        assert!(t.elements.attrs.motion.ticking(t.elements.ids[&2]));
        if parent {
            show(&mut t, 2100, 110., 110.);
        } else {
            // The loop moves from 305 toward 600−242.5 for 350/1250
            // of its remaining interval. Red now takes the whole residual.
            show(&mut t, 1100, 280.3, 319.7);
        }
        assert!(!t.elements.attrs.motion.ticking(t.elements.ids[&2]));
        assert!(
            t.elements
                .attrs
                .motion
                .ticking(t.elements.ids[&if parent { 1 } else { 3 }])
        );
        check(&pin, a, b);
        Ok(())
    }
}
#[test]
fn a_foreign_reset_or_peer_release_retries_only_the_admitted_owners() {
    for scale in [0.5, 1., 2.] {
        for axis in [1, 2] {
            for parent in [false, true] {
                for owner in [Regular, Enter, Change, Exit] {
                    let p = Pair {
                        axis,
                        owner,
                        from: Pixel,
                        to: Fill,
                        scale,
                    };
                    let result = p.foreign(parent);
                    assert_eq!(
                        result.is_ok(),
                        matches!(owner, Regular),
                        "{p:?} parent={parent} {result:?}"
                    );
                }
            }
        }
    }
}
