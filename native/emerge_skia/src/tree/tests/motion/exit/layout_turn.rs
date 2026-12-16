use super::*;
mod content;
mod cross;
mod natural;

fn turn(end: f64) -> Bytes {
    exit(scalar_spec(79, &[-71., end], 100., "linear", &[0]))
}
fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(80., 48., 1.).unwrap();
    t.seal().unwrap()
}
fn doc(fields: &[Bytes]) -> Bytes {
    sized_doc(bar(fields))
}
fn sized_doc(attrs: Bytes) -> Bytes {
    upload(&[
        node(1, 1, block(&[px(1, 80.), px(2, 48.)]), &[2, 3]),
        node(2, 4, attrs, &[4]),
        node(
            4,
            4,
            block(&[px(1, 6.), px(2, 4.), color([0, 200, 0]), vec![40, 1]]),
            &[],
        ),
        node(
            3,
            4,
            block(&[vec![1, 0], px(2, 48.), color([0, 0, 200]), vec![40, 1]]),
            &[],
        ),
    ])
}
fn reference(fields: &[Bytes]) -> Bytes {
    let mut t = Tree::default();
    t.upload(&doc(fields)).unwrap();
    draw(&mut t, Instant::now()).rasterize().unwrap()
}
fn same(s: &paint::Scene, expected: &[u8]) {
    let pixels = s.rasterize().unwrap();
    assert_eq!(pixels.len(), expected.len());
    if let Some((i, (a, b))) = pixels
        .chunks_exact(4)
        .zip(expected.chunks_exact(4))
        .enumerate()
        .find(|(_, (a, b))| a != b)
    {
        panic!("at ({},{}): {a:?} != {b:?}", i % 80, i / 80);
    }
}

fn sized(w: f64, h: f64, fields: &[Bytes]) -> Bytes {
    block(
        &[
            &[px(1, w), px(2, h), color([255, 0, 0]), vec![40, 1]][..],
            fields,
        ]
        .concat(),
    )
}
fn sized_reference(w: f64, h: f64, angle: f64, scale: f64) -> Bytes {
    let mut t = Tree::default();
    t.upload(&sized_doc(sized(
        w,
        h,
        &[number(79, angle), number(78, scale)],
    )))
    .unwrap();
    draw(&mut t, Instant::now()).rasterize().unwrap()
}

#[test]
fn pixel_axes_scale_before_projection_and_live_siblings_follow_the_occupied_width() {
    let at = Instant::now();
    for headroom in [0, 80] {
        for axes in [1, 2, 3] {
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            let row = |u: f64| {
                [
                    Some(number(79, 90. * u)),
                    (axes & 1 != 0).then(|| px(1, 20. + 20. * u)),
                    (axes & 2 != 0).then(|| px(2, 10. + 4. * u)),
                    (axes == 3).then(|| number(78, 1. + 0.5 * u)),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
            };
            let mut target = row(1.);
            target.reverse();
            let policy = exit(keyframes(
                &[block(&row(0.75)), block(&target)],
                100.,
                "linear",
                &[0],
            ));
            let wire = doc(&[policy]);
            let mut d = Tree::default();
            d.upload(&wire).unwrap();
            let start = reference(&[]);
            same(&draw(&mut d, at), &start);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            let shown = draw(&mut t, at);
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            same(&draw(&mut t, at), &start);
            t.motion_endpoints().observe(at);
            let frames = [25, 50, 75, 100].map(|ms| draw(&mut t, at + Duration::from_millis(ms)));
            for (i, s) in frames.iter().enumerate() {
                let u = (i + 1) as f64 / 4.;
                let w = if axes & 1 != 0 { 20. + 20. * u } else { 20. };
                let h = if axes & 2 != 0 { 10. + 4. * u } else { 10. };
                let scale = if axes == 3 { 1. + 0.5 * u } else { 1. };
                let angle = 90. * u;
                same(s, &sized_reference(w, h, angle, scale));
                let (sin, cos) = angle.to_radians().sin_cos();
                let edge = ((w * cos + h * sin) * scale) as f32;
                assert!(s.hits.target_at(s.viewport, edge - 0.25, 4.).is_none());
                let (_, id, x, y) = s.hits.target_at(s.viewport, edge + 0.25, 4.).unwrap();
                assert_eq!((id, y), (3, 4.));
                assert!((x - 0.25).abs() < 0.00001);
            }
            same(&shown, &start);
        }
    }
}

#[test]
fn size_exits_use_the_installed_local_sample_even_when_the_new_policy_has_no_turn() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let key = |w, h, angle| block(&[px(1, w), px(2, h), number(79, angle)]);
    let run = keyframes(
        &[key(20., 6., 0.), key(40., 14., 90.)],
        100.,
        "linear",
        &[0],
    );
    let sizes = |w, h| block(&[px(1, w), px(2, h)]);
    let resize = exit(keyframes(
        &[sizes(6., 4.), sizes(18., 18.)],
        100.,
        "linear",
        &[0],
    ));
    let both = exit(keyframes(
        &[key(6., 4., 9.), key(18., 18., 135.)],
        100.,
        "linear",
        &[0],
    ));
    for (w, running, replacement, end) in [
        (12., run.clone(), None, 45.),
        (12., run.clone(), Some(resize.clone()), 45.),
        (12., run, Some(both), 135.),
        (30., number(79, 45.), None, 45.),
    ] {
        let mut t = Tree::for_session(80);
        let mut p = Publisher::new(80);
        let policy = if replacement.is_some() {
            fade()
        } else {
            resize.clone()
        };
        p.apply(&sized_doc(sized(w, 10., &[running, policy])), 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, 80., 48., 1.);
        let shown = draw(&mut t, ms(50));
        same(&shown, &sized_reference(30., 10., 45., 1.));
        drop(draw(&mut t, ms(75)));
        if let Some(policy) = replacement {
            p.apply(&set_bar(sized(6., 4., &[policy])), 1.)
                .unwrap()
                .install_at(&mut t, ms(80));
        }
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(90));
        same(&draw(&mut t, ms(90)), &shown.rasterize().unwrap());
        t.motion_endpoints().observe(ms(100));
        for (time, u) in [(125, 0.25), (150, 0.5), (200, 1.)] {
            same(
                &draw(&mut t, ms(time)),
                &sized_reference(30. - 12. * u, 10. + 8. * u, 45. + (end - 45.) * u, 1.),
            );
        }
        same(&shown, &sized_reference(30., 10., 45., 1.));
    }
}

#[test]
fn a_paint_only_exit_keeps_the_interrupted_turn_and_size_without_projecting_twice() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let row = |w, angle| block(&[px(1, w), number(79, angle)]);
    let run = keyframes(&[row(20., 0.), row(40., 90.)], 100., "linear", &[0]);
    p.apply(&doc(&[run, fade()]), 1.)
        .unwrap()
        .install_at(&mut t, at);
    present_initial(&mut t, at, 80., 48., 1.);
    let cut = at + Duration::from_millis(50);
    let shown = draw(&mut t, cut);
    let expected = sized_reference(30., 10., 45., 1.);
    same(&shown, &expected);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, cut);
    same(&draw(&mut t, cut), &expected);
}

#[test]
fn a_rotating_column_child_rewraps_text_inside_the_local_box_before_sibling_placement() {
    let at = Instant::now();
    let scene = |fields: &[Bytes]| {
        upload(&[
            node(1, 3, block(&[px(1, 80.), px(2, 48.)]), &[2, 3]),
            node(2, 4, block(fields), &[4]),
            node(
                3,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
            node(4, 7, block(&[vec![1, 0], number(16, 8.)]), &[5]),
            node(5, 5, text("hi hi hi hi"), &[]),
        ])
    };
    let row = |u: f64| {
        [
            px(1, 48. - 24. * u),
            px(2, 18. + 4. * u),
            number(79, -90. * u),
            [vec![3, 0], (2. * u).to_be_bytes().to_vec()].concat(),
        ]
    };
    let policy = exit(keyframes(
        &[block(&row(1.)), block(&row(1.))],
        100.,
        "linear",
        &[0],
    ));
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    p.apply(&scene(&[&row(0.)[..], &[policy]].concat()), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    for ms in [25, 50, 75, 100] {
        let u = ms as f64 / 100.;
        let mut d = Tree::default();
        d.upload(&scene(&row(u))).unwrap();
        let s = draw(&mut t, at + Duration::from_millis(ms));
        same(&s, &draw(&mut d, at).rasterize().unwrap());
        let (sin, cos) = (90. * u).to_radians().sin_cos();
        let edge = ((48. - 24. * u) * sin + (18. + 4. * u) * cos) as f32;
        assert!(s.hits.target_at(s.viewport, 1., edge - 0.25).is_none());
        assert_eq!(s.hits.target_at(s.viewport, 1., edge + 0.25).unwrap().1, 3);
    }
}

#[test]
fn a_quarter_turn_cannot_hide_an_over_limit_local_width_or_disqualify_a_small_height() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let shrink = |tag| {
        let row = |v| block(&[number(79, 90.), px(tag, v)]);
        exit(keyframes(&[row(20.), row(4.)], 100., "linear", &[0]))
    };
    p.apply(
        &sized_doc(sized(65537., 10., &[number(79, 90.), fade()])),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let remove = patch(2, 0, &[]);
    p.apply(&set_bar(bar(&[shrink(1)])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    assert_eq!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .as_deref(),
        Some("installed exit extent exceeds pixel range")
    );
    p.apply(&set_bar(bar(&[shrink(2)])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    same(
        &draw(&mut t, at + Duration::from_millis(50)),
        &sized_reference(65537., 7., 90., 1.),
    );
}

#[test]
fn an_interrupted_layout_turn_keeps_the_installed_angle_and_local_box() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    let run = scalar_spec(79, &[360., 540.], 100., "linear", &[0]);
    p.apply(&doc(&[run, fade()]), 1.)
        .unwrap()
        .install_at(&mut t, at);
    present_initial(&mut t, at, 80., 48., 1.);
    let shown = draw(&mut t, ms(50));
    same(&shown, &reference(&[number(79, 450.)]));
    same(&draw(&mut t, ms(75)), &reference(&[number(79, 495.)]));
    let next = block(&[px(1, 12.), px(2, 6.), number(79, 15.), turn(0.)]);
    p.apply(&set_bar(next), 1.)
        .unwrap()
        .install_at(&mut t, ms(80));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(90));
    same(&draw(&mut t, ms(90)), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(ms(100));
    for (time, angle) in [(125, 337.5), (150, 225.), (175, 112.5), (200, 0.)] {
        same(&draw(&mut t, ms(time)), &reference(&[number(79, angle)]));
    }
}

#[test]
fn installed_interaction_paint_stays_independent_of_the_layout_angle() {
    use interaction::styles::{Inbox, Selection};
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let scene = doc(&[number(79, 450.), state(46, &[number(33, -90.)]), turn(540.)]);
    p.apply(&scene, 1.).unwrap().install_at(&mut t, at);
    let first = draw(&mut t, at);
    let id = first.hits.target_at(first.viewport, 5., 10.).unwrap().0;
    let inbox = Inbox::default();
    let mut selection = Selection::default();
    selection.over.push(id);
    inbox.post(&selection);
    assert!(inbox.collect(&mut t, true));
    let shown = draw(&mut t, at);
    let expected = |angle| reference(&[number(79, angle), number(33, -90.)]);
    same(&shown, &expected(450.));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &expected(450.));
    t.motion_endpoints().observe(at);
    same(
        &draw(&mut t, at + Duration::from_millis(50)),
        &expected(495.),
    );
}

#[test]
fn scale_turn_and_gradient_reflow_wrapped_rows_and_freeze_together_on_an_enclosing_cut() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let scene = |fields: &[Bytes]| {
        upload(&[
            node(1, 4, block(&[]), &[2]),
            node(2, 2, block(&[px(1, 44.), px(2, 48.), fade()]), &[3, 4]),
            node(3, 4, block(fields), &[]),
            node(4, 4, bar(&[]), &[]),
        ])
    };
    let static_frame = |fields: &[Bytes]| {
        let mut d = Tree::default();
        d.upload(&scene(fields)).unwrap();
        draw(&mut d, at).rasterize().unwrap()
    };
    let row = |u: f64| {
        let v = (200. * u) as u8;
        [
            number(79, -90. * u),
            number(78, 1. + u),
            gradients::gradient(&[[v, 20, 20, 255], [20, 20, 200 - v, 255]], 90.),
            px(1, 20. + 4. * u),
            px(2, 10. - 2. * u),
        ]
    };
    let mut target = row(1.);
    target.reverse();
    let policy = exit(keyframes(
        &[block(&row(1.)), block(&target)],
        100.,
        "linear",
        &[0],
    ));
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&scene(&[&row(0.)[2..], &[policy]].concat()), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    let half = draw(&mut t, ms(50));
    let pixels = static_frame(&row(0.5));
    same(&half, &pixels);
    assert_eq!(half.hits.target_at(half.viewport, 1., 34.).unwrap().1, 4);
    same(&draw(&mut t, ms(100)), &static_frame(&row(1.)));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(105));
    same(&draw(&mut t, ms(105)), &pixels);
    same(&half, &pixels);
}

#[test]
fn layout_turns_validate_every_key_both_owners_and_installed_fixed_axes_before_cutting() {
    let at = Instant::now();
    let mut d = Tree::default();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = doc(&[number(33, 0.), fade()]);
    d.upload(&start).unwrap();
    p.apply(&start, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let mut values = [0.; 33];
    values[32] = f64::INFINITY;
    let row = block(&[number(79, 4.), vec![1, 0]]);
    let mixed = exit(keyframes(&[row.clone(), row], 100., "linear", &[0]));
    let long = |end| {
        let rows: Vec<_> = (0..33)
            .map(|i| {
                if i == 32 {
                    block(&[px(1, end), number(79, 90.)])
                } else {
                    block(&[number(79, 0.), px(1, 20.)])
                }
            })
            .collect();
        exit(keyframes(&rows, 320., "linear", &[0]))
    };
    for (fields, reason) in [
        (
            block(&[vec![1, 0], px(2, 10.), turn(90.)]),
            "independent cross",
        ),
        (block(&[vec![1, 0], vec![2, 0], turn(90.)]), "pixel axis"),
        (bar(&[mixed]), "bounded pixel"),
        (bar(&[long(65537.)]), "bounded pixel"),
        (sized(65537., 10., &[long(36.)]), "bounded pixel"),
        (bar(&[number(33, 0.), turn(90.)]), "conflicting"),
        (
            bar(&[scalar_spec(33, &[0., 30.], 100., "linear", &[0]), turn(90.)]),
            "conflicting",
        ),
        (
            bar(&[exit(scalar_spec(79, &values, 100., "linear", &[0]))]),
            "finite",
        ),
    ] {
        let bad = set_bar(fields);
        assert!(p.apply(&bad, 1.).err().unwrap().contains(reason));
        assert!(d.patch(&bad).unwrap_err().contains(reason));
        assert_eq!(d.encode(), start);
    }
    let remove = patch(2, 0, &[]);
    let good = set_bar(bar(&[long(36.)]));
    d.patch(&good).unwrap();
    p.apply(&good, 1.).unwrap().install_at(&mut t, at);
    assert!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap()
            .contains("installed paint rotation")
    );
    p.apply(&set_bar(block(&[px(2, 10.), fade()])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let auto = draw(&mut t, at);
    p.apply(&good, 1.).unwrap().install_at(&mut t, at);
    assert!(
        p.apply_with_frame(&remove, 1., None, auto.exit_frame.clone())
            .err()
            .unwrap()
            .contains("installed pixel axes")
    );
    let newer = draw(&mut t, at);
    p.apply_with_frame(&remove, 1., None, newer.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &reference(&[]));
    t.motion_endpoints().observe(at);
    same(
        &draw(&mut t, at + Duration::from_millis(315)),
        &sized_reference(28., 10., 45., 1.),
    );
}

#[test]
fn installed_diagonal_is_checked_at_the_largest_exit_and_display_scale() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let policy = |scale| {
        let row = block(&[number(78, scale), number(79, 90.)]);
        exit(keyframes(&[row.clone(), row], 100., "linear", &[0]))
    };
    // Each axis fits separately at 4x. A 45-degree sample can overflow.
    let scene = upload(&[
        node(1, 4, block(&[]), &[2]),
        node(2, 4, block(&[px(1, 7e37), px(2, 7e37), fade()]), &[]),
    ]);
    p.apply(&scene, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let remove = patch(2, 0, &[]);
    p.apply(&set_bar(bar(&[policy(4.)])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    assert!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap()
            .contains("device range")
    );
    p.apply(&set_bar(bar(&[policy(2.)])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    assert!(
        t.refresh(80., 48., 2.)
            .unwrap_err()
            .contains("device range")
    );
    t.refresh(80., 48., 1.5).unwrap();
}

#[test]
fn signed_layout_turns_keep_full_revolutions_and_move_the_live_peer() {
    let at = Instant::now();
    let huge = 360. * (1u64 << 30) as f64;
    for headroom in [0, 80] {
        for start in [0., 360., -720., huge] {
            let end = start + if start < 0. { -360. } else { 360. };
            let fields = if start == 0. {
                vec![turn(end)]
            } else {
                vec![number(79, start), turn(end)]
            };
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            let initial = reference(&[]);
            assert!(reference(&fields) == initial);
            p.apply(&doc(&fields), 1.).unwrap().install_at(&mut t, at);
            let shown = draw(&mut t, at);
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            same(&draw(&mut t, at), &initial);
            t.motion_endpoints().observe(at);
            let frames = [25, 50, 75, 100].map(|ms| draw(&mut t, at + Duration::from_millis(ms)));
            for (i, s) in frames.iter().enumerate() {
                let angle = start + (end - start) * (i + 1) as f64 / 4.;
                same(s, &reference(&[number(79, angle)]));
                let x = if i % 2 == 0 { 10. } else { 20. };
                assert!(s.hits.target_at(s.viewport, x - 0.25, 4.).is_none());
                let (_, id, local, y) = s.hits.target_at(s.viewport, x + 0.25, 4.).unwrap();
                assert_eq!((id, local, y), (3, 0.25, 4.));
            }
            same(&shown, &initial);
            assert_eq!(shown.hits.target_at(shown.viewport, 1., 1.).unwrap().1, 4);
        }
    }
}
