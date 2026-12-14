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

pub(super) fn eased(curve: &str, v: f64) -> f64 {
    match curve {
        "linear" => v,
        "ease_in" => v.powi(3),
        "ease_out" => 1. - (1. - v).powi(3),
        "ease_in_out" if v < 0.5 => 4. * v.powi(3),
        "ease_in_out" => 1. - (-2. * v + 2.).powi(3) / 2.,
        _ => unreachable!(),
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
                        let ease = eased(curve, v);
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
    assert_eq!(
        err,
        "length keys need the viewport or a definite ordinary cross offer"
    );
    assert_eq!(s.hits.target_at(s.viewport, 19., 2.).unwrap().1, 3);
    assert!(s.hits.target_at(s.viewport, 21., 2.).is_none());
}

#[test]
fn a_cross_offered_row_reads_the_columns_padded_width_not_the_viewport() {
    use crate::tree::tests::attribute_table::{record, table};
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let host = |len| {
        block(&[
            len,
            px(2, 12.),
            [
                vec![3, 1],
                [0., 10., 0., 10.]
                    .into_iter()
                    .flat_map(f64::to_be_bytes)
                    .collect(),
            ]
            .concat(),
        ])
    };
    let run = |n, d| {
        keyframes(
            &[block(&[px(1, n)]), block(&[vec![1, 0]])],
            d,
            "linear",
            &[0],
        )
    };
    let raw = upload(&[
        node(1, 3, host(px(1, 420.)), &[2]),
        node(
            2,
            1,
            block(&[px(1, 100.), px(2, 12.), run(100., 2000.)]),
            &[3, 4],
        ),
        node(
            3,
            4,
            block(&[
                vec![1, 0],
                vec![2, 0],
                vec![40, 1],
                color([255, 0, 0]),
                run(40., 1000.),
            ]),
            &[],
        ),
        node(
            4,
            4,
            block(&[vec![1, 0], vec![2, 0], vec![40, 1], color([0, 0, 255])]),
            &[],
        ),
    ]);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&raw, 1.).unwrap().install_at(&mut t, at);
    let check = |t: &mut Tree, n, room, a| {
        t.sample_motion(ms(n));
        t.refresh(800., 12., 1.).unwrap();
        let s = t.seal().unwrap();
        let f = |i| t.layers.frames[t.elements.ids[&i]];
        assert_eq!((f(2).width, f(3).width, f(4).x), (room, a, 10. + a));
        let x = 10. + a + 2.;
        let (_, id, local, _) = s.hits.target_at(s.viewport, x, 3.).unwrap();
        assert_eq!((id, local), (4, 2.));
        let pix = s.rasterize().unwrap();
        let i = (3 * 800 + x as usize) * 4;
        assert_eq!(&pix[i..i + 4], &[0, 0, 255, 255]);
        s
    };
    check(&mut t, 0, 100., 40.);
    t.motion_endpoints().observe(at);
    let pin = check(&mut t, 500, 175., 63.75);
    p.apply(
        &table(1, 1, &[(3, host(px(1, 620.)))], &[record(1, 0, 3, &[2])]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, ms(500));
    check(&mut t, 500, 225., 76.25);
    assert!(p.apply(&set(1, 3, host(vec![1, 1])), 1.).is_err());
    check(&mut t, 1000, 350., 175.);
    t.motion_endpoints().observe(ms(1000));
    check(&mut t, 2000, 600., 300.);
    t.motion_endpoints().observe(ms(2000));
    assert!(!t.motion_active());
    assert_eq!(pin.hits.target_at(pin.viewport, 76., 3.).unwrap().1, 4);
}

#[test]
fn independent_cross_axis_loops_do_not_restart_a_finite_child() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for (axis, wrap, host) in [(1, 1, 3), (2, 3, 1)] {
        for order in [[2, 5], [5, 2]] {
            for scale in [0.5, 1., 2.] {
                let xy = |m, c| if axis == 1 { (m, c) } else { (c, m) };
                let run = |a, period, repeat| {
                    keyframes(
                        &[block(&[px(axis, a)]), block(&[vec![axis, 0]])],
                        period,
                        "linear",
                        repeat,
                    )
                };
                let leaf = |rgb| [px(axis, 600.), px(3 - axis, 8.), color(rgb), vec![40, 1]];
                let with = |attrs: [Bytes; 4], policy| {
                    block(&attrs.into_iter().chain([policy]).collect::<Vec<_>>())
                };
                let wire = upload(&[
                    node(1, host, block(&[px(axis, 600.), px(3 - axis, 16.)]), &order),
                    node(
                        2,
                        wrap,
                        block(&[px(axis, 600.), px(3 - axis, 8.), run(200., 2000., &[1])]),
                        &[3, 4],
                    ),
                    node(3, 4, with(leaf([255, 0, 0]), run(40., 1000., &[0])), &[]),
                    node(
                        4,
                        4,
                        block(&[
                            vec![axis, 0],
                            vec![3 - axis, 0],
                            color([0, 0, 255]),
                            vec![40, 1],
                        ]),
                        &[],
                    ),
                    node(5, 4, with(leaf([0, 255, 0]), run(100., 3000., &[1])), &[]),
                ]);
                let mut t = Tree::for_session(0);
                let mut p = Publisher::new(0);
                p.apply(&wire, scale).unwrap().install_at(&mut t, at);
                let check = |t: &mut Tree, n, room: f32, a: f32, other: f32| {
                    let (w, h) = xy(640. * scale, 16. * scale);
                    t.sample_motion(ms(n));
                    t.refresh(w, h, scale).unwrap();
                    let s = t.seal().unwrap();
                    let pixels = s.rasterize().unwrap();
                    for (id, len) in [(2, room), (3, a), (4, room - a), (5, other)] {
                        let f = t.layers.frames[t.elements.ids[&id]];
                        assert!(
                            (xy(f.width, f.height).0 / scale - len).abs() < 0.001,
                            "{axis} at {n} for {id}: {f:?} expected {len}"
                        );
                    }
                    let y = if order[0] == 2 { 2. } else { 10. };
                    for (main, cross, id, local, rgba) in [
                        (a + 2., y, 4, 2., [0, 0, 255, 255]),
                        (other - 2., 12. - y, 5, other - 2., [0, 255, 0, 255]),
                    ] {
                        let (x, y) = xy(main * scale, cross * scale);
                        let (_, hit, u, v) = s.hits.target_at(s.viewport, x, y).unwrap();
                        assert_eq!(hit, id);
                        assert!(((if axis == 1 { u } else { v }) - f64::from(local)).abs() < 0.001);
                        let i = (y as usize * w as usize + x as usize) * 4;
                        assert_eq!(&pixels[i..i + 4], &rgba);
                    }
                    let (x, y) = xy((other + 4.) * scale, (12. - y) * scale);
                    assert!(s.hits.target_at(s.viewport, x, y).is_none());
                    s
                };
                let pin = check(&mut t, 0, 200., 40., 100.);
                let old = pin.rasterize().unwrap();
                t.motion_endpoints().observe(at);
                let (w, h) = xy(640. * scale, 16. * scale);
                let mut trials = [500, 1000].map(|fail| {
                    let mut r = Raster::with_tree(Tree::for_session(0));
                    let mut writer = Publisher::new(0);
                    writer
                        .apply(&wire, scale)
                        .unwrap()
                        .install_at(&mut r.tree, at);
                    assert!(r.draw(w, h, scale).unwrap() == old);
                    r.tree.motion_endpoints().observe(at);
                    (fail, r, writer)
                });
                let y = if order[0] == 2 { 2. } else { 10. };
                let points = [(70., y), (150., y), (130., 12. - y), (220., 12. - y)]
                    .map(|(main, cross)| xy(main * scale, cross * scale));
                let picks = |r: &Raster| points.map(|(x, y)| r.hit_at(x, y));
                for (n, room, a, b) in [
                    (500, 300., 95., 183.33333),
                    (750, 350., 141.25, 225.),
                    (1000, 400., 200., 266.66666),
                    (1100, 420., 210., 283.33333),
                    (2000, 200., 100., 433.33333),
                    (3000, 400., 200., 100.),
                ] {
                    let reference = check(&mut t, n, room, a, b);
                    t.motion_endpoints().observe(ms(n));
                    assert!(t.motion_active());
                    if n > 1100 {
                        continue;
                    }
                    let expected = reference.rasterize().unwrap();
                    let targets = points.map(|(x, y)| {
                        reference
                            .hits
                            .target_at(reference.viewport, x, y)
                            .map(|(_, id, u, v)| (id, u, v))
                    });
                    for (fail, r, _) in &mut trials {
                        // The terminal refusal leaves the 500ms sample installed.
                        if *fail == 1000 && n == 750 {
                            continue;
                        }
                        r.tree.sample_motion(ms(n));
                        if n == *fail {
                            let shown = r.pixels().to_vec();
                            let hits = picks(r);
                            assert_ne!(hits[..2], targets[..2]);
                            assert_ne!(hits[2..], targets[2..]);
                            assert!(r.tree.layout(w, h, f32::MAX).is_err());
                            let error = r
                                .prepare(w, h, scale)
                                .unwrap()
                                .submit(|candidate, _| {
                                    assert!(candidate == expected && candidate != shown);
                                    Err("refused panels".into())
                                })
                                .unwrap_err();
                            assert_eq!(error, "refused panels");
                            drop(r.tree.motion_endpoints());
                            assert!(r.pixels() == shown);
                            assert_eq!(picks(r), hits);
                        } else {
                            assert!(r.draw(w, h, scale).unwrap() == expected);
                            assert_eq!(picks(r), targets);
                            for id in 2..=5 {
                                assert_eq!(bounds(r, id), t.layers.frames[t.elements.ids[&id]]);
                            }
                            r.tree.motion_endpoints().observe(ms(n));
                        }
                    }
                }
                for (_, mut r, mut writer) in trials {
                    for edit in [
                        set(2, wrap, block(&[px(axis, 600.), px(3 - axis, 8.)])),
                        set(5, 4, block(&leaf([0, 255, 0]))),
                    ] {
                        writer
                            .apply(&edit, scale)
                            .unwrap()
                            .install_at(&mut r.tree, ms(1100));
                    }
                    assert!(!r.tree.motion_active());
                }
                p.apply(&set(5, 4, block(&leaf([0, 255, 0]))), scale)
                    .unwrap()
                    .install_at(&mut t, ms(3000));
                check(&mut t, 3100, 420., 210., 600.);
                assert_eq!(pin.rasterize().unwrap(), old);
            }
        }
    }
}

#[test]
fn a_viewport_resize_at_the_deadline_releases_to_the_new_ordinary_split() {
    let start = Instant::now();
    let terminal = start + Duration::from_secs(1);
    for axis in [1, 2] {
        let dim = |w, h| if axis == 1 { (w, h) } else { (h, w) };
        let weight = |n: f64| [vec![axis, 3], n.to_be_bytes().to_vec()].concat();
        let doc = |run: bool| {
            let goal = weight(3.);
            let red = block(
                &[
                    goal.clone(),
                    vec![3 - axis, 0],
                    color([255, 0, 0]),
                    vec![40, 1],
                ]
                .into_iter()
                .chain(run.then(|| {
                    keyframes(
                        &[block(&[weight(1.)]), block(&[goal])],
                        1000.,
                        "linear",
                        &[0],
                    )
                }))
                .collect::<Vec<_>>(),
            );
            upload(&[
                node(
                    1,
                    if axis == 1 { 1 } else { 3 },
                    block(&[vec![1, 0], vec![2, 0]]),
                    &[2, 3],
                ),
                node(2, 4, red, &[]),
                node(
                    3,
                    4,
                    block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                    &[],
                ),
            ])
        };
        for scale in [0.5, 1., 2.] {
            let mut t = Tree::for_session(0);
            Publisher::new(0)
                .apply(&doc(true), 1.)
                .unwrap()
                .install_at(&mut t, start);
            present_initial(&mut t, start, 600., 600., 1.);
            t.sample_motion(terminal - Duration::from_micros(1));
            t.refresh(600., 600., 1.).unwrap();
            let pin = t.seal().unwrap();
            let saved = pin.rasterize().unwrap();
            let (x, y) = dim(500., 2.);
            assert_eq!(pin.hits.target_at(pin.viewport, x, y).unwrap().1, 3);
            t.sample_motion(terminal);
            t.refresh(800., 800., scale).unwrap();
            let ready = t.seal().unwrap();
            let mut d = Tree::default();
            d.upload_scaled(&doc(false), scale).unwrap();
            d.refresh(800., 800., scale).unwrap();
            assert!(ready.rasterize().unwrap() == d.seal().unwrap().rasterize().unwrap());
            let lengths = [2, 3].map(|id| {
                let f = t.layers.frames[t.elements.ids[&id]];
                dim(f.width, f.height).0
            });
            assert_eq!(lengths, [600., 200.]);
            for (pos, id, local) in [(599.5, 2, 599.5), (600.5, 3, 0.5)] {
                let (x, y) = dim(pos, 2.);
                let (_, hit, u, v) = ready.hits.target_at(ready.viewport, x, y).unwrap();
                assert_eq!(hit, id);
                assert_eq!(if axis == 1 { u } else { v }, f64::from(local / scale));
            }
            assert!(t.motion_active(), "terminal scene is only ready");
            drop(ready);
            t.refresh(800., 800., scale).unwrap();
            let installed = t.seal().unwrap();
            assert!(installed.rasterize().is_ok());
            t.motion_endpoints().observe(terminal);
            assert!(!t.motion_active());
            assert!(pin.rasterize().unwrap() == saved);
        }
    }
}

#[test]
fn detached_content_parent_remeasures_row_zero_after_a_sparse_child_edit() {
    use super::super::attribute_table::{record, table};
    let rows = |a, b, ms| keyframes(&[block(&[a]), block(&[b])], ms, "linear", &[0]);
    let parent = |last, ms| block(&[px(1, 60.), px(2, 8.), rows(vec![1, 1], last, ms)]);
    let child = |first| {
        block(&[
            vec![1, 0],
            px(2, 8.),
            color([255, 0, 0]),
            vec![40, 1],
            rows(px(1, first), vec![1, 0], 2000.),
        ])
    };
    let doc = table(
        0,
        1,
        &[(1, parent(px(1, 50.), 1000.)), (4, child(8.))],
        &[record(1, 0, 1, &[2]), record(2, 1, 4, &[])],
    );
    let mut t = Tree::default();
    t.upload_scaled(&doc, 2.).unwrap();
    assert!(Publisher::new(0).apply(&doc, 2.).is_err());
    let frame = |t: &mut Tree, device_width| {
        t.refresh(160., 16., 2.).unwrap();
        let scene = t.seal().unwrap();
        assert_eq!(t.layers.frames[t.elements.ids[&1]].width, device_width);
        assert_eq!(
            scene
                .hits
                .target_at(scene.viewport, device_width - 1., 2.)
                .unwrap()
                .1,
            2
        );
        assert!(
            scene
                .hits
                .target_at(scene.viewport, device_width + 1., 2.)
                .is_none()
        );
        scene
    };
    let first = frame(&mut t, 16.);
    let patch = |kind, id, fields, kids: &[u64]| {
        table(id, id, &[(kind, fields)], &[record(id, 0, kind, kids)])
    };
    t.patch(&patch(4, 2, child(20.), &[])).unwrap();
    assert_eq!(
        &first.rasterize().unwrap()[15 * 4..17 * 4],
        &[255, 0, 0, 255, 0, 0, 0, 0]
    );
    drop(first);
    let current = frame(&mut t, 40.);
    let pixels = current.rasterize().unwrap();
    assert_eq!(&pixels[39 * 4..41 * 4], &[255, 0, 0, 255, 0, 0, 0, 0]);
    let prior = t.encode();
    for (last, ms) in [
        (px(1, f64::NAN), 1000.),
        (px(1, 65_537.), 1000.),
        (px(2, 50.), 1000.),
        (px(1, 50.), 0.),
    ] {
        assert!(t.patch(&patch(1, 1, parent(last, ms), &[2])).is_err());
        assert_eq!(t.encode(), prior);
    }
    assert!(current.rasterize().unwrap() == pixels);
}

mod boundaries;
pub(in crate::tree::tests) mod distribution;
pub(in crate::tree::tests) mod natural;
pub(in crate::tree::tests) mod upward;

#[test]
fn a_parent_and_image_swap_at_regular_completion_reflow_the_cross_axis_before_release() {
    use crate::tree::tests::images::{GRID, WIDE, load, loader, path};
    let art = |file| block(&[path(file), vec![1, 0], vec![2, 1], vec![40, 1]]);
    let panel = |animated| {
        if animated {
            block(&[
                vec![1, 0],
                vec![2, 0],
                keyframes(
                    &[block(&[px(1, 40.)]), block(&[vec![1, 0]])],
                    1000.,
                    "linear",
                    &[0],
                ),
            ])
        } else {
            block(&[vec![1, 0], vec![2, 0]])
        }
    };
    let parent = |w| block(&[px(1, w), vec![2, 0]]);
    let doc = |w, animated, file| {
        upload(&[
            node(1, 1, parent(w), &[2, 4]),
            node(2, 4, panel(animated), &[3]),
            node(3, 9, art(file), &[]),
            node(
                4,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let mut l = loader();
    let start = Instant::now();
    let end = start + Duration::from_secs(1);
    let sample = |t: &mut Tree, now, w| {
        t.sample_motion(now);
        t.refresh(w, 240., 1.).unwrap();
        t.seal().unwrap()
    };
    p.apply(&doc(600., true, GRID), 1.)
        .unwrap()
        .install_at(&mut t, start);
    load(&mut t, &mut l);
    sample(&mut t, start, 600.);
    t.motion_endpoints().observe(start);
    let old = sample(&mut t, end - Duration::from_micros(1), 600.);
    let pixels = old.rasterize().unwrap();
    let before = t.layers.frames[t.elements.ids[&3]];
    assert!((before.width - 300.).abs() < 0.001 && (before.height - 180.).abs() < 0.001);
    p.apply(&set(1, 1, parent(800.)), 1.)
        .unwrap()
        .install_at(&mut t, end);
    p.apply(&set(3, 9, art(WIDE)), 1.)
        .unwrap()
        .install_at(&mut t, end);
    load(&mut t, &mut l);
    let mut plain = Tree::default();
    plain.upload(&doc(800., false, WIDE)).unwrap();
    load(&mut plain, &mut loader());
    plain.refresh(800., 240., 1.).unwrap();
    let expected = plain.seal().unwrap().rasterize().unwrap();
    for ms in [0, 1, 2] {
        let now = end + Duration::from_millis(ms);
        let s = sample(&mut t, now, 800.);
        let after = t.layers.frames[t.elements.ids[&3]];
        assert_eq!((after.width, after.height), (400., 200.));
        assert!(s.rasterize().unwrap() == expected);
        for (x, id) in [(399., 3), (401., 4)] {
            assert_eq!(s.hits.target_at(s.viewport, x, 2.).unwrap().1, id);
        }
        if ms == 0 {
            assert!(t.motion_active());
        } else {
            t.motion_endpoints().observe(now);
            assert!(!t.motion_active());
        }
    }
    assert!(old.rasterize().unwrap() == pixels);
}

#[test]
fn cancelling_the_last_size_track_uses_the_bound_image_even_during_cleanup() {
    use crate::tree::tests::images::{GRID, WIDE, load, loader, path};
    let art = |file| block(&[path(file), vec![1, 0], vec![2, 1], vec![40, 1]]);
    let panel = |moving: bool| {
        block(
            &[px(1, 40.), px(2, 240.)]
                .into_iter()
                .chain(moving.then(|| {
                    keyframes(
                        &[block(&[px(1, 40.)]), block(&[vec![1, 0]])],
                        1000.,
                        "linear",
                        &[0],
                    )
                }))
                .collect::<Vec<_>>(),
        )
    };
    let doc = |moving, file| {
        upload(&[
            node(3, 1, block(&[px(1, 600.), px(2, 240.)]), &[1]),
            node(1, 4, panel(moving), &[2]),
            node(2, 9, art(file), &[]),
        ])
    };
    let scene = |t: &mut Tree| {
        t.refresh(600., 240., 1.).unwrap();
        t.seal().unwrap()
    };
    let start = Instant::now();
    let mid = start + Duration::from_millis(500);
    for early in [true, false] {
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let mut l = loader();
        p.apply(&doc(true, GRID), 1.)
            .unwrap()
            .install_at(&mut t, start);
        load(&mut t, &mut l);
        present_initial(&mut t, start, 600., 240., 1.);
        assert!(t.motion_active());
        t.sample_motion(mid);
        let old = scene(&mut t);
        let before = old.rasterize().unwrap();
        let image = |t: &Tree| t.layers.frames[t.elements.ids[&2]];
        assert_eq!((image(&t).width, image(&t).height), (320., 192.));
        p.apply(&set(2, 9, art(WIDE)), 1.)
            .unwrap()
            .install_at(&mut t, mid);
        let (ticket, req) = t.next_image().unwrap();
        p.apply(&set(1, 4, panel(false)), 1.)
            .unwrap()
            .install_at(&mut t, mid);
        let check = |t: &mut Tree, file, h| {
            let s = scene(t);
            assert!(!t.motion_active());
            assert_eq!((image(t).width, image(t).height), (40., h));
            assert_eq!(s.hits.target_at(s.viewport, 39., h - 1.).unwrap().1, 2);
            assert!(s.hits.target_at(s.viewport, 39., h + 1.).is_none());
            assert!(s.hits.target_at(s.viewport, 41., 1.).is_none());
            let mut plain = Tree::default();
            plain.upload(&doc(false, file)).unwrap();
            load(&mut plain, &mut loader());
            assert!(s.rasterize().unwrap() == scene(&mut plain).rasterize().unwrap());
        };
        if !early {
            check(&mut t, GRID, 24.);
        }
        assert!(l.fulfill(req, |s| t.complete_image(&ticket, s)));
        check(&mut t, WIDE, 20.);
        assert!(!t.sample_motion(start + Duration::from_secs(2)));
        check(&mut t, WIDE, 20.);
        assert!(t.layers.trace.is_empty());
        assert!(old.rasterize().unwrap() == before);
        assert_eq!(old.hits.target_at(old.viewport, 319., 191.).unwrap().1, 2);
    }
}

#[test]
fn a_refused_release_retries_the_accepted_offer_and_retires_only_on_delivery() {
    enum Offer {
        Unchanged,
        Viewport,
        Parent,
        FillToFixed,
    }
    use Offer::*;
    for (axis, kind) in [(1, 1), (2, 3)] {
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        let host = |n| block(&[px(axis, n), px(3 - axis, 12.)]);
        let doc = |root, first| {
            upload(&[
                node(1, kind, root, &[2, 3]),
                node(2, 4, first, &[]),
                node(
                    3,
                    4,
                    block(&[
                        vec![axis, 0],
                        px(3 - axis, 12.),
                        color([0, 0, 255]),
                        vec![40, 1],
                    ]),
                    &[],
                ),
            ])
        };
        for offer in [Unchanged, Viewport, Parent, FillToFixed] {
            let resized = !matches!(offer, Unchanged);
            let extent = if resized { 800. } else { 600. };
            let split = if resized { 600. } else { 300. };
            let root = |n| {
                if matches!(offer, Viewport) || matches!(offer, FillToFixed) && n == 600. {
                    block(&[vec![axis, 0], px(3 - axis, 12.)])
                } else {
                    host(n)
                }
            };
            let from = if resized {
                vec![axis, 0]
            } else {
                px(axis, 40.)
            };
            let goal = if resized {
                [vec![axis, 3], 3f64.to_be_bytes().to_vec()].concat()
            } else {
                vec![axis, 0]
            };
            let red = [255, 0, 0];
            let run = keyframes(
                &[block(&[from]), block(std::slice::from_ref(&goal))],
                1000.,
                "linear",
                &[0],
            );
            let first = block(&[goal, px(3 - axis, 12.), color(red), vec![40, 1], run]);
            for scale in [0.5, 1., 2.] {
                let mut r = Raster::with_tree(Tree::for_session(0));
                let mut p = Publisher::new(0);
                let start = Instant::now();
                let end = start + Duration::from_secs(1);
                p.apply(&doc(root(600.), first.clone()), scale)
                    .unwrap()
                    .install_at(&mut r.tree, start);
                // Keep the viewport fixed for the pure model edit.
                let viewport = if matches!(offer, Parent) { 800. } else { 600. };
                let (w, h) = xy(viewport * scale, 12. * scale);
                r.draw(w, h, scale).unwrap();
                r.tree.motion_endpoints().observe(start);
                r.tree.sample_motion(end - Duration::from_micros(1));
                let old = r.draw(w, h, scale).unwrap().to_vec();
                let (x, y) = xy(500. * scale, 3. * scale);
                let hit = r.hit_at(x, y).unwrap();
                assert_eq!(hit.0, 3);
                if matches!(offer, Parent | FillToFixed) {
                    p.apply(&set(1, kind, host(extent)), scale)
                        .unwrap()
                        .install_at(&mut r.tree, end);
                }
                let (w, h) = xy(extent as f32 * scale, 12. * scale);
                let mut plain = Raster::default();
                plain
                    .tree
                    .upload_scaled(
                        &doc(
                            root(extent),
                            block(&[px(axis, split), px(3 - axis, 12.), color(red), vec![40, 1]]),
                        ),
                        scale,
                    )
                    .unwrap();
                let expected = plain.draw(w, h, scale).unwrap();
                r.tree.sample_motion(end);
                assert!(r.tree.layout(w, h, f32::MAX).is_err());
                assert!(r.tree.motion_active());
                assert!(r.pixels() == old);
                assert_eq!(r.hit_at(x, y), Some(hit));
                let err = r
                    .prepare(w, h, scale)
                    .unwrap()
                    .submit(|candidate, _| {
                        assert!(candidate == expected);
                        Err("release refused".into())
                    })
                    .unwrap_err();
                assert_eq!(err, "release refused");
                drop(r.tree.motion_endpoints());
                assert!(r.tree.motion_active());
                assert!(r.pixels() == old);
                assert_eq!(r.hit_at(x, y), Some(hit));
                assert_eq!(r.tree.encode(), doc(root(extent), first.clone()));
                r.tree.sample_motion(end);
                assert!(r.draw(w, h, scale).unwrap() == expected);
                r.tree.motion_endpoints().observe(end);
                assert!(!r.tree.motion_active());
                for id in [2, 3] {
                    assert_eq!(bounds(&r, id), bounds(&plain, id));
                }
                for u in [split as f32 - 2., split as f32 + 2.] {
                    let (x, y) = xy(u * scale, 3. * scale);
                    assert_eq!(r.hit_at(x, y), plain.hit_at(x, y));
                }
                let draws = r.draws;
                r.draw(w, h, scale).unwrap();
                assert_eq!(r.draws, draws);
                assert!(r.tree.layers.trace.is_empty());
            }
        }
    }
}

#[test]
fn a_continuous_parent_offer_preserves_the_child_curve_through_a_lost_release() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        let (w, h) = xy(800., 12.);
        let parent = keyframes(
            &[block(&[px(axis, 600.)]), block(&[px(axis, 800.)])],
            2000.,
            "linear",
            &[0],
        );
        for curve in ["linear", "ease_in", "ease_out", "ease_in_out"] {
            let child = keyframes(
                &[block(&[px(axis, 40.)]), block(&[vec![axis, 0]])],
                1000.,
                curve,
                &[0],
            );
            let doc = upload(&[
                node(
                    1,
                    kind,
                    block(&[px(axis, 600.), px(3 - axis, 12.), parent.clone()]),
                    &[2, 3],
                ),
                node(
                    2,
                    4,
                    block(&[
                        vec![axis, 0],
                        px(3 - axis, 12.),
                        color([255, 0, 0]),
                        vec![40, 1],
                        child,
                    ]),
                    &[],
                ),
                node(
                    3,
                    4,
                    block(&[
                        vec![axis, 0],
                        px(3 - axis, 12.),
                        color([0, 0, 255]),
                        vec![40, 1],
                    ]),
                    &[],
                ),
            ]);
            for hz in [30, 60, 120] {
                let mut t = Tree::for_session(0);
                let start = Instant::now();
                Publisher::new(0)
                    .apply(&doc, 1.)
                    .unwrap()
                    .install_at(&mut t, start);
                present_initial(&mut t, start, w, h, 1.);
                let mut installed = t.seal().unwrap();
                for i in 1..=2 * hz {
                    let us = i * 1_000_000 / hz;
                    let now = start + Duration::from_micros(us);
                    t.sample_motion(now);
                    let seconds = us as f64 / 1e6;
                    let room = 600. + 100. * seconds;
                    let a = 40. + (room / 2. - 40.) * eased(curve, seconds.min(1.));
                    if i == hz {
                        let old = installed.rasterize().unwrap();
                        assert!(t.layout(w, h, f32::MAX).is_err());
                        t.refresh(w, h, 1.).unwrap();
                        let lost = t.seal().unwrap();
                        drop(t.motion_endpoints());
                        assert!(lost.rasterize().unwrap() != old);
                        assert!(installed.rasterize().unwrap() == old);
                        assert!(t.motion_active());
                        t.sample_motion(now);
                    }
                    t.refresh(w, h, 1.).unwrap();
                    installed = t.seal().unwrap();
                    for (id, len) in [(1, room), (2, a), (3, room - a)] {
                        let f = t.layers.frames[t.elements.ids[&id]];
                        assert!(
                            (xy(f.width, f.height).0 - len as f32).abs() < 0.001,
                            "{axis}/{hz} {curve} {us}: {f:?} expected {len}"
                        );
                    }
                    if i == hz || i == 2 * hz {
                        let pixels = installed.rasterize().unwrap();
                        for (u, id, ink) in
                            [(a - 2., 2, [255, 0, 0, 255]), (a + 2., 3, [0, 0, 255, 255])]
                        {
                            let (x, y) = xy(u as f32, 3.);
                            let off = 4 * (y as usize * w as usize + x as usize);
                            assert_eq!(&pixels[off..off + 4], &ink);
                            let (_, hit, lx, ly) =
                                installed.hits.target_at(installed.viewport, x, y).unwrap();
                            assert_eq!(
                                (hit, xy(lx as f32, ly as f32).0),
                                (id, if id == 2 { u as f32 } else { 2. })
                            );
                        }
                    }
                    t.motion_endpoints().observe(now);
                    assert_eq!(t.motion_active(), i < 2 * hz);
                }
            }
        }
    }
}
