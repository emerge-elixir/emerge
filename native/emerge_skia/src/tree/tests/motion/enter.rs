use super::*;
use crate::tree::tests::{
    attribute_table::{record, table},
    nearby::mounted,
};

fn enter(mut frames: Bytes) -> Bytes {
    frames[0] = 66;
    frames
}
fn field(end: f64) -> Bytes {
    enter(scalar_spec(31, &[0., end], 100., "linear", &[0]))
}
fn attrs(x: f64, rgb: [u8; 3], spec: Option<Bytes>) -> Bytes {
    block(
        &[px(1, 8.), px(2, 8.), color(rgb), vec![40, 1], number(31, x)]
            .into_iter()
            .chain(spec)
            .collect::<Vec<_>>(),
    )
}
fn card(a: Bytes) -> Bytes {
    upload(&[
        node(1, 4, block(&[px(1, 256.), px(2, 12.)]), &[2]),
        node(2, 4, a, &[]),
    ])
}
fn frame(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(256., 12., 1.).unwrap();
    t.seal().unwrap()
}
fn check(s: &paint::Scene, x: usize, rgb: [u8; 3]) {
    let data = s.rasterize().unwrap();
    let [r, g, b] = rgb;
    let ink = [r, g, b, 255];
    for i in 0..256 {
        let inside = (x..x + 8).contains(&i);
        assert_eq!(
            &data[4 * i..4 * i + 4],
            if inside { &ink } else { &[0; 4] },
            "at {i}, expected start {x}"
        );
        let hit = s
            .hits
            .target_at(s.viewport, i as f32 + 0.5, 2.)
            .map(|(_, id, x, y)| (id, x, y));
        assert_eq!(hit, inside.then_some((2, i as f64 + 0.5 - x as f64, 2.)));
    }
}
#[test]
fn mount_spec_survives_repatch_and_withdrawal_then_releases_to_the_latest_base() {
    let a = Instant::now();
    let at = |ms| a + Duration::from_millis(ms);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let red = [255, 0, 0];
    let blue = [0, 0, 255];
    let green = [0, 255, 0];
    let initial = card(attrs(12., red, Some(field(100.))));
    let mut detached = Tree::default();
    detached.upload(&initial).unwrap();
    check(&frame(&mut detached, a), 12, red);
    p.apply(&initial, 1.).unwrap().install_at(&mut t, a);
    let unseen = frame(&mut t, a);
    check(&unseen, 0, red);
    drop(t.motion_endpoints());
    let first = frame(&mut t, at(24));
    check(&first, 0, red);
    let ack = t.motion_endpoints();
    ack.observe(at(24));
    ack.observe(at(40));
    p.apply(&set(2, 4, attrs(23., blue, Some(field(200.)))), 1.)
        .unwrap()
        .install_at(&mut t, at(30));
    let half = frame(&mut t, at(74));
    check(&half, 50, blue);
    p.apply(&set(2, 4, attrs(33., green, None)), 1.)
        .unwrap()
        .install_at(&mut t, at(74));
    check(&frame(&mut t, at(99)), 75, green);
    let base = frame(&mut t, at(124));
    check(&base, 33, green);
    drop(t.motion_endpoints());
    assert!(t.motion_active());
    check(&frame(&mut t, at(140)), 33, green);
    t.motion_endpoints().observe(at(140));
    assert!(!t.motion_active());
    check(&half, 50, blue);
    check(&first, 0, red);
    p.apply(&set(2, 4, attrs(7., blue, Some(field(100.)))), 1.)
        .unwrap()
        .install_at(&mut t, at(150));
    assert!(!t.motion_active());
    check(&frame(&mut t, at(150)), 7, blue);
}
#[test]
fn adding_enter_to_a_survivor_does_not_play_it_but_remounting_the_same_id_does() {
    let start = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let red = [255, 0, 0];
    let a = attrs(17., red, Some(field(100.)));
    p.apply(&card(attrs(17., red, None)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    check(&frame(&mut t, start), 17, red);
    p.apply(&set(2, 4, a.clone()), 1.)
        .unwrap()
        .install_at(&mut t, start);
    check(&frame(&mut t, start), 17, red);
    assert!(!t.motion_active());
    let remove = patch(1, 1, &[edges(1, 4, &[])]);
    let insert = patch(1, 1, &[edges(1, 4, &[2]), node(2, 4, a, &[])]);
    let mut stale = None::<motion::Endpoints>;
    for _ in 0..2 {
        p.apply(&remove, 1.).unwrap().install_at(&mut t, start);
        p.apply(&insert, 1.).unwrap().install_at(&mut t, start);
        check(&frame(&mut t, start), 0, red);
        if let Some(old) = stale.take() {
            old.observe(start);
            assert!(t.motion_active());
            check(&frame(&mut t, start + Duration::from_secs(2)), 0, red);
        }
        t.motion_endpoints().observe(start);
        check(&frame(&mut t, start + Duration::from_millis(50)), 50, red);
        check(&frame(&mut t, start + Duration::from_millis(100)), 17, red);
        stale = Some(t.motion_endpoints());
    }
}
#[test]
fn a_nearby_sidepane_starts_offscreen_and_returns_to_base_on_completion() {
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let now = Instant::now();
    let first = now + Duration::from_secs(1);
    p.apply(
        &upload(&[node(10, 4, block(&[px(1, 360.), px(2, 240.)]), &[])]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, now);
    t.refresh(360., 240., 1.).unwrap();
    let host = t.seal().unwrap();
    let empty = host.rasterize().unwrap();
    assert!(empty.iter().all(|&b| b == 0));
    let expected = [32, 64, 96, 255];
    let a = block(&[
        px(1, 120.),
        px(2, 240.),
        color([32, 64, 96]),
        vec![40, 1],
        enter(scalar_spec(31, &[500., 0.], 125., "ease_in", &[0])),
    ]);
    p.apply(
        &patch(
            10,
            10,
            &[mounted(edges(10, 4, &[]), &[(6, 11)]), node(11, 4, a, &[])],
        ),
        1.,
    )
    .unwrap()
    .install_at(&mut t, now);
    // A discarded insertion is still offscreen a second later at first display.
    t.refresh(360., 240., 1.).unwrap();
    assert!(t.seal().unwrap().rasterize().unwrap() == empty);
    assert!(t.motion_active());
    for (ms, range) in [
        (0, 499.0..501.0),
        (64, 300.0..500.0),
        (96, 200.0..350.0),
        (125, -0.01..0.01),
        (150, -0.01..0.01),
    ] {
        let at = first + Duration::from_millis(ms);
        t.sample_motion(at);
        t.refresh(360., 240., 1.).unwrap();
        let scene = t.seal().unwrap();
        let left = t.layers.paint[t.elements.ids[&11]].frame.x;
        assert!(range.contains(&left));
        let data = scene.rasterize().unwrap();
        for x in 0..360 {
            let visible = (left..left + 120.).contains(&(x as f32 + 0.5));
            assert_eq!(data[(360 + x) * 4..(361 + x) * 4] == expected, visible);
            assert_eq!(
                scene
                    .hits
                    .target_at(scene.viewport, x as f32 + 0.5, 1.5)
                    .is_some(),
                visible
            );
        }
        if ms == 125 {
            // Drop this terminal candidate. The installed run still needs a release.
            assert!(t.motion_active());
            continue;
        }
        t.motion_endpoints().observe(at);
    }
    assert!(!t.motion_active());
    assert!(host.rasterize().unwrap() == empty);
}
#[test]
fn unqualified_enter_specs_leave_the_run_and_the_detached_tree_alone() {
    let a = attrs(4., [255, 0, 0], Some(field(100.)));
    let wire = card(a);
    let mut p = Publisher::new(0);
    let mut d = Tree::default();
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    d.upload(&wire).unwrap();
    let saved = d.encode();
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    check(&frame(&mut t, start), 0, [255, 0, 0]);
    t.motion_endpoints().observe(start);
    for bad in [
        enter(scalar_spec(31, &[0., 1.], 100., "linear", &[2, 0, 0, 0, 0])),
        enter(scalar_spec(34, &[0., 65537.], 100., "linear", &[0])),
        field(65537.),
    ] {
        let fields = attrs(0., [0, 255, 0], Some(bad));
        for wire in [
            set(2, 4, fields.clone()),
            patch(2, 2, &[node(2, 4, fields.clone(), &[])]),
            card(fields),
        ] {
            assert!(p.apply(&wire, 1.).is_err());
            assert!(d.patch(&wire).is_err());
            assert_eq!(saved, d.encode());
        }
    }
    check(
        &frame(&mut t, start + Duration::from_millis(50)),
        50,
        [255, 0, 0],
    );
}

#[test]
fn a_surviving_card_does_not_restart_when_the_workspace_grows() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let red = [255, 0, 0];
    let grow = |target, n: u64| {
        let ids: Vec<_> = (2..2 + n).collect();
        let records = std::iter::once(record(1, 0, 1, &ids))
            .chain(
                ids.iter()
                    .map(|&id| record(id, if id == 2 { 1 } else { 2 }, 4, &[])),
            )
            .collect::<Vec<_>>();
        let mut defs = vec![
            (1, block(&[px(1, 256.), px(2, 12.)])),
            (4, attrs(11., red, Some(field(100.)))),
        ];
        if n > 1 {
            defs.push((4, block(&[px(1, 0.), px(2, 0.)])));
        }
        table(target, 1, &defs, &records)
    };
    p.apply(&grow(0, 1), 1.).unwrap().install_at(&mut t, start);
    let initial = frame(&mut t, start);
    t.motion_endpoints().observe(start);
    p.apply(&grow(1, 20), 1.)
        .unwrap()
        .install_at(&mut t, at(25));
    let intermediate: Vec<_> = [25, 50, 75].map(|ms| frame(&mut t, at(ms))).into();
    let base = frame(&mut t, at(100));
    t.motion_endpoints().observe(at(100));
    assert!(!t.motion_active());
    check(&initial, 0, red);
    for (scene, x) in intermediate.iter().zip([25, 50, 75]) {
        check(scene, x, red);
    }
    check(&base, 11, red);
    drop(intermediate);
    p.apply(&grow(1, 200), 1.)
        .unwrap()
        .install_at(&mut t, at(125));
    assert!(!t.motion_active());
    check(&frame(&mut t, at(125)), 11, red);
}

#[test]
fn alpha_anchors_once_and_a_rebased_display_checks_the_captured_translation_after_withdrawal() {
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let spec = enter(keyframes(
        &[
            block(&[number(31, 0.), number(35, 0.)]),
            block(&[number(31, 100.), number(35, 1.)]),
        ],
        100.,
        "linear",
        &[0],
    ));
    p.apply(&card(attrs(0., [255, 0, 0], Some(spec))), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let blank = frame(&mut t, start);
    let point = t.motion_endpoints();
    point.observe(at(24));
    point.observe(at(40));
    p.apply(&set(2, 4, attrs(11., [255, 0, 0], None)), 1.)
        .unwrap()
        .install_at(&mut t, at(40));
    assert!(
        t.refresh(256., 12., 1e34)
            .unwrap_err()
            .contains("captured enter translation")
    );
    let middle = frame(&mut t, at(74));
    let buf = middle.rasterize().unwrap();
    assert_eq!(&buf[4 * 51..4 * 52], &[128, 0, 0, 128]);
    assert_eq!(
        middle.hits.target_at(middle.viewport, 52., 2.).unwrap().2,
        2.
    );
    assert!(blank.rasterize().unwrap().iter().all(|&b| b == 0));
    check(&frame(&mut t, at(124)), 11, [255, 0, 0]);
}

#[test]
fn a_repeating_entrance_wraps_at_the_boundary_and_only_a_finite_run_releases() {
    for (repeat, finite) in [(&[1][..], false), (&[2, 0, 0, 0, 2][..], true)] {
        let at = Instant::now();
        let rgb = [255, 0, 0];
        let wire = card(attrs(
            7.,
            rgb,
            Some(enter(scalar_spec(31, &[0., 100.], 100., "linear", repeat))),
        ));
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        let first = at + Duration::from_secs(3);
        check(&frame(&mut t, first), 0, rgb);
        t.motion_endpoints().observe(first);
        for (ms, x) in [
            (50, 50),
            (100, 0),
            (150, 50),
            (200, if finite { 7 } else { 0 }),
            (250, if finite { 7 } else { 50 }),
        ] {
            let now = first + Duration::from_millis(ms);
            check(&frame(&mut t, now), x, rgb);
            t.motion_endpoints().observe(now);
            assert_eq!(t.motion_active(), !finite || ms < 200);
        }
    }
}

#[test]
fn a_solid_paint_entrance_blends_channels_then_releases_to_the_latest_base() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let first = block(&[color([0, 0, 255]), number(31, 0.)]);
    let last = block(&[number(31, 20.), vec![12, 0, 1, 255, 0, 0, 255]]);
    let spec = enter(keyframes(&[first, last], 100., "linear", &[0]));
    let initial = card(attrs(12., [0, 255, 0], Some(spec)));
    let mut d = Tree::default();
    d.upload(&initial).unwrap();
    check(&frame(&mut d, at), 12, [0, 255, 0]);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&initial, 1.).unwrap().install_at(&mut t, at);
    let unseen = frame(&mut t, ms(20));
    check(&unseen, 0, [0, 0, 255]);
    t.motion_endpoints().observe(ms(20));
    p.apply(&set(2, 4, attrs(11., [255, 255, 0], None)), 1.)
        .unwrap()
        .install_at(&mut t, ms(22));
    let half = frame(&mut t, ms(70));
    check(&half, 10, [128, 0, 128]);
    let base = frame(&mut t, ms(120));
    check(&base, 11, [255, 255, 0]);
    check(&unseen, 0, [0, 0, 255]);
}

#[test]
fn a_completed_entrance_installs_regular_frame_zero_before_starting_its_clock() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let red = [255, 0, 0];
    let next = |end| scalar_spec(31, &[10., end], 100., "linear", &[1]);
    let enter = enter(scalar_spec(35, &[0., 1.], 100., "linear", &[0]));
    for swapped in [false, true] {
        let attrs = |combo: bool, end| {
            let mut fields = vec![
                px(1, 8.),
                px(2, 8.),
                color(red),
                number(31, 2.),
                vec![40, 1],
                next(end),
            ];
            if combo {
                if swapped {
                    fields.insert(0, enter.clone())
                } else {
                    fields.push(enter.clone())
                }
            }
            block(&fields)
        };
        let doc = card(attrs(true, 30.));
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
        let mut d = Tree::default();
        d.upload(&doc).unwrap();
        check(&frame(&mut d, at), 10, red);
        let first = frame(&mut t, ms(20));
        assert_eq!(first.rasterize().unwrap()[2 * 4 + 3], 0);
        assert_eq!(first.hits.target_at(first.viewport, 2.5, 2.).unwrap().1, 2);
        t.motion_endpoints().observe(ms(20));
        let half = frame(&mut t, ms(70));
        let px = half.rasterize().unwrap();
        assert_eq!(&px[2 * 4..3 * 4], &[128, 0, 0, 128]);
        assert_eq!(px[12 * 4 + 3], 0);
        // Drop the declaration of enter, but not the mounted occurrence. Change
        // the successor while still entering. A discarded release isn't time.
        p.apply(&set(2, 4, attrs(false, 50.)), 1.)
            .unwrap()
            .install_at(&mut t, ms(71));
        let release = frame(&mut t, ms(170));
        check(&release, 10, red);
        drop(t.motion_endpoints());
        assert!(t.motion_active());
        check(&frame(&mut t, ms(250)), 10, red);
        t.motion_endpoints().observe(ms(251));
        assert!(t.motion_active());
        check(&frame(&mut t, ms(301)), 30, red);
        check(&frame(&mut t, ms(351)), 10, red);
        assert_eq!(half.rasterize().unwrap(), px);
    }
}

#[test]
fn a_pixel_entrance_reflows_both_axes_then_releases_to_latest_authored_geometry() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let spec = enter(keyframes(
        &[
            block(&[px(1, 8.), px(2, 8.)]),
            block(&[px(2, 24.), px(1, 40.)]),
        ],
        100.,
        "linear",
        &[0],
    ));
    let attrs = |w, h, policy| {
        let mut f = vec![px(1, w), px(2, h), color([255, 0, 0]), vec![40, 1]];
        if policy {
            f.push(spec.clone());
        }
        block(&f)
    };
    let wire = |a| {
        upload(&[
            node(1, 1, block(&[px(1, 80.), px(2, 32.)]), &[2, 3]),
            node(2, 4, a, &[]),
            node(
                3,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let mut d = Tree::default();
    let original = wire(attrs(38., 30., true));
    p.apply(&original, 1.).unwrap().install_at(&mut t, at);
    d.upload(&original).unwrap();
    let check = |t: &mut Tree, time, w, h| {
        t.sample_motion(ms(time));
        t.refresh(80., 32., 1.).unwrap();
        let s = t.seal().unwrap();
        let ink = s.rasterize().unwrap();
        for y in 0..32 {
            for x in 0..80 {
                let expected = if x >= w {
                    ([0, 0, 255, 255], Some((3, (x - w) as f64 + 0.5)))
                } else if y < h {
                    ([255, 0, 0, 255], Some((2, x as f64 + 0.5)))
                } else {
                    ([0; 4], None)
                };
                let i = 4 * (80 * y + x);
                assert_eq!(&ink[i..i + 4], expected.0);
                assert_eq!(
                    s.hits
                        .target_at(s.viewport, x as f32 + 0.5, y as f32 + 0.5)
                        .map(|(_, i, u, _)| (i, u)),
                    expected.1
                );
            }
        }
        s
    };
    check(&mut d, 0, 38, 30);
    check(&mut t, 200, 8, 8);
    t.motion_endpoints().observe(ms(200));
    let pin = check(&mut t, 225, 16, 12);
    p.apply(&set(2, 4, attrs(32., 26., false)), 1.)
        .unwrap()
        .install_at(&mut t, ms(225));
    check(&mut t, 250, 24, 16);
    check(&mut t, 300, 32, 26);
    t.motion_endpoints().observe(ms(300));
    assert!(!t.motion_active());
    assert_eq!(pin.hits.target_at(pin.viewport, 17., 1.).unwrap().2, 1.);
}

#[test]
fn a_pixel_successor_uses_its_own_displayed_zero_after_a_geometry_entrance() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let spec = |axis, lo, hi, looping| {
        keyframes(
            &[block(&[px(axis, lo)]), block(&[px(axis, hi)])],
            100.,
            "linear",
            if looping { &[1] } else { &[0] },
        )
    };
    let attrs = |combo: bool, end| {
        let mut f = vec![
            px(1, 12.),
            px(2, 8.),
            color([255, 0, 0]),
            vec![40, 1],
            spec(1, 16., end, true),
        ];
        if combo {
            f.push(enter(spec(2, 4., 8., false)));
        }
        block(&f)
    };
    let tree = |a| {
        upload(&[
            node(1, 1, block(&[px(1, 60.), px(2, 12.)]), &[2, 3]),
            node(2, 4, a, &[]),
            node(
                3,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let check = |t: &mut Tree, time, w, h| {
        t.sample_motion(ms(time));
        t.refresh(60., 12., 1.).unwrap();
        let s = t.seal().unwrap();
        let ink = s.rasterize().unwrap();
        for y in 0..12 {
            for x in 0..60 {
                let v = if x >= w {
                    [0, 0, 255, 255]
                } else if y < h {
                    [255, 0, 0, 255]
                } else {
                    [0; 4]
                };
                let i = 4 * (y * 60 + x);
                assert_eq!(&ink[i..i + 4], v, "{time} {x} {y} {w} {h}");
            }
        }
        assert_eq!(
            s.hits
                .target_at(s.viewport, w as f32 + 1., 2.)
                .map(|(_, i, u, v)| (i, u, v)),
            Some((3, 1., 2.))
        );
        s
    };
    let doc = tree(attrs(true, 30.));
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let mut d = Tree::default();
    d.upload(&doc).unwrap();
    check(&mut d, 0, 16, 8);
    p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
    check(&mut t, 20, 12, 4);
    t.motion_endpoints().observe(ms(20));
    let pin = check(&mut t, 70, 12, 6);
    p.apply(&set(2, 4, attrs(false, 48.)), 1.)
        .unwrap()
        .install_at(&mut t, ms(71));
    check(&mut t, 120, 16, 8);
    check(&mut t, 280, 16, 8);
    t.motion_endpoints().observe(ms(280));
    assert!(t.motion_active());
    check(&mut t, 330, 32, 8);
    check(&mut t, 380, 16, 8);
    assert_eq!(pin.hits.target_at(pin.viewport, 12.5, 2.).unwrap().2, 0.5);
}

#[test]
fn static_tiles_need_no_new_layout_during_entrance_handoff_and_no_packing_at_idle() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let run = |n: u64, animated: bool| {
        let ids = (10..10 + n).collect::<Vec<_>>();
        let card = [px(1, 8.), px(2, 8.), color([255, 0, 0]), vec![40, 1]];
        let owner = if animated {
            block(
                &card
                    .into_iter()
                    .chain([
                        enter(scalar_spec(35, &[0., 1.], 100., "linear", &[0])),
                        scalar_spec(31, &[10., 30.], 200., "linear", &[0]),
                    ])
                    .collect::<Vec<_>>(),
            )
        } else {
            block(&card)
        };
        let tile = nearby::chip(1., 8., [0, 255, 0], true);
        let doc = upload(
            &[
                node(1, 3, block(&[px(1, 1000.), px(2, 16.)]), &[2, 3]),
                node(2, 4, owner, &[]),
                node(3, 1, block(&[px(1, 1000.), px(2, 8.)]), &ids),
            ]
            .into_iter()
            .chain(ids.iter().map(|&id| node(id, 4, tile.clone(), &[])))
            .collect::<Vec<_>>(),
        );
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&doc, 1.).unwrap().install_at(&mut t, start);
        present_initial(&mut t, start, 1000., 16., 1.);
        assert_eq!(t.motion_active(), animated);
        let sample =
            |t: &mut Tree, ms, x: usize, a: u8| {
                let tick = animated && ms <= 300;
                assert_eq!(t.sample_motion(at(ms)), tick);
                assert_eq!(t.elements.touched.len(), usize::from(tick));
                t.refresh(1000., 16., 1.).unwrap();
                assert!(t.layers.trace.iter().all(
                    |(pass, id, _)| *id < 3 && !matches!(pass, Measure | Flow | Place | Reflow)
                ));
                let s = t.seal().unwrap();
                let pixels = s.rasterize().unwrap();
                assert_eq!(pixels.as_chunks::<4>().0[x + 2], [a, 0, 0, a]);
                assert_eq!(
                    s.hits.target_at(s.viewport, x as f32 + 2., 3.).unwrap().1,
                    2
                );
                assert_eq!(
                    pixels.as_chunks::<4>().0[8000 + n as usize - 1],
                    [0, 255, 0, 255]
                );
                assert_eq!(
                    s.hits.target_at(s.viewport, n as f32 - 0.5, 10.).unwrap().1,
                    n + 9
                );
                t.motion_endpoints().observe(at(ms));
                s
            };
        let work = [
            (10, 0, 26),
            (20, 0, 51),
            (70, 0, 179),
            (99, 0, 252),
            (100, 10, 255),
            (200, 20, 255),
            (300, 30, 255),
        ]
        .map(|(ms, x, a)| {
            if animated {
                sample(&mut t, ms, x, a);
                assert_eq!(t.motion_active(), ms < 300);
                // A changed non-windowed port can still pack its visible edges.
                // Alpha alone must not repack the pointer side.
                let [draw, hits] = t.output.packed_children;
                assert!(draw <= ids.len() + 2 && hits <= ids.len() + 2);
                if ms < 100 {
                    assert_eq!(hits, 0);
                }
            }
            (
                t.layers.trace.len(),
                t.output.recorded(),
                t.output.mounted_visits,
            )
        });
        let x = if animated { 30 } else { 0 };
        let held = sample(&mut t, 301, x, 255);
        for ms in 302..312 {
            assert!(!t.motion_active());
            let idle = sample(&mut t, ms, x, 255);
            assert!(held.same_drawing(&idle));
            assert!(t.layers.trace.is_empty() && t.layers.worksets_empty());
            assert_eq!(t.output.recorded(), [0; 2]);
            assert_eq!(t.output.packed_children, [0; 2]);
            assert_eq!(t.output.mounted_visits, [0; 2]);
        }
        // A new root still needs its own projection and routes after idle.
        p.apply(
            &patch(
                1,
                4,
                &[node(4, 4, nearby::chip(8., 8., [0, 0, 255], true), &[])],
            ),
            1.,
        )
        .unwrap()
        .install_at(&mut t, at(312));
        t.refresh(1000., 16., 1.).unwrap();
        let fresh = t.seal().unwrap();
        assert_eq!(fresh.hits.target_at(fresh.viewport, 2., 2.).unwrap().1, 4);
        assert_eq!(&fresh.rasterize().unwrap()[..4], &[0, 0, 255, 255]);
        assert!(fresh.hits.target_at(fresh.viewport, 0.5, 10.).is_none());
        assert_eq!(held.hits.target_at(held.viewport, 0.5, 10.).unwrap().1, 10);
        work
    };
    run(1000, false);
    assert_eq!(run(1, true), run(1000, true));
}

#[test]
fn a_fill_entrance_starts_the_entire_regular_table_before_its_peer_finishes() {
    fill_handoff(false);
}

#[test]
fn a_fill_entrance_starts_size_and_alpha_changes_at_the_same_installation() {
    fill_handoff(true);
}

fn fill_handoff(change: bool) {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for (axis, kind, wh) in [(1, 1, [600., 12.]), (2, 3, [12., 600.])] {
        let fill = || vec![axis, 0];
        let card = |ink, attrs: Vec<Bytes>| {
            block(
                &[color(ink), px(3 - axis, 12.), vec![40, 1]]
                    .into_iter()
                    .chain(attrs)
                    .collect::<Vec<_>>(),
            )
        };
        let doc = |red, blue| {
            upload(&[
                node(
                    1,
                    kind,
                    block(&[px(axis, 600.), px(3 - axis, 12.)]),
                    &[2, 3],
                ),
                node(2, 4, card([255, 0, 0], red), &[]),
                node(3, 4, card([0, 0, 255], blue), &[]),
            ])
        };
        let plain =
            |red, alpha, blue| doc(vec![px(axis, red), number(35, alpha)], vec![px(axis, blue)]);
        let ease = |a: [Bytes; 2], b: [Bytes; 2], ms| {
            keyframes(&[block(&a), block(&b)], ms, "linear", &[0])
        };
        let enter = enter(ease(
            [px(axis, 40.), number(35, 0.)],
            [number(35, 1.), fill()],
            1000.,
        ));
        let regular = ease(
            [fill(), number(35, 1.)],
            [number(35, 0.2), px(axis, 40.)],
            1000.,
        );
        let peer = keyframes(
            &[block(&[px(axis, 40.)]), block(&[fill()])],
            2000.,
            "linear",
            &[0],
        );
        for schedule in 0..if change { 6 } else { 4 } {
            let field = if axis == 1 { "width" } else { "height" };
            let retry = schedule == 1;
            let mut rows = if change {
                vec![px(axis, 40.), number(35, 1.), enter.clone()]
            } else {
                vec![fill(), enter.clone(), regular.clone()]
            };
            if schedule == 5 {
                rows.push(sidebar::policies(&[
                    (field, 1000., "linear"),
                    ("alpha", 1000., "linear"),
                ]));
            }
            if retry {
                rows.reverse();
            }
            let wire = doc(rows, vec![fill(), peer.clone()]);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
            let show = |t: &mut Tree, ms, red, alpha, blue, install| {
                let s = super::disjoint::ordinary_pose(t, at(ms), plain(red, alpha, blue), wh);
                if install {
                    s.size_frame.observe(at(ms));
                    t.motion_endpoints().observe(at(ms));
                }
                s
            };
            show(&mut t, 0, 40., 0., 40., true);
            let pin = show(&mut t, 500, 170., 0.5, 105., true);
            let old = pin.rasterize().unwrap();
            if change {
                if schedule >= 4 {
                    show(&mut t, 1000, 40., 1., 170., true);
                    assert!(t.motion_active());
                    show(&mut t, 1500, 40., 1., 365., true);
                    show(&mut t, 2000, 40., 1., 560., true);
                    assert!(!t.motion_active());
                    continue;
                }
                let mut target = vec![
                    px(axis, 200.),
                    number(35, 0.2),
                    sidebar::policies(&[
                        if schedule == 2 {
                            ("alpha", 500., "ease_in")
                        } else {
                            ("alpha", 1000., "linear")
                        },
                        (field, 1000., "linear"),
                    ]),
                ];
                if schedule != 3 {
                    target.push(enter.clone());
                }
                let update = if schedule == 2 {
                    super::at(doc(target.clone(), vec![fill(), peer.clone()]), 1)
                } else {
                    set(2, 4, card([255, 0, 0], target.clone()))
                };
                p.apply(&update, 1.).unwrap().install_at(&mut t, at(500));
                show(&mut t, 750, 235., 0.75, 137.5, true);
                if retry {
                    t.sample_motion(at(1000));
                    assert!(t.layout(wh[0], wh[1], f32::MAX).is_err());
                    assert!(t.motion_active());
                }
                show(&mut t, 1000, 300., 1., 170., !retry);
                assert!(t.motion_active());
                if retry {
                    show(&mut t, 1250, 300., 1., 202.5, true);
                    assert!(t.motion_active());
                    show(&mut t, 1625, 262.5, 0.7, 301.25, true);
                    show(&mut t, 2000, 225., 0.4, 400., true);
                    assert!(t.motion_active());
                    assert!(!t.elements.attrs.motion.ticking(t.elements.ids[&3]));
                } else {
                    if schedule == 2 {
                        show(&mut t, 1250, 275., 0.9, 227.5, true);
                    }
                    show(
                        &mut t,
                        1500,
                        250.,
                        if schedule == 2 { 0.2 } else { 0.6 },
                        285.,
                        true,
                    );
                }
                let deadline = if retry { 2250 } else { 2000 };
                show(&mut t, deadline, 200., 0.2, 400., false);
                assert!(t.motion_active());
                show(&mut t, deadline, 200., 0.2, 400., true);
                assert!(!t.motion_active());
                show(&mut t, 2500, 200., 0.2, 400., true);
                assert!(old == pin.rasterize().unwrap());
                let mut detached = Tree::default();
                detached
                    .upload(&doc(target, vec![fill(), peer.clone()]))
                    .unwrap();
                show(&mut detached, 0, 200., 0.2, 40., false);
                continue;
            }
            let rebind = |opacity| {
                set(
                    2,
                    4,
                    card(
                        [255, 0, 0],
                        vec![fill(), number(35, opacity), regular.clone(), enter.clone()],
                    ),
                )
            };
            if schedule == 2 {
                assert!(
                    p.apply(&set(3, 4, card([0, 0, 255], vec![fill()])), 1.)
                        .is_err()
                );
                p.apply(&rebind(0.3), 1.)
                    .unwrap()
                    .install_at(&mut t, at(750));
                show(&mut t, 750, 235., 0.75, 137.5, true);
            }
            show(&mut t, 1000, 300., 1., 170., !retry);
            assert!(t.motion_active());
            if retry {
                show(&mut t, 1200, 300., 1., 196., true);
                assert!(t.motion_active());
                show(&mut t, 1600, 196., 0.68, 378., true);
                show(&mut t, 2000, 92., 0.36, 560., true);
                assert!(t.motion_active());
            } else if schedule != 3 {
                show(&mut t, 1500, 170., 0.6, 365., true);
                if schedule == 2 {
                    p.apply(&rebind(0.4), 1.)
                        .unwrap()
                        .install_at(&mut t, at(1500));
                    show(&mut t, 1500, 170., 0.6, 365., true);
                }
            }
            let deadline = if retry { 2200 } else { 2000 };
            show(&mut t, deadline, 40., 0.2, 560., false);
            assert!(t.motion_active());
            show(&mut t, deadline, 40., 0.2, 560., true);
            assert!(!t.motion_active());
            assert!(old == pin.rasterize().unwrap());
            let mut detached = Tree::default();
            detached.upload(&wire).unwrap();
            super::disjoint::ordinary_pose(&mut detached, start, plain(560., 1., 40.), wh);
        }
    }
}

#[test]
fn a_completed_fill_entrance_returns_to_base_ink_before_the_joint_release() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for (axis, kind, fade) in [(1, 1, false), (1, 1, true), (2, 3, true)] {
        let parent = |room| block(&[px(axis, room), px(3 - axis, 12.)]);
        let doc = |room, red, alpha, blue, live| {
            let cell = |ink, size, opacity, policy| {
                block(
                    &[
                        color(ink),
                        px(3 - axis, 12.),
                        vec![40, 1],
                        number(35, opacity),
                        if live { vec![axis, 0] } else { px(axis, size) },
                    ]
                    .into_iter()
                    .chain(live.then_some(policy))
                    .collect::<Vec<_>>(),
                )
            };
            let keys = |paint: bool, duration| {
                let row = |length, a| {
                    block(
                        &[length]
                            .into_iter()
                            .chain(paint.then(|| number(35, a)))
                            .collect::<Vec<_>>(),
                    )
                };
                keyframes(
                    &[row(px(axis, 40.), 0.1), row(vec![axis, 0], 0.9)],
                    duration,
                    "linear",
                    &[0],
                )
            };
            upload(&[
                node(1, kind, parent(room), &[2, 3]),
                node(
                    2,
                    4,
                    cell([255, 0, 0], red, alpha, enter(keys(fade, 1000.))),
                    &[],
                ),
                node(3, 4, cell([0, 0, 255], blue, 1., keys(false, 2000.)), &[]),
            ])
        };
        let wire = doc(600., 0., 0.25, 0., true);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
        let show = |t: &mut Tree, ms, red, alpha, blue, install| {
            let room = if ms > 2000 { 800. } else { 600. };
            let wh = if axis == 1 {
                [room as f32, 12.]
            } else {
                [12., room as f32]
            };
            let s = super::disjoint::ordinary_pose(
                t,
                at(ms),
                doc(room, red, if fade { alpha } else { 0.25 }, blue, false),
                wh,
            );
            if install {
                s.size_frame.observe(at(ms));
                t.motion_endpoints().observe(at(ms));
            }
            s
        };
        show(&mut t, 0, 40., 0.1, 40., true);
        let pin = show(&mut t, 500, 170., 0.5, 105., true);
        let old = pin.rasterize().unwrap();
        show(&mut t, 1000, 300., 0.25, 170., false);
        assert!(t.motion_active());
        show(&mut t, 1250, 300., 0.25, 202.5, true);
        assert!(t.motion_active());
        show(&mut t, 1500, 300., 0.25, 235., true);
        show(&mut t, 2000, 300., 0.25, 300., false);
        assert!(t.motion_active());
        show(&mut t, 2000, 300., 0.25, 300., true);
        assert!(!t.motion_active());
        show(&mut t, 2000, 300., 0.25, 300., true);
        p.apply(&set(1, kind, parent(800.)), 1.)
            .unwrap()
            .install_at(&mut t, at(2500));
        show(&mut t, 2500, 400., 0.25, 400., true);
        assert!(!t.motion_active());
        assert!(pin.rasterize().unwrap() == old);
    }
}
