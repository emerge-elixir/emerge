use super::*;
use crate::tree::tests::boundaries::corners;

fn uniform(v: f64) -> Bytes {
    [14, 0].into_iter().chain(v.to_be_bytes()).collect()
}
fn each(v: [f64; 4]) -> Bytes {
    corners(14, v)
}
fn pad(v: [f64; 4]) -> Bytes {
    corners(3, v)
}
fn table(keys: &[Bytes]) -> Bytes {
    keyframes(
        &keys
            .iter()
            .map(|k| block(std::slice::from_ref(k)))
            .collect::<Vec<_>>(),
        100.,
        "linear",
        &[0],
    )
}
fn attrs(fixed: bool, fields: &[Bytes]) -> Bytes {
    let axes = if fixed {
        vec![px(1, 36.), px(2, 26.)]
    } else {
        vec![]
    };
    block(&[&axes[..], &[color([200, 0, 0]), vec![40, 1]], fields].concat())
}
fn doc(fixed: bool, fields: &[Bytes]) -> Bytes {
    upload(&[
        node(1, 1, block(&[px(1, 80.), px(2, 36.)]), &[2, 3]),
        node(2, 4, attrs(fixed, fields), &[4]),
        node(
            4,
            4,
            block(&[px(1, 12.), px(2, 8.), color([0, 200, 0])]),
            &[],
        ),
        node(
            3,
            4,
            block(&[vec![1, 0], px(2, 36.), vec![40, 1], color([0, 0, 200])]),
            &[],
        ),
    ])
}
fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(80., 36., 1.).unwrap();
    t.seal().unwrap()
}
fn reference(fixed: bool, fields: &[Bytes]) -> Bytes {
    let mut d = Tree::default();
    d.upload(&doc(fixed, fields)).unwrap();
    draw(&mut d, Instant::now()).rasterize().unwrap()
}
fn same(frame: &paint::Scene, expected: &[u8]) {
    let pixels = frame.rasterize().unwrap();
    assert_eq!(pixels.len(), expected.len());
    if let Some((i, (a, b))) = pixels
        .chunks_exact(4)
        .zip(expected.chunks_exact(4))
        .enumerate()
        .find(|(_, (a, b))| a != b)
    {
        panic!("at ({},{}): {a:?} != {b:?}", i % 80, i / 80)
    }
}
fn border(red: u8) -> Bytes {
    let mut ink = gradients::gradient(&[[red, 0, 180, 255], [0, red, 100, 255]], 90.);
    ink.remove(0);
    ink[0] = 15;
    ink
}

#[test]
fn interrupted_padding_and_width_follow_the_installed_clock_not_the_replacement_policy() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    for gradient in [false, true] {
        let fields = |u: f64| {
            let ink = if gradient {
                border((200. * u) as u8)
            } else {
                vec![15, 0, 0, 200, 200]
            };
            [
                pad([2. * u, 2., 4. * u, 6. - 4. * u]),
                each([2. + 2. * u, 4. * u, 2., 2. * u]),
                ink,
            ]
        };
        let row = |u| {
            let a = fields(u);
            block(&a[..if gradient { 3 } else { 2 }])
        };
        let spec = keyframes(&[row(0.), row(1.)], 100., "linear", &[0]);
        let mut base = vec![spec, fade()];
        if !gradient {
            base.push(fields(0.)[2].clone())
        };
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(&doc(false, &base), 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, 80., 36., 1.);
        let shown = draw(&mut t, ms(50));
        let start = reference(false, &fields(0.5));
        same(&shown, &start);
        drop(draw(&mut t, ms(75)));
        let next = attrs(
            false,
            &[
                pad([8.; 4]),
                uniform(5.),
                exit(table(&[uniform(9.), uniform(1.)])),
            ],
        );
        p.apply(&set(2, 4, next), 1.)
            .unwrap()
            .install_at(&mut t, ms(80));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(90));
        same(&draw(&mut t, ms(90)), &start);
        t.motion_endpoints().observe(ms(100));
        for (m, widths) in [(150, [2., 1.5, 1.5, 1.]), (200, [1.; 4])] {
            let mut expected = fields(0.5);
            expected[1] = each(widths);
            same(&draw(&mut t, ms(m)), &reference(false, &expected));
        }
        same(&shown, &start);
    }
}

#[test]
fn static_and_animated_padding_survive_a_width_too_large_for_subtraction() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let padding = pad([1., 2., 3., 4.]);
    let huge = each([0., 0., 0., 1e20]);
    for sampled in [false, true] {
        let source = if sampled {
            vec![table(&[pad([0.; 4]), pad([2., 4., 6., 8.])])]
        } else {
            vec![padding.clone()]
        };
        let mut t = Tree::for_session(80);
        let mut p = Publisher::new(80);
        let wire = doc(
            true,
            &[
                source,
                vec![huge.clone(), exit(table(&[uniform(10.), uniform(0.)]))],
            ]
            .concat(),
        );
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        present_initial(&mut t, at, 80., 36., 1.);
        let shown = draw(&mut t, ms(50));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(60));
        same(&draw(&mut t, ms(60)), &shown.rasterize().unwrap());
        t.motion_endpoints().observe(ms(60));
        same(
            &draw(&mut t, ms(160)),
            &reference(true, std::slice::from_ref(&padding)),
        );
    }
}

#[test]
fn installed_edge_priority_survives_release_and_border_ink_changes_independently() {
    use interaction::styles::{Inbox, Selection};
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let padding = pad([0., 1., 2., 3.]);
    let keys = exit(keyframes(
        &[
            block(&[border(20), uniform(1.), corners(13, [8.; 4])]),
            block(&[
                corners(13, [4., 8., 0., 4.]),
                each([4., 0., 2., 2.]),
                border(200),
            ]),
        ],
        100.,
        "linear",
        &[0],
    ));
    for (mask, x) in [(1, 2.), (3, 4.), (7, 6.)] {
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let wire = doc(
            true,
            &[
                padding.clone(),
                state(46, &[uniform(2.)]),
                state(59, &[uniform(4.)]),
                state(60, &[uniform(6.)]),
                border(0),
                keys.clone(),
            ],
        );
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        let first = draw(&mut t, at);
        let id = first.hits.target_at(first.viewport, 5., 5.).unwrap().0;
        let mut s = Selection {
            focus: (mask & 2 != 0).then_some(id),
            down: (mask & 4 != 0).then_some(id),
            ..Default::default()
        };
        s.over.push(id);
        let inbox = Inbox::default();
        inbox.post(&s);
        assert!(inbox.collect(&mut t, true));
        let shown = draw(&mut t, ms(1));
        same(
            &shown,
            &reference(true, &[padding.clone(), uniform(x), border(0)]),
        );
        inbox.post(&Selection::default());
        assert!(inbox.collect(&mut t, true));
        drop(draw(&mut t, ms(2)));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(5));
        same(&draw(&mut t, ms(5)), &shown.rasterize().unwrap());
        t.motion_endpoints().observe(ms(5));
        for (m, u) in [(55, 0.5), (105, 1.)] {
            let sides = each([4., 0., 2., 2.].map(|v| x + (v - x) * u));
            let radius = corners(13, [4. * u, 8. * u, 0., 4. * u]);
            same(
                &draw(&mut t, ms(m)),
                &reference(
                    true,
                    &[padding.clone(), sides, radius, border((200. * u) as u8)],
                ),
            );
        }
    }
}

#[test]
fn long_widths_check_every_operand_and_the_installed_padding_before_removal() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let mut d = Tree::default();
    let initial = doc(true, &[pad([0., 0., 0., 2e38]), fade()]);
    d.upload(&initial).unwrap();
    p.apply(&initial, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let long = |i, end| {
        let mut rows = vec![block(&[uniform(0.)]); 33];
        rows[i] = block(&[end]);
        exit(keyframes(&rows, 320., "linear", &[0]))
    };
    for (i, key, reason) in [
        (1, each([0.; 4]), "stride"),
        (32, each([0., 0., 0., -1.]), "non-negative"),
        (32, uniform(f64::INFINITY), "finite"),
        (32, vec![14, 2], "four-edge"),
        (32, each([0., 1e40, 0., 0.]), "device range"),
    ] {
        let bad = set(2, 4, attrs(true, &[long(i, key)]));
        assert!(d.patch(&bad).unwrap_err().contains(reason));
        assert_eq!(d.encode(), initial);
        assert!(p.apply(&bad, 1.).err().unwrap().contains(reason));
    }
    let large = long(32, each([1., 2., 3., 2e38]));
    let bad = set(2, 4, attrs(true, &[pad([0., 0., 0., 2e38]), large.clone()]));
    assert!(p.apply(&bad, 1.).err().unwrap().contains("device range"));
    p.apply(&set(2, 4, attrs(true, &[large])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let remove = patch(2, 0, &[]);
    assert!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap()
            .contains("device range")
    );
    let good = set(2, 4, attrs(true, &[long(32, each([2., 4., 0., 8.]))]));
    d.patch(&good).unwrap();
    p.apply(&good, 1.).unwrap().install_at(&mut t, at);
    let accepted = draw(&mut t, at);
    p.apply_with_frame(&remove, 1., None, accepted.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &accepted.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    same(
        &draw(&mut t, ms(315)),
        &reference(true, &[each([1., 2., 0., 4.])]),
    );
}

#[test]
fn cutting_a_shrinking_box_keeps_the_installed_geometry_and_border_pattern() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let scene = |style, fields: &[Bytes]| {
        upload(&[
            node(1, 4, block(&[px(1, 80.), px(2, 36.)]), &[2]),
            node(2, 4, block(&[fade()]), &[3]),
            node(
                3,
                4,
                attrs(
                    false,
                    &[
                        &[px(2, 26.), border(200), vec![51, style], pad([2.; 4])][..],
                        fields,
                    ]
                    .concat(),
                ),
                &[4],
            ),
            node(
                4,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 200, 0])]),
                &[],
            ),
        ])
    };
    let pose = |u: f64| [px(1, 50. - 20. * u), each([2. * u, 4. * u, 6. * u, 8. * u])];
    let policy = exit(keyframes(
        &[block(&[uniform(8.), px(1, 10.)]), block(&pose(1.))],
        100.,
        "linear",
        &[0],
    ));
    for style in 0..=2 {
        let reference = |u| {
            let mut d = Tree::default();
            d.upload(&scene(style, &pose(u))).unwrap();
            draw(&mut d, at).rasterize().unwrap()
        };
        let mut t = Tree::for_session(80);
        let mut p = Publisher::new(80);
        p.apply(&scene(style, &[policy.clone(), px(1, 50.)]), 1.)
            .unwrap()
            .install_at(&mut t, at);
        let shown = draw(&mut t, at);
        p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        same(&draw(&mut t, at), &reference(0.));
        t.motion_endpoints().observe(at);
        let half = draw(&mut t, ms(50));
        let pixels = reference(0.5);
        same(&half, &pixels);
        same(&draw(&mut t, ms(75)), &reference(0.75));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(80));
        same(&draw(&mut t, ms(80)), &pixels);
        same(&half, &pixels);
    }
}

#[test]
fn width_alone_changes_insets_but_never_supplies_color_or_an_input_route() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let padding = pad([1., 2., 3., 4.]);
    for headroom in [0, 80] {
        for fixed in [false, true] {
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            let policy = exit(table(&[uniform(9.), each([4., 2., 6., 8.]), uniform(2.)]));
            let wire = doc(fixed, &[padding.clone(), policy]);
            let first = reference(fixed, std::slice::from_ref(&padding));
            let mut d = Tree::default();
            d.upload(&wire).unwrap();
            same(&draw(&mut d, at), &first);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            let shown = draw(&mut t, at);
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            same(&draw(&mut t, at), &first);
            t.motion_endpoints().observe(at);
            let frames = [25, 50, 75, 100].map(|m| draw(&mut t, ms(m)));
            for (frame, key) in frames.iter().zip([
                [2., 1., 3., 4.],
                [4., 2., 6., 8.],
                [3., 2., 4., 5.],
                [2.; 4],
            ]) {
                same(frame, &reference(fixed, &[padding.clone(), each(key)]));
                let x = if fixed { 36. } else { 18. + key[1] + key[3] } as f32;
                assert!(frame.hits.target_at(frame.viewport, x - 0.5, 4.).is_none());
                let (_, id, u, v) = frame.hits.target_at(frame.viewport, x + 0.5, 4.).unwrap();
                assert_eq!((id, u, v), (3, 0.5, 4.));
            }
            same(&shown, &first);
        }
    }
}
