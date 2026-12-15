use super::{adjacent::Band, *};
fn owner(axis: u8, from: f64, ms: f64, curve: &str, loops: bool) -> Bytes {
    block(&[
        vec![axis, 0],
        px(3 - axis, 12.),
        color(if loops { [0, 0, 255] } else { [255, 0, 0] }),
        vec![40, 1],
        keyframes(
            &[block(&[px(axis, from)]), block(&[vec![axis, 0]])],
            ms,
            curve,
            &[u8::from(loops)],
        ),
    ])
}
fn doc(b: &Band, period: f64) -> Bytes {
    let axis = b.axis;
    upload(&[
        node(
            1,
            if axis == 1 { 1 } else { 3 },
            block(&[px(axis, 600.), px(3 - axis, 12.)]),
            &b.order,
        ),
        node(2, 4, owner(axis, 40., 1000., "linear", false), &[]),
        node(3, 4, owner(axis, 40., period, "linear", true), &[]),
    ])
}
fn start(b: &Band, period: f64, at: Instant) -> (Publisher, Tree) {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&doc(b, period), b.scale)
        .unwrap()
        .install_at(&mut t, at);
    b.check(&mut t, at, [40., 40.]);
    t.motion_endpoints().observe(at);
    (p, t)
}
#[test]
fn a_foreign_fill_loop_forecasts_both_old_charges_once_per_opportunity() {
    let at = Instant::now();
    for axis in [1, 2] {
        for (order, scale) in [([2, 3], 0.5), ([3, 2], 2.)] {
            let band = Band { axis, order, scale };
            for hz in [30, 60, 120] {
                let (_, mut t) = start(&band, 2000., at);
                let (mut goal, mut source, mut loop_goal, mut anchor) = (560., 40., 560., 0.);
                for step in 1..=hz / 2 {
                    let us = step * 1000000 / hz;
                    let a = us as f64 / 1e6;
                    let b = a / 2.;
                    let forecast = 40. + (goal - 40.) * a;
                    let width = source + (loop_goal - source) * (b - anchor) / (1. - anchor);
                    goal = 600. - width;
                    source = width;
                    anchor = b;
                    loop_goal = 600. - forecast;
                    band.check(
                        &mut t,
                        at + Duration::from_micros(us),
                        [(40. + (goal - 40.) * a) as f32, width as f32],
                    );
                }
            }
        }
    }
}
#[test]
fn missed_fill_wraps_do_not_replay_forecasts_or_delay_ordinary_release() {
    let at = Instant::now();
    for axis in [1, 2] {
        for (order, scale) in [([2, 3], 1.), ([3, 2], 2.)] {
            let band = Band { axis, order, scale };
            for (period, trace) in [
                (
                    700.,
                    vec![
                        (450, 123.571434, 374.2857),
                        (750, 179.28572, 67.19388),
                        (980, 389.44, 192.28572),
                        (1200, 471.5293, 128.47072),
                        (1500, 522.8571, 77.14286),
                        (1600, 485.7143, 114.28572),
                        (2200, 522.8571, 77.14286),
                    ],
                ),
                (
                    300.,
                    vec![
                        (400, 248., 144.),
                        (1000, 560., 40.),
                        (2000, 386.66666, 213.33334),
                        (2100, 560., 40.),
                    ],
                ),
                (
                    2000.,
                    vec![
                        (450, 221.35, 157.),
                        (470, 228.38509, 159.18065),
                        (470, 228.38509, 159.18065),
                        (1900, 242.26965, 357.73035),
                        (2000, 560., 40.),
                        (2600, 482., 118.),
                    ],
                ),
            ] {
                let (_, mut t) = start(&band, period, at);
                let pin = t.seal().unwrap();
                let saved = pin.rasterize().unwrap();
                for (n, a, b) in trace {
                    let now = at + Duration::from_millis(n);
                    band.check(&mut t, now, [a, b]);
                    t.motion_endpoints().observe(now);
                    assert!(t.motion_active());
                }
                assert!(pin.rasterize().unwrap() == saved);
            }
        }
    }
}

pub(in crate::tree::tests) fn heap_wire() -> Bytes {
    doc(
        &Band {
            axis: 1,
            order: [2, 3],
            scale: 1.,
        },
        700.,
    )
}
#[test]
fn a_sparse_edit_reanchors_only_changed_intervals() {
    use crate::tree::tests::attribute_table::{record, table};
    let epoch = Instant::now();
    let at = |n| epoch + Duration::from_millis(n);
    let band = Band {
        axis: 1,
        order: [3, 2],
        scale: 1.,
    };
    for (edit, trace) in [
        (
            1,
            [
                [342.25, 189.70967],
                [440.88885, 211.1529],
                [554.6237, 226.909],
                [573.0131, 226.98688],
                [573.0287, 226.9713],
                [529.7715, 270.2285],
                [760., 40.],
            ],
        ),
        (
            2,
            [
                [342.25, 80.],
                [399.13, 115.55],
                [451.8151, 138.6575],
                [462.2115, 137.7885],
                [461.5163, 138.4837],
                [454., 146.],
                [410., 190.],
            ],
        ),
        (
            3,
            [
                [342.25, 220.],
                [357.35, 220.],
                [376.98, 220.],
                [380., 220.],
                [380., 220.],
                [380., 220.],
                [380., 220.],
            ],
        ),
        (
            4,
            [
                [80., 189.70967],
                [140.77342, 216.1329],
                [207.41281, 243.01566],
                [217.14702, 245.70596],
                [302.4203, 272.86633],
                [327.0664, 272.9336],
                [560., 40.],
            ],
        ),
        (
            6,
            [
                [220., 189.70967],
                [220., 204.93289],
                [220., 224.72308],
                [220., 227.76773],
                [220., 258.2142],
                [220., 288.66064],
                [220., 40.],
            ],
        ),
    ] {
        let (mut p, mut t) = start(&band, 2000., epoch);
        let old = band.check(&mut t, at(450), [221.34999, 157.]);
        let pin = old.rasterize().unwrap();
        let id = if edit == 1 {
            1
        } else if edit == 4 || edit == 6 {
            2
        } else {
            3
        };
        let attrs = match edit {
            1 => block(&[px(1, 800.), px(2, 12.)]),
            2 | 4 => owner(1, 80., 500., "linear", edit == 2),
            _ => block(&[
                px(1, 220.),
                px(2, 12.),
                color(if id == 2 { [255, 0, 0] } else { [0, 0, 255] }),
                vec![40, 1],
            ]),
        };
        let patch = if edit == 1 {
            set(1, 1, attrs)
        } else {
            table(id, id, &[(4, attrs)], &[record(id, 0, 4, &[])])
        };
        p.apply(&patch, 1.).unwrap().install_at(&mut t, at(750));
        for (n, expected) in [750, 850, 980, 1000, 1200, 1400, 2000]
            .into_iter()
            .zip(trace)
        {
            band.check(&mut t, at(n), expected);
            t.motion_endpoints().observe(at(n));
            assert_eq!(t.motion_active(), edit != 3 || n < 1000);
        }
        assert!(old.rasterize().unwrap() == pin);
    }
}
#[test]
fn cubic_forecasts_read_the_real_padded_offer_and_gap() {
    let at = Instant::now();
    for axis in [1, 2] {
        let dim = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        let (w, h) = dim(600., 30.);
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
            node(2, 4, owner(axis, 40., 1000., "ease_in_out", false), &[]),
            node(3, 4, owner(axis, 40., 700., "ease_out", true), &[]),
        ]);
        let mut t = Tree::for_session(0);
        Publisher::new(0)
            .apply(&tree, 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, w, h, 1.);
        for (n, a, b) in [
            (450, 48.185966, 510.54193),
            (750, 61.05444, 134.07953),
            (980, 162.94249, 410.0053),
            (1000, 213.34259, 359.6574),
            (1200, 169.28818, 403.71182),
            (1900, 292.24927, 280.75073),
            (2100, 533., 40.),
            (2400, 332.49417, 240.50583),
        ] {
            let now = at + Duration::from_millis(n);
            t.sample_motion(now);
            t.refresh(w, h, 1.).unwrap();
            let s = t.seal().unwrap();
            t.motion_endpoints().observe(now);
            let widths = [2, 3].map(|id| {
                let f = t.layers.frames[t.elements.ids[&id]];
                dim(f.width, f.height).0
            });
            assert!(
                (widths[0] - a).abs() < 0.002 && (widths[1] - b).abs() < 0.002,
                "{n}: {widths:?}"
            );
            let hit = |v| {
                let (x, y) = dim(v, 6.);
                s.hits.target_at(s.viewport, x, y)
            };
            assert!(hit(5. + a + 8.).is_none());
            let (_, id, u, v) = hit(5. + a + 17. + 1.).unwrap();
            assert!(id == 3 && ((if axis == 1 { u } else { v }) - 1.).abs() < 0.002);
        }
    }
}
#[test]
fn a_ready_replacement_and_a_ready_release_do_not_start_the_next_clock_or_goal() {
    let epoch = Instant::now();
    let at = |n| epoch + Duration::from_millis(n);
    let band = Band {
        axis: 1,
        order: [2, 3],
        scale: 1.,
    };
    let (mut p, mut t) = start(&band, 2000., epoch);
    band.check(&mut t, at(450), [221.35, 157.]);
    p.apply(&set(3, 4, owner(1, 80., 500., "linear", true)), 1.)
        .unwrap()
        .install_at(&mut t, at(750));
    for (n, expected, install) in [
        (750, [342.25, 80.], false),
        (850, [413.35, 80.], true),
        (980, [480.26932, 107.729], true),
        (1000, [493.00122, 106.99878], false),
        (1200, [492.58395, 107.41605], true),
        (1400, [498., 102.], true),
    ] {
        band.check(&mut t, at(n), expected);
        if install {
            t.motion_endpoints().observe(at(n));
        };
        assert!(t.motion_active());
    }
}

#[test]
fn a_second_symbolic_loop_cannot_replace_the_accepted_finite_clock() {
    let at = Instant::now();
    let band = Band {
        axis: 2,
        order: [3, 2],
        scale: 2.,
    };
    let (mut p, mut t) = start(&band, 2000., at);
    let before = band.check(&mut t, at + Duration::from_millis(450), [221.35, 157.]);
    let pin = before.rasterize().unwrap();
    let error = p
        .apply(&set(2, 4, owner(2, 80., 700., "ease_out", true)), 2.)
        .err()
        .unwrap();
    assert!(
        error.contains("regular fill height requires passive allocation peers"),
        "{error}"
    );
    band.check(
        &mut t,
        at + Duration::from_millis(750),
        [317.71777, 189.70967],
    );
    assert!(before.rasterize().unwrap() == pin);
}

fn mixed(axis: u8, ms: f64, curve: &str) -> Bytes {
    upload(&[
        node(
            1,
            if axis == 1 { 1 } else { 3 },
            block(&[px(axis, 600.), px(3 - axis, 12.)]),
            &[2, 3],
        ),
        node(2, 4, owner(axis, 40., ms, curve, false), &[]),
        node(3, 4, owner(axis, 200., 2000., curve, true), &[]),
    ])
}

#[test]
fn the_finite_curve_uses_the_loop_charge_before_either_goal_changes() {
    for axis in [1, 2] {
        for scale in [0.5, 1., 2.] {
            let band = Band {
                axis,
                order: [2, 3],
                scale,
            };
            for curve in ["linear", "ease_in", "ease_out", "ease_in_out"] {
                let doc = mixed(axis, 1000., curve);
                for hz in [30, 60, 120] {
                    let at = Instant::now();
                    let mut t = Tree::for_session(0);
                    Publisher::new(0)
                        .apply(&doc, scale)
                        .unwrap()
                        .install_at(&mut t, at);
                    band.check(&mut t, at, [40., 200.]);
                    t.motion_endpoints().observe(at);
                    // The finite origin stays at 40. Only the looping peer
                    // advances its origin along the remaining eased interval.
                    let (mut finite_goal, mut loop_goal) = (400., 560.);
                    let (mut last, mut anchor) = (200., 0.);
                    for i in 1..=hz {
                        let us = i * 1_000_000 / hz;
                        let now = at + Duration::from_micros(us);
                        let u = viewport::eased(curve, us as f64 / 1e6);
                        let v = viewport::eased(curve, us as f64 / 2e6);
                        let prior = 40. + (finite_goal - 40.) * u;
                        let b = last + (loop_goal - last) * (v - anchor) / (1. - anchor);
                        let a = 40. + (600. - b - 40.) * u;
                        band.check(&mut t, now, [a as f32, b as f32]);
                        t.motion_endpoints().observe(now);
                        assert!(t.motion_active());
                        (finite_goal, loop_goal) = (600. - b, 600. - prior);
                        (last, anchor) = (b, v);
                    }
                }
            }
        }
    }
}

#[test]
fn mixed_deadlines_release_the_finite_leaf_against_the_frozen_loop_charge() {
    // The sibling (not the upward/content-parent) branch of main's
    // coupled_mixed_deadlines_use_frozen_loop_presentations_and_native_release.
    let at = Instant::now();
    for (curve, charges) in [
        ("linear", [320., 326., 200., 212., 332.]),
        ("ease_in", [240., 253.00357, 200., 200.02968, 239.50293]),
        ("ease_out", [293.33334, 280.235, 200., 221.69832, 338.27206]),
        ("ease_in_out", [296., 318.76398, 200., 200.16743, 412.81305]),
    ] {
        for axis in [1, 2] {
            for scale in [0.5, 1., 2.] {
                let band = Band {
                    axis,
                    order: [2, 3],
                    scale,
                };
                for (n, charge) in [1000, 1100, 2000, 2100, 2_001_100].into_iter().zip(charges) {
                    let long = n >= 2000;
                    let wire = mixed(axis, if long { 2000. } else { 1000. }, curve);
                    let mut t = Tree::for_session(0);
                    Publisher::new(0)
                        .apply(&wire, scale)
                        .unwrap()
                        .install_at(&mut t, at);
                    band.check(&mut t, at, [40., 200.]);
                    t.motion_endpoints().observe(at);
                    for ms in [Some(500), long.then_some(1750)].into_iter().flatten() {
                        let now = at + Duration::from_millis(ms);
                        if !long && curve == "linear" {
                            band.check(&mut t, now, [175., 290.]);
                        } else {
                            t.sample_motion(now);
                            let (w, h) = if axis == 1 { (800., 12.) } else { (12., 800.) };
                            t.refresh(w * scale, h * scale, scale).unwrap();
                            drop(t.seal().unwrap());
                        }
                        t.motion_endpoints().observe(now);
                    }
                    let now = at + Duration::from_millis(n);
                    band.check(&mut t, now, [600. - charge, charge]);
                    t.motion_endpoints().observe(now);
                    assert!(t.motion_active());
                }
            }
        }
    }
}

#[test]
fn a_forecast_pair_uses_its_cross_hosts_offer_and_preserves_clocks_on_edits() {
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_millis(ms);
    for axis in [1, 2] {
        let kind = if axis == 1 { 1 } else { 3 };
        let outer = 4 - kind;
        let host = |v| block(&[px(axis, v), px(3 - axis, 12.)]);
        for (order, scale) in [([2, 3], 0.5), ([3, 2], 1.), ([2, 3], 2.)] {
            let band = Band { axis, order, scale };
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(
                &upload(&[
                    node(10, outer, host(600.), &[1]),
                    node(1, kind, block(&[vec![axis, 0], px(3 - axis, 12.)]), &order),
                    node(2, 4, owner(axis, 40., 1000., "linear", false), &[]),
                    node(3, 4, owner(axis, 200., 2000., "linear", true), &[]),
                ]),
                scale,
            )
            .unwrap()
            .install_at(&mut t, epoch);
            let first = band.check(&mut t, epoch, [40., 200.]);
            t.motion_endpoints().observe(epoch);
            let pin = first.rasterize().unwrap();
            for (ts, expected) in [
                (500, [175., 290.]),
                (600, [202., 296.]),
                (750, [202.75, 80.]),
                (850, [272.27, 123.45]),
                (1000, [343.9625, 156.0375]),
                (1250, [420., 80.]),
                (1500, [335., 165.]),
                (2000, [335., 165.]),
            ] {
                if ts == 600 {
                    p.apply(&set(10, outer, host(500.)), scale)
                        .unwrap()
                        .install_at(&mut t, at(ts));
                }
                if ts == 750 {
                    p.apply(&set(3, 4, owner(axis, 80., 500., "linear", true)), scale)
                        .unwrap()
                        .install_at(&mut t, at(ts));
                }
                band.check(&mut t, at(ts), expected);
                t.motion_endpoints().observe(at(ts));
                assert!(t.motion_active());
            }
            assert!(first.rasterize().unwrap() == pin); // An ancestor losing its definite cross offer must not partially publish.
            assert!(
                p.apply(
                    &set(10, outer, block(&[vec![axis, 1], px(3 - axis, 12.)])),
                    scale
                )
                .is_err()
            );
            band.check(&mut t, at(2250), [420., 80.]);
        }
    }
}

mod several;

#[test]
fn a_refused_sample_keeps_installed_ink_and_retries_with_the_correct_loop_history() {
    for axis in [1, 2] {
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        let (w, h) = xy(600., 12.);
        let picks = |r: &Raster| {
            (0..600)
                .step_by(5)
                .map(|pos| {
                    let (x, y) = xy(pos as f32 + 0.5, 2.);
                    r.hit_at(x, y)
                })
                .collect::<Vec<_>>()
        };
        for nested in [false, true] {
            for (end, fail, retry) in [(1000, 500, 750), (1000, 1000, 1100), (2000, 2000, 2100)] {
                let doc = if nested {
                    viewport::upward::doc(axis, [2, 3], end as f64, 2000., ["linear"; 2])
                } else {
                    mixed(axis, end as f64, "linear")
                };
                let start = Instant::now();
                let at = |ms| start + Duration::from_millis(ms);
                let mount = || {
                    let mut r = Raster::with_tree(Tree::for_session(0));
                    Publisher::new(0)
                        .apply(&doc, 1.)
                        .unwrap()
                        .install_at(&mut r.tree, start);
                    r
                };
                let show = |r: &mut Raster, ms| {
                    r.tree.sample_motion(at(ms));
                    r.draw(w, h, 1.).unwrap();
                    r.tree.motion_endpoints().observe(at(ms));
                    assert!(r.tree.motion_active());
                };
                for measured in [false, true] {
                    let mut r = mount();
                    let mut control = mount();
                    for ms in [0, if fail == 500 { 250 } else { 500 }] {
                        show(&mut r, ms);
                        show(&mut control, ms);
                    }
                    let before = r.pixels().to_vec();
                    let targets = picks(&r);
                    r.tree.sample_motion(at(fail));
                    if measured {
                        // Measure and seal the same opportunity independently.
                        // Neither stream has observed a terminal receipt yet:
                        // acknowledging one would release that peer's reservation.
                        control.tree.sample_motion(at(fail));
                        control.tree.refresh(w, h, 1.).unwrap();
                        let ready = control.tree.seal().unwrap().rasterize().unwrap();
                        let error = r
                            .prepare(w, h, 1.)
                            .unwrap()
                            .submit(|candidate, _| {
                                assert!(candidate == ready && candidate != before);
                                Err("refused loop sample".into())
                            })
                            .unwrap_err();
                        assert_eq!(error, "refused loop sample");
                        drop(r.tree.motion_endpoints());
                    } else {
                        assert!(r.tree.layout(w, h, f32::MAX).is_err());
                    }
                    assert!(r.pixels() == before);
                    assert_eq!(picks(&r), targets);
                    for ms in [retry, end + 250, end + 500] {
                        show(&mut r, ms);
                        show(&mut control, ms);
                        if !nested && fail == 1000 && ms == 1250 {
                            // A skipped solve leaves the old loop goal intact.
                            // A measured terminal without a receipt reprices
                            // 317 toward 320 over the remaining 900ms.
                            let b = bounds(&r, 3);
                            let expected = if measured { 317.5 } else { 320. };
                            assert_eq!(xy(b.width, b.height).0, expected);
                        }
                        for id in 1..=3 {
                            assert_eq!(
                                bounds(&r, id),
                                bounds(&control, id),
                                "axis={axis} nested={nested} fail={fail} measured={measured} ms={ms} id={id}"
                            );
                        }
                        assert!(r.pixels() == control.pixels());
                        assert_eq!(picks(&r), picks(&control));
                    }
                }
            }
        }
    }
}

#[test]
fn a_foreign_wrap_keeps_the_finite_charge_at_the_first_observed_crossing() {
    for axis in [1, 2] {
        let band = Band {
            axis,
            order: [2, 3],
            scale: 1.,
        };
        let wire = mixed(axis, 4000., "linear");
        for crossing in [2000, 2100] {
            let start = Instant::now();
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
            let show = |t: &mut Tree, ms, a, b| {
                let now = start + Duration::from_millis(ms);
                band.check(t, now, [a, b]);
                t.motion_endpoints().observe(now);
                assert!(t.motion_active());
            };
            show(&mut t, 0, 40., 200.);
            show(&mut t, 500, 73.75, 290.);
            show(&mut t, 1750, 76.09375, 477.5);
            // Preserve the finite sample from the old goal of 600 - 477.5.
            // The loop restarts at 200 on its own cycle, not at `crossing`.
            let source = 40. + (122.5 - 40.) * crossing as f32 / 4000.;
            let first_loop_goal = 600. - source;
            let loop_at = |ms| 200. + (first_loop_goal - 200.) * (ms - 2000) as f32 / 2000.;
            show(&mut t, crossing, source, loop_at(crossing));
            let finite = |ms, goal| {
                source + (goal - source) * (ms - crossing) as f32 / (4000 - crossing) as f32
            };
            let b = loop_at(2500);
            show(&mut t, 2500, finite(2500, 600. - b), b);
            let next_b = b + (600. - finite(2500, 400.) - b) / 3.;
            show(&mut t, 3000, finite(3000, 600. - next_b), next_b);
            show(&mut t, 4000, 400., 200.);
            let blue = block(&[
                vec![axis, 0],
                px(3 - axis, 12.),
                color([0, 0, 255]),
                vec![40, 1],
            ]);
            let end = start + Duration::from_millis(4000);
            p.apply(&set(3, 4, blue), 1.)
                .unwrap()
                .install_at(&mut t, end);
            band.check(&mut t, end, [300., 300.]);
            assert!(!t.motion_active());
        }
    }
}

#[test]
fn moving_both_forecast_owners_reprices_the_pair_without_restarting_either_clock() {
    // At 500ms the last targets were 310 and 380. At the move the two
    // previous intervals give 202 and 296, not a fresh 40 and 200.
    let a = |ms: f32, b: f32| 202. + (500. - b - 202.) * (ms - 600.) / 400.;
    let b750 = 296. + (500. - 202. - 296.) * 150. / 1400.;
    let b900 = b750 + (500. - a(750., 296.) - b750) * 150. / 1250.;
    let b1000 = b900 + (500. - a(900., b750) - b900) * 100. / 1100.;
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for (axis, kind) in [(1, 1), (2, 3)] {
        let lane = |n| block(&[px(axis, n), px(3 - axis, 12.)]);
        for order in [[2, 3], [3, 2]] {
            for scale in [0.5, 2.] {
                let band = Band { axis, order, scale };
                let run = |moved: bool| {
                    let mut p = Publisher::new(0);
                    let mut t = Tree::for_session(0);
                    let wire = upload(&[
                        node(1, kind, lane(600.), &order),
                        node(2, 4, owner(axis, 40., 1000., "linear", false), &[]),
                        node(3, 4, owner(axis, 200., 2000., "linear", true), &[]),
                    ]);
                    p.apply(&wire, scale).unwrap().install_at(&mut t, start);
                    let tags = order.map(|id| {
                        let k = t.elements.ids[&id];
                        Attachment(k, t.elements.slots[k].attachment)
                    });
                    band.check(&mut t, start, [40., 200.]);
                    t.motion_endpoints().observe(start);
                    let old = band.check(&mut t, at(500), [175., 290.]);
                    let pin = old.rasterize().unwrap();
                    t.motion_endpoints().observe(at(500));
                    let edit = if moved {
                        patch(
                            1,
                            10,
                            &[
                                node(10, kind, lane(600.), &[order[0], order[1], 11]),
                                node(11, 4, lane(100.), &[]),
                            ],
                        )
                    } else {
                        set(1, kind, lane(500.))
                    };
                    p.apply(&edit, scale).unwrap().install_at(&mut t, at(600));
                    let samples = [
                        (600, [202., 296.]),
                        (750, [a(750., b750), b750]),
                        (900, [a(900., b900), b900]),
                        (1000, [500. - b1000, b1000]),
                        (2000, [300., 200.]),
                    ]
                    .map(|(ms, charges)| {
                        let s = band.check(&mut t, at(ms), charges);
                        assert!(tags.iter().all(|&tag| s.hits.has_target(tag)));
                        if moved {
                            let f = t.layers.frames[t.elements.ids[&11]];
                            let x = if axis == 1 { f.x } else { f.y };
                            assert!((x / scale - charges[0] - charges[1]).abs() < 0.002);
                        }
                        s.size_frame.observe(at(ms));
                        t.motion_endpoints().observe(at(ms));
                        assert!(t.motion_active());
                        s.rasterize().unwrap()
                    });
                    assert!(old.rasterize().unwrap() == pin);
                    samples
                };
                assert!(run(true) == run(false));
            }
        }
    }
}

#[test]
fn a_moving_lane_and_a_turned_numeric_driver_preserve_the_finite_source_and_phase() {
    for axis in [1, 2] {
        for mode in 0..3 {
            for reverse in [false, true] {
                let scaled = mode == 1;
                let numeric = mode == 2;
                let host = if axis == 1 { 1 } else { 3 };
                let wh = if axis == 1 {
                    [800., 200.]
                } else {
                    [200., 800.]
                };
                let doc = |pose: Option<[f32; 4]>| {
                    let fields = |tag, n| px(tag, f64::from(n));
                    let mut a = vec![px(3 - axis, 20.), color([255, 0, 0]), vec![40, 1]];
                    let mut b = vec![color([0, 0, 255]), vec![40, 1]];
                    if scaled {
                        a.extend([number(78, 1.25), number(79, 15.)]);
                    }
                    if numeric {
                        b.push(number(79, 15.));
                    }
                    let mut top = vec![px(3 - axis, 200.)];
                    if let Some([room, red, blue, cross]) = pose {
                        top.push(fields(axis, room));
                        a.push(px(axis, f64::from(red) / if scaled { 1.25 } else { 1. }));
                        b.extend([fields(axis, blue), fields(3 - axis, cross)]);
                    } else {
                        top.push(px(axis, 600.));
                        if !numeric {
                            top.push(keyframes(
                                &[block(&[px(axis, 600.)]), block(&[px(axis, 800.)])],
                                2000.,
                                "linear",
                                &[1],
                            ));
                        }
                        let fill = vec![axis, 0];
                        a.extend([
                            fill.clone(),
                            keyframes(
                                &[block(&[px(axis, 40.)]), block(std::slice::from_ref(&fill))],
                                1000.,
                                "linear",
                                &[0],
                            ),
                        ]);
                        let mut first = vec![px(axis, 200.)];
                        let mut last = vec![fill.clone()];
                        if numeric {
                            first.push(px(3 - axis, 20.));
                            last.push(px(3 - axis, 60.));
                            if reverse {
                                first.reverse();
                            } else {
                                last.reverse();
                            }
                        }
                        b.extend([
                            fill,
                            px(3 - axis, 20.),
                            keyframes(&[block(&first), block(&last)], 2000., "linear", &[1]),
                        ]);
                    }
                    upload(&[
                        node(
                            1,
                            host,
                            block(&top),
                            if reverse { &[3, 2] } else { &[2, 3] },
                        ),
                        node(2, 4, block(&a), &[]),
                        node(3, 4, block(&b), &[]),
                    ])
                };
                let start = Instant::now();
                let mut t = Tree::for_session(0);
                let mut p = Publisher::new(0);
                p.apply(&doc(None), 1.).unwrap().install_at(&mut t, start);
                let (sin, cos) = 15f32.to_radians().sin_cos();
                let source = if scaled { 50f32 } else { 40. };
                let tween = |a: f32, b: f32, u: f64| {
                    (f64::from(a) + (f64::from(b) - f64::from(a)) * u) as f32
                };
                let mut red_goal = 400.;
                let mut blue_from = 200.;
                let mut blue_goal = 600.
                    - if scaled {
                        source * cos + 25. * sin
                    } else {
                        source
                    };
                let mut anchor = 0.;
                for ms in [0, 250, 500, 750, 1000, 1250] {
                    let at = start + Duration::from_millis(ms);
                    let u = ms as f64 / 2000.;
                    let room = if numeric { 600. } else { tween(600., 800., u) };
                    let cross = if numeric { tween(20., 60., u) } else { 20. };
                    let blue = tween(blue_from, blue_goal, (u - anchor) / (1. - anchor));
                    if !numeric && ms != 0 {
                        let prior = tween(source, red_goal, (2. * u).min(1.));
                        let goal = room
                            - if scaled {
                                prior * cos + 25. * sin
                            } else {
                                prior
                            };
                        if goal != blue_goal {
                            blue_goal = goal;
                            blue_from = blue;
                            anchor = u;
                        }
                    }
                    red_goal = room
                        - if numeric {
                            blue * cos + cross * sin
                        } else {
                            blue
                        };
                    let red = tween(source, red_goal, (2. * u).min(1.));
                    let plain = doc(Some([room, red, blue, cross]));
                    disjoint::ordinary_pose(&mut t, at, plain, wh);
                    if ms != 1000 {
                        t.motion_endpoints().observe(at);
                    }
                    assert!(t.motion_active());
                    assert_eq!(
                        t.elements.attrs.motion.ticking(t.elements.ids[&2]),
                        ms <= 1000
                    );
                }
            }
        }
    }
}
