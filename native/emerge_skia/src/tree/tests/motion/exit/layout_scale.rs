use super::*;

fn scale_exit(values: &[f64]) -> Bytes {
    exit(scalar_spec(78, values, 100., "linear", &[0]))
}
fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(160., 96., 1.).unwrap();
    t.seal().unwrap()
}
fn reference(wire: &[u8]) -> Bytes {
    let mut t = Tree::default();
    t.upload(wire).unwrap();
    draw(&mut t, Instant::now()).rasterize().unwrap()
}
fn same(s: &paint::Scene, pixels: &[u8]) {
    let actual = s.rasterize().unwrap();
    assert_eq!(actual.len(), pixels.len());
    if let Some((i, (a, b))) = actual
        .chunks_exact(4)
        .zip(pixels.chunks_exact(4))
        .enumerate()
        .find(|(_, (a, b))| a != b)
    {
        panic!("at ({},{}): {a:?} != {b:?}", i % 160, i / 160);
    }
}
fn group(parent: &[Bytes], fields: &[Bytes]) -> Bytes {
    upload(&[
        node(
            1,
            1,
            block(&[&[px(1, 160.), px(2, 96.)][..], parent].concat()),
            &[2, 3],
        ),
        node(
            2,
            3,
            block(&[&[px(1, 64.), number(4, 2.), vec![40, 1]][..], fields].concat()),
            &[4, 6],
        ),
        node(4, 7, block(&[vec![1, 0]]), &[5]),
        node(5, 5, text("Hi there"), &[]),
        node(
            6,
            5,
            block(&[number(16, 10.), text("Local")[2..].to_vec()]),
            &[],
        ),
        node(
            3,
            4,
            block(&[vec![1, 0], px(2, 96.), color([0, 0, 200]), vec![40, 1]]),
            &[],
        ),
    ])
}

#[test]
fn interrupted_scale_starts_at_the_installed_factor_not_a_discarded_tick_or_unshown_base() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    let run = scalar_spec(78, &[1., 2.], 100., "linear", &[0]);
    let parent = [number(16, 12.), number(49, 1.), number(50, -2.)];
    p.apply(&group(&parent, &[run, fade()]), 1.)
        .unwrap()
        .install_at(&mut t, at);
    present_initial(&mut t, at, 160., 96., 1.);
    let shown = draw(&mut t, ms(50));
    let expected = |scale| reference(&group(&parent, &[number(78, scale)]));
    same(&shown, &expected(1.5));
    same(&draw(&mut t, ms(75)), &expected(1.75));
    p.apply(
        &set(2, 3, block(&[number(78, 0.25), scale_exit(&[2., 0.5])])),
        1.,
    )
    .unwrap()
    .install_at(&mut t, ms(80));
    p.apply(
        &set(1, 1, block(&[px(1, 160.), px(2, 96.), number(16, 22.)])),
        1.,
    )
    .unwrap()
    .install_at(&mut t, ms(85));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(90));
    let first = draw(&mut t, ms(90));
    t.motion_endpoints().observe(ms(100));
    let half = draw(&mut t, ms(150));
    let last = draw(&mut t, ms(200));
    same(&last, &expected(0.5));
    same(&half, &expected(1.));
    same(&first, &expected(1.5));
    same(&shown, &expected(1.5));
}

#[test]
fn scaling_with_a_gap_ramp_and_width_uses_one_clock_and_an_enclosing_cut_freezes_it() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let scene = |fields: &[Bytes]| {
        upload(&[
            node(
                1,
                4,
                block(&[number(16, 12.), number(49, 1.), number(50, 2.)]),
                &[2],
            ),
            node(2, 4, block(&[fade()]), &[3]),
            node(3, 4, block(fields), &[4]),
            node(4, 5, text("a b c"), &[]),
        ])
    };
    let row = |u: f64| {
        let v = (200. * u) as u8;
        [
            number(78, 1. + u),
            px(1, 64. - 16. * u),
            number(50, 2. - 4. * u),
            gradients::gradient(&[[v, 20, 20, 255], [20, 20, 200 - v, 255]], 90.),
        ]
    };
    let mut nominal = row(1.);
    nominal.reverse();
    let policy = exit(keyframes(
        &[block(&nominal), block(&row(1.))],
        100.,
        "linear",
        &[0],
    ));
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&scene(&[px(1, 64.), row(0.)[3].clone(), policy]), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    let half = draw(&mut t, ms(50));
    let pixels = reference(&scene(&row(0.5)));
    same(&half, &pixels);
    same(&draw(&mut t, ms(100)), &reference(&scene(&row(1.))));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(105));
    same(&draw(&mut t, ms(105)), &pixels);
    same(&half, &pixels);
}

#[test]
fn layout_scale_validates_all_rows_and_transform_ownership_in_both_ingresses() {
    let at = Instant::now();
    let mut d = Tree::default();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = strip(bar(&[number(34, 1.), fade()]));
    d.upload(&start).unwrap();
    p.apply(&start, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let policy = scale_exit(&[1., 2.]);
    for (fields, reason) in [
        (vec![number(34, 1.), policy.clone()], "conflicting"),
        (
            vec![
                scalar_spec(34, &[1., 2.], 100., "linear", &[0]),
                policy.clone(),
            ],
            "conflicting",
        ),
        (vec![number(78, 65537.), policy.clone()], "source"),
        (vec![scale_exit(&[1., 0.])], "supported range"),
        (vec![scale_exit(&[1., 1. / 65537.])], "supported range"),
        (vec![scale_exit(&[1., f64::NAN])], "finite"),
    ] {
        let bad = set_bar(bar(&fields));
        assert!(p.apply(&bad, 1.).err().unwrap().contains(reason));
        assert!(d.patch(&bad).unwrap_err().contains(reason));
        assert_eq!(d.encode(), start);
    }
    let mut values = [1.; 33];
    values[32] = 65537.;
    let bad = set_bar(bar(&[scale_exit(&values)]));
    assert!(p.apply(&bad, 1.).err().unwrap().contains("supported range"));
    assert!(d.patch(&bad).unwrap_err().contains("supported range"));
    values[0] = 1. / 65536.;
    values[32] = 65536.;
    let good = set_bar(bar(&[scale_exit(&values)]));
    d.patch(&good).unwrap();
    p.apply(&good, 1.).unwrap().install_at(&mut t, at);
    let remove = patch(2, 0, &[]);
    assert!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap()
            .contains("installed paint scale")
    );
    let newer = draw(&mut t, at);
    p.apply_with_frame(&remove, 1., None, newer.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
}

#[test]
fn inherited_size_and_gaps_are_independent_of_the_nested_scale_floor() {
    let at = Instant::now();
    let small = 1. / 65536.;
    let doc = |fields: &[Bytes]| {
        upload(&[
            node(
                1,
                4,
                block(&[
                    number(78, small),
                    number(16, 12. / small),
                    number(49, -1. / small),
                    number(50, 2. / small),
                ]),
                &[2],
            ),
            node(2, 4, block(fields), &[3]),
            node(3, 5, text("a b c"), &[]),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&doc(&[scale_exit(&[1., small])]), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let expected = reference(&doc(&[number(78, small)]));
    same(&shown, &expected);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &expected);
    t.motion_endpoints().observe(at);
    same(&draw(&mut t, at + Duration::from_millis(100)), &expected);
}

#[test]
fn check_the_whole_frozen_subtree_before_accepting_a_scale_or_display_change() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let scene = upload(&[
        node(1, 4, block(&[]), &[2]),
        node(2, 4, block(&[scale_exit(&[1., 2., 4.])]), &[3]),
        node(3, 4, block(&[number(16, 1e38)]), &[]),
    ]);
    p.apply(&scene, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let remove = patch(2, 0, &[]);
    assert!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap()
            .contains("device range")
    );
    p.apply(&set(2, 4, block(&[scale_exit(&[1., 2.])])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    assert!(
        t.refresh(160., 96., 2.)
            .unwrap_err()
            .contains("device range")
    );
    t.refresh(160., 96., 1.).unwrap();
}

#[test]
fn scale_exits_rewrap_inherited_text_and_scale_local_metrics_without_reviving_input() {
    let at = Instant::now();
    for headroom in [0, 80] {
        for parent in [vec![], vec![number(16, 14.), number(49, 1.)]] {
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            let wire = group(&parent, &[scale_exit(&[3., 0.5, 2.])]);
            let start = reference(&group(&parent, &[]));
            assert!(reference(&wire) == start);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            let shown = draw(&mut t, at);
            same(&shown, &start);
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            same(&draw(&mut t, at), &start);
            t.motion_endpoints().observe(at);
            let frames = [25, 50, 75, 100].map(|ms| draw(&mut t, at + Duration::from_millis(ms)));
            for (s, scale) in frames.iter().zip([0.75, 0.5, 1.25, 2.]) {
                same(s, &reference(&group(&parent, &[number(78, scale)])));
                let edge = 64. * scale as f32;
                assert!(s.hits.target_at(s.viewport, edge - 0.25, 2.).is_none());
                let (_, id, x, y) = s.hits.target_at(s.viewport, edge + 0.25, 2.).unwrap();
                assert_eq!((id, x, y), (3, 0.25, 2.));
            }
            same(&shown, &start);
            assert_eq!(shown.hits.target_at(shown.viewport, 1., 1.).unwrap().1, 2);
        }
    }
}
