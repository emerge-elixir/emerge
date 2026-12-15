use super::*;
mod moves;

fn owner(axis: u8, turn: bool, ms: f64, curve: &str, repeat: &[u8]) -> Bytes {
    let keys = if turn {
        vec![px(axis, 40.), vec![axis, 0], px(axis, 40.)]
    } else {
        vec![px(axis, 40.), vec![axis, 0]]
    };
    block(&[
        keys.last().unwrap().clone(),
        px(3 - axis, 12.),
        color(if turn { [255, 0, 0] } else { [0, 0, 255] }),
        vec![40, 1],
        keyframes(
            &keys.into_iter().map(|k| block(&[k])).collect::<Vec<_>>(),
            ms,
            curve,
            repeat,
        ),
    ])
}
fn parent(axis: u8, extent: f64) -> Bytes {
    block(&[px(axis, extent), px(3 - axis, 12.)])
}
pub(in crate::tree::tests) fn doc(axis: u8, order: [u64; 2], ms: f64, curve: &str) -> Bytes {
    upload(&[
        node(1, if axis == 1 { 1 } else { 3 }, parent(axis, 600.), &order),
        node(2, 4, owner(axis, true, 2000., "linear", &[0]), &[]),
        node(3, 4, owner(axis, false, ms, curve, &[0]), &[]),
    ])
}
pub(super) struct Band {
    pub(super) axis: u8,
    pub(super) order: [u64; 2],
    pub(super) scale: f32,
}
impl Band {
    fn xy(&self, main: f32, cross: f32) -> (f32, f32) {
        if self.axis == 1 {
            (main, cross)
        } else {
            (cross, main)
        }
    }
    pub(super) fn check(&self, t: &mut Tree, at: Instant, expected: [f32; 2]) -> paint::Scene {
        t.sample_motion(at);
        let (w, h) = self.xy(800. * self.scale, 12. * self.scale);
        t.refresh(w, h, self.scale).unwrap();
        let s = t.seal().unwrap();
        let pixels = s.rasterize().unwrap();
        let host = t.layers.frames[t.root.unwrap()];
        let extent = self.xy(host.width, host.height).0 / self.scale;
        let mut offset = 0.;
        for id in self.order {
            let len = expected[id as usize - 2];
            let f = t.layers.frames[t.elements.ids[&id]];
            let (start, _) = self.xy(f.x, f.y);
            let (actual, _) = self.xy(f.width, f.height);
            assert!(
                (actual / self.scale - len).abs() < 0.002
                    && (start / self.scale - offset).abs() < 0.002,
                "axis {} id {id} expected {offset}+{len}, got {start}+{actual} at {}x",
                self.axis,
                self.scale
            );
            for logical in [offset + 4., (offset + len).min(extent) - 4.] {
                let pos = (logical * self.scale).floor();
                let (x, y) = self.xy(pos, 2.);
                let index = (y as usize * w as usize + x as usize) * 4;
                assert_eq!(
                    &pixels[index..index + 4],
                    if id == 2 {
                        &[255, 0, 0, 255]
                    } else {
                        &[0, 0, 255, 255]
                    },
                    "ink at {logical} in {offset}+{len} for {id}, expected {expected:?}"
                );
                let (_, hit, u, v) = s.hits.target_at(s.viewport, x, y).unwrap();
                assert_eq!(hit, id);
                assert!(
                    ((if self.axis == 1 { u } else { v }) - (pos / self.scale - offset) as f64)
                        .abs()
                        < 0.002
                );
            }
            offset += len;
        }
        if offset > extent + 1. {
            // Overflow is clipped just as in an ordinary static Row, not a
            // second allocation of the 417px child against the residual 300px.
            let fixed = |i: usize, ink| {
                block(&[
                    px(self.axis, expected[i] as f64),
                    px(3 - self.axis, 12.),
                    color(ink),
                    vec![40, 1],
                ])
            };
            let wire = upload(&[
                node(
                    1,
                    if self.axis == 1 { 1 } else { 3 },
                    parent(self.axis, extent as f64),
                    &self.order,
                ),
                node(2, 4, fixed(0, [255, 0, 0]), &[]),
                node(3, 4, fixed(1, [0, 0, 255]), &[]),
            ]);
            let mut plain = Tree::default();
            plain.upload(&wire).unwrap();
            plain.refresh(w, h, self.scale).unwrap();
            let control = plain.seal().unwrap();
            assert!(pixels == control.rasterize().unwrap());
            let (x, y) = self.xy((offset - 4.) * self.scale, 2.);
            assert_eq!(
                s.hits
                    .target_at(s.viewport, x, y)
                    .map(|(_, i, u, v)| (i, u, v)),
                control
                    .hits
                    .target_at(control.viewport, x, y)
                    .map(|(_, i, u, v)| (i, u, v))
            );
        }
        if offset < 796. {
            let (x, y) = self.xy((offset + 4.) * self.scale, 2.);
            let index = (y as usize * w as usize + x as usize) * 4;
            assert_eq!(&pixels[index..index + 4], &[0; 4]);
            assert!(s.hits.target_at(s.viewport, x, y).is_none());
        }
        s
    }
}
#[test]
fn adjacent_keys_continue_from_the_joint_goal_and_reanchor_the_other_charge() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for axis in [1, 2] {
        for order in [[2, 3], [3, 2]] {
            for scale in [0.5, 1., 2.] {
                let band = Band { axis, order, scale };
                let mut t = Tree::for_session(0);
                let mut p = Publisher::new(0);
                p.apply(&doc(axis, order, 2000., "linear"), scale)
                    .unwrap()
                    .install_at(&mut t, start);
                if scale == 1. {
                    t.elements.attrs.motion.reverse_active();
                }
                let groups = shapes::FillShares::take_endpoint_groups;
                groups();
                let pin = band.check(&mut t, start, [40., 40.]);
                let old = pin.rasterize().unwrap();
                assert_eq!(groups(), 1);
                band.check(&mut t, at(500), [40., 40.]);
                t.motion_endpoints().observe(at(500));
                for (ms, a, b, solves) in [
                    (500, 170., 105., 0),
                    (1000, 300., 170., 1),
                    (1500, 170., 365., 0),
                    (2000, 40., 560., 0),
                ] {
                    band.check(&mut t, at(ms + 500), [a, b]);
                    assert_eq!(groups(), solves);
                    t.motion_endpoints().observe(at(ms + 500));
                }
                assert!(!t.motion_active());
                assert_eq!(old, pin.rasterize().unwrap());
                let (x, y) = band.xy(60. * scale, 2.);
                let (_, id, u, v) = pin.hits.target_at(pin.viewport, x, y).unwrap();
                assert_eq!((id, if axis == 1 { u } else { v }), (order[1], 20.));
            }
        }
    }
}
#[test]
fn a_late_segment_sample_keeps_the_previous_goal_but_not_a_replayed_sibling_anchor() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let band = Band {
        axis: 1,
        order: [3, 2],
        scale: 1.,
    };
    for (ms, curve, samples) in [
        (
            2000.,
            "linear",
            vec![
                (500, 170., 105.),
                (1200, 248., 196.),
                (1500, 170., 332.5),
                (2000, 40., 560.),
            ],
        ),
        (
            2000.,
            "ease_in",
            vec![
                (1000, 300., 72.5),
                (1500, 170., 237.901_8),
                (2000, 40., 560.),
            ],
        ),
        (
            700.,
            "linear",
            vec![
                (700, 222., 300.),
                (1000, 300., 300.),
                (1500, 170., 430.),
                (2000, 40., 560.),
            ],
        ),
        (
            3000.,
            "linear",
            vec![
                (500, 170., 83.333336),
                (1000, 300., 126.66667),
                (1500, 170., 235.),
                (2000, 40., 343.3333),
                (2500, 40., 451.6667),
                (3000, 40., 560.),
            ],
        ),
    ] {
        let mut t = Tree::for_session(0);
        Publisher::new(0)
            .apply(&doc(1, band.order, ms, curve), 1.)
            .unwrap()
            .install_at(&mut t, start);
        band.check(&mut t, start, [40., 40.]);
        t.motion_endpoints().observe(start);
        for (n, a, b) in samples {
            band.check(&mut t, at(n), [a, b]);
            t.motion_endpoints().observe(at(n));
            t.motion_active();
        }
        assert!(!t.motion_active());
    }
}
#[test]
fn a_sparse_reoffer_preserves_the_remaining_adjacent_intervals() {
    use crate::tree::tests::attribute_table::{record, table};
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let band = Band {
        axis: 1,
        order: [2, 3],
        scale: 1.,
    };
    p.apply(&doc(1, band.order, 2000., "linear"), 1.)
        .unwrap()
        .install_at(&mut t, start);
    band.check(&mut t, start, [40., 40.]);
    t.motion_endpoints().observe(start);
    band.check(&mut t, at(1000), [300., 170.]);
    let pin = band.check(&mut t, at(1500), [170., 365.]);
    let old = pin.rasterize().unwrap();
    p.apply(
        &table(
            1,
            1,
            &[(1, parent(1, 800.))],
            &[record(1, 0, 1, &band.order)],
        ),
        2.,
    )
    .unwrap()
    .install_at(&mut t, at(1500));
    let band = Band { scale: 2., ..band };
    band.check(&mut t, at(1500), [170., 365.]);
    for invalid in [
        owner(1, true, 2000., "linear", &[0]),
        owner(1, false, 2000., "linear", &[1]),
    ] {
        assert!(p.apply(&set(3, 4, invalid), 2.).is_err());
    }
    band.check(&mut t, at(1750), [105., 562.5]);
    band.check(&mut t, at(2000), [40., 760.]);
    assert_eq!(pin.rasterize().unwrap(), old);
}

#[test]
fn replacing_the_turn_does_not_restart_or_short_cut_an_admitted_sibling_hold() {
    let band = Band {
        axis: 1,
        order: [2, 3],
        scale: 1.,
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&doc(1, band.order, 700., "linear"), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let mut retired = None;
    for (ms, a, b) in [
        (0, 40., 40.),
        (700, 222., 300.),
        (1000, 300., 300.),
        (1500, 170., 430.),
    ] {
        band.check(&mut t, at(ms), [a, b]);
        if ms == 700 {
            retired = Some(t.motion_endpoints());
        } else {
            t.motion_endpoints().observe(at(ms));
            if let Some(old) = retired.take() {
                old.observe(at(ms));
            }
        }
        assert!(t.motion_active());
    }
    let replacement = block(&[
        px(1, 40.),
        px(2, 12.),
        color([255, 0, 0]),
        vec![40, 1],
        keyframes(
            &[
                block(&[px(1, 80.)]),
                block(&[vec![1, 0]]),
                block(&[px(1, 40.)]),
            ],
            100.,
            "linear",
            &[0],
        ),
    ]);
    p.apply(&set(2, 4, replacement), 1.)
        .unwrap()
        .install_at(&mut t, at(1500));
    for (ms, a, b) in [
        (1500, 80., 430.),
        (1550, 300., 417.),
        (1575, 170., 424.94446),
        (1600, 40., 432.8889),
        (1750, 40., 480.55554),
        (2000, 40., 560.),
    ] {
        band.check(&mut t, at(ms), [a, b]);
        let end = t.motion_endpoints();
        assert!(t.motion_active());
        end.observe(at(ms));
        assert_eq!(t.motion_active(), ms < 2000);
    }
}

fn two_keys(axis: u8, from: Bytes, to: Bytes, ms: f64, ink: [u8; 3]) -> Bytes {
    block(&[
        to.clone(),
        px(3 - axis, 12.),
        color(ink),
        vec![40, 1],
        keyframes(&[block(&[from]), block(&[to])], ms, "linear", &[0]),
    ])
}
#[test]
fn a_fixed_pair_reoffer_changes_goals_not_the_already_sampled_charges() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for axis in [1, 2] {
        let kind = if axis == 1 { 1 } else { 3 };
        for (order, scale) in [([2, 3], 0.5), ([3, 2], 2.)] {
            for weighted in [false, true] {
                for late in [false, true] {
                    let band = Band { axis, order, scale };
                    let mut t = Tree::for_session(0);
                    let mut p = Publisher::new(0);
                    let weight = |v: f64| [vec![axis, 3], v.to_be_bytes().to_vec()].concat();
                    let a0 = if weighted { weight(1.) } else { px(axis, 40.) };
                    let a1 = if weighted { weight(3.) } else { vec![axis, 0] };
                    let a = two_keys(axis, a0, a1, 1000., [255, 0, 0]);
                    p.apply(
                        &upload(&[
                            node(1, kind, parent(axis, 600.), &order),
                            node(2, 4, a, &[]),
                            node(3, 4, owner(axis, false, 2000., "linear", &[0]), &[]),
                        ]),
                        scale,
                    )
                    .unwrap()
                    .install_at(&mut t, start);
                    let [from, goal, next, other] = if weighted {
                        [560., 450., 600., 200.]
                    } else {
                        [40., 300., 400., 400.]
                    };
                    let g = if weighted { 150. } else { 300. };
                    let edit = if late { 1250 } else { 500 };
                    let phase = |ms: u64, end: u64| (ms as f32 / end as f32).min(1.);
                    let old = |ms| {
                        [
                            from + (goal - from) * phase(ms, 1000),
                            40. + (g - 40.) * phase(ms, 2000),
                        ]
                    };
                    let pin = band.check(&mut t, start, old(0));
                    let before = pin.rasterize().unwrap();
                    t.motion_endpoints().observe(start);
                    for ms in [250, 500, 750, 1000, 1250]
                        .into_iter()
                        .filter(|n| *n <= edit)
                    {
                        band.check(&mut t, at(ms), old(ms));
                        t.motion_endpoints().observe(at(ms));
                        t.motion_active();
                    }
                    p.apply(&set(1, kind, parent(axis, 800.)), scale)
                        .unwrap()
                        .install_at(&mut t, at(edit));
                    let [a, b] = old(edit);
                    let finish = if late { 2000 } else { 1000 };
                    let samples = [edit, 750, 1000, 1500, 1625, 1750]
                        .into_iter()
                        .filter(|n| *n >= edit)
                        .map(|ms| ms * 1000)
                        .chain([1_999_999, 2_000_000]);
                    for us in samples {
                        let now = start + Duration::from_micros(us);
                        let remaining = |end| phase(us - edit * 1000, (end - edit) * 1000);
                        band.check(
                            &mut t,
                            now,
                            [
                                a + (next - a) * remaining(finish),
                                b + (other - b) * remaining(2000),
                            ],
                        );
                        t.motion_endpoints().observe(now);
                        assert_eq!(t.motion_active(), us < 2_000_000);
                    }
                    assert!(!t.motion_active());
                    assert!(pin.rasterize().unwrap() == before);
                }
            }
        }
    }
}

#[test]
fn replacing_a_joint_peer_anchors_a_new_hold_only_when_the_peer_is_displayed() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let axis = 1;
    let order = [2, 3];
    let band = Band {
        axis,
        order,
        scale: 1.,
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let init = upload(&[
        node(1, 1, parent(axis, 600.), &order),
        node(
            2,
            4,
            two_keys(axis, px(axis, 40.), vec![axis, 0], 1000., [255, 0, 0]),
            &[],
        ),
        node(3, 4, owner(axis, false, 2000., "linear", &[0]), &[]),
    ]);
    p.apply(&init, 1.).unwrap().install_at(&mut t, start);
    band.check(&mut t, start, [40., 40.]);
    t.motion_endpoints().observe(start);
    band.check(&mut t, at(1000), [300., 170.]);
    t.motion_endpoints().observe(at(1000));
    assert!(t.motion_active());
    let pin = band.check(&mut t, at(1250), [300., 202.5]);
    let saved = pin.rasterize().unwrap();
    let next = two_keys(
        axis,
        vec![axis, 0],
        [vec![axis, 3], 3f64.to_be_bytes().to_vec()].concat(),
        500.,
        [0, 0, 255],
    );
    p.apply(&set(3, 4, next), 1.)
        .unwrap()
        .install_at(&mut t, at(1250));
    band.check(&mut t, at(1250), [300., 300.]);
    band.check(&mut t, at(1500), [300., 300.]);
    t.motion_endpoints().observe(at(1500));
    for (ms, sizes) in [
        (1625, [262.5, 337.5]),
        (1750, [225., 375.]),
        (2000, [150., 450.]),
    ] {
        band.check(&mut t, at(ms), sizes);
        t.motion_endpoints().observe(at(ms));
    }
    assert!(!t.motion_active());
    assert!(pin.rasterize().unwrap() == saved);
}

#[test]
fn a_late_peer_edit_does_not_shorten_or_extend_a_repriced_hold() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        let band = Band {
            axis,
            order: [2, 3],
            scale: 1.,
        };
        for arriving in [false, true] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            let init = upload(&[
                node(1, kind, parent(axis, 600.), &[2, 3]),
                node(
                    2,
                    4,
                    two_keys(axis, px(axis, 40.), vec![axis, 0], 1000., [255, 0, 0]),
                    &[],
                ),
                node(3, 4, owner(axis, false, 2000., "linear", &[0]), &[]),
            ]);
            p.apply(&init, 1.).unwrap().install_at(&mut t, start);
            for (ms, expected) in [(0, [40., 40.]), (1000, [300., 170.]), (1250, [300., 202.5])] {
                band.check(&mut t, at(ms), expected);
                t.motion_endpoints().observe(at(ms));
                assert!(t.motion_active());
            }
            p.apply(&set(1, kind, parent(axis, 800.)), 1.)
                .unwrap()
                .install_at(&mut t, at(1250));
            let pin = band.check(&mut t, at(1250), [300., 202.5]);
            let saved = pin.rasterize().unwrap();
            t.motion_endpoints().observe(at(1250));
            let edit = if arriving {
                // A fresh occurrence with the same final charge but a later
                // deadline. Never present the intervening one-child lane.
                p.apply(&order(1, kind, &[2]), 1.)
                    .unwrap()
                    .install_at(&mut t, at(1500));
                patch(
                    1,
                    1,
                    &[
                        edges(1, kind, &[2, 3]),
                        node(3, 4, owner(axis, false, 1500., "linear", &[0]), &[]),
                    ],
                )
            } else {
                set(
                    3,
                    4,
                    block(&[
                        vec![axis, 0],
                        px(3 - axis, 12.),
                        color([0, 0, 255]),
                        vec![40, 1],
                    ]),
                )
            };
            p.apply(&edit, 1.).unwrap().install_at(&mut t, at(1500));
            t.sample_motion(at(1500));
            let (w, h) = band.xy(800., 12.);
            assert!(t.layout(w, h, f32::MAX).is_err());
            assert!(pin.rasterize().unwrap() == saved);
            let (x, y) = band.xy(305., 3.);
            let old_peer = pin.hits.target_at(pin.viewport, x, y).unwrap().0;
            for (ms, install) in [
                (1500, false),
                (1500, true),
                (1750, true),
                (2000, true),
                (3000, true),
            ] {
                let phase = ((ms - 1250) as f32 / 750.).min(1.);
                let a = 300. + 100. * phase;
                let b = if arriving {
                    40. + 360. * (ms - 1500) as f32 / 1500.
                } else {
                    800. - a
                };
                let scene = band.check(&mut t, at(ms), [a, b]);
                let (x, y) = band.xy(a + 5., 3.);
                let peer = scene.hits.target_at(scene.viewport, x, y).unwrap().0;
                assert_eq!(peer != old_peer, arriving);
                let receipt = t.motion_endpoints();
                if install {
                    receipt.observe(at(ms));
                }
                assert_eq!(t.motion_active(), ms < if arriving { 3000 } else { 2000 });
                assert!(pin.rasterize().unwrap() == saved);
            }
        }
    }
}

#[test]
fn a_growing_lane_with_two_fill_clocks_keeps_the_early_boundary_in_sync_with_input() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        let band = Band {
            axis,
            order: [2, 3],
            scale: 1.,
        };
        let lane = block(&[
            px(axis, 600.),
            px(3 - axis, 12.),
            keyframes(
                &[block(&[px(axis, 600.)]), block(&[px(axis, 800.)])],
                2000.,
                "linear",
                &[0],
            ),
        ]);
        let doc = upload(&[
            node(1, kind, lane, &[2, 3]),
            node(
                2,
                4,
                two_keys(axis, px(axis, 40.), vec![axis, 0], 1000., [255, 0, 0]),
                &[],
            ),
            node(3, 4, owner(axis, false, 2000., "linear", &[0]), &[]),
        ]);
        for dense in [false, true] {
            let start = Instant::now();
            let mut t = Tree::for_session(0);
            Publisher::new(0)
                .apply(&doc, 1.)
                .unwrap()
                .install_at(&mut t, start);
            let (w, h) = band.xy(800., 12.);
            let checkpoints = [0, 500, 1000, 1250, 1500, 2000];
            let mut previous = 40.;
            for ms in (0..=2000)
                .step_by(10)
                .filter(|ms| dense || checkpoints.contains(ms))
            {
                let now = start + Duration::from_millis(ms);
                t.sample_motion(now);
                t.refresh(w, h, 1.).unwrap();
                let scene = t.seal().unwrap();
                let [room, a, b] = [1, 2, 3].map(|id| {
                    let f = t.layers.frames[t.elements.ids[&id]];
                    band.xy(f.width, f.height).0
                });
                let progress = ms as f32 / 2000.;
                let half = 300. + 100. * progress;
                assert!((room - 2. * half).abs() < 0.001);
                assert!((b - (40. + (half - 40.) * progress)).abs() < 0.001);
                // A parent sample isn't an edit. Once A finishes, it follows
                // its current joint share without easing again or shrinking.
                let expected = 40. + (half - 40.) * (2. * progress).min(1.);
                assert!(
                    (a - expected).abs() < 0.001,
                    "{axis}/{ms}ms: {a} vs {expected}"
                );
                assert!(a >= previous && a <= half + 0.001);
                previous = a;
                if checkpoints.contains(&ms) {
                    let rgba = scene.rasterize().unwrap();
                    let check = |pos, id, local| {
                        let (x, y) = band.xy(pos, 2.);
                        let off = 4 * (y as usize * w as usize + x as usize);
                        let ink = if id == 2 {
                            [255, 0, 0, 255]
                        } else {
                            [0, 0, 255, 255]
                        };
                        assert_eq!(&rgba[off..off + 4], &ink);
                        let (_, hit, u, v) = scene.hits.target_at(scene.viewport, x, y).unwrap();
                        assert_eq!((hit, band.xy(u as f32, v as f32).0), (id, local));
                    };
                    check(a - 2., 2, a - 2.);
                    check(a + 2., 3, 2.);
                    match ms {
                        1250 => check(365., 3, 2.5),
                        1500 => check(365., 2, 365.),
                        _ => {}
                    }
                }
                t.motion_endpoints().observe(now);
                assert_eq!(t.motion_active(), ms < 2000);
            }
        }
    }
}
