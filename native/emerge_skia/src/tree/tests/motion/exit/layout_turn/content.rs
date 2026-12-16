use super::*;

fn card(width: f64, fields: &[Bytes]) -> Bytes {
    block(
        &[
            &[
                px(1, width),
                number(16, 8.),
                color([255, 0, 0]),
                vec![40, 1],
            ][..],
            fields,
        ]
        .concat(),
    )
}

fn row(attrs: Bytes) -> Bytes {
    upload(&[
        node(1, 1, block(&[px(1, 80.), px(2, 48.)]), &[5, 2, 3]),
        node(
            5,
            4,
            block(&[vec![1, 0], vec![2, 0], color([0, 200, 0]), vec![40, 1]]),
            &[],
        ),
        node(2, 7, attrs, &[4]),
        node(4, 5, text("Hi Hi Hi Hi"), &[]),
        node(
            3,
            4,
            block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ])
}

fn ordinary(attrs: Bytes) -> paint::Scene {
    let mut t = Tree::default();
    t.upload(&row(attrs)).unwrap();
    draw(&mut t, Instant::now())
}

fn shrink() -> Bytes {
    let key = |w, angle| block(&[number(79, angle), px(1, w)]);
    exit(keyframes(
        &[key(8., -45.), key(22., 90.)],
        100.,
        "linear",
        &[0],
    ))
}

fn edge(s: &paint::Scene) -> usize {
    (0..80)
        .find(|&x| {
            s.hits
                .target_at(s.viewport, x as f32 + 0.5, 2.)
                .is_some_and(|(_, id, _, _)| id == 3)
        })
        .unwrap()
}

#[test]
fn a_turn_measures_each_wrapped_height_before_dividing_the_row() {
    let at = Instant::now();
    for headroom in [0, 80] {
        for explicit in [false, true] {
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            let panel = |w, field| {
                if explicit {
                    card(w, &[field, vec![2, 1]])
                } else {
                    card(w, &[field])
                }
            };
            let wire = row(panel(46., shrink()));
            let initial = ordinary(panel(46., number(79, 0.)));
            let mut d = Tree::default();
            d.upload(&wire).unwrap();
            same(&draw(&mut d, at), &initial.rasterize().unwrap());
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            let shown = draw(&mut t, at);
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            same(&draw(&mut t, at), &shown.rasterize().unwrap());
            t.motion_endpoints().observe(at);
            let frames = [25, 50, 75, 100].map(|ms| draw(&mut t, at + Duration::from_millis(ms)));
            for (i, s) in frames.iter().enumerate() {
                let u = (i + 1) as f64 / 4.;
                let expected = ordinary(panel(46. - 24. * u, number(79, 90. * u)));
                same(s, &expected.rasterize().unwrap());
                assert_eq!(edge(s), edge(&expected));
                assert!(s.hits.target_at(s.viewport, 40., 2.).is_none());
                assert_eq!(s.hits.target_at(s.viewport, 1., 2.).unwrap().1, 5);
            }
            assert!(edge(&frames[3]) > edge(&ordinary(panel(46., number(79, 90.)))));
            same(&shown, &initial.rasterize().unwrap());
            assert_eq!(edge(&shown), 63);
        }
    }
}

#[test]
fn a_natural_paragraph_changes_both_axes_before_sharing_width_with_fill_peers() {
    let at = Instant::now();
    let key = |u: f64| [number(16, 6. + 4. * u), number(79, 180. * u)];
    let policy = exit(keyframes(
        &[block(&key(1.)), block(&key(1.))],
        100.,
        "linear",
        &[0],
    ));
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = row(block(&[number(16, 6.), policy]));
    p.apply(&start, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    for ms in [25, 50, 75, 100] {
        let expected = ordinary(block(&key(ms as f64 / 100.)));
        let s = draw(&mut t, at + Duration::from_millis(ms));
        same(&s, &expected.rasterize().unwrap());
        assert_eq!(edge(&s), edge(&expected));
    }
}

#[test]
fn a_full_turn_remeasures_content_after_a_display_rebase_and_across_upright_samples() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&row(card(22., &[turn(360.)])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    for (ms, scale) in [(25, 1.), (25, 1.25), (50, 1.25), (75, 0.75), (100, 1.)] {
        let angle = 360. * ms as f64 / 100.;
        let wire = row(card(22., &[number(79, angle)]));
        let mut d = Tree::default();
        d.upload_scaled(&wire, scale).unwrap();
        d.refresh(80., 48., scale).unwrap();
        let expected = d.seal().unwrap();
        t.sample_motion(at + Duration::from_millis(ms));
        t.refresh(80., 48., scale).unwrap();
        let s = t.seal().unwrap();
        same(&s, &expected.rasterize().unwrap());
        assert_eq!(edge(&s), edge(&expected));
    }
}

#[test]
fn a_quarter_turned_size_exit_uses_the_installed_width_and_wrapping_not_a_new_fixed_height() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    let width = |w| block(&[px(1, w)]);
    let run = keyframes(&[width(52.), width(28.)], 100., "linear", &[0]);
    let scene = |w, fields: &[Bytes]| {
        let panel = card(w, fields);
        upload(&[
            node(1, 1, block(&[px(1, 80.), px(2, 48.)]), &[3, 2]),
            node(
                3,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
            node(2, 4, panel, &[4]),
            node(4, 7, block(&[vec![1, 0]]), &[5]),
            node(5, 5, text("Hi Hi Hi Hi"), &[]),
        ])
    };
    let reference = |w| {
        let mut d = Tree::default();
        d.upload(&scene(w, &[number(79, 90.)])).unwrap();
        draw(&mut d, at).rasterize().unwrap()
    };
    p.apply(&scene(48., &[number(79, 90.), run, fade()]), 1.)
        .unwrap()
        .install_at(&mut t, at);
    present_initial(&mut t, at, 80., 48., 1.);
    let shown = draw(&mut t, ms(50));
    same(&shown, &reference(40.));
    drop(draw(&mut t, ms(75)));
    let resize = exit(keyframes(&[width(8.), width(16.)], 100., "linear", &[0]));
    p.apply(&set_bar(card(8., &[px(2, 6.), resize])), 1.)
        .unwrap()
        .install_at(&mut t, ms(80));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(90));
    same(&draw(&mut t, ms(90)), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(ms(100));
    for (time, w) in [(125, 34.), (150, 28.), (175, 22.), (200, 16.)] {
        same(&draw(&mut t, ms(time)), &reference(w));
    }
    same(&shown, &reference(40.));
}

#[test]
fn a_scaled_turn_reflows_wrapped_children_and_an_enclosing_cut_keeps_the_installed_breaks() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let scene = |attrs| {
        upload(&[
            node(1, 4, block(&[]), &[2]),
            node(2, 1, block(&[px(1, 80.), px(2, 48.), fade()]), &[3, 4]),
            node(
                3,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
            node(4, 2, attrs, &[5, 6, 7]),
            node(
                5,
                4,
                block(&[px(1, 12.), px(2, 8.), color([120, 120, 0])]),
                &[],
            ),
            node(
                6,
                4,
                block(&[px(1, 12.), px(2, 8.), color([120, 0, 120])]),
                &[],
            ),
            node(
                7,
                4,
                block(&[px(1, 12.), px(2, 8.), color([0, 120, 120])]),
                &[],
            ),
        ])
    };
    let key = |u: f64| {
        [
            px(1, 40. - 24. * u),
            number(79, -180. * u),
            number(78, 1. + 0.5 * u),
            number(4, 2. * u),
        ]
    };
    let reference = |u| {
        let mut d = Tree::default();
        d.upload(&scene(block(&key(u)))).unwrap();
        draw(&mut d, at).rasterize().unwrap()
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let policy = exit(keyframes(
        &[block(&key(1.)), block(&key(1.))],
        100.,
        "linear",
        &[0],
    ));
    p.apply(&scene(block(&[px(1, 40.), vec![2, 1], policy])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(4, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &reference(0.));
    t.motion_endpoints().observe(at);
    let half = draw(&mut t, ms(50));
    same(&half, &reference(0.5));
    // Two 8px lines, 1px gap, at 1.25x: the leading fill ends at 58.75.
    assert_eq!(half.hits.target_at(half.viewport, 58.5, 2.).unwrap().1, 3);
    assert!(half.hits.target_at(half.viewport, 59., 2.).is_none());
    same(&draw(&mut t, ms(75)), &reference(0.75));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(80));
    same(&draw(&mut t, ms(80)), &reference(0.5));
    same(&half, &reference(0.5));
}

fn packed(parent: u8, attrs: Bytes) -> Bytes {
    let cell = |id, rgb| {
        node(
            id,
            4,
            block(&[px(1, 12.), px(2, 10.), color(rgb), vec![40, 1]]),
            &[],
        )
    };
    let peer = |id, rgb| {
        node(
            id,
            4,
            block(&[vec![1, 0], vec![2, 0], color(rgb), vec![40, 1]]),
            &[],
        )
    };
    upload(&[
        node(1, parent, block(&[px(1, 80.), px(2, 48.)]), &[5, 2, 3]),
        peer(5, [0, 200, 0]),
        node(2, 14, attrs, &[6, 7, 8]),
        cell(6, [255, 0, 0]),
        cell(7, [255, 200, 0]),
        cell(8, [200, 0, 200]),
        peer(3, [0, 0, 255]),
    ])
}

fn pack_reference(parent: u8, attrs: Bytes) -> paint::Scene {
    let mut t = Tree::default();
    t.upload(&packed(parent, attrs)).unwrap();
    draw(&mut t, Instant::now())
}

#[test]
fn filled_height_repacks_a_natural_width_before_rotation_and_the_row_split() {
    let at = Instant::now();
    let key = |u: f64| [number(79, 180. * u), number(4, 4. * u), number(78, 1. + u)];
    for headroom in [0, 80] {
        for explicit in [false, true] {
            let panel = |fields: &[Bytes]| {
                let size = if explicit {
                    vec![vec![1, 1], vec![2, 0]]
                } else {
                    vec![vec![2, 0]]
                };
                block(&[size.as_slice(), fields].concat())
            };
            let policy = exit(keyframes(
                &[block(&key(0.75)), block(&key(1.))],
                100.,
                "linear",
                &[0],
            ));
            let start = packed(1, panel(&[policy]));
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            let mut d = Tree::default();
            d.upload(&start).unwrap();
            p.apply(&start, 1.).unwrap().install_at(&mut t, at);
            let shown = draw(&mut t, at);
            same(&shown, &draw(&mut d, at).rasterize().unwrap());
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            same(&draw(&mut t, at), &shown.rasterize().unwrap());
            t.motion_endpoints().observe(at);
            let frames = [25, 50, 75, 100].map(|ms| draw(&mut t, at + Duration::from_millis(ms)));
            for (i, s) in frames.iter().enumerate() {
                let u = (i + 1) as f64 / 4.;
                let expected = pack_reference(1, panel(&key(u)));
                same(s, &expected.rasterize().unwrap());
                assert_eq!(edge(s), edge(&expected));
                assert!(s.hits.target_at(s.viewport, 40., 2.).is_none());
            }
            // Single 12 px column initially, a 48 px cross offer at 90°,
            // then two 24 px columns separated by an 8 px gap at 180°.
            assert_eq!(
                [edge(&shown), edge(&frames[1]), edge(&frames[3])],
                [46, 64, 68]
            );
        }
    }
}

#[test]
fn content_width_packs_at_each_local_height_before_the_turn_and_the_fill_split() {
    let at = Instant::now();
    for headroom in [0, 80] {
        for (parent, explicit) in [(1, true), (3, false)] {
            let panel = |fields: &[Bytes]| {
                if explicit {
                    block(&[&[vec![1, 1]][..], fields].concat())
                } else {
                    block(fields)
                }
            };
            let key = |u: f64| {
                [
                    px(2, 32. - 20. * u),
                    number(79, -90. * u),
                    number(78, 1. + 0.25 * u),
                ]
            };
            let mut last = key(1.);
            last.reverse();
            let policy = exit(keyframes(
                &[block(&key(0.75)), block(&last)],
                100.,
                "linear",
                &[0],
            ));
            let wire = packed(parent, panel(&[px(2, 32.), policy]));
            let mut d = Tree::default();
            d.upload(&wire).unwrap();
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            let shown = draw(&mut t, at);
            same(&shown, &draw(&mut d, at).rasterize().unwrap());
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            same(&draw(&mut t, at), &shown.rasterize().unwrap());
            t.motion_endpoints().observe(at);
            let frames = [25, 50, 75, 100].map(|ms| draw(&mut t, at + Duration::from_millis(ms)));
            for (i, s) in frames.iter().enumerate() {
                let u = (i + 1) as f64 / 4.;
                let reference = pack_reference(parent, panel(&key(u)));
                same(s, &reference.rasterize().unwrap());
                // 32px fits three cells per column, 27 and 22 fit two,
                // and 17 and 12 fit only one. Rotate the packed width once.
                let w = if i < 2 { 24. } else { 36. };
                let h = 32. - 20. * u;
                let (sin, cos) = (90. * u).to_radians().sin_cos();
                let (room, occupied) = if parent == 1 {
                    (80., w * cos + h * sin)
                } else {
                    (48., w * sin + h * cos)
                };
                let leading = ((room - occupied * (1. + 0.25 * u)) * 0.5) as f32;
                let hit = |v| {
                    if parent == 1 {
                        s.hits.target_at(s.viewport, v, 2.)
                    } else {
                        s.hits.target_at(s.viewport, 2., v)
                    }
                };
                assert_eq!(hit(leading - 0.25).unwrap().1, 5);
                assert!(hit(leading + 0.25).is_none());
                assert_eq!(hit(room as f32 - leading + 0.25).unwrap().1, 3);
            }
            same(
                &shown,
                &pack_reference(parent, panel(&key(0.))).rasterize().unwrap(),
            );
        }
    }
}

#[test]
fn a_height_only_exit_preserves_the_installed_turn_and_repacks_its_child_at_the_sampled_height() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let cell = |id, c| node(id, 4, block(&[px(1, 10.), px(2, 10.), color(c)]), &[]);
    let scene = |fields: &[Bytes]| {
        upload(&[
            node(1, 4, block(&[]), &[2]),
            node(2, 3, block(&[px(1, 80.), px(2, 48.), fade()]), &[3, 4]),
            node(
                3,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
            node(4, 4, block(fields), &[5]),
            node(5, 14, block(&[vec![1, 1], vec![2, 0]]), &[6, 7, 8]),
            cell(6, [255, 0, 0]),
            cell(7, [0, 200, 0]),
            cell(8, [200, 200, 0]),
        ])
    };
    let reference = |h| {
        let mut d = Tree::default();
        d.upload(&scene(&[vec![1, 1], px(2, h), number(79, 90.)]))
            .unwrap();
        draw(&mut d, at).rasterize().unwrap()
    };
    let height = |h| block(&[px(2, h)]);
    let run = keyframes(&[height(40.), height(20.)], 100., "linear", &[0]);
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    p.apply(
        &scene(&[vec![1, 1], px(2, 12.), number(79, 90.), run, fade()]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    present_initial(&mut t, at, 80., 48., 1.);
    let shown = draw(&mut t, ms(50));
    same(&shown, &reference(30.));
    same(&draw(&mut t, ms(75)), &reference(25.));
    let resize = exit(keyframes(&[height(5.), height(10.)], 100., "linear", &[0]));
    p.apply(&set(4, 4, block(&[px(1, 4.), px(2, 5.), resize])), 1.)
        .unwrap()
        .install_at(&mut t, ms(80));
    p.apply_with_frame(&patch(4, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(90));
    same(&draw(&mut t, ms(90)), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(ms(100));
    let half = draw(&mut t, ms(150));
    same(&half, &reference(20.));
    assert_eq!(half.hits.target_at(half.viewport, 1., 27.75).unwrap().1, 3);
    assert!(half.hits.target_at(half.viewport, 1., 28.25).is_none());
    same(&draw(&mut t, ms(155)), &reference(19.));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(160));
    same(&draw(&mut t, ms(160)), &reference(20.));
    same(&shown, &reference(30.));
}

#[test]
fn an_implicit_column_fill_is_not_a_content_width_on_the_policy_or_installed_branch() {
    let at = Instant::now();
    let host = |policy| block(&[px(2, 20.), policy]);
    let explicit = || block(&[vec![1, 1], px(2, 20.), turn(90.)]);
    let demand = || block(&[vec![1, 0], px(2, 8.), color([0, 200, 0])]);
    for kind in [3, 8] {
        let scene = |attrs| {
            upload(&[
                node(1, 4, block(&[px(1, 80.), px(2, 48.)]), &[2]),
                node(2, kind, attrs, &[3]),
                node(3, 4, demand(), &[]),
            ])
        };
        let mut d = Tree::default();
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let start = scene(host(fade()));
        d.upload(&start).unwrap();
        p.apply(&start, 1.).unwrap().install_at(&mut t, at);
        let shown = draw(&mut t, at);
        let bad = set(2, kind, host(turn(90.)));
        assert!(p.apply(&bad, 1.).err().unwrap().contains("automatic fill"));
        assert!(d.patch(&bad).unwrap_err().contains("automatic fill"));
        assert_eq!(d.encode(), start);
        let retry = set(2, kind, explicit());
        d.patch(&retry).unwrap();
        p.apply(&retry, 1.).unwrap().install_at(&mut t, at);
        let remove = patch(2, 0, &[]);
        assert!(
            p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
                .err()
                .unwrap()
                .contains("automatic fill")
        );
        let accepted = draw(&mut t, at);
        p.apply_with_frame(&remove, 1., None, accepted.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        same(&draw(&mut t, at), &accepted.rasterize().unwrap());
    }
}

#[test]
fn an_unshown_fixed_box_cannot_replace_the_installed_cross_offer_and_packing_rule() {
    let at = Instant::now();
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    let panel = |field| block(&[vec![1, 1], vec![2, 0], field]);
    let start = packed(1, panel(fade()));
    p.apply(&start, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let policy = |field| set(2, 14, block(&[px(1, 12.), px(2, 10.), field]));
    let remove = patch(2, 0, &[]);
    for axis in [1, 2] {
        let key = |n| block(&[px(axis, n), number(79, 90.)]);
        let resize = exit(keyframes(&[key(5.), key(10.)], 100., "linear", &[0]));
        p.apply(&policy(resize), 1.).unwrap().install_at(&mut t, at);
        assert!(
            p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
                .err()
                .unwrap()
                .contains("installed pixel axes")
        );
    }
    p.apply(&policy(turn(180.)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    for (ms, height, scale) in [
        (25, 48., 1.),
        (25, 20., 1.),
        (50, 20., 1.25),
        (100, 32., 1.),
    ] {
        let now = at + Duration::from_millis(ms);
        let resize = set(1, 1, block(&[px(1, 80.), px(2, height)]));
        p.apply(&resize, scale).unwrap().install_at(&mut t, now);
        t.sample_motion(now);
        t.refresh(80., 48., scale).unwrap();
        let sample = t.seal().unwrap();
        let mut reference = Tree::default();
        reference
            .upload_scaled(&packed(1, panel(number(79, ms as f64 * 1.8))), scale)
            .unwrap();
        reference.patch(&resize).unwrap();
        reference.refresh(80., 48., scale).unwrap();
        same(&sample, &reference.seal().unwrap().rasterize().unwrap());
    }
    same(
        &shown,
        &pack_reference(1, panel(fade())).rasterize().unwrap(),
    );
}

#[test]
fn a_natural_width_cannot_supply_width_keys_or_hide_a_bounded_expression() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let mut d = Tree::default();
    let start = packed(1, block(&[vec![1, 1], px(2, 30.), fade()]));
    d.upload(&start).unwrap();
    p.apply(&start, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    for attrs in [
        block(&[shrink()]),
        block(&[vec![1, 1], vec![2, 1], shrink()]),
        block(&[vec![1, 4, 1, 1], vec![2, 1], turn(90.)]),
        block(&[vec![1, 1], vec![2, 0], shrink()]),
        block(&[vec![1, 4, 1, 1], vec![2, 0], turn(90.)]),
        block(&[vec![1, 1], vec![2, 4, 0, 0], turn(90.)]),
        block(&[vec![1, 0], vec![2, 0], turn(90.)]),
        block(&[vec![1, 4, 1, 1], px(2, 30.), turn(90.)]),
        block(&[px(2, 30.), shrink()]),
        block(&[vec![1, 1], px(2, 30.), shrink()]),
    ] {
        let bad = set(2, 14, attrs);
        assert!(p.apply(&bad, 1.).err().unwrap().contains("pixel axis"));
        assert!(d.patch(&bad).unwrap_err().contains("pixel axis"));
        assert_eq!(d.encode(), start);
    }
    let remove = patch(2, 0, &[]);
    p.apply(&set(2, 14, block(&[px(1, 12.), px(2, 30.), shrink()])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    assert!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap()
            .contains("installed pixel axes")
    );
    p.apply(&set(2, 14, block(&[px(2, 12.), turn(90.)])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    for (ms, angle, scale) in [(50, 45., 1.), (50, 45., 1.25), (100, 90., 1.)] {
        let mut reference = Tree::default();
        reference
            .upload_scaled(
                &packed(1, block(&[vec![1, 1], px(2, 30.), number(79, angle)])),
                scale,
            )
            .unwrap();
        reference.refresh(80., 48., scale).unwrap();
        t.sample_motion(at + Duration::from_millis(ms));
        t.refresh(80., 48., scale).unwrap();
        same(
            &t.seal().unwrap(),
            &reference.seal().unwrap().rasterize().unwrap(),
        );
    }
}

#[test]
fn a_content_height_cannot_supply_a_pixel_height_key_on_either_declaration() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let mut d = Tree::default();
    let start = row(card(22., &[fade()]));
    d.upload(&start).unwrap();
    p.apply(&start, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let height = |h| block(&[number(79, 90.), px(2, h)]);
    let resize = exit(keyframes(&[height(10.), height(5.)], 100., "linear", &[0]));
    for attrs in [
        card(22., &[resize.clone(), vec![2, 1]]),
        card(22., std::slice::from_ref(&resize)),
        card(22., &[vec![2, 0], resize.clone()]),
        block(&[vec![1, 0], vec![2, 1], shrink()]),
    ] {
        let bad = set(2, 7, attrs);
        assert!(p.apply(&bad, 1.).err().unwrap().contains("pixel axis"));
        assert!(d.patch(&bad).unwrap_err().contains("pixel axis"));
        assert_eq!(d.encode(), start);
    }
    let remove = patch(2, 0, &[]);
    p.apply(&set(2, 7, card(22., &[px(2, 10.), resize])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    assert!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap()
            .contains("installed pixel axes")
    );
    p.apply(&set(2, 7, card(46., &[turn(90.)])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    same(
        &draw(&mut t, at + Duration::from_millis(100)),
        &ordinary(card(22., &[number(79, 90.)])).rasterize().unwrap(),
    );
}
