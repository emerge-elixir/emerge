use super::*;

fn shadow(inset: bool, geometry: [f64; 4], ink: Bytes) -> Bytes {
    geometry
        .into_iter()
        .flat_map(f64::to_be_bytes)
        .chain(ink)
        .chain([u8::from(inset)])
        .collect()
}
fn solid(c: [u8; 4]) -> Bytes {
    [1].into_iter().chain(c).collect()
}
fn ramp(colors: &[[u8; 4]], angle: f64) -> Bytes {
    materials::gradient(colors, angle)[1..].to_vec()
}
fn stack(slots: &[Bytes]) -> Bytes {
    [vec![52, slots.len() as u8], slots.concat()].concat()
}
fn table(rows: &[Bytes]) -> Bytes {
    keyframes(
        &rows
            .iter()
            .map(|r| block(std::slice::from_ref(r)))
            .collect::<Vec<_>>(),
        100.,
        "linear",
        &[0],
    )
}
fn card(fields: &[Bytes]) -> Bytes {
    block(
        &[
            &[
                px(1, 32.),
                px(2, 24.),
                vec![40, 1],
                [vec![13, 0], 4f64.to_be_bytes().to_vec()].concat(),
            ][..],
            fields,
        ]
        .concat(),
    )
}
fn doc(fields: &[Bytes]) -> Bytes {
    upload(&[
        node(1, 4, block(&[px(1, 80.), px(2, 48.)]), &[2]),
        node(2, 4, card(fields), &[]),
    ])
}
fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(80., 48., 1.).unwrap();
    t.seal().unwrap()
}
fn reference(fields: &[Bytes]) -> Vec<u8> {
    let mut d = Tree::default();
    d.upload(&doc(fields)).unwrap();
    draw(&mut d, Instant::now()).rasterize().unwrap()
}
fn same(frame: &paint::Scene, expected: &[u8]) {
    let actual = frame.rasterize().unwrap();
    assert_eq!(actual.len(), expected.len());
    if let Some((i, (a, b))) = actual
        .iter()
        .zip(expected)
        .enumerate()
        .find(|(_, (a, b))| a != b)
    {
        panic!("channel {i}: got {a}, expected {b}");
    }
}
fn blend(frame: &paint::Scene, a: &[u8], b: &[u8]) {
    for (i, ((x, y), z)) in a.iter().zip(b).zip(frame.rasterize().unwrap()).enumerate() {
        let avg = (u16::from(*x) + u16::from(*y)).div_ceil(2);
        assert!(
            avg.abs_diff(u16::from(z)) <= 2,
            "channel {i}: expected {avg} got {z}"
        );
    }
}

#[test]
fn interrupted_shadow_gradients_keep_the_installed_phase_then_lift_and_crossfade() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let make = |ink| stack(&[shadow(false, [10., 8., 0., 0.], ink)]);
    let a = make(ramp(&[[200, 0, 0, 255], [0, 200, 0, 155]], 0.));
    let b = make(ramp(&[[0, 0, 200, 255], [200, 0, 0, 255]], 90.));
    let c = make(ramp(
        &[[0, 255, 255, 255], [0, 0, 255, 155], [0, 255, 0, 255]],
        180.,
    ));
    let d = make(solid([200, 0, 100, 255]));
    let displayed = make(ramp(&[[100, 0, 100, 255], [100, 100, 0, 205]], 45.));
    let paired = make(ramp(&[[50, 0, 150, 255], [150, 50, 0, 230]], 67.5));
    let lifted = make(ramp(
        &[
            [100, 128, 178, 255],
            [100, 0, 178, 205],
            [100, 128, 50, 255],
        ],
        180.,
    ));
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&doc(&[table(&[a, b.clone()]), fade()]), 1.)
        .unwrap()
        .install_at(&mut t, at);
    present_initial(&mut t, at, 80., 48., 1.);
    let shown = draw(&mut t, ms(50));
    same(&shown, &reference(&[displayed]));
    assert_ne!(
        draw(&mut t, ms(75)).rasterize().unwrap(),
        shown.rasterize().unwrap()
    );
    let rows = [stack(&[]), b.clone(), c.clone(), d.clone()].map(|k| block(&[k]));
    let policy = exit(keyframes(&rows, 300., "linear", &[0]));
    p.apply(&set(2, 4, card(&[policy])), 1.)
        .unwrap()
        .install_at(&mut t, ms(80));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(90));
    same(&draw(&mut t, ms(90)), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(ms(100));
    let first = draw(&mut t, ms(150));
    let second = draw(&mut t, ms(250));
    let third = draw(&mut t, ms(350));
    let end = draw(&mut t, ms(400));
    same(&first, &reference(&[paired]));
    blend(&second, &reference(&[b]), &reference(&[c]));
    same(&third, &reference(&[lifted]));
    same(&end, &reference(&[d]));
}

#[test]
fn enclosing_cut_freezes_both_a_crossfade_and_an_unmatched_gradient_under_opacity() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let make = |n: usize| {
        stack(&[
            shadow(
                false,
                [16., 0., 0., 0.],
                ramp(&vec![[n as u8, 30, 200, 190]; n], 90.),
            ),
            shadow(
                true,
                [8., 4., 0., 0.],
                ramp(&[[255, 0, 0, 255], [0, 255, 0, 255]], 0.),
            ),
        ])
    };
    let dest = stack(&[shadow(
        false,
        [16., 0., 0., 0.],
        ramp(&[[20, 255, 30, 230]; 256], 45.),
    )]);
    let a = make(255);
    let doc = |s, policy| {
        upload(&[
            node(1, 4, block(&[]), &[2]),
            node(2, 4, block(&[fade()]), &[3]),
            node(3, 4, card(&[s, policy, number(35, 0.6)]), &[]),
        ])
    };
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    p.apply(&doc(a, exit(table(&[stack(&[]), dest]))), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    let half = draw(&mut t, ms(50));
    let pixels = half.rasterize().unwrap();
    assert_ne!(draw(&mut t, ms(75)).rasterize().unwrap(), pixels);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(80));
    let frozen = draw(&mut t, ms(80));
    same(&frozen, &pixels);
    same(&half, &pixels);
    assert_eq!(
        frozen.dither_policy().unwrap(),
        half.dither_policy().unwrap()
    );
}

#[test]
fn all_255_slots_can_change_phase_then_leave_an_empty_stack_without_truncation() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let slots = |inset, alpha| {
        stack(
            &(0..255)
                .map(|i| {
                    shadow(
                        inset,
                        if inset {
                            [6., 0., 0., 0.]
                        } else {
                            [24., 0., 0., 0.]
                        },
                        solid([i, 0, 200, if i == 254 { alpha } else { 0 }]),
                    )
                })
                .collect::<Vec<_>>(),
        )
    };
    let policy = exit(table(&[slots(false, 100), slots(true, 200), stack(&[])]));
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&doc(&[slots(false, 200), policy]), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    let half = stack(&[
        shadow(false, [24., 0., 0., 0.], solid([254, 0, 200, 100])),
        shadow(true, [6., 0., 0., 0.], solid([254, 0, 200, 100])),
    ]);
    same(&draw(&mut t, ms(25)), &reference(&[half]));
    same(&draw(&mut t, ms(50)), &reference(&[slots(true, 200)]));
    same(&draw(&mut t, ms(75)), &reference(&[slots(true, 100)]));
    same(&draw(&mut t, ms(100)), &reference(&[]));
}

#[test]
fn a_new_shadow_destination_must_fit_the_installed_scale_at_removal() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&doc(&[number(78, 4.), fade()]), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let policy = |x| {
        exit(table(&[
            stack(&[]),
            stack(&[shadow(false, [x, 0., 0., 0.], solid([200, 0, 0, 255]))]),
        ]))
    };
    p.apply(&set(2, 4, card(&[policy(3e37)])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let remove = patch(2, 0, &[]);
    let err = p
        .apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .err()
        .expect("shadow paint bounds must fit the installed scale");
    assert!(err.contains("device range"));
    p.apply(&set(2, 4, card(&[policy(2.)])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &shown.rasterize().unwrap());
}

#[test]
fn invalid_and_oversized_shadow_rows_reject_in_both_ingresses_and_allow_retry() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let simple = stack(&[shadow(false, [0.; 4], solid([200, 0, 0, 255]))]);
    let large = stack(&[shadow(true, [0.; 4], ramp(&[[0; 4]; 257], 0.))]);
    let policy = |index, ink| {
        let mut keys = vec![block(std::slice::from_ref(&simple)); 33];
        keys[index] = block(&[ink]);
        exit(keyframes(&keys, 320., "linear", &[0]))
    };
    let valid = policy(32, stack(&[]));
    let initial = doc(&[large.clone(), fade()]);
    let mut d = Tree::default();
    d.upload(&initial).unwrap();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&initial, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    for (fields, reason) in [
        (vec![policy(1, stack(&[]))], "stride"),
        (vec![policy(32, large.clone())], "exceeds 256 stops"),
        (
            vec![valid.clone(), state(46, std::slice::from_ref(&large))],
            "exceeds 256 stops",
        ),
        (vec![valid.clone(), large], "exceeds 256 stops"),
        (
            vec![policy(
                32,
                stack(&[shadow(false, [0., 0., -1., 0.], solid([0; 4]))]),
            )],
            "non-negative",
        ),
        (vec![policy(32, vec![52, 1, 1])], "truncated"),
    ] {
        let bad = set(2, 4, card(&fields));
        assert!(d.patch(&bad).unwrap_err().contains(reason));
        assert!(p.apply(&bad, 1.).err().unwrap().contains(reason));
        assert_eq!(d.encode(), initial);
    }
    let good = set(2, 4, card(&[simple, valid]));
    d.patch(&good).unwrap();
    p.apply(&good, 1.).unwrap().install_at(&mut t, at);
    let remove = patch(2, 0, &[]);
    assert!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap()
            .contains("exceeds 256 stops")
    );
    let accepted = draw(&mut t, at);
    p.apply_with_frame(&remove, 1., None, accepted.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    same(&draw(&mut t, at), &accepted.rasterize().unwrap());
    t.motion_endpoints().observe(at);
    same(
        &draw(&mut t, ms(315)),
        &reference(&[stack(&[shadow(false, [0.; 4], solid([200, 0, 0, 128]))])]),
    );
}

#[test]
fn selected_shadows_survive_style_release_and_share_a_clock_with_independent_ink_and_pose() {
    use interaction::styles::{Inbox, Selection};
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let slot = |x: u8| {
        stack(&[shadow(
            false,
            [f64::from(x), 2., 2., -1.],
            solid([200, x, 20, 230]),
        )])
    };
    let base = |x| {
        vec![
            slot(x),
            color([50, x, 50]),
            number(33, f64::from(x)),
            number(35, 0.8),
        ]
    };
    let mut end = base(40);
    end.reverse();
    let policy = exit(keyframes(
        &[block(&base(0)), block(&end)],
        100.,
        "linear",
        &[0],
    ));
    for (mask, x) in [(1, 8), (3, 16), (7, 24)] {
        let fields = [
            state(46, &base(8)),
            state(59, &base(16)),
            state(60, &base(24)),
            policy.clone(),
        ];
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(&doc(&fields), 1.).unwrap().install_at(&mut t, at);
        let first = draw(&mut t, at);
        let id = first.hits.target_at(first.viewport, 5., 5.).unwrap().0;
        let inbox = Inbox::default();
        let mut s = Selection {
            focus: (mask & 2 != 0).then_some(id),
            down: (mask & 4 != 0).then_some(id),
            ..Default::default()
        };
        s.over.push(id);
        inbox.post(&s);
        assert!(inbox.collect(&mut t, true));
        let shown = draw(&mut t, at);
        same(&shown, &reference(&base(x)));
        inbox.post(&Selection::default());
        assert!(inbox.collect(&mut t, true));
        drop(draw(&mut t, ms(1)));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(2));
        same(&draw(&mut t, ms(2)), &shown.rasterize().unwrap());
        t.motion_endpoints().observe(ms(2));
        same(&draw(&mut t, ms(52)), &reference(&base((40 + x) / 2)));
        same(&draw(&mut t, ms(102)), &reference(&base(40)));
    }
}

#[test]
fn pair_each_phase_in_order_and_fade_only_its_unmatched_slots() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let panels = |u: f64| {
        let v = (200. * u) as u8;
        let outer = shadow(
            false,
            [10. + 10. * u, 5., 4. + 4. * u, 2. * u],
            solid([200 - v, 0, v, 255]),
        );
        let inner = shadow(true, [4., 2. * u, 0., 1.], solid([v, 200 - v, 40, 255]));
        let extra = shadow(false, [30., 16., 0., 0.], solid([70, 200, 40, 200 - v]));
        let inset = shadow(true, [0., -4., 0., 1.], solid([255, 0, 80, v]));
        match v {
            0 => stack(&[outer, inner, extra]),
            200 => stack(&[inner, outer, inset]),
            _ => stack(&[outer, extra, inner, inset]),
        }
    };
    for headroom in [0, 80] {
        let mut t = Tree::for_session(headroom);
        let mut p = Publisher::new(headroom);
        let policy = exit(table(&[stack(&[]), panels(1.)]));
        let tree = doc(&[panels(0.), color([20, 30, 40]), policy]);
        p.apply(&tree, 1.).unwrap().install_at(&mut t, at);
        let shown = draw(&mut t, at);
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        let first = draw(&mut t, at);
        t.motion_endpoints().observe(at);
        let quarter = draw(&mut t, ms(25));
        let half = draw(&mut t, ms(50));
        let end = draw(&mut t, ms(100));
        for (frame, u) in [(&first, 0.), (&quarter, 0.25), (&half, 0.5), (&end, 1.)] {
            same(frame, &reference(&[panels(u), color([20, 30, 40])]));
            assert!(frame.hits.target_at(frame.viewport, 5., 5.).is_none());
        }
        assert!(shown.hits.target_at(shown.viewport, 5., 5.).is_some());
        same(&shown, &first.rasterize().unwrap());
    }
}
