//! The shared workload has no passive fill inside its Row. Exercise both
//! axes at a real cross offer, including either policy's sparse withdrawal.
use super::*;
fn cell(axis: u8, from: f64, run: Option<(f64, f64)>, rgb: [u8; 3]) -> Bytes {
    let base = [px(axis, from), px(3 - axis, 10.), color(rgb), vec![40, 1]];
    block(
        &base
            .into_iter()
            .chain(run.map(|(first, ms)| {
                keyframes(
                    &[block(&[px(axis, first)]), block(&[vec![axis, 0]])],
                    ms,
                    "linear",
                    &[1],
                )
            }))
            .collect::<Vec<_>>(),
    )
}
#[test]
fn a_cross_offered_unary_parent_gives_its_child_the_current_offer() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for axis in [1, 2] {
        let kind = if axis == 1 { 1 } else { 3 };
        let outer = 4 - kind;
        let host = |v| block(&[px(axis, v), px(3 - axis, 10.)]);
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        for scale in [0.5, 1., 2.] {
            for edit in 1..=8 {
                let mut p = Publisher::new(0);
                let mut t = Tree::for_session(0);
                p.apply(
                    &upload(&[
                        node(10, outer, host(240.), &[1, 11]),
                        node(11, 4, block(&[px(axis, 4.), px(3 - axis, 0.)]), &[]),
                        node(1, kind, parent(axis, 200., 1000., "linear"), &[2]),
                        node(2, 4, cell(axis, 4., Some((40., 2000.)), [255, 0, 0]), &[]),
                    ]),
                    scale,
                )
                .unwrap()
                .install_at(&mut t, start);
                let check = |t: &mut Tree, ts, room: f32, looped: f32| {
                    let now = at(ts);
                    t.sample_motion(now);
                    let (w, h) = xy(
                        (if edit == 7 && ts >= 600 { 242. } else { 240. }) * scale,
                        10. * scale,
                    );
                    t.refresh(w, h, scale).unwrap();
                    let s = t.seal().unwrap();
                    for (id, width) in [(1, room), (2, looped)] {
                        let f = t.layers.frames[t.elements.ids[&id]];
                        assert!(
                            (xy(f.width, f.height).0 / scale - width).abs() < 0.002,
                            "axis {axis}, edit {edit}, {ts}: {id}: {f:?} vs {width}"
                        );
                    }
                    let pix = s.rasterize().unwrap();
                    for i in 0..(240. * scale) as usize {
                        let z = i as f32 + 0.5;
                        let u = z / scale;
                        let (x, y) = xy(z, 2.);
                        if [room, looped]
                            .iter()
                            .any(|v| ((u - v) * scale).abs() < 0.51)
                        {
                            continue;
                        }
                        let target = if u < looped {
                            Some(2)
                        } else if u < room {
                            Some(1)
                        } else {
                            None
                        };
                        let hit = s.hits.target_at(s.viewport, x, y);
                        assert_eq!(hit.map(|v| v.1), target);
                        if let Some((_, _, xx, yy)) = hit {
                            assert!(
                                ((if axis == 1 { xx } else { yy }) - f64::from(u)).abs() < 0.001
                            );
                        }
                        let off = 4 * (w as usize * y as usize + x as usize);
                        assert_eq!(
                            &pix[off..off + 4],
                            match target {
                                Some(2) => [255, 0, 0, 255],
                                Some(_) => [0, 255, 0, 255],
                                None => [0; 4],
                            }
                        );
                    }
                    t.motion_endpoints().observe(now);
                    s
                };
                let pin = check(&mut t, 0, 200., 40.);
                let old = pin.rasterize().unwrap();
                drop(check(&mut t, 250, 160., 55.));
                drop(check(&mut t, 500, 120., 60.));
                let (id, k, b) = match edit {
                    2 => (2, 4, cell(axis, 80., None, [255, 0, 0])),
                    3 => (1, kind, cell(axis, 170., None, [0, 255, 0])),
                    1 => (10, outer, host(170.)),
                    5 => (10, outer, block(&[px(axis, 240.), px(3 - axis, 11.)])),
                    6 => (11, 4, block(&[px(axis, 4.), px(3 - axis, 1.)])),
                    4 => (
                        10,
                        outer,
                        block(&[px(axis, 240.), px(3 - axis, 10.), number(35, 1.)]),
                    ),
                    _ => (10, outer, host(240.)),
                };
                p.apply(&set(id, k, b), scale)
                    .unwrap()
                    .install_at(&mut t, at(600));
                for ts in [600, 750, 850, 1000, 1250, 1500, 2000] {
                    let room = match edit {
                        2 => 104. - 24. * ((ts - 600) as f32 / 400.).min(1.),
                        3 => 170.,
                        _ => 200. - 160. * (ts as f32 / 1000.).min(1.),
                    };
                    let child = if edit == 2 {
                        80.
                    } else {
                        40. + (room - 40.) * (ts % 2000) as f32 / 2000.
                    };
                    drop(check(&mut t, ts, room, child));
                }
                assert!(pin.rasterize().unwrap() == old);
                assert_eq!(t.motion_active(), edit != 2);
                if edit == 1 {
                    assert!(
                        p.apply(
                            &set(10, outer, block(&[vec![axis, 1], px(3 - axis, 10.)])),
                            scale
                        )
                        .is_err()
                    );
                    drop(check(&mut t, 2500, 40., 40.));
                }
            }
        }
    }
}

#[test]
fn a_refused_sibling_release_cannot_freeze_or_restart_a_foreign_nested_loop() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        let (w, h) = xy(600., 20.);
        let finite = keyframes(
            &[block(&[px(axis, 40.)]), block(&[vec![axis, 0]])],
            1000.,
            "linear",
            &[0],
        );
        let wire = upload(&[
            node(
                10,
                4 - kind,
                block(&[px(axis, 600.), px(3 - axis, 20.)]),
                &[1, 5],
            ),
            node(
                1,
                kind,
                block(&[px(axis, 600.), px(3 - axis, 10.)]),
                &[2, 3],
            ),
            node(
                2,
                4,
                block(&[
                    vec![axis, 0],
                    px(3 - axis, 10.),
                    color([255, 0, 0]),
                    vec![40, 1],
                    finite,
                ]),
                &[],
            ),
            node(
                3,
                4,
                block(&[
                    vec![axis, 0],
                    px(3 - axis, 10.),
                    color([0, 0, 255]),
                    vec![40, 1],
                ]),
                &[],
            ),
            node(5, kind, parent(axis, 100., 2000., "linear"), &[6]),
            node(6, 4, cell(axis, 200., Some((200., 800.)), [255, 0, 0]), &[]),
        ]);
        let start = Instant::now();
        let mount = || {
            let mut r = Raster::with_tree(Tree::for_session(0));
            Publisher::new(0)
                .apply(&wire, 1.)
                .unwrap()
                .install_at(&mut r.tree, start);
            r
        };
        let mut control = mount();
        let mut retry = mount();
        let picks = |r: &Raster| {
            [(230., 2.), (140., 12.)].map(|(x, y)| {
                let (x, y) = xy(x, y);
                r.hit_at(x, y).map(|p| p.0)
            })
        };
        for ms in [0, 500, 1000, 1100, 1599, 1600, 2000] {
            let now = start + Duration::from_millis(ms);
            control.tree.sample_motion(now);
            control.draw(w, h, 1.).unwrap();
            control.tree.motion_endpoints().observe(now);
            retry.tree.sample_motion(now);
            if ms == 1000 {
                let before = retry.pixels().to_vec();
                assert_eq!(picks(&retry), [Some(3), None]);
                assert_eq!(picks(&control), [Some(2), Some(6)]);
                assert!(retry.tree.layout(w, h, f32::MAX).is_err());
                let error = retry
                    .prepare(w, h, 1.)
                    .unwrap()
                    .submit(|candidate, _| {
                        assert!(candidate == control.pixels());
                        Err("lost nested sample".into())
                    })
                    .unwrap_err();
                assert_eq!(error, "lost nested sample");
                drop(retry.tree.motion_endpoints());
                assert!(retry.pixels() == before);
                assert_eq!(picks(&retry), [Some(3), None]);
                continue;
            }
            assert!(retry.draw(w, h, 1.).unwrap() == control.pixels());
            assert_eq!(picks(&retry), picks(&control));
            let a = 40. + 260. * (ms as f32 / 1000.).min(1.);
            let room = 100. + 100. * ms as f32 / 2000.;
            let inner = 200. + (room - 200.) * (ms % 800) as f32 / 800.;
            for (id, len) in [(2, a), (3, 600. - a), (5, room), (6, inner)] {
                let f = bounds(&retry, id);
                assert_eq!(f, bounds(&control, id));
                assert!(
                    (xy(f.width, f.height).0 - len).abs() < 0.001,
                    "{ms} {id}: {f:?} vs {len}"
                );
            }
            for (pos, id) in [(room - 2., Some(6)), (room + 2., None)] {
                let (x, y) = xy(pos, 12.);
                let off = 4 * (y as usize * w as usize + x as usize);
                assert_eq!(retry.hit_at(x, y).map(|p| p.0), id);
                assert_eq!(retry.pixels()[off + 3], if id.is_some() { 255 } else { 0 });
            }
            retry.tree.motion_endpoints().observe(now);
            assert!(retry.tree.motion_active());
        }
    }
}
