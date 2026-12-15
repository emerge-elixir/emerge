use super::*;

struct Lane {
    axis: u8,
    scale: f32,
}

impl Lane {
    fn xy(&self, main: f32, cross: f32) -> (f32, f32) {
        if self.axis == 1 {
            (main, cross)
        } else {
            (cross, main)
        }
    }

    fn kind(&self) -> u8 {
        if self.axis == 1 { 1 } else { 3 }
    }

    fn wire(&self, parent: Bytes, child_ms: f64, curve: &str) -> Bytes {
        let axis = self.axis;
        let fill = vec![axis, 0];
        let child = keyframes(
            &[block(&[px(axis, 40.)]), block(std::slice::from_ref(&fill))],
            child_ms,
            curve,
            &[0],
        );
        self.pair(parent, child, None)
    }

    fn pair(&self, parent: Bytes, child: Bytes, outer: Option<Bytes>) -> Bytes {
        let fill = vec![self.axis, 0];
        let cross = px(3 - self.axis, 12.);
        let host = outer.map(|keys| {
            node(
                4,
                self.kind(),
                block(&[fill.clone(), cross.clone(), keys]),
                &[1],
            )
        });
        upload(
            &host
                .into_iter()
                .chain([
                    node(
                        1,
                        self.kind(),
                        block(&[fill.clone(), cross.clone(), parent]),
                        &[2, 3],
                    ),
                    node(
                        2,
                        4,
                        block(&[
                            fill.clone(),
                            cross.clone(),
                            color([255, 0, 0]),
                            vec![40, 1],
                            child,
                        ]),
                        &[],
                    ),
                    node(
                        3,
                        4,
                        block(&[fill, cross, color([0, 0, 255]), vec![40, 1]]),
                        &[],
                    ),
                ])
                .collect::<Vec<_>>(),
        )
    }

    fn check(&self, r: &Raster, room: f32, a: f32) {
        let scale = self.scale;
        for (id, extent) in [(1, room), (2, a), (3, room - a)] {
            let f = bounds(r, id);
            let actual = self.xy(f.width, f.height).0;
            assert!(
                (actual - extent * scale).abs() < 0.001,
                "{id}: {actual} vs {extent} @ {scale}"
            );
        }
        let (w, _) = self.xy(600. * scale, 12. * scale);
        for (pos, id, local, ink) in [
            (a - 5., 2, a - 5., [255, 0, 0, 255]),
            (a + 5., 3, 5., [0, 0, 255, 255]),
        ] {
            let (x, y) = self.xy(pos * scale, 2. * scale);
            let off = 4 * (y as usize * w as usize + x as usize);
            assert_eq!(&r.pixels()[off..off + 4], &ink);
            let (hit, u, v) = r.hit_at(x, y).unwrap();
            assert_eq!(hit, id);
            assert!((self.xy(u as f32, v as f32).0 - local).abs() < 0.001);
        }
    }

    fn release(&self, doc: &[u8], sample_us: u64, room: f32) {
        let start = Instant::now();
        let at = |us| start + Duration::from_micros(us);
        let scale = self.scale;
        let (w, h) = self.xy(600. * scale, 12. * scale);
        let mut r = Raster::with_tree(Tree::for_session(0));
        let mut p = Publisher::new(0);
        p.apply(doc, scale).unwrap().install_at(&mut r.tree, start);
        for us in [0, 500_000, 1_000_000, 1_500_000, 1_750_000] {
            r.tree.sample_motion(at(us));
            r.draw(w, h, scale).unwrap();
            r.tree.motion_endpoints().observe(at(us));
        }
        // The 2.1s sample retries a failed 2s release. The other schedules
        // go directly to the boundary or skip past it without an attempt.
        if sample_us == 2_100_000 {
            let old = r.pixels().to_vec();
            let f = bounds(&r, 2);
            let (x, y) = self.xy(self.xy(f.width, f.height).0 + 5. * scale, 2. * scale);
            let hit = r.hit_at(x, y).unwrap();
            r.tree.sample_motion(at(2_000_000));
            assert!(r.tree.layout(w, h, f32::MAX).is_err());
            let error = r
                .prepare(w, h, scale)
                .unwrap()
                .submit(|candidate, _| {
                    assert!(candidate != old);
                    Err("refused boundary".into())
                })
                .unwrap_err();
            assert_eq!(error, "refused boundary");
            drop(r.tree.motion_endpoints());
            assert!(r.pixels() == old);
            assert_eq!(r.hit_at(x, y), Some(hit));
        }
        let solves = shapes::FillShares::take_endpoint_groups;
        solves();
        let now = at(sample_us);
        r.tree.sample_motion(now);
        r.draw(w, h, scale).unwrap();
        assert!(solves() <= 1);
        self.check(&r, room, room / 2.);
        r.tree.motion_endpoints().observe(now);
        assert!(r.tree.motion_active());
        // Only the repeating parent should remain live.
        let plain = block(&[px(self.axis, 600.), px(3 - self.axis, 12.)]);
        p.apply(&set(1, self.kind(), plain), scale)
            .unwrap()
            .install_at(&mut r.tree, now);
        r.tree.sample_motion(now);
        r.draw(w, h, scale).unwrap();
        self.check(&r, 600., 300.);
        assert!(!r.tree.motion_active());
    }
}

#[test]
fn a_finite_child_releases_on_the_current_pixel_turn_or_reset_without_replaying_cycles() {
    for axis in [1, 2] {
        let a = block(&[px(axis, 600.)]);
        let b = block(&[px(axis, 800.)]);
        let times = [vec![2], 2000u32.to_be_bytes().to_vec()].concat();
        for turn in [false, true] {
            let keys = [a.clone(), b.clone(), a.clone()];
            for repeat in [&[1][..], &times] {
                let parent = if turn {
                    keyframes(&keys, 4000., "linear", repeat)
                } else {
                    keyframes(&keys[..2], 2000., "linear", repeat)
                };
                for scale in [0.5, 1., 2.] {
                    let lane = Lane { axis, scale };
                    let doc = lane.wire(parent.clone(), 2000., "linear");
                    lane.release(&doc, 2_000_000, if turn { 800. } else { 600. });
                    lane.release(&doc, 2_100_000, if turn { 790. } else { 610. });
                    lane.release(&doc, 2_001_750_000, 775.);
                }
            }
        }
    }
}

#[test]
fn a_finite_child_releases_on_both_directions_of_a_mixed_viewport_boundary() {
    for axis in [1, 2] {
        for reverse in [false, true] {
            let pixel = block(&[px(axis, 200.)]);
            let fill = block(&[vec![axis, 0]]);
            let keys = if reverse {
                [fill.clone(), pixel, fill]
            } else {
                [pixel.clone(), fill, pixel]
            };
            for turn in [false, true] {
                for curve in ["linear", "ease_in", "ease_out", "ease_in_out"] {
                    let parent = if turn {
                        keyframes(&keys, 4000., curve, &[1])
                    } else {
                        keyframes(&keys[..2], 2000., curve, &[1])
                    };
                    for scale in [0.5, 1., 2.] {
                        let lane = Lane { axis, scale };
                        let doc = lane.wire(parent.clone(), 2000., curve);
                        for deadline in [2_000_000, 2_100_000, 2_001_100_000] {
                            let us = deadline % if turn { 4_000_000 } else { 2_000_000 };
                            let phase = eased(curve, (us % 2_000_000) as f64 / 2e6);
                            let room = if reverse ^ (us >= 2_000_000) {
                                600. - 400. * phase
                            } else {
                                200. + 400. * phase
                            };
                            lane.release(&doc, deadline, room as f32);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_late_release_splits_the_current_pixel_interval_after_a_viewport_key() {
    for axis in [1, 2] {
        let parent = keyframes(
            &[
                block(&[vec![axis, 0]]),
                block(&[px(axis, 200.)]),
                block(&[px(axis, 400.)]),
                block(&[px(axis, 600.)]),
            ],
            6000.,
            "linear",
            &[1],
        );
        for scale in [0.5, 1., 2.] {
            let lane = Lane { axis, scale };
            let (w, h) = lane.xy(600. * scale, 12. * scale);
            let doc = lane.wire(parent.clone(), 4000., "linear");
            let mut r = Raster::with_tree(Tree::for_session(0));
            let start = Instant::now();
            Publisher::new(0)
                .apply(&doc, scale)
                .unwrap()
                .install_at(&mut r.tree, start);
            for (ms, room) in [
                (0, 600.),
                (1000, 400.),
                (2500, 250.),
                (3750, 375.),
                (4100, 410.),
                (5000, 500.),
                (6000, 600.),
            ] {
                let now = start + Duration::from_millis(ms);
                r.tree.sample_motion(now);
                r.draw(w, h, scale).unwrap();
                let a = 40. + (room / 2. - 40.) * (ms as f32 / 4000.).min(1.);
                lane.check(&r, room, a);
                r.tree.motion_endpoints().observe(now);
                assert!(r.tree.motion_active());
            }
        }
    }
}

#[test]
fn one_moving_offer_is_solved_once_for_sixty_four_identical_consumers() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        let lane = Lane { axis, scale: 1. };
        let (w, h) = lane.xy(600., 24.);
        let moving = |from, period, loops: bool, ink| {
            block(&[
                vec![axis, 0],
                px(3 - axis, 12.),
                color(ink),
                vec![40, 1],
                keyframes(
                    &[block(&[px(axis, from)]), block(&[vec![axis, 0]])],
                    period,
                    "linear",
                    &[u8::from(loops)],
                ),
            ])
        };
        let cell = moving(40., 1000., false, [255, 0, 0]);
        let mount = |n: u64| {
            let ids: Vec<_> = (10..10 + n).collect();
            let children: Vec<_> = ids.iter().copied().chain([3]).collect();
            let doc = upload(
                &[
                    node(
                        1,
                        4 - kind,
                        block(&[px(axis, 600.), px(3 - axis, 24.)]),
                        &[2, 4],
                    ),
                    node(2, kind, moving(200., 2000., true, [0, 0, 0]), &children),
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
                    node(4, 4, moving(100., 3000., true, [0, 255, 0]), &[]),
                ]
                .into_iter()
                .chain(ids.iter().map(|&id| node(id, 4, cell.clone(), &[])))
                .collect::<Vec<_>>(),
            );
            let mut r = Raster::with_tree(Tree::for_session(0));
            let start = Instant::now();
            Publisher::new(0)
                .apply(&doc, 1.)
                .unwrap()
                .install_at(&mut r.tree, start);
            let solves = shapes::FillShares::take_endpoint_groups;
            [0, 500, 1000, 1500].map(|ms| {
                let now = start + Duration::from_millis(ms);
                solves();
                r.tree.sample_motion(now);
                r.draw(w, h, 1.).unwrap();
                assert_eq!(solves(), 1, "{n} consumers at {ms}ms");
                let work = r.tree.layers.trace.len();
                let room = 200. + ms as f32 / 5.;
                let goal = room / (n + 1) as f32;
                let size = 40. + (goal - 40.) * (ms as f32 / 1000.).min(1.);
                let residual = (room - n as f32 * size).max(0.);
                for (i, &id) in ids.iter().enumerate() {
                    let f = bounds(&r, id);
                    assert!((lane.xy(f.width, f.height).0 - size).abs() < 0.001);
                    assert!((lane.xy(f.x, f.y).0 - i as f32 * size).abs() < 0.003);
                }
                let peer = bounds(&r, 3);
                assert!((lane.xy(peer.width, peer.height).0 - residual).abs() < 0.003);
                let other = bounds(&r, 4);
                assert!(
                    (lane.xy(other.width, other.height).0 - (100. + ms as f32 / 6.)).abs() < 0.001
                );
                let (x, y) = lane.xy(room + 2., 2.);
                let off = 4 * (y as usize * w as usize + x as usize);
                assert_eq!(&r.pixels()[off..off + 4], &[0; 4]);
                assert!(r.hit_at(x, y).is_none());
                let (x, y) = lane.xy(room - 2., 2.);
                let (id, u, v) = r.hit_at(x, y).unwrap();
                if residual > 0. {
                    assert_eq!(id, 3);
                    assert!((lane.xy(u as f32, v as f32).0 - (residual - 2.)).abs() < 0.003);
                } else {
                    let i = ((room - 2.) / size).floor();
                    assert_eq!(id, ids[i as usize]);
                    assert!((lane.xy(u as f32, v as f32).0 - (room - 2. - i * size)).abs() < 0.003);
                }
                let off = 4 * (y as usize * w as usize + x as usize);
                assert_eq!(
                    &r.pixels()[off..off + 4],
                    if residual > 0. {
                        &[0, 0, 255, 255]
                    } else {
                        &[255, 0, 0, 255]
                    }
                );
                let (x, y) = lane.xy(90., 15.);
                let hit = r.hit_at(x, y).unwrap();
                assert_eq!(hit.0, 4);
                r.tree.motion_endpoints().observe(now);
                assert!(r.tree.motion_active());
                (work, other, hit)
            })
        };
        let one = mount(1);
        let many = mount(64);
        for ((small, panel, hit), (large, other, pick)) in one.into_iter().zip(many) {
            // No more than one full seven-pass traversal per extra cell.
            assert!(large <= small + 63 * 7);
            assert_eq!(panel, other);
            assert_eq!(hit, pick);
        }
    }
}

#[test]
fn a_refused_parent_interval_cannot_publish_dependent_charges_or_move_their_deadline() {
    #[derive(Debug, Clone, Copy)]
    enum Case {
        Late(bool),
        Mixed,
        Wrapper,
    }
    use Case::*;
    for axis in [1, 2] {
        let px_key = |n| block(&[px(axis, n)]);
        let fill = || block(&[vec![axis, 0]]);
        for scale in [0.5, 1., 2.] {
            let lane = Lane { axis, scale };
            let (w, h) = lane.xy(600. * scale, 12. * scale);
            for case in [Late(false), Late(true), Mixed, Wrapper] {
                let (doc, prior, loss, retry, last) = match case {
                    Late(earlier) => (
                        lane.pair(
                            keyframes(&[fill(), px_key(400.), px_key(800.)], 2000., "linear", &[0]),
                            keyframes(&[px_key(40.), px_key(40.), fill()], 2000., "linear", &[0]),
                            None,
                        ),
                        if earlier {
                            (1500, 600., 170.)
                        } else {
                            (1000, 400., 40.)
                        },
                        if earlier { 1750 } else { 1500 },
                        (1750, 700., 272.5),
                        (2000, 800., 400.),
                    ),
                    Mixed => (
                        lane.wire(
                            keyframes(&[px_key(200.), fill()], 2000., "linear", &[1]),
                            1000.,
                            "linear",
                        ),
                        (0, 200., 40.),
                        500,
                        (750, 350., 141.25),
                        (2000, 200., 100.),
                    ),
                    Wrapper => (
                        lane.pair(
                            keyframes(&[px_key(200.), px_key(400.)], 4000., "linear", &[1]),
                            keyframes(&[px_key(40.), fill()], 2000., "linear", &[0]),
                            Some(keyframes(
                                &[px_key(200.), px_key(600.)],
                                1000.,
                                "linear",
                                &[0],
                            )),
                        ),
                        (1500, 275., 113.125),
                        2000,
                        (2100, 305., 152.5),
                        (4000, 200., 100.),
                    ),
                };
                let mut r = Raster::with_tree(Tree::for_session(0));
                let start = Instant::now();
                let at = |ms| start + Duration::from_millis(ms);
                Publisher::new(0)
                    .apply(&doc, scale)
                    .unwrap_or_else(|e| panic!("{case:?}: {e}"))
                    .install_at(&mut r.tree, start);
                let show = |r: &mut Raster, (ms, room, a)| {
                    r.tree.sample_motion(at(ms));
                    r.draw(w, h, scale).unwrap();
                    lane.check(r, room, a);
                    if matches!(case, Wrapper) {
                        let host = bounds(r, 4);
                        assert_eq!(
                            lane.xy(host.width, host.height).0,
                            if ms == 0 { 200. } else { 600. } * scale
                        );
                    }
                    r.tree.motion_endpoints().observe(at(ms));
                    assert_eq!(
                        r.tree.motion_active(),
                        !matches!(case, Late(_)) || ms < 2000
                    );
                };
                show(
                    &mut r,
                    (0, if matches!(case, Late(_)) { 600. } else { 200. }, 40.),
                );
                if prior.0 != 0 {
                    show(&mut r, prior);
                }
                let before = r.pixels().to_vec();
                let picks = |r: &Raster| {
                    (0..(600. * scale) as usize)
                        .map(|i| {
                            let (x, y) = lane.xy(i as f32 + 0.5, 2.);
                            r.hit_at(x, y)
                        })
                        .collect::<Vec<_>>()
                };
                let installed = picks(&r);
                r.tree.sample_motion(at(loss));
                assert!(r.tree.layout(w, h, f32::MAX).is_err());
                assert_eq!(
                    r.prepare(w, h, scale)
                        .unwrap()
                        .submit(|candidate, _| {
                            assert!(candidate != before);
                            Err("refused dependent layout".into())
                        })
                        .unwrap_err(),
                    "refused dependent layout"
                );
                drop(r.tree.motion_endpoints());
                assert!(r.pixels() == before);
                assert_eq!(picks(&r), installed);
                assert!(r.tree.motion_active());
                show(&mut r, retry);
                if matches!(case, Mixed) {
                    show(&mut r, (1000, 400., 200.));
                }
                show(&mut r, last);
            }
        }
    }
}

#[test]
fn a_parent_reset_midway_through_a_finite_child_keeps_its_deadline() {
    enum Schedule {
        Sparse,
        BeforeReset,
        SkipReset,
    }
    use Schedule::*;
    for axis in [1, 2] {
        let lane = Lane { axis, scale: 1. };
        let (w, h) = lane.xy(600., 12.);
        for mixed in [false, true] {
            let keys = if mixed {
                [px(axis, 200.), vec![axis, 0]]
            } else {
                [px(axis, 600.), px(axis, 800.)]
            };
            let doc = lane.wire(
                keyframes(&keys.map(|k| block(&[k])), 2000., "linear", &[1]),
                4000.,
                "linear",
            );
            for schedule in [Sparse, BeforeReset, SkipReset] {
                let mut r = Raster::with_tree(Tree::for_session(0));
                let mut p = Publisher::new(0);
                let start = Instant::now();
                p.apply(&doc, 1.).unwrap().install_at(&mut r.tree, start);
                let mut sample = |ms| {
                    let now = start + Duration::from_millis(ms);
                    r.tree.sample_motion(now);
                    r.draw(w, h, 1.).unwrap();
                    let phase = (ms % 2000) as f32 / 2000.;
                    let room = if mixed {
                        200. + 400. * phase
                    } else {
                        600. + 200. * phase
                    };
                    // A reset changes the offer, not the child's elapsed phase.
                    let expected = 40. + (room / 2. - 40.) * (ms as f32 / 4000.);
                    lane.check(&r, room, expected);
                    if ms == 2000 {
                        // Using the previous offer would leave this point red.
                        let (pos, local) = if mixed { (120., 50.) } else { (190., 20.) };
                        let (x, y) = lane.xy(pos, 3.);
                        let (id, u, v) = r.hit_at(x, y).unwrap();
                        assert_eq!((id, lane.xy(u as f32, v as f32)), (3, (local, 3.)));
                        let i = (y * w + x) as usize;
                        assert_eq!(r.pixels().as_chunks::<4>().0[i], [0, 0, 255, 255]);
                    }
                    r.tree.motion_endpoints().observe(now);
                    assert!(r.tree.motion_active());
                };
                sample(0);
                if mixed {
                    sample(1750);
                } else {
                    sample(500);
                    sample(1000);
                    sample(1500);
                }
                if matches!(schedule, BeforeReset) {
                    sample(1999);
                }
                if !matches!(schedule, SkipReset) {
                    sample(2000);
                }
                sample(2500);
                sample(4000);
                let now = start + Duration::from_secs(4);
                p.apply(
                    &set(1, lane.kind(), block(&[px(axis, 600.), px(3 - axis, 12.)])),
                    1.,
                )
                .unwrap()
                .install_at(&mut r.tree, now);
                r.tree.sample_motion(now);
                r.draw(w, h, 1.).unwrap();
                lane.check(&r, 600., 300.);
                assert!(!r.tree.motion_active());
            }
        }
    }
}

#[test]
fn a_lost_release_preserves_dependent_clocks_and_the_full_natural_split() {
    enum Case {
        ToContent,
        FromContent,
        Together,
        ChildLast,
    }
    use Case::*;
    for axis in [1, 2] {
        let cross = px(3 - axis, 12.);
        let host = |field| block(&[field, cross.clone()]);
        let root = |a, b, d| keyframes(&[block(&[a]), block(&[b])], d, "linear", &[0]);
        let begin = Instant::now();
        let ms = |n| begin + Duration::from_millis(n);
        for scale in [0.5, 1., 2.] {
            let lane = Lane { axis, scale };
            let (w, h) = lane.xy(600. * scale, 12. * scale);
            let natural = |parent| {
                let fill = |ink, child, id| {
                    node(
                        id,
                        4,
                        block(&[vec![axis, 0], cross.clone(), color(ink), vec![40, 1]]),
                        &[child],
                    )
                };
                upload(&[
                    node(1, lane.kind(), parent, &[2, 3]),
                    fill([255, 0, 0], 4, 2),
                    fill([0, 0, 255], 5, 3),
                    node(4, 4, host(px(axis, 20.)), &[]),
                    node(5, 4, host(px(axis, 580.)), &[]),
                ])
            };
            let mut probe = Publisher::new(0);
            let nested = lane.wire(root(px(axis, 200.), vec![axis, 1], 1000.), 2000., "linear");
            assert!(probe.apply(&nested, scale).is_err());
            for case in [ToContent, FromContent, Together, ChildLast] {
                let mut p = Publisher::new(0);
                let mut r = Raster::with_tree(Tree::for_session(0));
                let (doc, prior, split, control) = match case {
                    ToContent | FromContent => {
                        let content = vec![axis, 1];
                        let fixed = px(axis, 600.);
                        let (a, b, split) = if matches!(case, ToContent) {
                            (fixed, content, 20.)
                        } else {
                            (content, fixed, 300.)
                        };
                        let keys = root(a, b.clone(), 2000.);
                        (
                            natural(block(&[px(axis, 10.), cross.clone(), keys])),
                            (600., 160.),
                            split,
                            natural(host(b)),
                        )
                    }
                    Together | ChildLast => {
                        let together = matches!(case, Together);
                        let parent = root(
                            px(axis, 200.),
                            px(axis, 600.),
                            if together { 2000. } else { 1000. },
                        );
                        let prior = if together { (400., 120.) } else { (600., 170.) };
                        let cell =
                            |ink| block(&[vec![axis, 0], cross.clone(), color(ink), vec![40, 1]]);
                        let plain = upload(&[
                            node(1, lane.kind(), host(px(axis, 600.)), &[2, 3]),
                            node(2, 4, cell([255, 0, 0]), &[]),
                            node(3, 4, cell([0, 0, 255]), &[]),
                        ]);
                        (lane.wire(parent, 2000., "linear"), prior, 300., plain)
                    }
                };
                p.apply(&doc, scale).unwrap().install_at(&mut r.tree, begin);
                for time in [0, 1000] {
                    r.tree.sample_motion(ms(time));
                    r.draw(w, h, scale).unwrap();
                    r.tree.motion_endpoints().observe(ms(time));
                    assert!(r.tree.motion_active());
                }
                lane.check(&r, prior.0, prior.1);
                let old = r.pixels().to_vec();
                let (x, y) = lane.xy(200. * scale, 2.);
                let hit = r.hit_at(x, y).unwrap();
                let mut cold = Raster::default();
                cold.tree.upload_scaled(&control, scale).unwrap();
                let expected = cold.draw(w, h, scale).unwrap().to_vec();
                r.tree.sample_motion(ms(2000));
                assert_eq!(
                    r.prepare(w, h, scale)
                        .unwrap()
                        .submit(|candidate, _| {
                            assert!(candidate == expected);
                            Err("lost dependent release".into())
                        })
                        .unwrap_err(),
                    "lost dependent release"
                );
                drop(r.tree.motion_endpoints());
                assert!(r.tree.motion_active());
                let ticking = |id| {
                    r.tree
                        .elements
                        .attrs
                        .motion
                        .ticking(r.tree.elements.ids[&id])
                };
                assert_eq!(ticking(1), !matches!(case, ChildLast));
                assert_eq!(ticking(2), matches!(case, Together | ChildLast));
                assert!(old == r.pixels());
                assert_eq!(r.hit_at(x, y), Some(hit));
                for time in [2100, 2300] {
                    r.tree.sample_motion(ms(time));
                    assert!(r.draw(w, h, scale).unwrap() == expected);
                    lane.check(&r, 600., split);
                    for i in 0..(600. * scale) as u32 {
                        let (x, y) = lane.xy(i as f32 + 0.5, 2.);
                        assert_eq!(r.hit_at(x, y), cold.hit_at(x, y));
                    }
                    r.tree.motion_endpoints().observe(ms(time));
                    assert!(!r.tree.motion_active());
                }
            }
        }
    }
}

#[test]
fn a_weighted_parent_resolves_both_splits_before_its_children_and_pays_the_outer_lane() {
    for axis in [1, 2] {
        for scale in [0.5, 1., 2.] {
            for reverse in [false, true] {
                let lane = Lane { axis, scale };
                let kind = lane.kind();
                let cross = px(3 - axis, 12.);
                let fill = vec![axis, 0];
                let weight = |n: f64| block(&[[vec![axis, 3], n.to_be_bytes().to_vec()].concat()]);
                let keys = keyframes(&[weight(1.), weight(3.)], 2000., "linear", &[1]);
                let finite = keyframes(
                    &[block(&[px(axis, 40.)]), block(std::slice::from_ref(&fill))],
                    2000.,
                    "linear",
                    &[0],
                );
                let parent = block(&[keys, cross.clone()]);
                let bad = upload(&[node(1, kind, parent.clone(), &[])]);
                assert!(Publisher::new(0).apply(&bad, scale).is_err());
                let wire = upload(&[
                    node(
                        10,
                        kind,
                        block(&[px(axis, 600.), cross.clone()]),
                        if reverse { &[11, 1] } else { &[1, 11] },
                    ),
                    node(1, kind, parent, &[2, 3]),
                    node(
                        2,
                        4,
                        block(&[
                            fill.clone(),
                            cross.clone(),
                            finite,
                            color([255, 0, 0]),
                            vec![40, 1],
                        ]),
                        &[],
                    ),
                    node(
                        3,
                        4,
                        block(&[fill.clone(), cross.clone(), color([0, 0, 255]), vec![40, 1]]),
                        &[],
                    ),
                    node(
                        11,
                        4,
                        block(&[fill, cross.clone(), color([0, 255, 0]), vec![40, 1]]),
                        &[],
                    ),
                ]);
                let mut r = Raster::with_tree(Tree::for_session(0));
                let mut p = Publisher::new(0);
                let start = Instant::now();
                let (w, h) = lane.xy(600. * scale, 12. * scale);
                p.apply(&wire, scale)
                    .unwrap()
                    .install_at(&mut r.tree, start);
                for ms in [0, 500, 1750, 2100, 2500] {
                    let at = start + Duration::from_millis(ms);
                    r.tree.sample_motion(at);
                    r.draw(w, h, scale).unwrap();
                    let room = 300. + 150. * ((ms % 2000) as f32 / 2000.);
                    let red = 40. + (room / 2. - 40.) * (ms as f32 / 2000.).min(1.);
                    let off = if reverse { 600. - room } else { 0. };
                    for (id, len, pos) in [
                        (1, room, off),
                        (2, red, off),
                        (3, room - red, off + red),
                        (11, 600. - room, if reverse { 0. } else { room }),
                    ] {
                        let f = bounds(&r, id);
                        assert!(
                            (lane.xy(f.width, f.height).0 - len * scale).abs() < 0.001,
                            "{id} {ms}: {f:?} expected {len}"
                        );
                        if id != 1 {
                            let (x, y) = lane.xy((pos + 5.) * scale, 3. * scale);
                            let (hit, u, v) = r.hit_at(x, y).unwrap();
                            assert_eq!(hit, id);
                            assert!((lane.xy(u as f32, v as f32).0 - 5.).abs() < 0.001);
                        }
                    }
                    r.tree.motion_endpoints().observe(at);
                    assert!(r.tree.motion_active());
                    assert_eq!(
                        r.tree
                            .elements
                            .attrs
                            .motion
                            .ticking(r.tree.elements.ids[&2]),
                        ms < 2000
                    );
                    if ms == 500 {
                        assert!(
                            p.apply(&set(11, 4, block(&[px(axis, 100.), cross.clone()])), scale)
                                .is_err()
                        );
                    }
                }
            }
        }
    }
}
