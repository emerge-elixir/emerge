use super::*;

fn inner(axis: u8, n: f64) -> Bytes {
    block(&[px(axis, n), px(3 - axis, 8.)])
}
fn root(axis: u8, descending: bool, curve: &str) -> Bytes {
    let mut keys = [block(&[vec![axis, 1]]), block(&[px(axis, 600.)])];
    if descending {
        keys.reverse();
    }
    block(&[
        px(axis, 10.),
        px(3 - axis, 8.),
        color([0, 255, 0]),
        vec![40, 1],
        keyframes(&keys, 1000., curve, &[0]),
    ])
}
pub(in crate::tree::tests) fn doc(axis: u8, descending: bool, curve: &str) -> Bytes {
    let cell = |ink| block(&[vec![axis, 0], px(3 - axis, 8.), color(ink), vec![40, 1]]);
    upload(&[
        node(
            1,
            if axis == 1 { 1 } else { 3 },
            root(axis, descending, curve),
            &[2, 3],
        ),
        node(2, 4, cell([255, 0, 0]), &[4]),
        node(3, 4, cell([0, 0, 255]), &[5]),
        node(4, 4, inner(axis, 20.), &[]),
        node(5, 4, inner(axis, 20.), &[]),
    ])
}
#[test]
fn a_content_endpoint_blends_the_allowance_for_each_passive_fill_not_just_the_root_extent() {
    use super::super::attribute_table::{record, table};
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for axis in [1, 2] {
        for scale in [0.5, 1., 2.] {
            for descending in [false, true] {
                for edited in [false, true] {
                    let mut p = Publisher::new(0);
                    let mut t = Tree::for_session(0);
                    p.apply(&doc(axis, descending, "linear"), scale)
                        .unwrap()
                        .install_at(&mut t, at(0));
                    let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
                    let check_us = |t: &mut Tree, us, room: f32, a: f32, b: f32| {
                        t.sample_motion(start + Duration::from_micros(us));
                        let (w, h) = xy(640. * scale, 8. * scale);
                        t.refresh(w, h, scale).unwrap();
                        let s = t.seal().unwrap();
                        for (id, x, width) in [(1, 0., room), (2, 0., a), (3, a, b)] {
                            let f = t.layers.frames[t.elements.ids[&id]];
                            assert!(
                                (xy(f.x, f.y).0 / scale - x).abs() < 0.001
                                    && (xy(f.width, f.height).0 / scale - width).abs() < 0.001,
                                "axis {axis} us {us} id {id} got {f:?} expected {x},{width}"
                            );
                        }
                        let pix = s.rasterize().unwrap();
                        for i in 0..(640. * scale) as u32 {
                            let u = (i as f32 + 0.5) / scale;
                            let (x, y) = xy(u * scale, 2.);
                            if [a, a + b, room]
                                .iter()
                                .any(|e| (e - u).abs() * scale < 0.51)
                            {
                                continue;
                            }
                            let (id, origin, rgb) = if u < a {
                                (Some(2), 0., [255, 0, 0, 255])
                            } else if u < a + b {
                                (Some(3), a, [0, 0, 255, 255])
                            } else if u < room {
                                (Some(1), 0., [0, 255, 0, 255])
                            } else {
                                (None, 0., [0; 4])
                            };
                            let off = 4 * (w as usize * y as usize + x as usize);
                            assert_eq!(&pix[off..off + 4], rgb);
                            let hit = s.hits.target_at(s.viewport, x, y);
                            assert_eq!(hit.map(|v| v.1), id);
                            if let Some((_, _, xx, yy)) = hit {
                                assert!(
                                    ((if axis == 1 { xx } else { yy }) - (u - origin) as f64).abs()
                                        < 0.001
                                );
                            }
                        }
                        s
                    };
                    let check =
                        |t: &mut Tree, ms: u64, room, a, b| check_us(t, ms * 1000, room, a, b);
                    let phase = |t: &mut Tree, us: u64| {
                        let p = us as f32 / 1_000_000.;
                        let p = if descending { 1. - p } else { p };
                        let cell = 20. + 280. * p * p;
                        check_us(t, 100_000 + us, 40. + 560. * p, cell, cell)
                    };
                    let w = if descending { 600. } else { 40. };
                    drop(check(&mut t, 0, w, w / 2., w / 2.));
                    let pin = check(&mut t, 100, w, w / 2., w / 2.);
                    let old = pin.rasterize().unwrap();
                    pin.size_frame.observe(at(100));
                    t.motion_endpoints().observe(at(100));
                    drop(phase(&mut t, 10));
                    drop(if descending {
                        check(&mut t, 350, 460., 177.5, 177.5)
                    } else {
                        check(&mut t, 350, 180., 37.5, 37.5)
                    });
                    drop(check(&mut t, 600, 320., 90., 90.));
                    if edited {
                        let patch = table(4, 4, &[(4, inner(axis, 40.))], &[record(4, 0, 4, &[])]);
                        p.apply(&patch, scale).unwrap().install_at(&mut t, at(700));
                        if descending {
                            drop(check(&mut t, 700, 264., 76.8, 64.8));
                            drop(check(&mut t, 850, 187.5, 53.4375, 38.4375));
                        } else {
                            drop(check(&mut t, 700, 376., 128.8, 120.8));
                            drop(check(&mut t, 850, 460., 182.5, 177.5));
                        }
                    }
                    if !edited {
                        drop(phase(&mut t, 750_000));
                        drop(phase(&mut t, 999_990));
                    }
                    let (room, a, b) = match (descending, edited) {
                        (true, true) => (60., 40., 20.),
                        (true, false) => (40., 20., 20.),
                        _ => (600., 300., 300.),
                    };
                    drop(check(&mut t, 1100, room, a, b));
                    assert!(t.motion_active());
                    let last = check(&mut t, 1500, room, a, b);
                    t.motion_endpoints().observe(at(1500));
                    assert!(!t.motion_active());
                    assert_eq!(pin.rasterize().unwrap(), old);
                    assert!(
                        p.apply(&set(4, 4, block(&[vec![axis, 0], px(3 - axis, 8.)])), scale)
                            .is_err()
                    );
                    assert!(last.hits.target_at(last.viewport, 1., 1.).is_some());
                }
            }
        }
    }
}

#[test]
fn equal_parent_boxes_can_offer_different_shares_to_their_children() {
    let at = Instant::now();
    for axis in [1, 2] {
        for curve in ["linear", "ease_in", "ease_out", "ease_in_out"] {
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            p.apply(&doc(axis, false, curve), 1.)
                .unwrap()
                .install_at(&mut t, at);
            p.apply(&set(5, 4, inner(axis, 580.)), 1.)
                .unwrap()
                .install_at(&mut t, at);
            for ms in [0, 250, 500, 750, 1000] {
                let now = at + Duration::from_millis(ms);
                t.sample_motion(now);
                t.refresh(640., 640., 1.).unwrap();
                let scene = t.seal().unwrap();
                let u = ms as f32 / 1000.;
                let eased = match curve {
                    "linear" => u,
                    "ease_in" => u * u * u,
                    "ease_out" => 1. - (1. - u).powi(3),
                    _ if u <= 0.5 => 4. * u.powi(3),
                    _ => 1. - 4. * (1. - u).powi(3),
                };
                let a = 20. + 280. * eased;
                for (id, size) in [(1, 600.), (2, a), (3, 600. - a)] {
                    let f = t.layers.frames[t.elements.ids[&id]];
                    assert!(
                        ((if axis == 1 { f.width } else { f.height }) - size).abs() < 0.001,
                        "{axis}/{curve}/{ms} {id} {f:?} expected {size}"
                    );
                }
                let (x, y) = if axis == 1 {
                    (a + 1., 1.)
                } else {
                    (1., a + 1.)
                };
                let (_, id, xx, yy) = scene.hits.target_at(scene.viewport, x, y).unwrap();
                assert_eq!((id, if axis == 1 { xx } else { yy }), (3, 1.));
                scene.size_frame.observe(now);
                t.motion_endpoints().observe(now);
            }
            assert!(!t.motion_active());
        }
    }
}

#[test]
fn the_installed_content_source_need_not_be_the_last_ready_measurement() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for axis in [1, 2] {
        for late in [false, true] {
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&doc(axis, false, "linear"), 1.)
                .unwrap()
                .install_at(&mut t, at);
            let measure = |t: &mut Tree, ts, expected| {
                t.sample_motion(ms(ts));
                t.refresh(640., 640., 1.).unwrap();
                let s = t.seal().unwrap();
                let f = t.layers.frames[t.elements.ids[&1]];
                assert_eq!(if axis == 1 { f.width } else { f.height }, expected);
                s
            };
            let first = measure(&mut t, 0, 40.);
            let old = t.motion_endpoints();
            p.apply(&set(4, 4, inner(axis, 40.)), 1.)
                .unwrap()
                .install_at(&mut t, ms(100));
            let next = measure(&mut t, 200, 60.);
            let new = t.motion_endpoints();
            if late {
                next.size_frame.observe(ms(300));
                new.observe(ms(300));
            } else {
                first.size_frame.observe(ms(300));
                old.observe(ms(300));
                next.size_frame.observe(ms(350));
                new.observe(ms(350));
            }
            drop(measure(&mut t, 800, if late { 330. } else { 320. }));
            // During an undisplayed reversal, current child demand is not
            // a new source. Keep both the displayed extent and clock.
            let kind = if axis == 1 { 1 } else { 3 };
            p.apply(&set(1, kind, root(axis, false, "ease_in")), 1.)
                .unwrap()
                .install_at(&mut t, ms(800));
            p.apply(&set(4, 4, inner(axis, 80.)), 1.)
                .unwrap()
                .install_at(&mut t, ms(800));
            drop(measure(&mut t, 850, 100.));
            p.apply(&set(1, kind, root(axis, false, "linear")), 1.)
                .unwrap()
                .install_at(&mut t, ms(1050));
            drop(measure(&mut t, 1050, if late { 465. } else { 460. }));
            drop(measure(&mut t, 1300, 600.));
            t.motion_endpoints().observe(ms(1300));
            assert!(!t.motion_active());
        }
    }
}

#[test]
fn replaying_either_or_both_fill_cells_keeps_their_once_blended_offer() {
    // main: dimension_samples::replaying_children_inside_a_mixed_pool_does_not_interpolate_them_twice.
    // Retained installs the parent's fitted lengths on its passive cells;
    // replay must consume those attrs without sampling the parent again.
    let start = Instant::now();
    for axis in [1, 2] {
        let xy = |u, v| if axis == 1 { (u, v) } else { (v, u) };
        let (w, h) = xy(640., 8.);
        let frames = |t: &Tree| [1, 2, 3, 4, 5].map(|id| t.layers.frames[t.elements.ids[&id]]);
        let mut t = Tree::for_session(0);
        Publisher::new(0)
            .apply(&doc(axis, false, "linear"), 1.)
            .unwrap()
            .install_at(&mut t, start);
        for ms in [0, 250, 500, 750, 1000] {
            let now = start + Duration::from_millis(ms);
            let phase = ms as f64 / 1000.;
            // Build an independent, ordinary pixel tree. Checking against the
            // previous seal alone could bless the same wrong answer twice.
            let attrs =
                |size, ink| block(&[px(axis, size), px(3 - axis, 8.), color(ink), vec![40, 1]]);
            let cell = 20. + 280. * phase * phase;
            let mut plain = Tree::default();
            plain
                .upload(&upload(&[
                    node(
                        1,
                        if axis == 1 { 1 } else { 3 },
                        attrs(40. + 560. * phase, [0, 255, 0]),
                        &[2, 3],
                    ),
                    node(2, 4, attrs(cell, [255, 0, 0]), &[4]),
                    node(3, 4, attrs(cell, [0, 0, 255]), &[5]),
                    node(4, 4, inner(axis, 20.), &[]),
                    node(5, 4, inner(axis, 20.), &[]),
                ]))
                .unwrap();
            plain.refresh(w, h, 1.).unwrap();
            let expected = plain.seal().unwrap();
            let ink = expected.rasterize().unwrap();
            let picks = |s: &paint::Scene| {
                (0..640)
                    .map(|i| {
                        let (x, y) = xy(i as f32 + 0.5, 3.);
                        s.hits
                            .target_at(s.viewport, x, y)
                            .map(|(_, id, u, v)| (id, u, v))
                    })
                    .collect::<Vec<_>>()
            };
            let wanted = picks(&expected);
            t.sample_motion(now);
            for mask in 0..4 {
                for (i, id) in [2, 3].into_iter().enumerate() {
                    if mask & (1 << i) != 0 {
                        for pass in [Measure, Flow, Reflow, Place] {
                            t.layers.enqueue(pass, t.elements.ids[&id], &t.elements);
                        }
                    }
                }
                t.refresh(w, h, 1.).unwrap();
                let s = t.seal().unwrap();
                assert_eq!(
                    frames(&t),
                    frames(&plain),
                    "axis {axis}, {ms}ms, mask {mask}"
                );
                assert!(s.rasterize().unwrap() == ink);
                assert_eq!(picks(&s), wanted);
                s.size_frame.observe(now);
                t.motion_endpoints().observe(now);
            }
        }
        assert!(!t.motion_active());
    }
}
