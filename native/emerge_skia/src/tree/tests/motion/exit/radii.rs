use super::*;
use crate::tree::tests::boundaries::corners;

fn uniform(value: f64) -> Bytes {
    [13, 0].into_iter().chain(value.to_be_bytes()).collect()
}
fn each(values: [f64; 4]) -> Bytes {
    corners(13, values)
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
fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(80., 10., 1.).unwrap();
    t.seal().unwrap()
}
fn reference(fields: &[Bytes]) -> Bytes {
    let mut t = Tree::default();
    t.upload(&strip(bar(fields))).unwrap();
    draw(&mut t, Instant::now()).rasterize().unwrap()
}
#[test]
fn an_interrupted_radius_uses_the_installed_corners_and_newer_destination() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let regular = table(&[each([0., 2., 4., 6.]), each([8., 6., 0., 4.])]);
    p.apply(&strip(bar(&[regular, fade()])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    present_initial(&mut t, at, 80., 10., 1.);
    let shown = draw(&mut t, ms(50));
    let start = reference(&[each([4., 4., 2., 5.])]);
    assert_eq!(shown.rasterize().unwrap(), start);
    assert_ne!(draw(&mut t, ms(75)).rasterize().unwrap(), start);
    let exit = exit(table(&[uniform(9.), uniform(0.)]));
    p.apply(&set_bar(bar(&[uniform(1.), exit])), 1.)
        .unwrap()
        .install_at(&mut t, ms(80));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(90));
    assert_eq!(draw(&mut t, ms(90)).rasterize().unwrap(), start);
    t.motion_endpoints().observe(ms(100));
    let half = draw(&mut t, ms(150));
    assert_eq!(draw(&mut t, ms(200)).rasterize().unwrap(), reference(&[]));
    assert_eq!(
        half.rasterize().unwrap(),
        reference(&[each([2., 2., 1., 2.5])])
    );
    assert_eq!(shown.rasterize().unwrap(), start);
}

#[test]
fn enclosing_cut_freezes_the_installed_corner_mask_width_gradient_and_turn() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let ink = |red| gradients::gradient(&[[red, 20, 30, 255], [0, red, 200, 255]], 0.);
    let doc = |fields: &[Bytes]| {
        upload(&[
            node(1, 4, block(&[px(1, 80.), px(2, 10.)]), &[2]),
            node(2, 4, block(&[px(1, 80.), px(2, 10.), fade()]), &[3]),
            node(
                3,
                4,
                block(
                    &[
                        &[
                            px(2, 10.),
                            corners(14, [1., 2., 1., 0.]),
                            vec![15, 0, 240, 240, 0],
                        ][..],
                        fields,
                    ]
                    .concat(),
                ),
                &[],
            ),
        ])
    };
    let pose = |u: f64| {
        [
            px(1, 40. - 20. * u),
            each([8. * u, 0., 6. * u, 4. * u]),
            ink((200. * u) as u8),
            number(33, 90. * u),
        ]
    };
    let reference = |u| {
        let mut d = Tree::default();
        d.upload(&doc(&pose(u))).unwrap();
        draw(&mut d, at).rasterize().unwrap()
    };
    let mut end = pose(1.);
    end.reverse();
    let policy = exit(keyframes(
        &[
            block(&[uniform(5.), number(33, 60.), ink(40), px(1, 4.)]),
            block(&end),
        ],
        100.,
        "linear",
        &[0],
    ));
    for headroom in [0, 80] {
        let mut t = Tree::for_session(headroom);
        let mut p = Publisher::new(headroom);
        p.apply(&doc(&[px(1, 40.), ink(0), policy.clone()]), 1.)
            .unwrap()
            .install_at(&mut t, at);
        let shown = draw(&mut t, at);
        p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        assert_eq!(draw(&mut t, at).rasterize().unwrap(), reference(0.));
        t.motion_endpoints().observe(at);
        let half = draw(&mut t, ms(50));
        let pixels = reference(0.5);
        assert_eq!(half.rasterize().unwrap(), pixels);
        assert_eq!(draw(&mut t, ms(75)).rasterize().unwrap(), reference(0.75));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(80));
        assert_eq!(draw(&mut t, ms(80)).rasterize().unwrap(), pixels);
        assert_eq!(half.rasterize().unwrap(), pixels);
    }
}

#[test]
fn all_radius_rows_and_the_installed_scale_are_checked_before_publication() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let mut d = Tree::default();
    let initial = strip(bar(&[number(78, 4.), fade()]));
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
        (32, uniform(f64::NAN), "finite"),
        (32, vec![13, 2], "four-edge"),
        (32, uniform(1e40), "device range"),
    ] {
        let bad = set_bar(bar(&[long(i, key)]));
        assert!(d.patch(&bad).unwrap_err().contains(reason));
        assert_eq!(d.encode(), initial);
        assert!(p.apply(&bad, 1.).err().unwrap().contains(reason));
    }
    let large = set_bar(bar(&[long(32, uniform(1e38))]));
    p.apply(&large, 1.).unwrap().install_at(&mut t, at);
    let remove = patch(2, 0, &[]);
    assert!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap()
            .contains("device range")
    );
    let good = set_bar(bar(&[long(32, each([8., 4., 0., 0.]))]));
    d.patch(&good).unwrap();
    check_strip(&mut d, 20);
    p.apply(&good, 1.).unwrap().install_at(&mut t, at);
    let accepted = draw(&mut t, at);
    p.apply_with_frame(&remove, 1., None, accepted.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    assert_eq!(
        draw(&mut t, at).rasterize().unwrap(),
        accepted.rasterize().unwrap()
    );
    t.motion_endpoints().observe(at);
    assert_eq!(
        draw(&mut t, ms(315)).rasterize().unwrap(),
        reference(&[each([4., 2., 0., 0.])])
    );
}

#[test]
fn corners_require_a_painted_box_and_regular_keys_keep_their_variant() {
    let mut d = Tree::default();
    let mut p = Publisher::new(0);
    let mixed = table(&[uniform(2.), each([0., 1., 2., 3.])]);
    let label = upload(&[
        node(1, 4, block(&[]), &[2]),
        node(
            2,
            5,
            block(&[text("no box")[2..].to_vec(), exit(mixed.clone())]),
            &[],
        ),
    ]);
    for (wire, reason) in [
        (label, "painted box"),
        (strip(bar(&[mixed])), "inconsistent animation keyframes"),
    ] {
        assert!(d.upload(&wire).unwrap_err().contains(reason));
        assert!(p.apply(&wire, 1.).err().unwrap().contains(reason));
    }
}

#[test]
fn mixed_corner_exits_from_square_preserve_the_peer_and_all_five_readers() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let wide = each([8., 0., 6., 2.]);
    for headroom in [0, 80] {
        let mut t = Tree::for_session(headroom);
        let mut p = Publisher::new(headroom);
        let policy = exit(table(&[uniform(20.), wide.clone(), uniform(4.)]));
        let wire = strip(bar(&[policy]));
        let mut d = Tree::default();
        d.upload(&wire).unwrap();
        check_strip(&mut d, 20);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        let shown = draw(&mut t, at);
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        let first = draw(&mut t, at);
        t.motion_endpoints().observe(at);
        assert_eq!(first.rasterize().unwrap(), shown.rasterize().unwrap());
        drop(first);
        let frames = [25, 50, 75, 100].map(|m| draw(&mut t, ms(m)));
        for (frame, key) in frames.iter().zip([
            each([4., 0., 3., 1.]),
            wide.clone(),
            each([6., 2., 5., 3.]),
            uniform(4.),
        ]) {
            assert_eq!(frame.rasterize().unwrap(), reference(&[key]));
            assert!(frame.hits.target_at(frame.viewport, 5., 5.).is_none());
            assert_eq!(frame.hits.target_at(frame.viewport, 20.5, 5.).unwrap().1, 3);
        }
        assert_eq!(shown.rasterize().unwrap(), reference(&[]));
    }
}
