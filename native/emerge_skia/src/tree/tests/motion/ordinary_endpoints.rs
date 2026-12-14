//! Publicly expressible endpoints of main's dimension_samples fixtures. Bounds
//! can be ordinary declarations, never length keys. No AxisFootprint injector.
use super::*;

fn transition(a: Bytes, b: Bytes) -> Bytes {
    keyframes(&[block(&[a]), block(&[b])], 1000., "linear", &[0])
}
#[test]
fn a_definite_parent_keeps_even_siblings_at_the_sampled_edges_through_release() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        let parent = |length: Bytes, run: Option<Bytes>| {
            block(
                &[length, px(3 - axis, 40.), number(4, 7.), vec![37, 1]]
                    .into_iter()
                    .chain(run)
                    .collect::<Vec<_>>(),
            )
        };
        let child = |rgb| {
            block(&[
                px(axis, 20.),
                px(3 - axis, 40.),
                vec![5, 1],
                vec![6, 1],
                color(rgb),
                vec![40, 1],
            ])
        };
        let doc = |attrs| {
            upload(&[
                node(1, kind, attrs, &[2, 3]),
                node(2, 4, child([255, 0, 0]), &[]),
                node(3, 4, child([0, 0, 255]), &[]),
            ])
        };
        let (w, h) = if axis == 1 { (600., 40.) } else { (40., 600.) };
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let at = Instant::now();
        // Static source of the reference test: 200px natural floor, inactive
        // even spacing, two centered siblings as a single 47px group.
        let bound = [vec![axis, 5, 1], number(2, 200.)].concat();
        p.apply(&doc(parent(bound.clone(), None)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        let draw = |t: &mut Tree| {
            t.refresh(w, h, 1.).unwrap();
            t.seal().unwrap()
        };
        let _plain = draw(&mut t);
        let start = |t: &Tree, id| {
            let f = t.layers.frames[t.elements.ids[&id]];
            if axis == 1 { f.x } else { f.y }
        };
        assert_eq!(start(&t, 2), 76.5);
        assert!(
            p.apply(
                &set(
                    1,
                    kind,
                    parent(px(axis, 600.), Some(transition(bound, px(axis, 600.))))
                ),
                1.
            )
            .is_err()
        );
        p.apply(
            &set(
                1,
                kind,
                parent(
                    px(axis, 600.),
                    Some(transition(px(axis, 200.), px(axis, 600.))),
                ),
            ),
            1.,
        )
        .unwrap()
        .install_at(&mut t, at);
        for us in [0, 1, 250000, 500000, 750000, 999999, 1000000, 1500000] {
            let now = at + Duration::from_micros(us);
            t.sample_motion(now);
            let room = 200. + 400. * (us as f64 / 1e6).min(1.);
            compare(&mut t, &doc(parent(px(axis, room), None)), [w, h], &[2, 3]);
            assert_eq!(start(&t, 2), 0.);
            assert!((f64::from(start(&t, 3)) - (room - 20.)).abs() < 0.001);
            t.motion_endpoints().observe(now);
        }
        assert!(!t.motion_active());
    }
}

#[test]
fn implicit_column_reads_the_childs_actual_demand_not_its_pixel_or_fill_spelling_alone() {
    let at = Instant::now();
    let attrs = |size: Bytes| block(&[size, px(2, 40.), color([255, 0, 0]), vec![40, 1]]);
    let cap = super::super::bounded::bound(1, 4, 50., Some(1.), false);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let doc = upload(&[
        node(1, 4, block(&[px(1, 600.), px(2, 40.)]), &[2]),
        node(
            2,
            3,
            block(&[px(2, 40.), color([0, 0, 255]), vec![40, 1]]),
            &[3],
        ),
        node(3, 4, attrs(px(1, 40.)), &[]),
    ]);
    p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
    let check = |t: &mut Tree, parent: f32, child: f32| {
        t.refresh(600., 40., 1.).unwrap();
        let s = t.seal().unwrap();
        let rgba = s.rasterize().unwrap();
        for (i, w) in [(2, parent), (3, child)] {
            assert_eq!(t.layers.frames[t.elements.ids[&i]].width, w);
        }
        for x in 0..600 {
            let u = x as f32 + 0.5;
            let (target, ink) = if u < child {
                (Some(3), [255, 0, 0, 255])
            } else if u < parent {
                (Some(2), [0, 0, 255, 255])
            } else {
                (None, [0; 4])
            };
            assert_eq!(&rgba[4 * x..4 * x + 4], &ink);
            assert_eq!(
                s.hits.target_at(s.viewport, u, 3.).map(|(_, i, _, _)| i),
                target
            );
        }
        s
    };
    let pin = check(&mut t, 40., 40.);
    let old = pin.rasterize().unwrap();
    assert!(
        p.apply(&set(3, 4, attrs(transition(px(1, 40.), cap.clone()))), 1.)
            .is_err()
    );
    p.apply(&set(3, 4, attrs(cap)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    drop(check(&mut t, 600., 50.));
    p.apply(&set(3, 4, attrs(transition(px(1, 40.), px(1, 50.)))), 1.)
        .unwrap()
        .install_at(&mut t, at);
    for (ms, width) in [(0, 40.), (500, 45.), (1000, 50.)] {
        let now = at + Duration::from_millis(ms);
        t.sample_motion(now);
        drop(check(&mut t, width, width));
        t.motion_endpoints().observe(now);
    }
    assert!(pin.rasterize().unwrap() == old);
}

#[test]
fn a_moving_float_or_wrapped_leaf_uses_the_same_breaks_as_a_plain_pixel_edit() {
    for kind in [2, 7, 8] {
        let doc = |size: Bytes| {
            upload(&[
                node(1, kind, block(&[px(1, 100.), px(2, 80.)]), &[2, 3]),
                node(
                    2,
                    4,
                    block(&[
                        size,
                        px(2, 20.),
                        vec![5, 2],
                        color([255, 0, 0]),
                        vec![40, 1],
                    ]),
                    &[],
                ),
                node(
                    3,
                    4,
                    block(&[
                        px(1, 30.),
                        px(2, 20.),
                        vec![5, 0],
                        color([0, 0, 255]),
                        vec![40, 1],
                    ]),
                    &[],
                ),
            ])
        };
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let at = Instant::now();
        p.apply(&doc(transition(px(1, 40.), px(1, 80.))), 1.)
            .unwrap()
            .install_at(&mut t, at);
        for ms in [0, 500, 749, 750, 751, 900, 1000, 1200] {
            let now = at + Duration::from_millis(ms);
            t.sample_motion(now);
            let w = 40. + 40. * (ms as f64 / 1000.).min(1.);
            compare(&mut t, &doc(px(1, w)), [100., 80.], &[2, 3]);
            t.motion_endpoints().observe(now);
        }
        assert!(!t.motion_active());
    }
}

// A fresh plain tree has no cached offer, transform, clip or pick. Check both
// the sampled owner's placement and what every pointer position can actually hit.
fn compare(t: &mut Tree, plain: &Bytes, size: [f32; 2], ids: &[u64]) {
    let draw = |t: &mut Tree| {
        t.refresh(size[0], size[1], 1.).unwrap();
        t.seal().unwrap()
    };
    let actual = draw(t);
    let mut fresh = Tree::default();
    fresh.upload(plain).unwrap();
    let expected = draw(&mut fresh);
    for id in ids {
        assert_eq!(
            t.layers.frames[t.elements.ids[id]],
            fresh.layers.frames[fresh.elements.ids[id]]
        );
    }
    assert!(actual.rasterize().unwrap() == expected.rasterize().unwrap());
    for y in 0..size[1] as usize {
        for x in 0..size[0] as usize {
            let pick = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, x as f32 + 0.5, y as f32 + 0.5)
                    .map(|(_, i, x, y)| (i, x, y))
            };
            assert_eq!(pick(&actual), pick(&expected));
        }
    }
}

#[test]
fn a_paint_sample_preserves_transformed_sibling_charges_in_an_inset_pool() {
    for (axis, kind, size) in [(1, 1, [600., 40.]), (2, 3, [40., 600.])] {
        for angle in [0., 33., 90.] {
            for even in [0, 1] {
                let pool = block(&[
                    px(axis, 600.),
                    px(3 - axis, 40.),
                    [vec![3, 0], 5f64.to_be_bytes().to_vec()].concat(),
                    [vec![14, 0], 2f64.to_be_bytes().to_vec()].concat(),
                    number(4, 7.),
                    vec![37, even],
                ]);
                let cell = |floor, rgb, ink| {
                    block(&[
                        super::super::bounded::bound(
                            axis,
                            if floor { 5 } else { 4 },
                            if floor { 700. } else { 50. },
                            Some(if floor { 2. } else { 1. }),
                            false,
                        ),
                        px(3 - axis, 40.),
                        vec![5, 1],
                        vec![6, 1],
                        number(79, angle),
                        number(78, 1.5),
                        color(rgb),
                        vec![40, 1],
                        ink,
                    ])
                };
                let doc = |ink| {
                    upload(&[
                        node(1, kind, pool.clone(), &[2, 3]),
                        node(2, 4, cell(false, [255, 0, 0], number(35, 1.)), &[]),
                        node(3, 4, cell(true, [0, 0, 255], ink), &[]),
                    ])
                };
                let at = Instant::now();
                let mut t = Tree::for_session(0);
                let mut p = Publisher::new(0);
                p.apply(&doc(scalar_spec(35, &[1., 0.], 100., "linear", &[0])), 1.)
                    .unwrap()
                    .install_at(&mut t, at);
                for (ms, alpha) in [(0, 1.), (50, 0.5), (100, 0.)] {
                    let now = at + Duration::from_millis(ms);
                    t.sample_motion(now);
                    compare(&mut t, &doc(number(35, alpha)), size, &[2, 3]);
                    t.motion_endpoints().observe(now);
                }
            }
        }
    }
}

#[test]
fn end_aligned_content_and_front_attachment_follow_the_sampled_box() {
    for (axis, kind, size) in [(1, 1, [600., 40.]), (2, 3, [40., 600.])] {
        let attrs = |length| block(&[length, px(3 - axis, 40.), vec![5, 1], vec![6, 1]]);
        let doc = |length| {
            upload(&[
                node(
                    1,
                    kind,
                    block(&[px(axis, 600.), px(3 - axis, 40.)]),
                    &[2, 3],
                ),
                super::super::nearby::mounted(node(2, 4, attrs(length), &[10]), &[(6, 20)]),
                node(
                    10,
                    4,
                    block(&[
                        px(1, 100.),
                        px(2, 100.),
                        vec![5, 2],
                        vec![6, 2],
                        color([255, 0, 0]),
                        vec![40, 1],
                    ]),
                    &[],
                ),
                node(
                    20,
                    4,
                    block(&[
                        px(1, 10.),
                        px(2, 10.),
                        vec![5, 2],
                        vec![6, 2],
                        color([0, 255, 0]),
                        vec![40, 1],
                    ]),
                    &[],
                ),
                node(
                    3,
                    4,
                    block(&[
                        vec![axis, 0],
                        px(3 - axis, 40.),
                        color([0, 0, 255]),
                        vec![40, 1],
                    ]),
                    &[],
                ),
            ])
        };
        let at = Instant::now();
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(&doc(transition(px(axis, 40.), px(axis, 100.))), 1.)
            .unwrap()
            .install_at(&mut t, at);
        for ms in [0, 1, 250, 500, 750, 999, 1000] {
            let now = at + Duration::from_millis(ms);
            t.sample_motion(now);
            compare(
                &mut t,
                &doc(px(axis, 40. + 60. * ms as f64 / 1000.)),
                size,
                &[2, 3, 10, 20],
            );
            t.motion_endpoints().observe(now);
        }
        p.apply(&set(2, 4, attrs(vec![axis, 1])), 1.)
            .unwrap()
            .install_at(&mut t, at + Duration::from_secs(1));
        compare(&mut t, &doc(px(axis, 100.)), size, &[2, 3, 10, 20]);
    }
}

#[test]
fn a_capped_peer_refits_at_one_sample_after_failed_edits_and_absent_field_restoration() {
    use super::super::{boundaries::uniform, bounded::bound};
    let host = |padded| {
        if padded {
            block(&[vec![1, 0], px(2, 60.), uniform(3, 20.)])
        } else {
            block(&[px(1, 800.)])
        }
    };
    let child = |width, ink| block(&[width, px(2, 20.), color(ink), vec![40, 1]]);
    let cap = bound(1, 4, 50., None, false);
    let moving = block(&[
        vec![1, 0],
        px(2, 20.),
        color([0, 255, 0]),
        vec![40, 1],
        transition(px(1, 40.), vec![1, 0]),
    ]);
    let doc = |padded, middle| {
        upload(&[
            node(1, 1, host(padded), &[2, 3, 4]),
            node(2, 4, child(cap.clone(), [255, 0, 0]), &[]),
            node(3, 4, middle, &[]),
            node(4, 4, child(vec![1, 0], [0, 0, 255]), &[]),
        ])
    };
    let mut r = Raster::with_tree(Tree::for_session(0));
    let mut p = Publisher::new(0);
    let start = Instant::now();
    p.apply(&doc(true, moving.clone()), 1.)
        .unwrap()
        .install_at(&mut r.tree, start);
    r.draw(600., 60., 1.).unwrap();
    r.tree.motion_endpoints().observe(start);
    for (ms, padded, offer, scale, reject) in [
        (500, true, 600., 1., false),
        (500, true, 600., 2., false),
        (500, true, 700., 2., false),
        (500, false, 900., 1., true),
        (500, true, 600., 1., false),
        (500, false, 900., 1., false),
        (500, true, 600., 1., false),
        (1000, true, 600., 1., false),
    ] {
        let now = start + Duration::from_millis(ms);
        p.apply(&set(1, 1, host(padded)), scale)
            .unwrap()
            .install_at(&mut r.tree, now);
        let expected = doc(padded, moving.clone());
        assert_eq!(r.tree.encode(), expected);
        for bad in [
            set(999, 4, child(vec![1, 0], [0; 3])),
            set(3, 4, child(transition(px(1, 40.), cap.clone()), [0; 3])),
        ] {
            assert!(p.apply(&bad, scale).is_err());
            assert_eq!(r.tree.encode(), expected);
        }
        r.tree.sample_motion(now);
        let (w, h) = (offer * scale, 60. * scale);
        let pad = if padded { 20. } else { 0. };
        let remaining = if padded { offer - 40. } else { 800. } - 50.;
        let goal = remaining / 2.;
        let width = if ms == 500 { (40. + goal) / 2. } else { goal };
        let mut plain = Raster::default();
        plain
            .tree
            .upload_scaled(&doc(padded, child(px(1, width.into()), [0, 255, 0])), scale)
            .unwrap();
        plain.draw(w, h, scale).unwrap();
        if reject {
            let old = r.pixels().to_vec();
            let hit = Some((2, 3., 4.));
            assert_eq!(r.hit_at(46., 48.), hit);
            assert_eq!(plain.hit_at(46., 48.), None);
            let err = r
                .prepare(w, h, scale)
                .unwrap()
                .submit(|candidate, reused| {
                    assert!(!reused && candidate == plain.pixels());
                    Err("refused resized lane".into())
                })
                .unwrap_err();
            assert_eq!(err, "refused resized lane");
            drop(r.tree.motion_endpoints());
            assert!(r.pixels() == old);
            assert_eq!(r.hit_at(46., 48.), hit);
            r.tree.sample_motion(now);
        }
        assert!(r.draw(w, h, scale).unwrap() == plain.pixels());
        for (id, x, span) in [
            (2, pad, 50.),
            (3, pad + 50., width),
            (4, pad + 50. + width, remaining - width),
        ] {
            let b = bounds(&r, id);
            assert_eq!((b.x, b.width), (x * scale, span * scale));
            assert_eq!(
                r.hit_at((x + 3.) * scale, (pad + 4.) * scale),
                Some((id, 3., 4.))
            );
        }
        r.tree.motion_endpoints().observe(now);
        assert_eq!(r.tree.motion_active(), ms < 1000);
    }
}

#[test]
fn authored_splits_do_not_borrow_the_running_loops_width_or_advance_its_clock() {
    let run = keyframes(
        &[block(&[px(1, 999.)]), block(&[px(1, 800.)])],
        1000.,
        "linear",
        &[1],
    );
    let start = Instant::now();
    let doc = |length, animation: Option<Bytes>| {
        let fields = [length, px(2, 8.), color([255, 0, 0]), vec![40, 1]]
            .into_iter()
            .chain(animation)
            .collect::<Vec<_>>();
        upload(&[
            node(1, 1, block(&[px(1, 600.), px(2, 8.)]), &[2, 3]),
            node(2, 4, block(&fields), &[]),
            node(
                3,
                4,
                block(&[vec![1, 0], px(2, 8.), color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    // The projected cap is an alternative operand, not an animation key or
    // a change in the live declaration. Take it from an ordinary cold Row.
    let plain = |length, charge| {
        let mut r = Raster::default();
        r.tree.upload(&doc(length, None)).unwrap();
        r.draw(600., 8., 1.).unwrap();
        assert_eq!(bounds(&r, 2).width, charge);
        assert_eq!(bounds(&r, 3).width, 600. - charge);
        let e = &r.tree.elements;
        e.attrs.authored(e.ids[&2]).sizing.width
    };
    let base = plain(px(1, 40.), 40.);
    let cap = plain(super::super::bounded::bound(1, 4, 50., None, false), 50.);
    let wire = doc(px(1, 40.), Some(run));
    let mut t = Tree::for_session(0);
    Publisher::new(0)
        .apply(&wire, 1.)
        .unwrap()
        .install_at(&mut t, start);
    let check = |t: &Tree| {
        let e = &t.elements;
        assert_eq!(e.attrs.authored(e.ids[&2]).sizing.width, base);
        let residual = |room, override_width: Option<Length>| {
            shapes::FillShares::endpoint_split(e, e.ids[&1], room, 0, 1., |c| {
                let w = e.attrs.authored(c).sizing.width;
                if c == e.ids[&2] {
                    override_width.unwrap_or(w)
                } else {
                    w
                }
            })
            .unwrap()
            .share(1.)
        };
        assert_eq!(residual(600., None), 560.);
        assert_eq!(residual(600., Some(cap)), 550.);
        assert_eq!(residual(800., Some(cap)), 750.);
        assert_eq!(residual(600., None), 560.);
        assert_eq!(t.encode(), wire);
    };
    check(&t); // before any frame exists
    for (ms, width) in [(0, 999.), (500, 899.5), (1000, 999.), (1250, 949.25)] {
        let now = start + Duration::from_millis(ms);
        t.sample_motion(now);
        t.refresh(600., 8., 1.).unwrap();
        let s = t.seal().unwrap();
        let before = t.frames().collect::<Vec<_>>();
        assert_eq!(t.layers.frames[t.elements.ids[&2]].width, width);
        assert_eq!(t.layers.frames[t.elements.ids[&3]].width, 0.);
        check(&t);
        assert_eq!(t.frames().collect::<Vec<_>>(), before);
        assert_eq!(s.hits.target_at(s.viewport, 599., 1.).unwrap().1, 2);
        assert_eq!(s.rasterize().unwrap(), [255, 0, 0, 255].repeat(600 * 8));
        s.size_frame.observe(now);
        t.motion_endpoints().observe(now);
        assert!(t.motion_active());
    }
}
