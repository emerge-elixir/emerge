use super::*;
use crate::tree::tests::weighted::weight;

fn host(main: u8, cross: Bytes) -> Bytes {
    block(&[px(main, if main == 1 { 80. } else { 48. }), cross])
}
fn panel(main: u8, size: f64, fields: &[Bytes]) -> Bytes {
    filled_panel(main, size, vec![3 - main, 0], fields)
}
fn filled_panel(main: u8, size: f64, fill: Bytes, fields: &[Bytes]) -> Bytes {
    block(
        &[
            &[px(main, size), fill, color([255, 0, 0]), vec![40, 1]][..],
            fields,
        ]
        .concat(),
    )
}
fn peer(id: u64, c: [u8; 3]) -> Bytes {
    node(
        id,
        4,
        block(&[vec![1, 0], vec![2, 0], color(c), vec![40, 1]]),
        &[],
    )
}
fn lane(main: u8, size: Bytes, attrs: Bytes) -> Bytes {
    upload(&[
        node(1, if main == 1 { 1 } else { 3 }, size, &[5, 2, 3]),
        peer(5, [0, 180, 0]),
        node(2, 4, attrs, &[4]),
        node(
            4,
            4,
            block(&[px(1, 6.), px(2, 4.), color([255, 255, 0]), vec![40, 1]]),
            &[],
        ),
        peer(3, [0, 0, 255]),
    ])
}
fn ordinary(wire: &[u8]) -> paint::Scene {
    let mut t = Tree::default();
    t.upload(wire).unwrap();
    draw(&mut t, Instant::now())
}

fn prose(width: f64, fields: &[Bytes]) -> Bytes {
    upload(&[
        node(1, 3, host(2, px(1, width)), &[5, 2, 3]),
        peer(5, [0, 180, 0]),
        node(
            2,
            7,
            block(&[&[vec![1, 0], color([255, 0, 0]), vec![40, 1]][..], fields].concat()),
            &[4],
        ),
        node(4, 5, text("Hi Hi Hi Hi"), &[]),
        peer(3, [0, 0, 255]),
    ])
}

#[test]
fn a_filled_paragraph_wraps_at_the_current_column_width_before_projecting_its_height() {
    let at = Instant::now();
    let key = |u: f64| {
        [
            number(79, -180. * u),
            number(16, 6. + 2. * u),
            [vec![3, 0], (2. * u).to_be_bytes().to_vec()].concat(),
        ]
    };
    for headroom in [0, 80] {
        let policy = exit(keyframes(
            &[block(&key(0.75)), block(&key(1.))],
            100.,
            "linear",
            &[0],
        ));
        let start = prose(36., &[number(16, 6.), policy]);
        let mut t = Tree::for_session(headroom);
        let mut p = Publisher::new(headroom);
        let initial = ordinary(&start);
        p.apply(&start, 1.).unwrap().install_at(&mut t, at);
        let shown = draw(&mut t, at);
        same(&shown, &initial.rasterize().unwrap());
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        same(&draw(&mut t, at), &shown.rasterize().unwrap());
        t.motion_endpoints().observe(at);
        for (ms, width) in [(25, 36.), (25, 24.), (50, 24.), (75, 24.), (100, 30.)] {
            let now = at + Duration::from_millis(ms);
            p.apply(&set(1, 3, host(2, px(1, width))), 1.)
                .unwrap()
                .install_at(&mut t, now);
            let sample = draw(&mut t, now);
            let expected = ordinary(&prose(width, &key(ms as f64 / 100.)));
            same(&sample, &expected.rasterize().unwrap());
            for y in 0..48 {
                let hit = |s: &paint::Scene| {
                    s.hits
                        .target_at(s.viewport, 2., y as f32 + 0.25)
                        .map(|r| r.1)
                };
                assert_eq!(hit(&sample), hit(&expected).filter(|id| *id != 2));
            }
        }
        same(&shown, &initial.rasterize().unwrap());
    }
}

#[test]
fn an_upright_start_tracks_inherited_cross_offers_through_sparse_edits_and_rebases() {
    let at = Instant::now();
    let lane_attrs = || {
        block(&[
            weight(1, 2.),
            weight(2, 0.5),
            [vec![3, 0], 2f64.to_be_bytes().to_vec()].concat(),
        ])
    };
    for main in [1, 2] {
        let scene = |cross, field| {
            upload(&[
                node(1, 4, host(main, cross), &[2]),
                node(2, if main == 1 { 1 } else { 3 }, lane_attrs(), &[3, 4]),
                node(3, 4, panel(main, 14., &[field]), &[]),
                node(
                    4,
                    4,
                    block(&[vec![1, 0], vec![2, 0], vec![40, 1], color([0, 0, 200])]),
                    &[],
                ),
            ])
        };
        let start = scene(px(3 - main, 30.), turn(360.));
        let mut t = Tree::for_session(80);
        let mut p = Publisher::new(80);
        let mut d = Tree::default();
        d.upload(&start).unwrap();
        p.apply(&start, 1.).unwrap().install_at(&mut t, at);
        let shown = draw(&mut t, at);
        let unbounded = set(1, 4, host(main, vec![3 - main, 1]));
        d.patch(&unbounded).unwrap();
        assert_eq!(d.encode(), scene(vec![3 - main, 1], turn(360.)));
        p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        same(&draw(&mut t, at), &shown.rasterize().unwrap());
        t.motion_endpoints().observe(at);
        p.apply(&unbounded, 1.).unwrap().install_at(&mut t, at);
        same(&draw(&mut t, at), &draw(&mut d, at).rasterize().unwrap());
        // Even an equal parent patch republishes the branch. Its frozen
        // visual and exit policy differ; do not lose the same-tick turn.
        for (ms, cross, scale) in [
            (25, 30., 1.),
            (25, 36., 1.),
            (25, 36., 1.25),
            (50, 22., 1.),
            (75, 28., 1.),
            (100, 30., 1.),
        ] {
            let now = at + Duration::from_millis(ms);
            let size = px(3 - main, cross);
            p.apply(&set(1, 4, host(main, size.clone())), scale)
                .unwrap()
                .install_at(&mut t, now);
            t.sample_motion(now);
            t.refresh(80., 48., scale).unwrap();
            let sample = t.seal().unwrap();
            let mut reference = Tree::default();
            reference
                .upload_scaled(&scene(size, number(79, 3.6 * ms as f64)), scale)
                .unwrap();
            reference.refresh(80., 48., scale).unwrap();
            let expected = reference.seal().unwrap();
            same(&sample, &expected.rasterize().unwrap());
            let at_edge = ((cross - 2.) * f64::from(scale)) as f32;
            if ms == 25 || ms == 75 {
                let hit = |v| {
                    if main == 1 {
                        sample.hits.target_at(sample.viewport, v, 3.)
                    } else {
                        sample.hits.target_at(sample.viewport, 3., v)
                    }
                };
                assert!(hit(at_edge - 0.25).is_none());
                assert_eq!(hit(at_edge + 0.25).unwrap().1, 4);
            }
        }
        same(&shown, &ordinary(&start).rasterize().unwrap());
    }
}

#[test]
fn the_installed_fill_axis_uses_the_current_parent_not_the_newer_child_policy() {
    let at = Instant::now();
    let remove = patch(2, 0, &[]);
    for main in [1, 2] {
        for divided in [true, false] {
            let shape = if main == 1 { 1 } else { 3 };
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            let fixed = host(main, px(3 - main, 30.));
            let size = if divided {
                fixed.clone()
            } else {
                host(main, vec![3 - main, 1])
            };
            let installed = panel(if divided { 3 - main } else { main }, 14., &[fade()]);
            p.apply(&lane(main, size, installed), 1.)
                .unwrap()
                .install_at(&mut t, at);
            let shown = draw(&mut t, at);
            p.apply(&set(1, shape, fixed), 1.)
                .unwrap()
                .install_at(&mut t, at);
            p.apply(&set(2, 4, panel(main, 14., &[turn(90.)])), 1.)
                .unwrap()
                .install_at(&mut t, at);
            p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            let reference = |angle| {
                ordinary(&lane(
                    main,
                    host(main, px(3 - main, 30.)),
                    panel(
                        if divided { 3 - main } else { main },
                        14.,
                        &[number(79, angle)],
                    ),
                ))
            };
            same(&draw(&mut t, at), &reference(0.).rasterize().unwrap());
            t.motion_endpoints().observe(at);
            for (ms, angle) in [(50, 45.), (100, 90.)] {
                same(
                    &draw(&mut t, at + Duration::from_millis(ms)),
                    &reference(angle).rasterize().unwrap(),
                );
            }
        }
    }
}

#[test]
fn an_equal_parent_patch_cannot_hide_a_concurrent_fixed_box_exit_sample() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&doc(&[turn(90.)]), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    for (ms, angle) in [(50, 45.), (100, 90.)] {
        let now = at + Duration::from_millis(ms);
        p.apply(&set(1, 1, host(1, px(2, 48.))), 1.)
            .unwrap()
            .install_at(&mut t, now);
        same(&draw(&mut t, now), &reference(&[number(79, angle)]));
    }
}

#[test]
fn a_weighted_cross_fill_keeps_its_installed_weight_and_cannot_be_keyed() {
    let at = Instant::now();
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    let mut d = Tree::default();
    let scene = |a| lane(1, host(1, px(2, 40.)), a);
    let attrs = |w, extra| filled_panel(1, 20., weight(2, w), &[extra]);
    let start = scene(attrs(0.5, fade()));
    d.upload(&start).unwrap();
    p.apply(&start, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let card = t.elements.live(2).unwrap();
    let key = |n| block(&[number(79, 90.), weight(2, n)]);
    let keyed = exit(keyframes(&[key(1.), key(2.)], 100., "linear", &[0]));
    for (a, reason) in [
        (attrs(0., turn(90.)), "weight"),
        (attrs(f64::INFINITY, turn(90.)), "weight"),
        (attrs(2., keyed), "bounded pixel"),
        (
            filled_panel(2, 10., weight(1, 2.), &[super::content::shrink()]),
            "pixel axis",
        ),
    ] {
        let bad = set(2, 4, a);
        assert!(p.apply(&bad, 1.).err().unwrap().contains(reason));
        assert!(d.patch(&bad).unwrap_err().contains(reason));
        assert_eq!(d.encode(), start);
    }
    let changed = set(2, 4, attrs(100., turn(90.)));
    d.patch(&changed).unwrap();
    p.apply(&changed, 1.).unwrap().install_at(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    let half = draw(&mut t, at + Duration::from_millis(50));
    assert_eq!(t.elements.attrs[card].sizing.height, Length::Weighted(0.5));
    same(
        &half,
        &ordinary(&scene(panel(1, 20., &[number(79, 45.)])))
            .rasterize()
            .unwrap(),
    );
}

#[test]
fn a_size_only_exit_preserves_the_installed_cross_fill_and_quarter_turn() {
    let at = Instant::now();
    let scene = |w, extra| {
        lane(
            1,
            host(1, px(2, 30.)),
            panel(1, w, &[number(79, 90.), extra]),
        )
    };
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    let start = scene(20., fade());
    p.apply(&start, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let key = |w| block(&[px(1, w)]);
    let resize = exit(keyframes(&[key(5.), key(10.)], 100., "linear", &[0]));
    p.apply(&set(2, 4, block(&[px(1, 5.), px(2, 6.), resize])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    for (ms, w) in [(50, 15.), (100, 10.)] {
        let s = draw(&mut t, at + Duration::from_millis(ms));
        same(&s, &ordinary(&scene(w, fade())).rasterize().unwrap());
        assert_eq!(s.hits.target_at(s.viewport, 55.25, 2.).unwrap().1, 3);
    }
}

#[test]
fn a_cross_fill_uses_the_parent_offer_once_before_rotation_and_splitting_main_space() {
    let at = Instant::now();
    for headroom in [0, 80] {
        for (main, cross, weight_value) in [
            (1, 40., None),
            (2, 24., None),
            (1, 40., Some(2.)),
            (2, 24., Some(0.5)),
        ] {
            let scene = |a| lane(main, host(main, px(3 - main, cross)), a);
            let key = |u: f64| {
                [
                    number(79, 90. * u),
                    px(main, 20. - 8. * u),
                    number(78, 1. + u),
                ]
            };
            let policy = exit(keyframes(
                &[block(&key(0.75)), block(&key(1.))],
                100.,
                "linear",
                &[0],
            ));
            let fill = weight_value.map_or_else(|| vec![3 - main, 0], |w| weight(3 - main, w));
            let start = scene(filled_panel(main, 20., fill, &[policy]));
            let initial = ordinary(&scene(panel(main, 20., &[])));
            let mut detached = Tree::default();
            detached.upload(&start).unwrap();
            assert_eq!(detached.encode(), start);
            same(&draw(&mut detached, at), &initial.rasterize().unwrap());
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            p.apply(&start, 1.).unwrap().install_at(&mut t, at);
            let shown = draw(&mut t, at);
            let card = t.elements.live(2).unwrap();
            same(&shown, &initial.rasterize().unwrap());
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            same(&draw(&mut t, at), &shown.rasterize().unwrap());
            t.motion_endpoints().observe(at);
            let frames = [25, 50, 75, 100].map(|ms| {
                let sample = draw(&mut t, at + Duration::from_millis(ms));
                assert_eq!(
                    t.elements.attrs[card].sizing.axis(usize::from(2 - main)),
                    weight_value.map_or(Length::Fill, Length::Weighted)
                );
                sample
            });
            for (i, s) in frames.iter().enumerate() {
                let u = (i + 1) as f64 / 4.;
                let size = 20. - 8. * u;
                let expected = ordinary(&scene(panel(
                    main,
                    size,
                    &[number(79, 90. * u), number(78, 1. + u)],
                )));
                same(s, &expected.rasterize().unwrap());
                let room = if main == 1 { 80. } else { 48. };
                let (sin, cos) = (90. * u).to_radians().sin_cos();
                let occupied = size * (1. + u) * cos + cross * sin;
                let lead = ((room - occupied) * 0.5) as f32;
                let hit = |v| {
                    if main == 1 {
                        s.hits.target_at(s.viewport, v, 2.)
                    } else {
                        s.hits.target_at(s.viewport, 2., v)
                    }
                };
                assert_eq!(hit(lead - 0.25).unwrap().1, 5);
                assert!(hit(lead + 0.25).is_none());
                assert_eq!(hit(room as f32 - lead + 0.25).unwrap().1, 3);
            }
            same(&shown, &initial.rasterize().unwrap());
        }
    }
}
