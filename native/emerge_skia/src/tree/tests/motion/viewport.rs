use super::*;

#[test]
fn a_viewport_root_samples_fill_and_pixel_keys_before_its_child_allocates() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for (axis, shape) in [(1, 1), (2, 3)] {
        let dim = |w, h| if axis == 1 { (w, h) } else { (h, w) };
        let viewport = || vec![axis, 0];
        let style = |rgb| [viewport(), px(3 - axis, 12.), color(rgb), vec![40, 1]];
        for reverse in [false, true] {
            let mut rows = [block(&[px(axis, 200.)]), block(&[viewport()])];
            if reverse {
                rows.reverse();
            }
            let parent = block(&[
                viewport(),
                px(3 - axis, 12.),
                keyframes(&rows, 2000., "linear", &[1]),
            ]);
            let child = block(
                &style([255, 0, 0])
                    .into_iter()
                    .chain([keyframes(
                        &[block(&[px(axis, 40.)]), block(&[viewport()])],
                        1000.,
                        "linear",
                        &[0],
                    )])
                    .collect::<Vec<_>>(),
            );
            let doc = upload(&[
                node(1, shape, parent.clone(), &[2, 3]),
                node(2, 4, child, &[]),
                node(3, 4, block(&style([0, 0, 255])), &[]),
            ]);
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
            let check = |t: &mut Tree, n, offer, scale, room, a| {
                t.sample_motion(ms(n));
                let (w, h) = dim(offer * scale, 12. * scale);
                t.refresh(w, h, scale).unwrap();
                let s = t.seal().unwrap();
                let get = |id| t.layers.frames[t.elements.ids[&id]];
                assert_eq!(dim(get(1).width, get(1).height).0, room * scale);
                assert_eq!(dim(get(2).width, get(2).height).0, a * scale);
                assert_eq!(dim(get(3).x, get(3).y).0, a * scale);
                let (x, y) = dim((a + 2.) * scale, 2.);
                let (_, id, u, v) = s.hits.target_at(s.viewport, x, y).unwrap();
                assert_eq!((id, if axis == 1 { u } else { v }), (3, 2.));
                let pixels = s.rasterize().unwrap();
                let off = 4 * (w as usize * y as usize + x as usize);
                assert_eq!(&pixels[off..off + 4], &[0, 0, 255, 255]);
                s
            };
            let start = if reverse { 600. } else { 200. };
            let first = check(&mut t, 0, 600., 1., start, 40.);
            let saved = first.rasterize().unwrap();
            t.motion_endpoints().observe(at);
            let (room, a) = if reverse { (500., 145.) } else { (300., 95.) };
            check(&mut t, 500, 600., 1., room, a);
            let (room, a) = if reverse {
                (650., 182.5)
            } else {
                (350., 107.5)
            };
            check(&mut t, 500, 800., 2., room, a);
            check(&mut t, 1000, 600., 1., 400., 200.);
            t.motion_endpoints().observe(ms(1000));
            let room = if reverse { 250. } else { 550. };
            check(&mut t, 1750, 600., 1., room, room / 2.);
            check(&mut t, 2000, 600., 1., start, start / 2.);
            assert_eq!(saved, first.rasterize().unwrap());
        }
    }
}

#[test]
fn a_later_pixel_root_segment_preserves_the_child_curve_at_each_rate_and_scale() {
    let at = Instant::now();
    for (axis, shape) in [(1, 1), (2, 3)] {
        let dim = |w, h| if axis == 1 { (w, h) } else { (h, w) };
        let parent = block(&[
            vec![axis, 0],
            px(3 - axis, 12.),
            keyframes(
                &[
                    block(&[vec![axis, 0]]),
                    block(&[px(axis, 400.)]),
                    block(&[px(axis, 800.)]),
                ],
                2000.,
                "linear",
                &[0],
            ),
        ]);
        for curve in ["linear", "ease_in", "ease_out", "ease_in_out"] {
            let child = block(&[
                vec![axis, 0],
                px(3 - axis, 12.),
                keyframes(
                    &[
                        block(&[px(axis, 40.)]),
                        block(&[px(axis, 40.)]),
                        block(&[vec![axis, 0]]),
                    ],
                    2000.,
                    curve,
                    &[0],
                ),
            ]);
            let doc = upload(&[
                node(1, shape, parent.clone(), &[2, 3]),
                node(2, 4, child, &[]),
                node(3, 4, block(&[vec![axis, 0], px(3 - axis, 12.)]), &[]),
            ]);
            for scale in [0.5, 1., 2.] {
                for hz in [30u32, 60, 120] {
                    let mut p = Publisher::new(0);
                    let mut t = Tree::for_session(0);
                    p.apply(&doc, scale).unwrap().install_at(&mut t, at);
                    for n in 0..=2 * hz {
                        let us = u64::from(n) * 1_000_000 / u64::from(hz);
                        let time = us as f64 / 1e6;
                        let v = (time - 1.).max(0.);
                        let ease = match curve {
                            "linear" => v,
                            "ease_in" => v.powi(3),
                            "ease_out" => 1. - (1. - v).powi(3),
                            _ if v < 0.5 => 4. * v.powi(3),
                            _ => 1. - (-2. * v + 2.).powi(3) / 2.,
                        };
                        let room = 600. - 200. * time.min(1.) + 400. * v;
                        let a = 40. + (room / 2. - 40.) * ease;
                        let now = at + Duration::from_micros(us);
                        t.sample_motion(now);
                        let (w, h) = dim(600. * scale, 12. * scale);
                        t.refresh(w, h, scale).unwrap();
                        let s = t.seal().unwrap();
                        for (id, expected) in [(1, room), (2, a), (3, room - a)] {
                            let f = t.layers.frames[t.elements.ids[&id]];
                            assert!(
                                (dim(f.width, f.height).0 - expected as f32 * scale).abs() < 0.001,
                                "{axis}/{scale}/{hz} {curve} {us}"
                            );
                        }
                        drop(s);
                        t.motion_endpoints().observe(now);
                    }
                    assert!(!t.motion_active());
                }
            }
        }
    }
}

#[test]
fn a_sparse_viewport_key_replacement_waits_for_its_own_display_and_cannot_move_below_the_root() {
    use crate::tree::tests::attribute_table::{record, table};
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let attrs = |keys: &[Bytes]| {
        block(&[
            px(1, 80.),
            px(2, 8.),
            keyframes(
                &keys
                    .iter()
                    .map(|l| block(std::slice::from_ref(l)))
                    .collect::<Vec<_>>(),
                100.,
                "linear",
                &[0],
            ),
        ])
    };
    let fill = || vec![1, 0];
    let doc = |root| {
        table(
            0,
            1,
            &[
                (1, root),
                (
                    4,
                    block(&[fill(), px(2, 8.), color([255, 0, 0]), vec![40, 1]]),
                ),
            ],
            &[record(1, 0, 1, &[2]), record(2, 1, 4, &[])],
        )
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&doc(attrs(&[fill(), px(1, 40.)])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let frame = |t: &mut Tree, n, width| {
        t.sample_motion(ms(n));
        t.refresh(80., 8., 1.).unwrap();
        let s = t.seal().unwrap();
        assert_eq!(t.layers.frames[t.elements.ids[&1]].width, width);
        assert_eq!(s.hits.target_at(s.viewport, width - 1., 2.).unwrap().1, 2);
        assert!(s.hits.target_at(s.viewport, width + 1., 2.).is_none());
        s
    };
    frame(&mut t, 0, 80.);
    t.motion_endpoints().observe(at);
    let old = frame(&mut t, 50, 60.);
    frame(&mut t, 100, 40.);
    let retired = t.motion_endpoints();
    p.apply(&set(1, 1, attrs(&[px(1, 16.), fill(), px(1, 32.)])), 1.)
        .unwrap()
        .install_at(&mut t, ms(101));
    retired.observe(ms(120));
    frame(&mut t, 200, 16.);
    t.motion_endpoints().observe(ms(200));
    frame(&mut t, 250, 80.);
    frame(&mut t, 300, 32.);
    t.motion_endpoints().observe(ms(300));
    assert!(!t.motion_active());
    assert!(old.hits.target_at(old.viewport, 59., 2.).is_some());
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(
        &upload(&[
            node(1, 4, block(&[fill(), px(2, 8.)]), &[2]),
            node(2, 1, block(&[px(1, 20.), px(2, 8.)]), &[3]),
            node(3, 4, block(&[fill(), px(2, 8.), vec![40, 1]]), &[]),
        ]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    t.refresh(80., 8., 1.).unwrap();
    let s = t.seal().unwrap();
    let err = p
        .apply(&set(2, 1, attrs(&[fill(), px(1, 40.)])), 1.)
        .err()
        .expect("only the display supplies a viewport key");
    assert_eq!(err, "viewport length keys require the viewport root");
    assert_eq!(s.hits.target_at(s.viewport, 19., 2.).unwrap().1, 3);
    assert!(s.hits.target_at(s.viewport, 21., 2.).is_none());
}
