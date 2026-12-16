use super::*;

fn xy(x: f64, y: f64) -> Bytes {
    number(36, x).into_iter().chain(y.to_be_bytes()).collect()
}
fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(96., 80., 1.).unwrap();
    t.seal().unwrap()
}
fn attrs(fields: &[Bytes]) -> Bytes {
    block(&[&[color([20, 20, 20]), vec![40, 1]][..], fields].concat())
}
fn doc(shape: u8, fields: &[Bytes]) -> Bytes {
    let cell = |id, rgb| {
        node(
            id,
            4,
            block(&[px(1, 16.), px(2, 12.), color(rgb), vec![40, 1]]),
            &[],
        )
    };
    upload(&[
        node(1, 1, block(&[px(1, 96.), px(2, 80.)]), &[2, 3]),
        node(2, shape, attrs(fields), &[4, 5, 6]),
        cell(4, [200, 0, 0]),
        cell(5, [0, 200, 0]),
        cell(6, [0, 0, 200]),
        node(
            3,
            4,
            block(&[vec![1, 0], px(2, 80.), color([90, 90, 90]), vec![40, 1]]),
            &[],
        ),
    ])
}
fn reference(shape: u8, fields: &[Bytes]) -> Bytes {
    let mut t = Tree::default();
    t.upload(&doc(shape, fields)).unwrap();
    draw(&mut t, Instant::now()).rasterize().unwrap()
}
fn same(frame: &paint::Scene, expected: &[u8]) {
    let actual = frame.rasterize().unwrap();
    assert_eq!(actual.len(), expected.len());
    if let Some((i, (a, b))) = actual
        .chunks_exact(4)
        .zip(expected.chunks_exact(4))
        .enumerate()
        .find(|(_, (a, b))| a != b)
    {
        panic!("at ({},{}): {a:?} != {b:?}", i % 96, i / 96);
    }
}

#[test]
fn wrapped_lines_and_prose_use_each_sampled_axis_and_ordinary_even_distribution() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    for (shape, even) in [
        (1, true),
        (3, true),
        (3, false),
        (2, false),
        (2, true),
        (14, false),
        (14, true),
        (7, false),
        (8, false),
    ] {
        let fields = |x, y| [px(1, 38.), px(2, 30.), vec![37, u8::from(even)], xy(x, y)];
        let samples = [(10., 10.), (4., 5.), (-2., 0.), (-8., -5.), (-14., -10.)];
        let expected = samples.map(|(x, y)| reference(shape, &fields(x, y)));
        if matches!(shape, 1 | 3) && even {
            assert_eq!(expected[0], expected[4]);
        } else {
            assert!(
                expected[0] != expected[4],
                "unchanged reference for shape {shape} even {even}"
            );
        }
        let policy = exit(keyframes(
            &[block(&[number(4, 70.)]), block(&[xy(-14., -10.)])],
            100.,
            "linear",
            &[0],
        ));
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(
            &doc(shape, &[&fields(10., 10.)[..], &[policy]].concat()),
            1.,
        )
        .unwrap()
        .install_at(&mut t, at);
        let shown = draw(&mut t, at);
        same(&shown, &expected[0]);
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        let departing = |frame: paint::Scene, image: &[u8]| {
            same(&frame, image);
            // Repacking the ghost must not restore the host or any cell's
            // listener. Only its live sibling still accepts input.
            assert!(frame.hits.ids().eq([3]));
        };
        departing(draw(&mut t, at), &expected[0]);
        t.motion_endpoints().observe(at);
        for (m, image) in [25, 50, 75, 100].into_iter().zip(&expected[1..]) {
            departing(draw(&mut t, ms(m)), image);
        }
        same(&shown, &expected[0]);
    }
}

#[test]
fn cutting_a_running_gap_uses_the_installed_pair_and_unshown_policy_destinations() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    let run = keyframes(
        &[block(&[xy(0., -2.)]), block(&[xy(8., 6.)])],
        100.,
        "linear",
        &[0],
    );
    let wire = doc(2, &[px(1, 40.), run, fade()]);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
    present_initial(&mut t, at, 96., 80., 1.);
    let shown = draw(&mut t, ms(50));
    let start = reference(2, &[px(1, 40.), xy(4., 2.)]);
    same(&shown, &start);
    drop(draw(&mut t, ms(75)));
    let key = |v| block(&[number(4, v)]);
    let policy = exit(keyframes(&[key(20.), key(-4.)], 100., "linear", &[0]));
    p.apply(&set(2, 2, attrs(&[px(1, 50.), xy(18., 18.), policy])), 1.)
        .unwrap()
        .install_at(&mut t, ms(80));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(90));
    same(&draw(&mut t, ms(90)), &start);
    t.motion_endpoints().observe(ms(100));
    for (m, x, y) in [(125, 2., 0.5), (150, 0., -1.), (200, -4., -4.)] {
        same(&draw(&mut t, ms(m)), &reference(2, &[px(1, 40.), xy(x, y)]));
    }
    same(&shown, &start);
}

#[test]
fn enclosing_cut_freezes_backwards_children_with_their_sampled_insets_and_ink() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let scene = |fields: &[Bytes]| {
        let cell = |id, rgb| node(id, 4, block(&[px(1, 16.), px(2, 12.), color(rgb)]), &[]);
        upload(&[
            node(1, 4, block(&[px(1, 96.), px(2, 80.)]), &[2]),
            node(2, 4, block(&[fade()]), &[3]),
            node(
                3,
                1,
                block(&[&[px(1, 90.), px(2, 60.)][..], fields].concat()),
                &[4, 5, 6],
            ),
            cell(4, [200, 0, 0]),
            cell(5, [0, 200, 0]),
            cell(6, [0, 0, 200]),
        ])
    };
    let sample = |u: f64| {
        let v = (200. * u) as u8;
        let pad = crate::tree::tests::boundaries::corners(3, [4., 0., 0., 18. + 4. * u]);
        let border: Bytes = [14, 0]
            .into_iter()
            .chain((2. + 4. * u).to_be_bytes())
            .collect();
        [
            xy(4. - 32. * u, 5. * u),
            pad,
            gradients::gradient(&[[v, 20, 20, 255], [20, 20, 200 - v, 255]], 90.),
            border,
        ]
    };
    let reference = |u| {
        let mut t = Tree::default();
        t.upload(&scene(&sample(u))).unwrap();
        draw(&mut t, at).rasterize().unwrap()
    };
    let mut nominal = sample(1.);
    nominal[0] = number(4, 20.);
    nominal.reverse();
    let policy = exit(keyframes(
        &[block(&nominal), block(&sample(1.))],
        100.,
        "linear",
        &[0],
    ));
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    p.apply(&scene(&[&sample(0.)[..], &[policy]].concat()), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &reference(0.));
    t.motion_endpoints().observe(at);
    let backwards = draw(&mut t, ms(75));
    let pixels = reference(0.75);
    same(&backwards, &pixels);
    // The last child moved left by eight pixels. It still paints last.
    assert_eq!(&pixels[4 * (10 * 96 + 27)..][..4], &[0, 0, 200, 255]);
    same(&draw(&mut t, ms(100)), &reference(1.));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, backwards.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(105));
    same(&draw(&mut t, ms(105)), &pixels);
    same(&backwards, &pixels);
}

#[test]
fn spacing_rechecks_signed_device_bounds_and_row_strides_before_removal() {
    let at = Instant::now();
    let mut d = Tree::default();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = doc(1, &[number(78, 4.), fade()]);
    d.upload(&start).unwrap();
    p.apply(&start, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let long = |i, end| {
        let mut rows = vec![block(&[number(4, 0.)]); 33];
        rows[i] = end;
        set(2, 1, attrs(&[exit(keyframes(&rows, 320., "linear", &[0]))]))
    };
    for (i, key, reason) in [
        (10, block(&[xy(2., 3.)]), "stride"),
        (32, block(&[number(4, 0.), xy(1., 2.)]), "duplicate"),
        (32, block(&[xy(0., f64::NEG_INFINITY)]), "finite"),
        (32, block(&[number(4, -1e40)]), "device range"),
    ] {
        let bad = long(i, key);
        assert!(d.patch(&bad).unwrap_err().contains(reason));
        assert_eq!(d.encode(), start);
        assert!(p.apply(&bad, 1.).err().unwrap().contains(reason));
    }
    p.apply(&long(32, block(&[xy(0., -1e38)])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let remove = patch(2, 0, &[]);
    assert!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap()
            .contains("device range")
    );
    let good = long(32, block(&[xy(-6., 2.)]));
    d.patch(&good).unwrap();
    p.apply(&good, 1.).unwrap().install_at(&mut t, at);
    let accepted = draw(&mut t, at);
    p.apply_with_frame(&remove, 1., None, accepted.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &accepted.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    same(
        &draw(&mut t, at + Duration::from_millis(315)),
        &reference(1, &[xy(-3., 1.)]),
    );
}

#[test]
fn raw_mixed_spacing_is_exit_only_and_requires_a_box() {
    let mut d = Tree::default();
    let mut p = Publisher::new(0);
    let mixed = keyframes(
        &[block(&[xy(2., 3.)]), block(&[number(4, 4.)])],
        100.,
        "linear",
        &[0],
    );
    let label = upload(&[
        node(1, 4, block(&[]), &[2]),
        node(
            2,
            5,
            block(&[text("label")[2..].to_vec(), exit(mixed.clone())]),
            &[],
        ),
    ]);
    for (wire, reason) in [
        (label, "spacing exit requires a painted box"),
        (doc(1, &[mixed]), "inconsistent animation keyframes"),
    ] {
        assert!(d.upload(&wire).unwrap_err().contains(reason));
        assert!(p.apply(&wire, 1.).err().unwrap().contains(reason));
    }
}

#[test]
fn signed_spacing_exits_from_zero_reflow_the_peer_without_reviving_child_hits() {
    let at = Instant::now();
    for headroom in [0, 80] {
        let mut t = Tree::for_session(headroom);
        let mut p = Publisher::new(headroom);
        let policy = exit(keyframes(
            &[
                block(&[number(4, 8.)]),
                block(&[xy(-6., 2.)]),
                block(&[number(4, 4.)]),
            ],
            100.,
            "linear",
            &[0],
        ));
        let wire = doc(1, &[policy]);
        let mut d = Tree::default();
        d.upload(&wire).unwrap();
        let start = reference(1, &[]);
        same(&draw(&mut d, at), &start);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        let shown = draw(&mut t, at);
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        same(&draw(&mut t, at), &start);
        t.motion_endpoints().observe(at);
        let frames = [25, 50, 75, 100].map(|m| draw(&mut t, at + Duration::from_millis(m)));
        for (frame, x) in frames.iter().zip([-3., -6., -1., 4.]) {
            same(frame, &reference(1, &[number(4, x)]));
            let edge = (48. + 2. * x) as f32;
            assert!(
                frame
                    .hits
                    .target_at(frame.viewport, edge - 0.25, 4.)
                    .is_none()
            );
            let (_, id, u, v) = frame
                .hits
                .target_at(frame.viewport, edge + 0.25, 4.)
                .unwrap();
            assert_eq!((id, u, v), (3, 0.25, 4.));
        }
        same(&shown, &start);
        assert_eq!(shown.hits.target_at(shown.viewport, 20., 4.).unwrap().1, 5);
    }
}
