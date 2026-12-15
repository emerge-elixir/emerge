//! Regular pixel keys describe logical lengths, even across a move.
use super::*;

fn frame(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(200., 240., 1.).unwrap();
    t.seal().unwrap()
}

fn compare(t: &Tree, s: &paint::Scene, wire: Bytes, tag: Attachment) {
    let mut cold = Tree::default();
    cold.upload(&wire).unwrap();
    let plain = frame(&mut cold, Instant::now());
    for (&id, &k) in &cold.elements.ids {
        assert_eq!(
            t.layers.frames[t.elements.ids[&id]], cold.layers.frames[k],
            "owner {id}"
        );
    }
    assert!(s.rasterize().unwrap() == plain.rasterize().unwrap());
    let mut found = false;
    for x in (0..200).step_by(3) {
        for y in (0..240).step_by(3) {
            let pick = |scene: &paint::Scene| {
                scene
                    .hits
                    .target_at(scene.viewport, x as f32 + 0.5, y as f32 + 0.5)
            };
            let hit = pick(s);
            if let Some((key, 2, ..)) = hit {
                assert_eq!(key, tag);
                found = true;
            }
            assert_eq!(
                hit.map(|(_, id, u, v)| (id, u, v)),
                pick(&plain).map(|(_, id, u, v)| (id, u, v))
            );
        }
    }
    assert!(found);
}

#[test]
fn a_numeric_move_rebases_the_live_extent_before_turning_and_charging_its_new_lane() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        for (before, after) in [(0.5, 2.), (2., 0.5)] {
            for angle in [0., 15.] {
                let doc = |moved: bool, length| {
                    let host = |scale| block(&[px(1, 100.), px(2, 96.), number(78, scale)]);
                    let peer = |id, rgb| {
                        node(
                            id,
                            4,
                            block(&[vec![1, 0], vec![2, 0], color(rgb), vec![40, 1]]),
                            &[],
                        )
                    };
                    upload(&[
                        node(1, 3, block(&[px(1, 200.), px(2, 240.)]), &[10, 20]),
                        node(10, kind, host(before), if moved { &[3] } else { &[2, 3] }),
                        node(20, kind, host(after), if moved { &[2, 4] } else { &[4] }),
                        node(
                            2,
                            4,
                            block(&[
                                length,
                                px(3 - axis, 40.),
                                number(79, angle),
                                color([255, 0, 0]),
                                vec![40, 1],
                            ]),
                            &[],
                        ),
                        peer(3, [0, 0, 255]),
                        peer(4, [0, 255, 0]),
                    ])
                };
                let mut p = Publisher::new(0);
                let mut t = Tree::for_session(0);
                let start = Instant::now();
                let at = |ms| start + Duration::from_millis(ms);
                p.apply(&doc(false, pixel_spec(axis, &[40., 80.])), 1.)
                    .unwrap()
                    .install_at(&mut t, start);
                let k = t.elements.ids[&2];
                let tag = Attachment(k, t.elements.slots[k].attachment);
                let check = |t: &mut Tree, ms, len: f64, install| {
                    let moved = ms >= 600;
                    let scale = if moved { after } else { before } as f32;
                    let s = frame(t, at(ms));
                    let (sin, cos) = (angle as f32).to_radians().sin_cos();
                    let size = t.layers.frames[k];
                    let main = if axis == 1 { size.width } else { size.height };
                    assert!((main - scale * (len as f32 * cos + 40. * sin)).abs() < 0.001);
                    compare(t, &s, doc(moved, px(axis, len)), tag);
                    if install {
                        s.size_frame.observe(at(ms));
                        t.motion_endpoints().observe(at(ms));
                    }
                    s
                };
                let solves = shapes::FillShares::take_endpoint_groups;
                solves();
                check(&mut t, 0, 40., true);
                let old = check(&mut t, 500, 60., true);
                let pixels = old.rasterize().unwrap();
                let edit = patch(
                    1,
                    1,
                    &[
                        edges(1, 3, &[10, 20]),
                        edges(10, kind, &[3]),
                        edges(20, kind, &[2, 4]),
                    ],
                );
                p.apply(&edit, 1.).unwrap().install_at(&mut t, at(600));
                check(&mut t, 600, 64., false);
                check(&mut t, 600, 64., true);
                check(&mut t, 800, 72., true);
                check(&mut t, 1000, 80., true);
                assert!(!t.motion_active());
                assert_eq!(solves(), 0);
                assert!(old.rasterize().unwrap() == pixels);
                assert!(old.hits.has_target(tag));
            }
        }
    }
}

#[test]
fn a_promoted_run_takes_the_viewport_and_cannot_reacquire_a_stale_front_host() {
    use crate::tree::tests::nearby::mounted;
    for (axis, kind, viewport) in [(1, 1, 200.), (2, 3, 240.)] {
        for front in [false, true] {
            let shape = if front { 4 } else { kind };
            let owner = |field| {
                node(
                    2,
                    shape,
                    block(&[field, px(3 - axis, 16.), color([255, 0, 0]), vec![40, 1]]),
                    &[],
                )
            };
            let host = || {
                let a = block(&[
                    px(axis, 100.),
                    px(3 - axis, 48.),
                    color([0, 0, 255]),
                    vec![40, 1],
                ]);
                if front {
                    mounted(node(1, 4, a, &[]), &[(6, 2)])
                } else {
                    node(1, 4 - kind, a, &[2])
                }
            };
            let goal = if front { px(axis, 80.) } else { vec![axis, 0] };
            let keys = keyframes(
                &[block(&[px(axis, 40.)]), block(&[goal])],
                1000.,
                "linear",
                &[0],
            );
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&upload(&[host(), owner(keys)]), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let k = t.elements.ids[&2];
            let tag = Attachment(k, t.elements.slots[k].attachment);
            frame(&mut t, start);
            t.motion_endpoints().observe(start);
            let old = frame(&mut t, at(500));
            let old_len = if front { 60. } else { 70. };
            compare(&t, &old, upload(&[host(), owner(px(axis, old_len))]), tag);
            let pin = old.rasterize().unwrap();
            t.motion_endpoints().observe(at(500));
            p.apply(&patch(1, 2, &[]), 1.)
                .unwrap()
                .install_at(&mut t, at(600));
            assert_eq!(t.root, Some(k));
            assert!(t.elements.slots[k].parent.is_none() && t.elements.slots[k].slot.is_none());
            let end = if front { 80. } else { viewport };
            for (ms, install) in [(600, false), (600, true), (750, true), (1000, true)] {
                let s = frame(&mut t, at(ms));
                let len = 40. + (end - 40.) * ms as f64 / 1000.;
                compare(&t, &s, upload(&[owner(px(axis, len))]), tag);
                if install {
                    s.size_frame.observe(at(ms));
                    t.motion_endpoints().observe(at(ms));
                } else {
                    drop(t.motion_endpoints());
                    let stale = mounted(node(1, 4, block(&[]), &[]), &[(6, 2)]);
                    assert_eq!(
                        p.apply(&patch(2, 2, &[stale]), 1.).err().as_deref(),
                        Some("unreachable patch record")
                    );
                }
                assert_eq!(t.motion_active(), ms < 1000);
            }
            assert!(old.rasterize().unwrap() == pin);
            assert!(old.hits.has_target(tag));
        }
    }
}

#[test]
fn a_two_axis_move_keeps_one_phase_across_linear_wrap_float_and_front_roles() {
    use crate::tree::tests::nearby::mounted;
    let size = |u: f64| [px(1, 40. + 40. * u), px(2, 40. + 20. * u)];
    for from in [1, 3] {
        for to in [1, 3, 2, 7, 4] {
            for (before, after) in [(1., 1.), (0.5, 2.), (2., 0.5)] {
                let host =
                    |scale| block(&[px(1, 100.), px(2, 96.), number(78, scale), number(16, 10.)]);
                let target = |moved: bool| {
                    let children: &[u64] = if moved && to != 4 { &[2, 4] } else { &[4] };
                    let n = node(20, to, host(after), children);
                    if moved && to == 4 {
                        mounted(n, &[(6, 2)])
                    } else {
                        n
                    }
                };
                let doc = |moved: bool, fields: &[Bytes]| {
                    let card = block(
                        &fields
                            .iter()
                            .cloned()
                            .chain([color([255, 0, 0]), vec![40, 1]])
                            .chain((to == 7).then_some(vec![5, 0]))
                            .collect::<Vec<_>>(),
                    );
                    upload(&[
                        node(1, 3, block(&[px(1, 200.), px(2, 240.)]), &[10, 20]),
                        node(10, from, host(before), if moved { &[3] } else { &[2, 3] }),
                        target(moved),
                        node(2, 4, card, &[]),
                        node(
                            3,
                            4,
                            block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                            &[],
                        ),
                        node(
                            4,
                            5,
                            block(&[text("AA BB")[2..].to_vec(), vec![40, 1]]),
                            &[],
                        ),
                    ])
                };
                for curve in ["linear", "ease_in", "ease_out"] {
                    let keys = |end: &[Bytes]| {
                        keyframes(&[block(&size(0.)), block(end)], 1000., curve, &[0])
                    };
                    let mut p = Publisher::new(0);
                    let mut t = Tree::for_session(0);
                    let start = Instant::now();
                    let at = |ms| start + Duration::from_millis(ms);
                    p.apply(&doc(false, &[keys(&size(1.))]), 1.)
                        .unwrap()
                        .install_at(&mut t, start);
                    let k = t.elements.ids[&2];
                    let tag = Attachment(k, t.elements.slots[k].attachment);
                    frame(&mut t, start);
                    t.motion_endpoints().observe(start);
                    let old = frame(&mut t, at(500));
                    let plain =
                        |moved, ms| doc(moved, &size(viewport::eased(curve, ms as f64 / 1000.)));
                    compare(&t, &old, plain(false, 500), tag);
                    let pin = old.rasterize().unwrap();
                    t.motion_endpoints().observe(at(500));
                    let symbolic = keys(&[vec![1, 0], vec![2, 0]]);
                    assert_eq!(
                        p.apply(&set(2, 4, block(&[symbolic])), 1.).err().as_deref(),
                        Some(
                            "paired dimensions require one moving cell and at most one passive fill in an independent Row or Column"
                        )
                    );
                    let edit = patch(
                        1,
                        1,
                        &[edges(1, 3, &[10, 20]), edges(10, from, &[3]), target(true)],
                    );
                    p.apply(&edit, 1.).unwrap().install_at(&mut t, at(600));
                    for ms in [600, 750, 1000] {
                        let s = frame(&mut t, at(ms));
                        compare(&t, &s, plain(true, ms), tag);
                        if ms == 600 {
                            drop(t.motion_endpoints());
                        } else {
                            s.size_frame.observe(at(ms));
                            t.motion_endpoints().observe(at(ms));
                        }
                        assert_eq!(t.motion_active(), ms < 1000);
                    }
                    assert!(old.rasterize().unwrap() == pin);
                }
            }
        }
    }
}

#[test]
fn replacing_the_parent_kind_keeps_the_child_run_and_changes_its_offer() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        let parent = |id, shape| {
            node(
                id,
                shape,
                block(&[px(axis, 200.), px(3 - axis, 40.)]),
                &[2, 3],
            )
        };
        let doc = |id, shape, fields: Vec<Bytes>| {
            upload(&[
                parent(id, shape),
                node(
                    2,
                    4,
                    block(
                        &[
                            fields,
                            vec![px(3 - axis, 16.), color([255, 0, 0]), vec![40, 1]],
                        ]
                        .concat(),
                    ),
                    &[],
                ),
                node(
                    3,
                    4,
                    block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                    &[],
                ),
            ])
        };
        for looping in [false, true] {
            let start = Instant::now();
            let at = |ms| start + Duration::from_millis(ms);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            let keys = if looping {
                keyframes(
                    &[block(&[px(axis, 40.)]), block(&[vec![axis, 0]])],
                    1000.,
                    "linear",
                    &[1],
                )
            } else {
                pixel_spec(axis, &[40., 200.])
            };
            p.apply(&doc(1, kind, vec![vec![axis, 0], keys]), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let k = t.elements.ids[&2];
            let tag = Attachment(k, t.elements.slots[k].attachment);
            let show = |t: &mut Tree, ms, id, shape, len| {
                let s = frame(t, at(ms));
                compare(t, &s, doc(id, shape, vec![px(axis, len)]), tag);
                s.size_frame.observe(at(ms));
                t.motion_endpoints().observe(at(ms));
                s
            };
            show(&mut t, 0, 1, kind, 40.);
            let old = show(&mut t, 500, 1, kind, if looping { 70. } else { 120. });
            let pixels = old.rasterize().unwrap();
            let cross = 4 - kind;
            assert_eq!(
                p.apply(&patch(1, 1, &[parent(1, cross)]), 1.)
                    .err()
                    .as_deref(),
                Some("live occurrence changed kind")
            );
            p.apply(&patch(1, 10, &[parent(10, cross)]), 1.)
                .unwrap()
                .install_at(&mut t, at(600));
            show(&mut t, 600, 10, cross, 136.);
            show(&mut t, 750, 10, cross, 160.);
            show(&mut t, 1000, 10, cross, if looping { 40. } else { 200. });
            assert_eq!(t.motion_active(), looping);
            if looping {
                show(&mut t, 1250, 10, cross, 80.);
                p.apply(&patch(10, 11, &[parent(11, kind)]), 1.)
                    .unwrap()
                    .install_at(&mut t, at(1500));
                show(&mut t, 1500, 11, kind, 70.);
                show(&mut t, 2000, 11, kind, 40.);
                assert!(t.motion_active());
            }
            assert!(old.rasterize().unwrap() == pixels);
            assert!(old.hits.has_target(tag));
        }
    }
}

#[test]
fn a_root_wrapper_and_two_unshown_moves_preserve_the_original_three_cycles() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        let across = 4 - kind;
        let lane = |n| block(&[px(axis, n), px(3 - axis, 40.)]);
        let wrapper = || node(40, 4, block(&[vec![1, 0], vec![2, 0]]), &[20]);
        let peer = |id| {
            node(
                id,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            )
        };
        for dest in [kind, across] {
            let doc = |moved: bool, fields: Vec<Bytes>| {
                let root = node(
                    20,
                    across,
                    block(&[px(axis, 200.), px(3 - axis, 80.)]),
                    &[1, 10],
                );
                let owner = node(
                    2,
                    4,
                    block(
                        &[
                            fields,
                            vec![px(3 - axis, 16.), color([255, 0, 0]), vec![40, 1]],
                        ]
                        .concat(),
                    ),
                    &[],
                );
                let children = if moved {
                    (&[3][..], &[2, 11][..])
                } else {
                    (&[2, 3][..], &[11][..])
                };
                let nodes = [
                    root,
                    node(1, kind, lane(200.), children.0),
                    node(10, dest, lane(160.), children.1),
                    owner,
                    peer(3),
                    peer(11),
                ];
                upload(
                    &moved
                        .then(wrapper)
                        .into_iter()
                        .chain(nodes)
                        .collect::<Vec<_>>(),
                )
            };
            for wrap_first in [false, true] {
                for attach_first in [false, true] {
                    for shift in [600, 1000, 2100] {
                        let start = Instant::now();
                        let at = |ms| start + Duration::from_millis(ms);
                        let mut p = Publisher::new(0);
                        let mut t = Tree::for_session(0);
                        // A finite fill needs a main-axis pool; use a literal for the cross move.
                        let (goal, mid, end) = if dest == kind {
                            (vec![axis, 0], 70., 80.)
                        } else {
                            (px(axis, 160.), 100., 160.)
                        };
                        let keys = keyframes(
                            &[block(&[px(axis, 40.)]), block(std::slice::from_ref(&goal))],
                            1000.,
                            "linear",
                            &[2, 0, 0, 0, 3],
                        );
                        p.apply(&doc(false, vec![goal, keys]), 1.)
                            .unwrap()
                            .install_at(&mut t, start);
                        let k = t.elements.ids[&2];
                        let tag = Attachment(k, t.elements.slots[k].attachment);
                        frame(&mut t, start);
                        t.motion_endpoints().observe(start);
                        let old = frame(&mut t, at(500));
                        compare(&t, &old, doc(false, vec![px(axis, mid)]), tag);
                        let pin = old.rasterize().unwrap();
                        t.motion_endpoints().observe(at(500));
                        let wrap = patch(20, 40, &[wrapper()]);
                        let mut first = [
                            edges(20, across, &[1, 10, 30]),
                            edges(1, kind, &[3]),
                            node(30, kind, lane(120.), &[2]),
                        ];
                        let mut second = [edges(20, across, &[1, 10]), edges(10, dest, &[2, 11])];
                        if attach_first {
                            first.reverse();
                            second.reverse();
                        }
                        let moves = [patch(20, 20, &first), patch(20, 20, &second)];
                        let edits = if wrap_first {
                            [&wrap, &moves[0], &moves[1]]
                        } else {
                            [&moves[0], &moves[1], &wrap]
                        };
                        for edit in edits {
                            p.apply(edit, 1.).unwrap().install_at(&mut t, at(shift));
                        }
                        t.sample_motion(at(shift));
                        assert!(t.layout(200., 240., f32::MAX).is_err());
                        assert!(old.hits.has_target(tag));
                        assert!(old.rasterize().unwrap() == pin);

                        for ms in [shift, shift + 100, 3000] {
                            let s = frame(&mut t, at(ms));
                            let phase = if ms == 3000 {
                                1.
                            } else {
                                (ms % 1000) as f64 / 1000.
                            };
                            compare(
                                &t,
                                &s,
                                doc(true, vec![px(axis, 40. + (end - 40.) * phase)]),
                                tag,
                            );
                            s.size_frame.observe(at(ms));
                            t.motion_endpoints().observe(at(ms));
                            assert_eq!(t.motion_active(), ms < 3000);
                        }
                    }
                }
            }
        }
    }
}
