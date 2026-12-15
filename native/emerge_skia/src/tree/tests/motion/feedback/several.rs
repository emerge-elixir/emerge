//! One looping fill competes with two finite owners. No assumption of equal
//! run durations, start receipts or order. Pinned width/height driver on main.
use super::*;
#[test]
fn a_foreign_loop_borrows_a_whole_finite_group_without_resetting_early_finishers() {
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_secs(2) + Duration::from_millis(ms);
    for axis in [1, 2] {
        let kind = if axis == 1 { 1 } else { 3 };
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        for scale in [0.5, 1., 2.] {
            for rev in [false, true] {
                for edit in 0..9 {
                    let mut p = Publisher::new(0);
                    let mut t = Tree::for_session(0);
                    let linear = |x| block(&[x, px(3 - axis, 12.)]);
                    let ids = if rev { [4, 3, 2] } else { [2, 3, 4] };
                    p.apply(
                        &upload(&[
                            node(10, 4 - kind, linear(px(axis, 1024.)), &[1]),
                            node(1, kind, linear(vec![axis, 0]), &ids),
                            node(2, 4, owner(axis, 40., 1000., "linear", false), &[]),
                            node(
                                3,
                                4,
                                owner(
                                    axis,
                                    if edit >= 4 { 120. } else { 40. },
                                    if edit >= 4 { 600. } else { 1000. },
                                    "linear",
                                    false,
                                ),
                                &[],
                            ),
                            node(4, 4, owner(axis, 200., 2000., "linear", true), &[]),
                        ]),
                        scale,
                    )
                    .unwrap()
                    .install_at(&mut t, epoch);
                    let (w, h) = xy(1024. * scale, 12. * scale);
                    t.refresh(w, h, scale).unwrap();
                    drop(t.seal().unwrap());
                    let mut pin = None;
                    for (ms, expected) in [0, 250, 500, 600, 750, 850, 1000, 1250, 1500, 2000]
                        .into_iter()
                        .zip(TRACES[edit.min(4)][..5].iter().chain(if edit < 5 {
                            &TRACES[edit][5..]
                        } else {
                            &HOLDS[edit - 5]
                        }))
                    {
                        if (edit < 5 && ms == 600) || (edit >= 5 && ms == 850) {
                            let change = match edit {
                                1 | 5 => Some((4, owner(axis, 80., 500., "linear", true))),
                                2 | 6 => Some((
                                    4,
                                    block(&[
                                        px(axis, 80.),
                                        px(3 - axis, 12.),
                                        color([0, 0, 255]),
                                        vec![40, 1],
                                    ]),
                                )),
                                3 => Some((3, owner(axis, 70., 900., "linear", false))),
                                7 => Some((2, owner(axis, 70., 900., "linear", false))),
                                8 => Some((10, linear(px(axis, 800.)))),
                                _ => None,
                            };
                            if let Some((id, b)) = change {
                                p.apply(&set(id, if id == 10 { 4 - kind } else { 4 }, b), scale)
                                    .unwrap()
                                    .install_at(&mut t, at(ms));
                            }
                        }
                        t.sample_motion(at(ms));
                        t.refresh(w, h, scale).unwrap();
                        let s = t.seal().unwrap();
                        let pixels = s.rasterize().unwrap();
                        let mut offset = 0f32;
                        for id in ids {
                            let width = expected[id as usize - 2];
                            let f = t.layers.frames[t.elements.ids[&id]];
                            assert!(
                                (xy(f.width, f.height).0 / scale - width).abs() < 0.003,
                                "axis {axis}, rev={rev}, edit={edit} ms={ms} id={id}: {f:?} expected {width}"
                            );
                            let room = if edit == 8 && ms >= 850 { 800. } else { 1024. };
                            let local = width.min(room - offset) / 2.;
                            let u = offset + local;
                            let (x, y) = xy(u * scale, 2.);
                            let hit = s.hits.target_at(s.viewport, x, y).unwrap();
                            assert_eq!(hit.1, id);
                            assert!((xy(hit.2 as f32, hit.3 as f32).0 - local).abs() < 0.003);
                            let off = 4 * (w as usize * y as usize + x as usize);
                            assert_eq!(
                                &pixels[off..off + 3],
                                if id == 4 { [0, 0, 255] } else { [255, 0, 0] }
                            );
                            offset += width;
                        }
                        if offset < 1022. {
                            let (x, y) = xy((offset + 2.) * scale, 2.);
                            assert_eq!(s.hits.target_at(s.viewport, x, y), None);
                        }
                        t.motion_endpoints().observe(at(ms));
                        if ms == 0 {
                            pin = Some((s, pixels));
                        }
                    }
                    let (s, pix) = pin.unwrap();
                    assert!(s.rasterize().unwrap() == pix);
                    assert_eq!(t.motion_active(), edit != 2 && edit != 6);
                }
            }
        }
    }
}
const TRACES: [[[f32; 3]; 10]; 5] = [
    [
        [40.0, 40.0, 200.0],
        [121.375, 121.375, 293.0],
        [186.14285, 186.14285, 359.4286],
        [210.19, 210.19, 376.7],
        [244.03653, 244.03653, 399.90256],
        [267.20825, 267.20825, 409.39236],
        [302.60004, 302.60004, 418.79996],
        [303.77597, 303.77597, 416.44806],
        [316.2951, 316.2951, 391.40982],
        [412.0, 412.0, 200.0],
    ],
    [
        [40.0, 40.0, 200.0],
        [121.375, 121.375, 293.0],
        [186.14285, 186.14285, 359.4286],
        [215.37143, 215.37143, 80.0],
        [282.73642, 282.73642, 233.97714],
        [312.7528, 312.7528, 281.63672],
        [345.06052, 345.06052, 333.87897],
        [432.8, 432.8, 158.40001],
        [367.46667, 367.46667, 289.06668],
        [367.46667, 367.46667, 289.06668],
    ],
    [
        [40.0, 40.0, 200.0],
        [121.375, 121.375, 293.0],
        [186.14285, 186.14285, 359.4286],
        [215.37143, 215.37143, 80.0],
        [311.60715, 311.60715, 80.0],
        [375.76428, 375.76428, 80.0],
        [472.0, 472.0, 80.0],
        [472.0, 472.0, 80.0],
        [472.0, 472.0, 80.0],
        [472.0, 472.0, 80.0],
    ],
    [
        [40.0, 40.0, 200.0],
        [121.375, 121.375, 293.0],
        [186.14285, 186.14285, 359.4286],
        [210.19, 70.0, 376.7],
        [238.19574, 109.0435, 415.47806],
        [256.34253, 132.36684, 434.9588],
        [282.17188, 164.29861, 459.65622],
        [282.17188, 214.2042, 484.66528],
        [264.01276, 264.01276, 495.9745],
        [412.0, 412.0, 200.0],
    ],
    [
        [40.0, 120.0, 200.0],
        [122.625, 224.375, 283.0],
        [192.16666, 306.94443, 335.33334],
        [219.50668, 339.1778, 345.64444],
        [259.90656, 339.1778, 357.58255],
        [287.0903, 335.78445, 362.61105],
        [328.38763, 328.38763, 367.2247],
        [328.96436, 328.96436, 366.0713],
        [333.08734, 333.08734, 357.82532],
        [412.0, 412.0, 200.0],
    ],
];

// After the short finite owner starts its hold at .75: replace or withdraw
// the loop, replace the longer owner, or resize the independent offer.
const HOLDS: [[[f32; 3]; 5]; 4] = [
    [
        [289.22742, 336.79016, 80.0],
        [424.30264, 424.30264, 175.39473],
        [458.3722, 458.3722, 107.25564],
        [432.8, 432.8, 158.40001],
        [432.8, 432.8, 158.40001],
    ],
    [
        [289.22742, 336.79016, 80.0],
        [472.0, 472.0, 80.0],
        [472.0, 472.0, 80.0],
        [472.0, 472.0, 80.0],
        [472.0, 472.0, 80.0],
    ],
    [
        [70.0, 335.78445, 362.61105],
        [110.6817, 314.0902, 395.81958],
        [168.26027, 291.0856, 441.8288],
        [218.88815, 276.15283, 471.6943],
        [412.0, 412.0, 200.0],
    ],
    [
        [289.22742, 336.79016, 362.61105],
        [230.99634, 230.99634, 338.00732],
        [227.92087, 227.92087, 344.15826],
        [240.83614, 240.83614, 318.32773],
        [300.0, 300.0, 200.0],
    ],
];

#[test]
fn a_forecast_hold_cannot_keep_the_uninstalled_start_of_a_replaced_peer() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(
        &upload(&[
            node(1, 1, block(&[px(1, 1024.), px(2, 12.)]), &[2, 3, 4]),
            node(2, 4, owner(1, 40., 1000., "linear", false), &[]),
            node(3, 4, owner(1, 40., 1000., "linear", false), &[]),
            node(4, 4, owner(1, 200., 2000., "linear", true), &[]),
        ]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, start);
    let frame = |t: &mut Tree, ts, observe| {
        t.sample_motion(at(ts));
        t.refresh(1024., 12., 1.).unwrap();
        drop(t.seal().unwrap());
        if observe {
            t.motion_endpoints().observe(at(ts));
            t.motion_active();
        }
        [2, 3, 4].map(|id| t.layers.frames[t.elements.ids[&id]].width)
    };
    frame(&mut t, 0, true);
    frame(&mut t, 500, true);
    frame(&mut t, 1000, true);
    let replace = |p: &mut Publisher, t: &mut Tree, ts, from| {
        p.apply(&set(3, 4, owner(1, from, 500., "linear", false)), 1.)
            .unwrap()
            .install_at(t, at(ts))
    };
    replace(&mut p, &mut t, 1250, 70.);
    let [held, unseen, _] = frame(&mut t, 1250, false);
    assert_eq!(unseen, 70.);
    assert_eq!(frame(&mut t, 1350, false)[0], held);
    replace(&mut p, &mut t, 1350, 90.);
    assert_eq!(frame(&mut t, 1350, false)[..2], [held, 90.]);
    assert_eq!(frame(&mut t, 1500, true)[..2], [held, 90.]);
    let mid = frame(&mut t, 1700, true);
    let ordinary = (1024. - mid[2]) * 0.5;
    assert!(
        (mid[0] - (held + 0.4 * (ordinary - held))).abs() < 0.002,
        "{held} -> {mid:?}"
    );
    let [a, b, l] = frame(&mut t, 2000, true);
    assert!(
        (a - b).abs() < 0.002 && (a + b + l - 1024.).abs() < 0.002,
        "{a}/{b}/{l}"
    );
}

#[test]
fn passive_pixels_and_gaps_are_paid_before_the_loop_and_finite_deadlines() {
    let epoch = Instant::now();
    for axis in [1, 2] {
        for edit in [false, true] {
            let kind = if axis == 1 { 1 } else { 3 };
            let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
            // Same 1024px distributable pool as TRACES[4], after 3 gaps and a
            // 40px static child. The two finite owners finish at 600 and 1000ms.
            let order = [3, 5, 4, 2];
            let extent = 1094.;
            let passive = |w| block(&[px(axis, w), px(3 - axis, 12.), vec![40, 1]]);
            p.apply(
                &upload(&[
                    node(
                        1,
                        kind,
                        block(&[px(axis, extent), px(3 - axis, 12.), number(4, 10.)]),
                        &order,
                    ),
                    node(2, 4, owner(axis, 40., 1000., "linear", false), &[]),
                    node(3, 4, owner(axis, 120., 600., "linear", false), &[]),
                    node(4, 4, owner(axis, 200., 2000., "linear", true), &[]),
                    node(5, 4, passive(40.), &[]),
                ]),
                1.,
            )
            .unwrap()
            .install_at(&mut t, epoch);
            for (ms, expected) in [0, 250, 500, 600, 750, 850, 1000, 1250, 1500, 2000]
                .into_iter()
                .zip(
                    TRACES[4][..5]
                        .iter()
                        .chain(if edit { &HOLDS[3] } else { &TRACES[4][5..] }),
                )
            {
                let at = epoch + Duration::from_millis(ms);
                // Increasing the passive charge by 224px has the same effect as
                // the 1024 -> 800 parent reoffer in HOLDS[3].
                if edit && ms == 850 {
                    p.apply(&set(5, 4, passive(264.)), 1.)
                        .unwrap()
                        .install_at(&mut t, at);
                }
                t.sample_motion(at);
                let (w, h) = if axis == 1 {
                    (1094., 12.)
                } else {
                    (12., 1094.)
                };
                t.refresh(w, h, 1.).unwrap();
                let scene = t.seal().unwrap();
                let mut offset = 0.;
                for id in order {
                    let r = t.layers.frames[t.elements.ids[&id]];
                    let (start, size) = if axis == 1 {
                        (r.x, r.width)
                    } else {
                        (r.y, r.height)
                    };
                    let want = if id == 5 {
                        if edit && ms >= 850 { 264. } else { 40. }
                    } else {
                        expected[id as usize - 2]
                    };
                    assert!(
                        (size - want).abs() < 0.003 && (start - offset).abs() < 0.005,
                        "{id} at {ms} expected {offset}+{want} got {start}+{size}"
                    );
                    if start + 2. < extent as f32 {
                        let (x, y) = if axis == 1 {
                            (start + 2., 2.)
                        } else {
                            (2., start + 2.)
                        };
                        assert_eq!(scene.hits.target_at(scene.viewport, x, y).unwrap().1, id);
                    }
                    offset += want + 10.;
                }
                t.motion_endpoints().observe(at);
            }
        }
    }
}

#[test]
fn a_late_forecast_release_reads_current_padding_scale_and_scroll_membership() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        let host = |pad| {
            block(&[
                vec![axis, 0],
                px(3 - axis, 32.),
                boundaries::uniform(3, pad),
            ])
        };
        let peer = |port| {
            block(&[
                px(axis, 10.),
                px(3 - axis, 12.),
                vec![7, u8::from(port)],
                vec![89, 0, 16, 2],
                color([0, 255, 0]),
                vec![40, 1],
            ])
        };
        for port in [None, Some(false), Some(true)] {
            for scale in [0.5, 1., 2.] {
                let mut p = Publisher::new(0);
                let mut t = Tree::for_session(0);
                let start = Instant::now();
                let at = |ms| start + Duration::from_millis(ms);
                let deadline = if port.is_some() { 1000 } else { 2000 };
                let wire = upload(
                    &port
                        .map(|_| {
                            node(
                                5,
                                kind,
                                block(&[px(axis, 600.), px(3 - axis, 32.)]),
                                &[1, 4],
                            )
                        })
                        .into_iter()
                        .chain([
                            node(
                                1,
                                kind,
                                if port.is_some() {
                                    block(&[px(axis, 590.), px(3 - axis, 32.)])
                                } else {
                                    host(0.)
                                },
                                &[2, 3],
                            ),
                            node(
                                2,
                                4,
                                owner(axis, 40., deadline as f64, "linear", false),
                                &[],
                            ),
                            node(3, 4, owner(axis, 200., 2000., "linear", true), &[]),
                        ])
                        .chain(port.map(|v| node(4, 4, peer(v), &[6])))
                        .chain(port.map(|_| node(6, 4, block(&[px(1, 4.), px(2, 24.)]), &[])))
                        .collect::<Vec<_>>(),
                );
                p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
                let draw = |t: &mut Tree, ms, extent, scale| {
                    t.sample_motion(at(ms));
                    let (w, h) = xy(extent * scale, 32. * scale);
                    t.refresh(w, h, scale).unwrap();
                    let s = t.seal().unwrap();
                    s.size_frame.observe(at(ms));
                    t.motion_endpoints().observe(at(ms));
                    s
                };
                drop(draw(&mut t, 0, 600., 1.));
                let old = draw(&mut t, 500, 600., 1.);
                let pin = if port.is_none() {
                    draw(&mut t, 1750, 600., 1.)
                } else {
                    old
                };
                let saved = pin.rasterize().unwrap();
                let hit = |s: &paint::Scene, x, y| s.hits.target_at(s.viewport, x, y);
                let (px0, py0) = xy(20., 2.);
                let before = hit(&pin, px0, py0);
                assert_eq!(before.unwrap().1, 2);
                let check_old = || {
                    if let Some(active) = port {
                        let (x, y) = xy(595., 4.);
                        let (tag, id, _, _) = hit(&pin, x, y).unwrap();
                        assert_eq!(id, 4);
                        assert_eq!(pin.hits.scroll_port(tag).is_some(), active);
                    }
                };
                check_old();
                let (edit, extent, inset, room) = if let Some(v) = port {
                    (set(4, 4, peer(!v)), 600., 0., 590.)
                } else {
                    (set(1, kind, host(10.)), 800., 10., 780.)
                };
                p.apply(&edit, scale)
                    .unwrap()
                    .install_at(&mut t, at(deadline));
                t.sample_motion(at(deadline));
                let (w, h) = xy(extent * scale, 32. * scale);
                assert!(t.layout(w, h, f32::MAX).is_err());
                assert!(t.motion_active());
                for ms in [deadline + 100, 4000] {
                    let s = draw(&mut t, ms, extent, scale);
                    let [a, b] = [2, 3].map(|id| {
                        let f = t.layers.frames[t.elements.ids[&id]];
                        xy(f.width, f.height).0 / scale
                    });
                    assert!((a + b - room).abs() < 0.001);
                    let expected = match ms {
                        1100 => 322.5,
                        2100 => 221.,
                        4000 => 200.,
                        _ => unreachable!(),
                    };
                    assert!((b - expected).abs() < 0.001);
                    let pixels = s.rasterize().unwrap();
                    for i in 0..(extent * scale) as usize {
                        let pos = (i as f32 + 0.5) / scale;
                        let (x, y) = xy(i as f32 + 0.5, (inset + 4.) * scale);
                        let got = hit(&s, x, y);
                        let (id, origin, rgb) = if pos < inset || pos >= extent - inset {
                            assert!(got.is_none());
                            continue;
                        } else if pos < inset + a {
                            (2, inset, [255, 0, 0, 255])
                        } else if pos < inset + room {
                            (3, inset + a, [0, 0, 255, 255])
                        } else {
                            (4, inset + room, [0, 255, 0, 255])
                        };
                        let (tag, target, u, v) = got.unwrap();
                        assert_eq!(target, id);
                        assert!((xy(u as f32, v as f32).0 - (pos - origin)).abs() < 0.001);
                        if id == 4 {
                            assert_eq!(s.hits.scroll_port(tag).is_some(), port == Some(false));
                        }
                        if (pos - inset - a).abs() * scale > 0.5 {
                            assert_eq!(
                                pixels.as_chunks::<4>().0[y as usize * w as usize + x as usize],
                                rgb
                            );
                        }
                    }
                    assert!(t.motion_active());
                }
                p.apply(
                    &set(3, 4, block(&[vec![axis, 0], px(3 - axis, 12.)])),
                    scale,
                )
                .unwrap()
                .install_at(&mut t, at(4000));
                drop(draw(&mut t, 4000, extent, scale));
                assert!(!t.motion_active());
                assert_eq!(hit(&pin, px0, py0), before);
                check_old();
                assert!(pin.rasterize().unwrap() == saved);
            }
        }
    }
}

#[test]
fn cancelling_the_last_moving_finite_peer_does_not_cut_short_a_forecast_hold() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
        let (w, h) = xy(1024., 12.);
        for order in [[2, 3, 4], [4, 3, 2]] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            let wire = upload(&[
                node(
                    1,
                    kind,
                    block(&[px(axis, 1024.), px(3 - axis, 12.)]),
                    &order,
                ),
                node(2, 4, owner(axis, 40., 1000., "linear", false), &[]),
                node(3, 4, owner(axis, 120., 600., "linear", false), &[]),
                node(4, 4, owner(axis, 200., 2000., "linear", true), &[]),
            ]);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
            let draw = |t: &mut Tree, ms| {
                t.sample_motion(at(ms));
                t.refresh(w, h, 1.).unwrap();
                let s = t.seal().unwrap();
                let sizes = [2, 3, 4].map(|id| {
                    let f = t.layers.frames[t.elements.ids[&id]];
                    xy(f.width, f.height).0
                });
                t.motion_endpoints().observe(at(ms));
                assert!(t.motion_active());
                (s, sizes)
            };
            for (ms, expected) in [0, 250, 500, 600, 750].into_iter().zip(TRACES[4]) {
                let (_, sizes) = draw(&mut t, ms);
                assert!(
                    sizes
                        .into_iter()
                        .zip(expected)
                        .all(|(a, b)| (a - b).abs() < 0.003)
                );
            }
            // Advance the hold admitted at 750ms against the previous loop
            // charge, before removing the slow owner's reservation at 850ms.
            let [_, held, blue] = TRACES[4][4];
            let carried = held + ((1024. - blue) / 2. - held) * 0.4;
            let passive =
                |length| block(&[length, px(3 - axis, 12.), color([0, 255, 0]), vec![40, 1]]);
            assert!(p.apply(&set(2, 4, passive(vec![axis, 0])), 1.).is_err());
            p.apply(&set(2, 4, passive(px(axis, 80.))), 1.)
                .unwrap()
                .install_at(&mut t, at(850));
            for ms in [850, 925, 1000, 1250, 2000] {
                let (s, [fixed, size, looping]) = draw(&mut t, ms);
                assert_eq!(fixed, 80.);
                let phase = ((ms - 850) as f32 / 150.).min(1.);
                let expected = carried + (944. - looping - carried) * phase;
                assert!((size - expected).abs() < 0.003);
                if ms == 2000 {
                    assert_eq!(looping, 200.);
                }
                let offset = if order[0] == 2 { fixed } else { looping };
                let (x, y) = xy(offset + expected - 4., 3.);
                let (_, id, u, v) = s.hits.target_at(s.viewport, x, y).unwrap();
                assert_eq!(id, 3);
                assert!((xy(u as f32, v as f32).0 - expected + 4.).abs() < 0.003);
                let i = y as usize * w as usize + x as usize;
                assert_eq!(
                    s.rasterize().unwrap().as_chunks::<4>().0[i],
                    [255, 0, 0, 255]
                );
            }
        }
    }
}

#[test]
fn two_loops_share_one_release_without_replaying_skipped_boundaries() {
    for axis in [1, 2] {
        for weight in [1., 2.] {
            for order in [[2, 3, 4], [4, 2, 3], [3, 4, 2]] {
                for deadline in [1000, 2_001_100] {
                    let lane = if axis == 1 { 1 } else { 3 };
                    let wh = if axis == 1 { [600., 12.] } else { [12., 600.] };
                    let doc = |sizes: Option<[f32; 3]>| {
                        let cell = |i: usize, n, ms, ink| {
                            let end = if i == 2 && weight > 1. {
                                [vec![axis, 3], 2f64.to_be_bytes().to_vec()].concat()
                            } else {
                                vec![axis, 0]
                            };
                            let attrs = if let Some(sz) = sizes {
                                vec![px(axis, f64::from(sz[i]))]
                            } else {
                                vec![
                                    vec![axis, 0],
                                    keyframes(
                                        &[block(&[px(axis, n)]), block(&[end])],
                                        ms,
                                        "linear",
                                        &[u8::from(i > 0)],
                                    ),
                                ]
                            };
                            node(
                                2 + i as u64,
                                4,
                                block(
                                    &[attrs, vec![px(3 - axis, 12.), color(ink), vec![40, 1]]]
                                        .concat(),
                                ),
                                &[],
                            )
                        };
                        upload(&[
                            node(1, lane, block(&[px(axis, 600.), px(3 - axis, 12.)]), &order),
                            cell(0, 40., 1000., [255, 0, 0]),
                            cell(1, 200., 2000., [0, 0, 255]),
                            cell(2, 80., 1000., [0, 255, 0]),
                        ])
                    };
                    let start = Instant::now();
                    let mut t = Tree::for_session(0);
                    let mut p = Publisher::new(0);
                    p.apply(&doc(None), 1.).unwrap().install_at(&mut t, start);
                    let unit = 560f32 / (1. + weight);
                    let b = 200. + (unit - 200.) * 0.25;
                    let c = 80. + (unit * weight - 80.) * 0.5;
                    let goal = 600. - (b + c);
                    let red = 40. + (goal - 40.) * 0.5;
                    let next = (600. - goal) / (1. + weight);
                    let (b2, c2) = if deadline == 1000 {
                        (200. + (unit - 200.) * 0.5, 80.)
                    } else {
                        (
                            200. + (next - 200.) * 0.55,
                            80. + (next * weight - 80.) * 0.1,
                        )
                    };
                    let mut old = None;
                    for (ms, expected) in [
                        (0, [40., 200., 80.]),
                        (500, [red, b, c]),
                        (deadline, [600. - (b2 + c2), b2, c2]),
                    ] {
                        let at = start + Duration::from_millis(ms);
                        shapes::FillShares::take_endpoint_groups();
                        let s = disjoint::ordinary_pose(&mut t, at, doc(Some(expected)), wh);
                        assert_eq!(shapes::FillShares::take_endpoint_groups(), 1);
                        if ms == 500 {
                            old = Some((s.rasterize().unwrap(), s));
                        }
                        t.motion_endpoints().observe(at);
                        assert!(t.motion_active());
                        for id in 2..=4 {
                            assert_eq!(
                                t.elements.attrs.motion.ticking(t.elements.ids[&id]),
                                id != 2 || ms != deadline
                            );
                        }
                    }
                    let (bytes, s) = old.unwrap();
                    assert!(s.rasterize().unwrap() == bytes);
                    let at = start + Duration::from_millis(deadline + 100);
                    t.sample_motion(at);
                    t.refresh(wh[0], wh[1], 1.).unwrap();
                    let total = (2..=4)
                        .map(|id| {
                            let r = t.layers.frames[t.elements.ids[&id]];
                            if axis == 1 { r.width } else { r.height }
                        })
                        .sum::<f32>();
                    assert!((total - 600.).abs() < 0.001);
                }
            }
        }
    }
}
