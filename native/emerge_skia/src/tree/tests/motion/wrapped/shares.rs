use super::*;
use crate::tree::tests::{bounded::bound, weighted::weight};

// A and B have different goal weights. C is *not* on either clock: its
// ordinary fill has the minimum of its child (or a static cap).
fn weighted(widths: [Bytes; 2], animate: bool, passive: Bytes, child: f64) -> Bytes {
    let [a, b] = widths;
    let run = |x, w, ms| {
        animate.then(|| {
            keyframes(
                &[block(&[px(1, x)]), block(&[weight(1, w)])],
                ms,
                "linear",
                &[0],
            )
        })
    };
    upload(&[
        node(1, 2, block(&[vec![1, 0], px(2, 50.)]), &[2, 3, 4]),
        node(2, 4, cell(a, [255, 0, 0], run(8., 3., 1000.)), &[]),
        node(3, 4, cell(passive, [0, 255, 0], None), &[5]),
        node(5, 4, block(&[px(1, child), px(2, 3.)]), &[]),
        node(4, 4, cell(b, [0, 0, 255], run(4., 1., 2000.)), &[]),
    ])
}
#[test]
fn weighted_goals_pay_the_measured_minimum_and_static_cap_before_dividing() {
    for scale in [1., 1.5] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let epoch = Instant::now();
        let at = |ms| epoch + Duration::from_millis(ms);
        let fill = || vec![1, 0];
        let goals = || [weight(1, 3.), weight(1, 1.)];
        p.apply(&weighted([fill(), fill()], true, fill(), 36.), scale)
            .unwrap()
            .install_at(&mut t, epoch);
        let pose = |t: &mut Tree, ms, a, b, passive, child| {
            compare(
                t,
                at(ms),
                scale,
                weighted([px(1, a), px(1, b)], false, passive, child),
            )
        };
        pose(&mut t, 0, 8., 4., fill(), 36.);
        t.motion_endpoints().observe(epoch);
        // 64 pixels left after C's ordinary minimum, 48/16 at the goal.
        pose(&mut t, 500, 28., 7., fill(), 36.);
        p.apply(&set(5, 4, block(&[px(1, 48.), px(2, 3.)])), scale)
            .unwrap()
            .install_at(&mut t, at(500));
        pose(&mut t, 500, 28., 7., fill(), 48.);
        pose(&mut t, 1000, 39., 9., fill(), 48.);
        t.motion_endpoints().observe(at(1000));
        // Cap C at 12: A and B now finish at 66/22. A holds only to 2s.
        let cap = || bound(1, 4, 12., None, false);
        p.apply(&set(3, 4, cell(cap(), [0, 255, 0], None)), scale)
            .unwrap()
            .install_at(&mut t, at(1000));
        pose(&mut t, 1000, 39., 9., cap(), 48.);
        pose(&mut t, 1500, 52.5, 15.5, cap(), 48.);
        compare(
            &mut t,
            at(2000),
            scale,
            weighted(goals(), false, cap(), 48.),
        );
        t.motion_endpoints().observe(at(2000));
        assert!(!t.motion_active());
    }
}

#[test]
fn a_loop_reoffers_its_remaining_easing_and_skips_whole_wraps() {
    let doc = |w, animate: bool, charge| {
        upload(&[
            node(1, 2, block(&[px(1, 100.)]), &[2, 3]),
            node(
                2,
                4,
                cell(
                    w,
                    [255, 0, 0],
                    animate.then(|| {
                        keyframes(
                            &[block(&[px(1, 8.)]), block(&[vec![1, 0]])],
                            1000.,
                            "ease_in",
                            &[1],
                        )
                    }),
                ),
                &[],
            ),
            node(3, 4, cell(px(1, charge), [0, 255, 0], None), &[]),
        ])
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_millis(ms);
    p.apply(&doc(vec![1, 0], true, 28.), 1.)
        .unwrap()
        .install_at(&mut t, epoch);
    let pose = |t: &mut Tree, ms, n, charge| compare(t, at(ms), 1., doc(px(1, n), false, charge));
    pose(&mut t, 0, 8., 28.);
    t.motion_endpoints().observe(epoch);
    pose(&mut t, 500, 16., 28.);
    p.apply(&set(3, 4, cell(px(1, 44.), [0, 255, 0], None)), 1.)
        .unwrap()
        .install_at(&mut t, at(500));
    pose(&mut t, 500, 16., 44.);
    pose(
        &mut t,
        750,
        16. + 40. * (0.75f64.powi(3) - 0.125) / 0.875,
        44.,
    );
    shapes::FillShares::take_endpoint_groups();
    pose(&mut t, 9500, 14., 44.);
    assert_eq!(shapes::FillShares::take_endpoint_groups(), 0);
    assert!(t.motion_active());
}

#[test]
fn a_single_destination_line_uses_the_linear_forecast_not_the_displayed_partition() {
    let doc = |kind, widths: Option<[f32; 3]>| {
        upload(
            &std::iter::once(node(1, kind, block(&[px(1, 100.), px(2, 50.)]), &[2, 3, 4]))
                .chain(
                    [(80., 700., false), (30., 1100., false), (36., 500., true)]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (start, ms, loops))| {
                            node(
                                2 + i as u64,
                                4,
                                cell(
                                    widths.map_or(vec![1, 0], |w| px(1, w[i].into())),
                                    [[255, 0, 0], [0, 255, 0], [0, 0, 255]][i],
                                    widths.is_none().then(|| {
                                        keyframes(
                                            &[block(&[px(1, start)]), block(&[vec![1, 0]])],
                                            ms,
                                            "linear",
                                            &[u8::from(loops)],
                                        )
                                    }),
                                ),
                                &[],
                            )
                        }),
                )
                .collect::<Vec<_>>(),
        )
    };
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_millis(ms);
    let start = |kind| {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&doc(kind, None), 1.)
            .unwrap()
            .install_at(&mut t, epoch);
        (p, t)
    };
    let (_, mut linear) = start(1);
    let (_, mut wrap) = start(2);
    for ms in [0, 250, 450, 700, 1100, 1500, 9750] {
        linear.sample_motion(at(ms));
        linear.refresh(100., 50., 1.).unwrap();
        linear.seal().unwrap();
        let widths = [2, 3, 4].map(|id| linear.layers.frames[linear.elements.ids[&id]].width);
        compare(&mut wrap, at(ms), 1., doc(2, Some(widths)));
        if ms == 0 {
            assert!(wrap.layers.frames[wrap.elements.ids[&3]].y > 0.);
        }
        wrap.motion_endpoints().observe(at(ms));
        linear.motion_endpoints().observe(at(ms));
    }
}

#[test]
fn mixed_forecasts_split_and_rejoin_only_on_the_destination_line() {
    // A, divider, loop, B. The divider has no clock. Ordinary pixel layout
    // is the oracle for placement.
    let doc = |charge, widths: Option<[Bytes; 3]>| {
        let owner = |i: usize, x, weight_: f64, ms, loops: bool, rgb| {
            let dest = if loops {
                vec![1, 0]
            } else {
                weight(1, weight_)
            };
            cell(
                widths.as_ref().map_or_else(|| vec![1, 0], |w| w[i].clone()),
                rgb,
                widths.is_none().then(|| {
                    keyframes(
                        &[block(&[px(1, x)]), block(&[dest])],
                        ms,
                        "linear",
                        &[u8::from(loops)],
                    )
                }),
            )
        };
        upload(&[
            node(
                1,
                2,
                block(&[px(1, 100.), px(2, 50.), number(4, 2.)]),
                &[2, 3, 4, 5],
            ),
            node(2, 4, owner(0, 10., 3., 1000., false, [255, 0, 0]), &[]),
            node(3, 4, cell(px(1, charge), [0, 255, 0], None), &[]),
            node(4, 4, owner(1, 8., 1., 2000., true, [0, 0, 255]), &[]),
            node(5, 4, owner(2, 6., 1., 2000., false, [255, 255, 0]), &[]),
        ])
    };
    for scale in [1., 1.5] {
        let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
        let epoch = Instant::now();
        let at = |ms| epoch + Duration::from_millis(ms);
        p.apply(&doc(20., None), scale)
            .unwrap()
            .install_at(&mut t, epoch);
        let pose = |t: &mut Tree, ms, charge, widths: [f64; 3]| {
            compare(
                t,
                at(ms),
                scale,
                doc(charge, Some(widths.map(|x| px(1, x)))),
            )
        };
        let edit = |p: &mut Publisher, t: &mut Tree, ms, charge| {
            p.apply(&set(3, 4, cell(px(1, charge), [0, 255, 0], None)), scale)
                .unwrap()
                .install_at(t, at(ms))
        };
        let pin = pose(&mut t, 0, 20., [10., 8., 6.]);
        let saved = pin.rasterize().unwrap();
        t.motion_endpoints().observe(epoch);
        let second_loop = keyframes(
            &[block(&[px(1, 12.)]), block(&[vec![1, 0]])],
            700.,
            "linear",
            &[1],
        );
        assert!(
            p.apply(
                &set(3, 4, cell(vec![1, 0], [0, 255, 0], Some(second_loop))),
                scale
            )
            .is_err()
        );
        assert!(t.encode() == doc(20., None));
        // 74px after gaps and divider. L aimed for 58, while A/B aimed for
        // 3/4 and 1/4 of 66. A full-width divider now separates A from L/B.
        edit(&mut p, &mut t, 500, 100.);
        drop(pose(&mut t, 500, 100., [29.75, 20.5, 8.625]));
        drop(pose(&mut t, 1250, 100., [100., 54.9375, 25.84375]));
        t.motion_endpoints().observe(at(1250));
        assert!(t.motion_active());
        // Rejoining cannot jump A to its new target: B has 750ms left.
        edit(&mut p, &mut t, 1250, 20.);
        drop(pose(&mut t, 1250, 20., [100., 54.9375, 25.84375]));
        drop(pose(
            &mut t,
            1625,
            20.,
            [58.044921875, 52.546875, 15.603515625],
        ));
        let released = |t: &mut Tree, ms, x| {
            compare(
                t,
                at(ms),
                scale,
                doc(20., Some([weight(1, 3.), px(1, x), weight(1, 1.)])),
            )
        };
        drop(released(&mut t, 2000, 8.));
        t.motion_endpoints().observe(at(2000));
        assert!(t.motion_active());
        drop(released(&mut t, 21000, 11.4));
        assert!(pin.rasterize().unwrap() == saved);
    }
}

#[test]
fn frozen_foreign_charges_change_both_goal_breaks_without_an_edit() {
    // [32, F, L, 46] at gap 2. At zero, freezing F=70 puts L with F;
    // freezing L=8 fits *all four*. A single displayed partition cannot answer both.
    let mut warm = None;
    for tail in [0, 96] {
        let doc = |widths: Option<[f64; 2]>| {
            let extras =
                (6..6 + tail).map(|id| node(id, 4, cell(px(1, 100.), [0, 255, 255], None), &[]));
            let extra_ids: Vec<_> = (6..6 + tail).collect();
            let order: Vec<_> = extra_ids
                .iter()
                .copied()
                .take(tail as usize / 2)
                .chain([2, 3, 4, 5])
                .chain(extra_ids.iter().copied().skip(tail as usize / 2))
                .collect();
            let clock = |i, x, ms, loops, color| {
                cell(
                    widths.map_or(vec![1, 0], |w| px(1, w[i])),
                    color,
                    widths.is_none().then(|| {
                        keyframes(
                            &[block(&[px(1, x)]), block(&[vec![1, 0]])],
                            ms,
                            "linear",
                            &[u8::from(loops)],
                        )
                    }),
                )
            };
            upload(
                &[
                    node(
                        1,
                        2,
                        block(&[px(1, 100.), px(2, 50.), number(4, 2.)]),
                        &order,
                    ),
                    node(2, 4, cell(px(1, 32.), [0, 255, 0], None), &[]),
                    node(3, 4, clock(0, 70., 2000., false, [255, 0, 0]), &[]),
                    node(4, 4, clock(1, 8., 1000., true, [0, 0, 255]), &[]),
                    node(5, 4, cell(px(1, 46.), [255, 255, 0], None), &[]),
                ]
                .into_iter()
                .chain(extras)
                .collect::<Vec<_>>(),
            )
        };
        let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
        let epoch = Instant::now();
        let at = |ms| epoch + Duration::from_millis(ms);
        p.apply(&doc(None), 1.).unwrap().install_at(&mut t, epoch);
        compare(&mut t, epoch, 1., doc(Some([70., 8.])));
        t.motion_endpoints().observe(epoch);
        shapes::FillShares::take_wrap_edges();
        // F's old goal was 8, L's 28. At .5s the frozen charges are 54.5
        // and 18. Now L's line pays the 32px chip and F's drops the 46px chip:
        // their goals are 9.5 and 46. The line transition preserves F's pose.
        compare(&mut t, at(500), 1., doc(Some([54.5, 18.])));
        compare(&mut t, at(750), 1., doc(Some([54.5 - 8.5 / 6., 13.75])));
        let reads = shapes::FillShares::take_wrap_edges();
        assert!(reads > 0);
        if let Some(expected) = warm {
            assert_eq!(reads, expected + 1, "one greedy lookahead into the suffix");
        } else {
            warm = Some(reads);
        }
    }
}
