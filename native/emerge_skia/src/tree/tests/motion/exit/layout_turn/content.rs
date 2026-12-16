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
        card(22., &[vec![2, 0], turn(90.)]),
        block(&[vec![1, 0], vec![2, 1], shrink()]),
    ] {
        let bad = set(2, 7, attrs);
        assert!(p.apply(&bad, 1.).err().unwrap().contains("pixel width"));
        assert!(d.patch(&bad).unwrap_err().contains("pixel width"));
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
            .contains("installed pixel width")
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
