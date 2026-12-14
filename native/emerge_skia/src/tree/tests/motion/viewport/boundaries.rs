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
        let cross = px(3 - axis, 12.);
        let child = keyframes(
            &[block(&[px(axis, 40.)]), block(std::slice::from_ref(&fill))],
            child_ms,
            curve,
            &[0],
        );
        upload(&[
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
