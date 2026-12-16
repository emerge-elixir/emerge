use super::*;

fn padding(px: f64) -> Bytes {
    [vec![3, 0], px.to_be_bytes().to_vec()].concat()
}

fn badge(parent: u8, attrs: Bytes, click: bool) -> Bytes {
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
        node(2, 4, attrs, &[4]),
        node(
            4,
            4,
            block(&[
                px(1, 30.),
                px(2, 10.),
                color([255, 0, 0]),
                vec![40, u8::from(click)],
            ]),
            &[],
        ),
        peer(3, [0, 0, 200]),
    ])
}

fn ordinary(wire: Bytes, scale: f32) -> paint::Scene {
    let mut t = Tree::default();
    t.upload_scaled(&wire, scale).unwrap();
    t.refresh(80., 48., scale).unwrap();
    t.seal().unwrap()
}

#[test]
fn unkeyed_lengths_keep_their_ordinary_local_basis_and_sibling_allocation() {
    use crate::tree::tests::{bounded::bound, weighted::weight};
    let at = Instant::now();
    let key = |u: f64| {
        [
            number(79, 180. * u),
            padding(4. * u),
            number(78, 1. + 0.25 * u),
        ]
    };
    for (parent, main) in [(1, 1), (3, 2)] {
        let cross = 3 - main;
        let cap = [vec![main, 4, 1], number(2, 16.)].concat();
        let floor = [vec![main, 5, 1], number(2, 22.)].concat();
        for lengths in [
            [vec![main, 0], px(cross, 12.)],
            [weight(main, 2.), vec![cross, 0]],
            [vec![main, 4, 1, 0], vec![cross, 1]],
            [
                bound(main, 4, 18., Some(2.), true),
                bound(cross, 4, 24., None, false),
            ],
            [cap, vec![cross, 4, 1, 1]],
            [floor, vec![cross, 0]],
        ] {
            let scene = |fields: &[Bytes], click| {
                badge(parent, block(&[lengths.as_slice(), fields].concat()), click)
            };
            let policy = exit(keyframes(
                &[block(&key(0.75)), block(&key(1.))],
                100.,
                "linear",
                &[0],
            ));
            for headroom in [0, 80] {
                let mut t = Tree::for_session(headroom);
                let mut p = Publisher::new(headroom);
                let start = scene(std::slice::from_ref(&policy), true);
                let initial = ordinary(start.clone(), 1.);
                p.apply(&start, 1.).unwrap().install_at(&mut t, at);
                let shown = draw(&mut t, at);
                same(&shown, &initial.rasterize().unwrap());
                p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                    .unwrap()
                    .install_at(&mut t, at);
                same(&draw(&mut t, at), &shown.rasterize().unwrap());
                t.motion_endpoints().observe(at);
                let frames =
                    [25, 50, 75, 100].map(|ms| draw(&mut t, at + Duration::from_millis(ms)));
                for (i, s) in frames.iter().enumerate() {
                    // Omit the departing listener in the ordinary oracle so
                    // overlapping peers underneath it are still pickable.
                    let expected = ordinary(scene(&key((i + 1) as f64 / 4.), false), 1.);
                    same(s, &expected.rasterize().unwrap());
                    for n in 0..if main == 1 { 80 } else { 48 } {
                        let v = n as f32 + 0.25;
                        let (x, y) = if main == 1 { (v, 2.) } else { (2., v) };
                        let hit = |s: &paint::Scene| {
                            s.hits
                                .target_at(s.viewport, x, y)
                                .map(|(_, id, x, y)| (id, x, y))
                        };
                        assert_eq!(hit(s), hit(&expected));
                    }
                }
                same(&shown, &initial.rasterize().unwrap());
            }
        }
    }
}

#[test]
fn an_installed_content_cap_uses_its_own_formula_during_a_pixel_resize() {
    let at = Instant::now();
    let panel = |fields: &[Bytes]| {
        badge(
            1,
            block(&[&[color([200, 200, 0]), vec![1, 4, 1, 0]][..], fields].concat()),
            false,
        )
    };
    let start = panel(&[px(2, 12.), fade()]);
    let key = |u: f64| [px(2, 12. + 8. * u), number(79, 90. * u), padding(4. * u)];
    let policy = exit(keyframes(
        &[block(&key(1.)), block(&key(1.))],
        100.,
        "linear",
        &[0],
    ));
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    p.apply(&start, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    // The policy has no formula and the bytes at the installed span differ.
    p.apply(&set(2, 4, block(&[px(1, 4.), px(2, 6.), policy])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    for (ms, scale) in [(25, 1.), (50, 1.25), (75, 1.), (100, 1.)] {
        t.sample_motion(at + Duration::from_millis(ms));
        t.refresh(80., 48., scale).unwrap();
        let expected = ordinary(panel(&key(ms as f64 / 100.)), scale);
        same(&t.seal().unwrap(), &expected.rasterize().unwrap());
    }
}

#[test]
fn a_future_turn_cannot_close_a_cycle_between_packed_width_and_a_height_share() {
    let at = Instant::now();
    let parent = |w| block(&[w, px(2, 48.)]);
    let scene = |width, field| {
        upload(&[
            node(1, 3, parent(width), &[2, 3]),
            node(
                2,
                4,
                block(&[vec![1, 0], px(2, 10.), color([200, 0, 0]), field]),
                &[],
            ),
            node(3, 14, block(&[vec![1, 1], vec![2, 0]]), &[4, 5]),
            node(
                4,
                4,
                block(&[px(1, 20.), px(2, 18.), color([0, 200, 0])]),
                &[],
            ),
            node(
                5,
                4,
                block(&[px(1, 20.), px(2, 18.), color([0, 0, 200])]),
                &[],
            ),
        ])
    };
    // The full turn starts and ends upright. Only intermediate samples
    // make the packed width an input to the other child's occupied height.
    let mut d = Tree::default();
    let error = d.upload(&scene(vec![1, 1], number(79, 45.))).unwrap_err();
    assert!(error.contains("before its height is assigned"), "{error}");
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    p.apply(&scene(vec![1, 1], turn(360.)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let remove = patch(2, 0, &[]);
    assert_eq!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap(),
        error
    );
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    p.apply(&set(1, 3, parent(px(1, 36.))), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    draw(&mut t, at);
    t.motion_endpoints().observe(at);
    let sample = draw(&mut t, at + Duration::from_millis(25));
    same(
        &sample,
        &ordinary(scene(px(1, 36.), number(79, 90.)), 1.)
            .rasterize()
            .unwrap(),
    );
    assert_eq!(
        p.apply(&set(1, 3, parent(vec![1, 1])), 1.).err().unwrap(),
        error
    );
}

#[test]
fn a_content_row_remeasures_text_and_gaps_at_each_scale_even_after_a_display_change() {
    let at = Instant::now();
    let scene = |fields: &[Bytes]| {
        upload(&[
            node(1, 4, block(&[]), &[2]),
            node(
                2,
                1,
                block(&[px(1, 80.), px(2, 48.), fade(), number(16, 8.)]),
                &[3, 4],
            ),
            node(3, 1, block(fields), &[5, 6]),
            node(
                4,
                4,
                block(&[vec![1, 0], vec![2, 0], vec![40, 1], color([0, 0, 255])]),
                &[],
            ),
            node(5, 5, text("Hi"), &[]),
            node(
                6,
                4,
                block(&[px(1, 6.), px(2, 6.), color([255, 0, 0])]),
                &[],
            ),
        ])
    };
    let key = |u: f64| {
        [
            number(79, -180. * u),
            number(78, 1. + 0.5 * u),
            number(4, 4. * u),
            number(16, 8. + 4. * u),
            number(49, u),
            padding(2. * u),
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
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    let start = scene(&[vec![1, 1], vec![2, 1], fade()]);
    p.apply(&start, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    // Neither the newer fixed box nor its font size reached the display.
    p.apply(
        &set(
            3,
            1,
            block(&[px(1, 5.), px(2, 9.), number(16, 20.), policy]),
        ),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    let compare = |t: &mut Tree, ms, scale| {
        let u = ms as f64 / 100.;
        let expected = ordinary(
            scene(&[&[vec![1, 1], vec![2, 1]][..], &key(u)].concat()),
            scale,
        );
        t.sample_motion(at + Duration::from_millis(ms));
        t.refresh(80., 48., scale).unwrap();
        let s = t.seal().unwrap();
        same(&s, &expected.rasterize().unwrap());
        for x in 0..80 {
            let hit = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, x as f32 + 0.25, 1.)
                    .map(|r| r.1)
            };
            assert_eq!(hit(&s), hit(&expected));
        }
        s
    };
    compare(&mut t, 25, 1.);
    compare(&mut t, 25, 1.25);
    let half = compare(&mut t, 50, 1.);
    compare(&mut t, 75, 1.);
    let cut = at + Duration::from_millis(80);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, cut);
    same(&draw(&mut t, cut), &half.rasterize().unwrap());
    same(&shown, &ordinary(start, 1.).rasterize().unwrap());
}

#[test]
fn an_inline_text_turn_reserves_the_whole_phrase_and_moves_a_live_inline_block() {
    let at = Instant::now();
    let scene = |field| {
        upload(&[
            node(1, 7, block(&[px(1, 38.), number(16, 9.)]), &[2, 3]),
            node(
                2,
                5,
                block(&[text("Hi Hi Hi")[2..].to_vec(), vec![40, 1], field]),
                &[],
            ),
            node(
                3,
                4,
                block(&[px(1, 11.), px(2, 7.), color([0, 200, 0]), vec![40, 1]]),
                &[4],
            ),
            node(4, 6, block(&[]), &[]),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&scene(turn(360.)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    for ms in [10, 25, 50, 75, 100] {
        let expected = ordinary(scene(number(79, 3.6 * ms as f64)), 1.);
        let s = draw(&mut t, at + Duration::from_millis(ms));
        same(&s, &expected.rasterize().unwrap());
        for y in 0..48 {
            for x in 0..38 {
                let hit = |s: &paint::Scene| {
                    s.hits
                        .target_at(s.viewport, x as f32 + 0.5, y as f32 + 0.5)
                        .map(|r| r.1)
                };
                assert_eq!(hit(&s), hit(&expected).filter(|id| *id != 2));
            }
        }
    }
}

#[test]
fn a_badge_measures_both_content_axes_before_turning_and_dividing_the_remainder() {
    let at = Instant::now();
    for headroom in [0, 80] {
        for (parent, size) in [
            (1, vec![]),
            (3, vec![vec![1, 1], vec![2, 1]]),
            (1, vec![vec![1, 1]]),
            (3, vec![vec![2, 1]]),
        ] {
            let panel = |fields: &[Bytes]| {
                block(
                    &[
                        size.as_slice(),
                        &[color([255, 200, 0]), vec![40, 1]],
                        fields,
                    ]
                    .concat(),
                )
            };
            let key = |u: f64| [number(79, 90. * u), padding(4. * u)];
            let policy = exit(keyframes(
                &[block(&key(0.75)), block(&key(1.))],
                100.,
                "linear",
                &[0],
            ));
            let wire = badge(parent, panel(&[policy]), true);
            let initial = ordinary(wire.clone(), 1.);
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            let shown = draw(&mut t, at);
            same(&shown, &initial.rasterize().unwrap());
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            same(&draw(&mut t, at), &shown.rasterize().unwrap());
            t.motion_endpoints().observe(at);
            let frames = [25, 50, 75, 100].map(|ms| draw(&mut t, at + Duration::from_millis(ms)));
            for (i, s) in frames.iter().enumerate() {
                let u = (i + 1) as f64 / 4.;
                let reference = ordinary(badge(parent, panel(&key(u)), true), 1.);
                same(s, &reference.rasterize().unwrap());
                let (w, h) = (30. + 8. * u, 10. + 8. * u);
                let (sin, cos) = (90. * u).to_radians().sin_cos();
                let (room, used) = if parent == 1 {
                    (80., w * cos + h * sin)
                } else {
                    (48., w * sin + h * cos)
                };
                let lead = ((room - used) * 0.5) as f32;
                let hit = |v| {
                    if parent == 1 {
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
