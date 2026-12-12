use super::*;
mod boundary;

fn looping(axis: u8, from: f64, to: f64, ms: f64, curve: &str) -> Bytes {
    block(&[
        px(axis, to),
        px(3 - axis, 12.),
        color([0, 0, 255]),
        vec![40, 1],
        keyframes(
            &[block(&[px(axis, from)]), block(&[px(axis, to)])],
            ms,
            curve,
            &[1],
        ),
    ])
}
pub(in crate::tree::tests) fn loop_wire() -> Bytes {
    doc(
        1,
        [2, 3],
        owner(1, 40., None, 1000., [255, 0, 0]),
        looping(1, 40., 140., 800., "linear"),
    )
}

#[test]
fn a_foreign_literal_loop_consumes_its_current_charge_and_never_extends_the_deadline() {
    let at = Instant::now();
    for axis in [1, 2] {
        for (order, scale) in [([2, 3], 0.5), ([3, 2], 2.)] {
            for (ms, trace) in [
                (
                    800.,
                    vec![
                        (0, 40., 40.),
                        (200, 139., 65.),
                        (400, 228., 90.),
                        (600, 307., 115.),
                        (799, 375.679875, 139.875),
                        (800, 376.1, 40.),
                        (850, 420.5125, 46.25),
                        (1000, 535., 65.),
                        (1200, 510., 90.),
                        (2000, 510., 90.),
                    ],
                ),
                (
                    800.,
                    vec![
                        (0, 40., 40.),
                        (450, 248.6875, 96.25),
                        (850, 434.1875, 46.25),
                        (850, 434.1875, 46.25),
                        (900, 471.95834, 52.5),
                        (1100, 522.5, 77.5),
                    ],
                ),
                (
                    2000.,
                    vec![
                        (0, 40., 40.),
                        (200, 142., 50.),
                        (400, 240., 60.),
                        (1000, 510., 90.),
                        (1200, 500., 100.),
                        (2000, 560., 40.),
                    ],
                ),
            ] {
                let mut p = Publisher::new(0);
                let mut t = Tree::for_session(0);
                p.apply(
                    &doc(
                        axis,
                        order,
                        owner(axis, 40., None, 1000., [255, 0, 0]),
                        looping(axis, 40., 140., ms, "linear"),
                    ),
                    scale,
                )
                .unwrap()
                .install_at(&mut t, at);
                let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
                let (w, h) = xy(600. * scale, 12. * scale);
                present_initial(&mut t, at, w, h, scale);
                let first = t.seal().unwrap();
                let saved = first.rasterize().unwrap();
                for (n, a, b) in trace {
                    let now = at + Duration::from_millis(n);
                    t.sample_motion(now);
                    t.refresh(w, h, scale).unwrap();
                    let s = t.seal().unwrap();
                    t.motion_endpoints().observe(now);
                    assert!(t.motion_active());
                    let widths = [2, 3].map(|id| {
                        let f = t.layers.frames[t.elements.ids[&id]];
                        xy(f.width, f.height).0 / scale
                    });
                    assert!(
                        (f64::from(widths[0]) - a).abs() < 0.002
                            && (f64::from(widths[1]) - b).abs() < 0.002,
                        "{axis}/{ms}/{n}: {widths:?}, wanted {a}/{b}"
                    );
                    let mut d = Tree::default();
                    d.upload_scaled(
                        &doc(
                            axis,
                            order,
                            static_owner(axis, a, [255, 0, 0]),
                            static_owner(axis, b, [0, 0, 255]),
                        ),
                        scale,
                    )
                    .unwrap();
                    d.refresh(w, h, scale).unwrap();
                    let plain = d.seal().unwrap();
                    assert!(s.rasterize().unwrap() == plain.rasterize().unwrap());
                    for i in 0..(600. * scale) as usize {
                        let (x, y) = xy(i as f32 + 0.5, 2.);
                        let pick = |s: &paint::Scene| {
                            s.hits.target_at(s.viewport, x, y).map(|p| (p.1, p.2, p.3))
                        };
                        match (pick(&s), pick(&plain)) {
                            (Some((id, u, v)), Some((wanted, x, y))) => assert!(
                                id == wanted && (u - x).abs() < 0.002 && (v - y).abs() < 0.002
                            ),
                            (None, None) => (),
                            other => panic!("{other:?}"),
                        }
                    }
                }
                assert!(first.rasterize().unwrap() == saved);
            }
        }
    }
}

#[test]
fn sparse_peer_edits_preserve_the_finite_curve_and_wait_for_the_new_loop_start() {
    use crate::tree::tests::attribute_table::{record, table};
    let epoch = Instant::now();
    let at = |n| epoch + Duration::from_millis(n);
    for edit in [0, 1, 2] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&loop_wire(), 1.).unwrap().install_at(&mut t, epoch);
        present_initial(&mut t, epoch, 800., 12., 1.);
        let check = |t: &mut Tree, n, a: f32, b: f32, ack| {
            let now = at(n);
            t.sample_motion(now);
            t.refresh(800., 12., 1.).unwrap();
            let s = t.seal().unwrap();
            if ack {
                t.motion_endpoints().observe(now);
            }
            let ws = [2, 3].map(|id| t.layers.frames[t.elements.ids[&id]].width);
            assert!(
                (ws[0] - a).abs() < 0.002 && (ws[1] - b).abs() < 0.002,
                "{edit}/{n}: {ws:?}, {a}/{b}"
            );
            let (_, id, x, _) = s.hits.target_at(s.viewport, a + 1., 2.).unwrap();
            assert!(id == 3 && (x - 1.).abs() < 0.002);
            s
        };
        let pin = check(&mut t, 450, 248.6875, 96.25, true);
        let before = pin.rasterize().unwrap();
        let attrs = match edit {
            0 => looping(1, 80., 220., 200., "linear"),
            1 => static_owner(1, 220., [0, 0, 255]),
            _ => block(&[px(1, 800.), px(2, 12.)]),
        };
        let wire = if edit == 2 {
            set(1, 1, attrs)
        } else {
            table(3, 3, &[(4, attrs)], &[record(3, 0, 4, &[])])
        };
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at(850));
        match edit {
            0 => {
                check(&mut t, 850, 434.1875, 80., false);
                check(&mut t, 900, 462.79167, 80., true);
                check(&mut t, 950, 468.0625, 115., true);
                check(&mut t, 1000, 450., 150., true);
                check(&mut t, 1100, 520., 80., true);
            }
            1 => {
                check(&mut t, 850, 434.1875, 220., true);
                check(&mut t, 900, 416.125, 220., true);
                check(&mut t, 1000, 380., 220., false);
                assert!(
                    t.motion_active(),
                    "an unshown terminal does not retire the finite owner"
                );
                check(&mut t, 1100, 380., 220., true);
                assert!(!t.motion_active());
            }
            _ => {
                check(&mut t, 850, 434.1875, 46.25, true);
                check(&mut t, 900, 538.625, 52.5, true);
                check(&mut t, 1100, 722.5, 77.5, true);
            }
        }
        assert!(pin.rasterize().unwrap() == before);
    }
}

#[test]
fn a_foreign_wrap_keeps_only_the_remaining_easing() {
    let at = Instant::now();
    for resize in [false, true] {
        let a = block(&[
            vec![1, 0],
            px(2, 12.),
            keyframes(
                &[block(&[px(1, 40.)]), block(&[vec![1, 0]])],
                1000.,
                "ease_in",
                &[0],
            ),
        ]);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(
            &doc(1, [2, 3], a, looping(1, 40., 140., 800., "ease_out")),
            1.,
        )
        .unwrap()
        .install_at(&mut t, at);
        present_initial(&mut t, at, 800., 12., 1.);
        for (n, b, ordinary, reoffered) in [
            (400, 127.5, 67.68, 67.68),
            (600, 138.4375, 131.0575, 133.42001),
            (850, 57.60254, 298.8921, 401.61734),
            (900, 73.00781, 366.7975, 498.48145),
            (1000, 97.8125, 502.1875, 702.1875),
            (1200, 127.5, 472.5, 672.5),
        ] {
            let now = at + Duration::from_millis(n);
            if resize && n == 600 {
                p.apply(&set(1, 1, block(&[px(1, 800.), px(2, 12.)])), 1.)
                    .unwrap()
                    .install_at(&mut t, now);
            }
            t.sample_motion(now);
            t.refresh(800., 12., 1.).unwrap();
            let s = t.seal().unwrap();
            t.motion_endpoints().observe(now);
            let target = if resize { reoffered } else { ordinary };
            let widths = [2, 3].map(|id| t.layers.frames[t.elements.ids[&id]].width);
            assert!(
                (widths[0] - target).abs() < 0.002 && (widths[1] - b).abs() < 0.002,
                "{resize}/{n}: {widths:?}"
            );
            assert_eq!(
                &s.rasterize().unwrap()[4 * (target.ceil() as usize + 2)..][..4],
                &[0, 0, 255, 255]
            );
        }
    }
}

#[test]
fn a_late_opportunity_skips_four_pixel_intervals_in_the_padded_pool() {
    let at = Instant::now();
    for axis in [1, 2] {
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        let tree = upload(&[
            node(
                1,
                if axis == 1 { 1 } else { 3 },
                block(&[
                    px(axis, 600.),
                    px(3 - axis, 30.),
                    [vec![3, 0], 5f64.to_be_bytes().to_vec()].concat(),
                    number(4, 17.),
                ]),
                &[2, 3],
            ),
            node(2, 4, owner(axis, 40., None, 1000., [255, 0, 0]), &[]),
            node(3, 4, looping(axis, 40., 140., 200., "linear"), &[]),
        ]);
        let (w, h) = xy(600., 30.);
        let mut t = Tree::for_session(0);
        Publisher::new(0)
            .apply(&tree, 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, w, h, 1.);
        for (ms, a, b) in [
            (150, 102.7, 115.),
            (850, 395.30002, 65.),
            (970, 437.46, 125.),
            (1000, 533., 40.),
            (1150, 458., 115.),
        ] {
            let now = at + Duration::from_millis(ms);
            t.sample_motion(now);
            t.refresh(w, h, 1.).unwrap();
            let s = t.seal().unwrap();
            t.motion_endpoints().observe(now);
            let charge = |id| {
                let f = t.layers.frames[t.elements.ids[&id]];
                xy(f.width, f.height).0
            };
            assert!((charge(2) - a).abs() < 0.002 && (charge(3) - b).abs() < 0.002);
            let (x, y) = xy(5. + a + 8., 6.);
            assert!(s.hits.target_at(s.viewport, x, y).is_none());
            let (x, y) = xy(5. + a + 17. + 1., 6.);
            let (_, id, u, v) = s.hits.target_at(s.viewport, x, y).unwrap();
            assert!(id == 3 && ((if axis == 1 { u } else { v }) - 1.).abs() < 0.002);
        }
    }
}
