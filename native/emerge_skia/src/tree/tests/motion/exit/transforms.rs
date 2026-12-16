use super::*;

fn pose(turn: f64, zoom: f64) -> [Bytes; 2] {
    [number(33, turn), number(34, zoom)]
}
fn depart(turn: f64, zoom: f64) -> Bytes {
    let [angle, scale] = pose(turn, zoom);
    exit(keyframes(
        &[block(&pose(-71., 3.)), block(&[scale, angle])],
        100.,
        "linear",
        &[0],
    ))
}
fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(80., 10., 1.).unwrap();
    t.seal().unwrap()
}
fn reference(fields: &[Bytes]) -> Vec<u8> {
    let mut t = Tree::default();
    t.upload(&strip(bar(fields))).unwrap();
    draw(&mut t, Instant::now()).rasterize().unwrap()
}
#[test]
fn paint_exits_keep_full_signed_turns_and_the_installed_slot_at_both_headrooms() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for headroom in [0, 80] {
        for (fields, start, end) in [
            (vec![], 0., 360.),
            (vec![number(33, 360.)], 360., 720.),
            (vec![number(33, -720.)], -720., -1080.),
        ] {
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            let tree = strip(bar(&[fields, vec![depart(end, 0.)]].concat()));
            let mut d = Tree::default();
            d.upload(&tree).unwrap();
            check_strip(&mut d, 20);
            p.apply(&tree, 1.).unwrap().install_at(&mut t, at);
            let shown = draw(&mut t, at);
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            let first = draw(&mut t, ms(20));
            t.motion_endpoints().observe(ms(20));
            let quarter = draw(&mut t, ms(45));
            let half = draw(&mut t, ms(70));
            let last = draw(&mut t, ms(120));
            for (scene, u) in [(&first, 0.), (&quarter, 0.25), (&half, 0.5), (&last, 1.)] {
                assert_eq!(
                    scene.rasterize().unwrap(),
                    reference(&pose(start + (end - start) * u, 1. - u))
                );
                assert!(scene.hits.target_at(scene.viewport, 10., 5.).is_none());
                assert_eq!(
                    scene
                        .hits
                        .target_at(scene.viewport, 22., 5.)
                        .map(|(_, i, x, y)| (i, x, y)),
                    Some((3, 2., 5.))
                );
            }
            assert_eq!(first.rasterize().unwrap(), shown.rasterize().unwrap());
            assert_eq!(shown.hits.target_at(shown.viewport, 10., 5.).unwrap().1, 2);
        }
    }
}

#[test]
fn a_single_exit_field_preserves_the_other_transform_and_later_keys() {
    let at = Instant::now();
    let turns = 360. * f64::from(1u32 << 30);
    for (field, base, targets, expected) in [
        (
            33,
            pose(turns + 30., 0.75),
            [turns + 150., turns + 390.],
            [pose(90., 0.75), pose(270., 0.75)],
        ),
        (
            34,
            pose(-45., 1.),
            [0., -1.],
            [pose(-45., 0.5), pose(-45., -0.5)],
        ),
    ] {
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let policy = exit(scalar_spec(
            field,
            &[8., targets[0], targets[1]],
            100.,
            "linear",
            &[0],
        ));
        let attrs = bar(&[base.to_vec(), vec![policy]].concat());
        p.apply(&strip(attrs), 1.).unwrap().install_at(&mut t, at);
        let shown = draw(&mut t, at);
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        assert_eq!(
            draw(&mut t, at).rasterize().unwrap(),
            shown.rasterize().unwrap()
        );
        t.motion_endpoints().observe(at);
        for (ms, fields) in [25, 75].into_iter().zip(expected) {
            let frame = draw(&mut t, at + Duration::from_millis(ms));
            assert_eq!(frame.rasterize().unwrap(), reference(&fields));
        }
    }
}

#[test]
fn selected_turns_survive_focus_press_and_a_later_uninstalled_style_change() {
    use interaction::styles::{Inbox, Selection};
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for (mask, turn, zoom) in [(1, 360., 1.), (3, 720., 0.75), (7, -360., 0.75)] {
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let fields = [
            state(46, &[number(33, 360.)]),
            state(59, &pose(720., 0.75)),
            state(60, &[number(33, -360.)]),
            depart(0., 0.25),
        ];
        p.apply(&strip(bar(&fields)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        let initial = draw(&mut t, at);
        let id = initial.hits.target_at(initial.viewport, 10., 5.).unwrap().0;
        let inbox = Inbox::default();
        let mut selection = Selection {
            focus: (mask & 2 != 0).then_some(id),
            down: (mask & 4 != 0).then_some(id),
            ..Default::default()
        };
        selection.over.push(id);
        inbox.post(&selection);
        assert!(inbox.collect(&mut t, true));
        let shown = draw(&mut t, at);
        inbox.post(&Selection::default());
        assert!(inbox.collect(&mut t, true));
        drop(draw(&mut t, ms(1)));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(2));
        assert_eq!(
            draw(&mut t, ms(2)).rasterize().unwrap(),
            reference(&pose(turn, zoom))
        );
        t.motion_endpoints().observe(ms(2));
        assert_eq!(
            draw(&mut t, ms(12)).rasterize().unwrap(),
            reference(&pose(turn * 0.9, zoom * 0.9 + 0.025))
        );
    }
}

#[test]
fn mixed_ink_and_size_exits_use_the_moving_center_and_freeze_on_an_enclosing_cut() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let ramp = |value| gradients::gradient(&[[value, 0, 0, 255], [0, value, 0, 255]], 0.);
    let policy = exit(keyframes(
        &[
            block(&[number(33, -12.), px(1, 1.), ramp(0), number(34, 2.)]),
            block(&[px(1, 12.), number(34, 0.5), number(33, 90.), ramp(200)]),
        ],
        100.,
        "linear",
        &[0],
    ));
    let doc = |attrs| {
        upload(&[
            node(1, 3, block(&[]), &[2]),
            node(2, 4, block(&[fade()]), &[3]),
            node(3, 4, attrs, &[]),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let child =
        |w, ink, fields: &[Bytes]| block(&[&[px(1, w), px(2, 10.), ink][..], fields].concat());
    p.apply(&doc(child(20., ramp(100), &[fade()])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    // The policy adds a plane that the displayed root didn't need.
    p.apply(&set(3, 4, child(20., ramp(0), &[policy])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    assert_eq!(
        draw(&mut t, at).rasterize().unwrap(),
        shown.rasterize().unwrap()
    );
    t.motion_endpoints().observe(at);
    let half = draw(&mut t, ms(50));
    let mut d = Tree::default();
    d.upload(&doc(child(16., ramp(150), &pose(45., 0.75))))
        .unwrap();
    let pixels = draw(&mut d, at).rasterize().unwrap();
    assert_eq!(half.rasterize().unwrap(), pixels);
    assert_ne!(draw(&mut t, ms(75)).rasterize().unwrap(), pixels);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(80));
    assert_eq!(draw(&mut t, ms(80)).rasterize().unwrap(), pixels);
    assert_eq!(half.rasterize().unwrap(), pixels);
}

#[test]
fn layout_ownership_is_rechecked_against_the_installed_pose_before_cutting() {
    let at = Instant::now();
    for (layout, paint) in [(number(79, 180.), 33), (number(78, 1.25), 34)] {
        let policy = exit(scalar_spec(paint, &[1., 2.], 100., "linear", &[0]));
        let initial = strip(bar(&[layout.clone(), fade()]));
        let mut d = Tree::default();
        d.upload(&initial).unwrap();
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(&initial, 1.).unwrap().install_at(&mut t, at);
        let shown = draw(&mut t, at);
        let before = shown.rasterize().unwrap();
        for (fields, reason) in [
            (vec![layout, policy.clone()], "conflicting layout and paint"),
            (vec![depart(0., 65537.)], "exit paint scale"),
            (vec![depart(f64::NAN, 1.)], "finite"),
        ] {
            let bad = set_bar(bar(&fields));
            assert!(d.patch(&bad).unwrap_err().contains(reason));
            assert!(p.apply(&bad, 1.).err().unwrap().contains(reason));
            assert_eq!(d.encode(), initial);
        }
        p.apply(&set_bar(bar(&[policy])), 1.)
            .unwrap()
            .install_at(&mut t, at);
        let remove = patch(2, 0, &[]);
        assert!(
            p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
                .err()
                .unwrap()
                .contains("installed layout transform")
        );
        let next = draw(&mut t, at);
        p.apply_with_frame(&remove, 1., None, next.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        assert_eq!(
            draw(&mut t, at).rasterize().unwrap(),
            next.rasterize().unwrap()
        );
        assert_eq!(shown.rasterize().unwrap(), before);
    }
}

#[test]
fn discarded_poses_and_newer_unshown_declarations_cannot_replace_the_exit_start() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for tag in [65, 66] {
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let mut run = keyframes(
            &[block(&pose(360., 0.5)), block(&pose(540., 1.5))],
            100.,
            "linear",
            &[0],
        );
        run[0] = tag;
        p.apply(&strip(bar(&[run, fade()])), 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, 80., 10., 1.);
        let shown = draw(&mut t, ms(50));
        assert_eq!(shown.rasterize().unwrap(), reference(&pose(450., 1.)));
        assert_ne!(
            draw(&mut t, ms(75)).rasterize().unwrap(),
            shown.rasterize().unwrap()
        );
        p.apply(&set_bar(bar(&[number(33, -45.), depart(630., 0.5)])), 1.)
            .unwrap()
            .install_at(&mut t, ms(80));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(90));
        assert_eq!(
            draw(&mut t, ms(90)).rasterize().unwrap(),
            shown.rasterize().unwrap()
        );
        t.motion_endpoints().observe(ms(100));
        assert_eq!(
            draw(&mut t, ms(125)).rasterize().unwrap(),
            reference(&pose(495., 0.875))
        );
        assert_eq!(
            draw(&mut t, ms(150)).rasterize().unwrap(),
            reference(&pose(540., 0.75))
        );
    }
}
