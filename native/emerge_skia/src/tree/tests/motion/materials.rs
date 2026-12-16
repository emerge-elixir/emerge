use super::*;

pub(in crate::tree::tests) fn shadow(x: f64, y: f64, rgba: [u8; 4]) -> Bytes {
    [52, 1]
        .into_iter()
        .chain([x, y, 12., 2.].into_iter().flat_map(f64::to_be_bytes))
        .chain([1])
        .chain(rgba)
        .chain([0])
        .collect()
}
pub(in crate::tree::tests) fn gradient(colors: &[[u8; 4]], angle: f64) -> Bytes {
    [63, 3]
        .into_iter()
        .chain((colors.len() as u32).to_be_bytes())
        .chain(colors.iter().flat_map(|c| [1, c[0], c[1], c[2], c[3]]))
        .chain(angle.to_be_bytes())
        .collect()
}
fn spec(rows: &[Bytes], ms: f64, repeat: &[u8]) -> Bytes {
    keyframes(
        &rows
            .iter()
            .map(|f| block(std::slice::from_ref(f)))
            .collect::<Vec<_>>(),
        ms,
        "linear",
        repeat,
    )
}
fn frame(t: &mut Tree, at: Instant, w: f32, h: f32) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(w, h, 1.).unwrap();
    t.seal().unwrap()
}

#[test]
fn a_shadow_loop_matches_ordinary_edits_without_layout_or_moving_the_hit() {
    for alpha_range in [0., 80.] {
        let color_at = |u: f64| [15, 23, 42, (96. + alpha_range * u).round() as u8];
        let field = |u| shadow(12. * u, -12. + 12. * u, color_at(u));
        let doc = |f| {
            upload(&[node(
                1,
                4,
                block(&[px(1, 120.), px(2, 64.), vec![40, 1], color([96, 43, 12]), f]),
                &[],
            )])
        };
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut t = Tree::for_session(0);
        Publisher::new(0)
            .apply(&doc(spec(&[field(0.), field(1.)], 100., &[1])), 1.)
            .unwrap()
            .install_at(&mut t, start);
        present_initial(&mut t, start, 800., 600., 1.);
        let pins = [0, 25, 50, 75, 100].map(|ms| {
            let s = frame(&mut t, at(ms), 800., 600.);
            if ms > 0 {
                assert!(t.motion_active());
                assert_eq!(
                    t.layers.frames[t.elements.ids[&1]],
                    Rect {
                        x: 0.,
                        y: 0.,
                        width: 120.,
                        height: 64.
                    }
                );
                assert!(
                    !t.layers
                        .trace
                        .iter()
                        .any(|(pass, _, _)| matches!(pass, Measure | Flow | Place | Reflow))
                );
            }
            let mut d = Tree::default();
            d.upload(&doc(field((ms % 100) as f64 / 100.))).unwrap();
            d.refresh(800., 600., 1.).unwrap();
            (s, d.seal().unwrap().rasterize().unwrap())
        });
        assert!(pins[0].1 != pins[1].1);
        for (s, expected) in pins {
            assert!(s.rasterize().unwrap() == expected);
            assert!(s.hits.target_at(s.viewport, 122., 40.).is_none());
        }
    }
}

#[test]
fn dense_nearby_tint_is_periodic_after_days_and_never_reappears_after_removal() {
    use super::super::{images::image_loader, nearby::mounted};
    const PERIOD: u64 = 18_000;
    let rows = (-1..=1)
        .flat_map(|sign| {
            (0..=180).map(move |position| {
                let stops = (0..=180)
                    .map(|stop| {
                        [
                            255,
                            255,
                            255,
                            match position - stop - 1 {
                                -2 | 0 => 230,
                                -1 => 255,
                                1 => 179,
                                2 => 128,
                                3 => 77,
                                4 => 51,
                                5 => 26,
                                _ => 0,
                            },
                        ]
                    })
                    .collect::<Vec<_>>();
                gradient(
                    &stops,
                    60. * sign as f64 * (1. - position as f64 / 120.).max(0.),
                )
            })
        })
        .collect::<Vec<_>>();
    let xml=br##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32"><path d="M0 0H64L32 32Z" fill="#804020"/></svg>"##;
    let src = |define| images::inline_source(xml, define);
    let overlay = |art| {
        block(&[
            art,
            vec![64, 1],
            px(1, 64.),
            px(2, 32.),
            spec(&rows, PERIOD as f64, &[1]),
        ])
    };
    let root = |children: &[u64]| {
        node(
            1,
            3,
            block(&[vec![1, 0], vec![2, 0], color([0, 0, 0])]),
            children,
        )
    };
    let marker = node(
        5,
        4,
        block(&[
            px(1, 8.),
            px(2, 8.),
            color([0, 0, 255]),
            scalar_spec(31, &[0., 40., 0.], PERIOD as f64, "linear", &[1]),
        ]),
        &[],
    );
    let wire = upload(&[
        root(&[2, 5]),
        mounted(
            node(2, 4, block(&[px(1, 64.), px(2, 32.)]), &[3]),
            &[(6, 4)],
        ),
        node(3, 9, block(&[src(true), px(1, 64.), px(2, 32.)]), &[]),
        node(4, 9, overlay(src(false)), &[]),
        marker.clone(),
    ]);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    present_initial(&mut t, start, 64., 64., 1.);
    let mut l = image_loader(true, 0);
    while let Some((ticket, request)) = t.next_image() {
        assert!(l.fulfill(request, |s| t.complete_image(&ticket, s)));
    }
    let offsets = [0, 16, 1000, 3000, 6000, 12000, PERIOD - 1];
    let pixels = |t: &mut Tree, ms| frame(t, at(ms), 64., 64.).rasterize().unwrap();
    let expected = offsets.map(|ms| pixels(&mut t, ms));
    // The top half contains the title only, not the other moving box.
    assert!(
        expected
            .windows(2)
            .any(|p| p[0][..64 * 32 * 4] != p[1][..64 * 32 * 4])
    );
    for hours in [12, 24, 72] {
        for (ms, bytes) in offsets.iter().zip(&expected) {
            assert!(pixels(&mut t, hours * 3600000 + ms) == *bytes);
        }
    }
    let end = 72 * 3600000 + PERIOD;
    let last = frame(&mut t, at(end - 1), 64., 64.);
    let pinned = last.rasterize().unwrap();
    assert!(pinned == expected.last().unwrap().as_slice());
    // The title is still on screen when the replacement starts loading.
    let replacement = overlay(images::path("test_assets/single_axis_wide.svg"));
    p.apply(&set(4, 9, replacement), 1.)
        .unwrap()
        .install_at(&mut t, at(end - 1));
    let (ticket, request) = t.next_image().unwrap();

    p.apply(&order(1, 3, &[5]), 1.)
        .unwrap()
        .install_at(&mut t, at(end));
    for id in [2, 3, 4] {
        assert!(!t.elements.ids.contains_key(&id));
    }
    assert!(!l.fulfill(request, |s| {
        assert!(s.dimensions().is_some());
        t.complete_image(&ticket, s)
    }));
    assert!(!t.needs_images());
    assert!(t.motion_active());
    let mut clean = Tree::for_session(0);
    Publisher::new(0)
        .apply(&upload(&[root(&[5]), marker]), 1.)
        .unwrap()
        .install_at(&mut clean, at(end));
    present_initial(&mut clean, at(end), 64., 64., 1.);
    for ms in (0..2 * PERIOD).step_by(300) {
        assert!(pixels(&mut t, end + ms) == pixels(&mut clean, end + ms));
    }
    let stop = end + 2 * PERIOD;
    p.apply(&order(1, 3, &[]), 1.)
        .unwrap()
        .install_at(&mut t, at(stop));
    assert!(
        pixels(&mut t, stop)
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [0, 0, 0, 255])
    );
    assert!(!t.motion_active());
    assert!(!t.sample_motion(at(stop + PERIOD)));
    assert_eq!(t.sample_indicators(at(stop + PERIOD)), (false, None));
    assert!(last.rasterize().unwrap() == pinned);
}

#[test]
fn scrolling_a_shadow_loop_keeps_the_scroll_and_shadow_on_the_same_frame() {
    use super::super::scrolling::set_input;
    let field = |u| shadow(12. * u, 12. * u - 12., [15, 23, 42, 96]);
    let doc = |f| {
        upload(&[
            node(1, 4, block(&[px(1, 100.), px(2, 64.), vec![7, 1], f]), &[2]),
            node(
                2,
                4,
                block(&[px(1, 80.), px(2, 200.), color([90, 30, 10]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let now = Instant::now();
    let mut t = Tree::for_session(0);
    Publisher::new(0)
        .apply(&doc(spec(&[field(0.), field(1.)], 100., &[1])), 1.)
        .unwrap()
        .install_at(&mut t, now);
    present_initial(&mut t, now, 800., 600., 1.);
    let mut previous = None;
    for (serial, ms, offset) in [(1, 25, 24.), (2, 50, 51.), (3, 100, 0.)] {
        let mut d = Tree::for_session(0);
        Publisher::new(0)
            .apply(&doc(field((ms % 100) as f64 / 100.)), 1.)
            .unwrap()
            .install_at(&mut d, now);
        d.refresh(800., 600., 1.).unwrap();
        for tree in [&mut t, &mut d] {
            assert_eq!(
                tree.layers.scroll.view(tree.elements.ids[&1]).range[1],
                136.
            );
            let moved = set_input(tree, 1, [0., offset / 136.], serial, None);
            assert!(moved || offset == 0.);
        }
        let got = frame(&mut t, now + Duration::from_millis(ms), 800., 600.);
        assert!(t.motion_active());
        assert_paint_only(&t);
        assert_eq!(
            t.layers.scroll.view(t.elements.ids[&1]).offset()[1],
            offset as f32
        );
        let (_, id, x, y) = got.hits.target_at(got.viewport, 12., 8.).unwrap();
        assert_eq!((id, x, y), (2, 12., 8. + offset));
        let pixels = got.rasterize().unwrap();
        assert!(pixels == frame(&mut d, now, 800., 600.).rasterize().unwrap());
        if let Some((old, bytes)) = previous.replace((got, pixels)) {
            assert!(old.rasterize().unwrap() == bytes);
        }
    }
}

#[test]
fn malformed_material_rows_cannot_replace_the_accepted_scene_or_clock() {
    let good = shadow(1., 2., [0, 0, 0, 96]);
    let s = |fields: &[Bytes]| {
        block(&[
            px(1, 16.),
            px(2, 16.),
            color([90, 30, 10]),
            spec(fields, 100., &[1]),
        ])
    };
    let ok = s(&[good.clone(), shadow(21., 2., [0, 0, 0, 96])]);
    let doc = |attrs: Bytes| upload(&[node(1, 4, attrs, &[])]);
    let now = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&doc(ok.clone()), 4.)
        .unwrap()
        .install_at(&mut t, now);
    present_initial(&mut t, now, 128., 128., 1.);
    let mut d = Tree::default();
    d.upload_scaled(&doc(ok), 4.).unwrap();
    let saved = d.encode();
    let pin = frame(&mut t, now, 128., 128.);
    let old = pin.rasterize().unwrap();
    let mut bad_flag = good.clone();
    *bad_flag.last_mut().unwrap() = 2;
    for invalid in [
        shadow(f64::NAN, 0., [0; 4]),
        shadow(1e38, 0., [0; 4]),
        bad_flag,
        vec![52, 0],
        vec![52, 1, 1],
        gradient(&[[0; 4]; 2], 0.),
    ] {
        let attrs = s(&[good.clone(), invalid]);
        for wire in [
            set(1, 4, attrs.clone()),
            patch(1, 1, &[node(1, 4, attrs.clone(), &[])]),
            doc(attrs),
        ] {
            assert!(p.apply(&wire, 4.).is_err());
            assert!(d.patch(&wire).is_err());
            assert_eq!(d.encode(), saved);
        }
    }
    let actual = frame(&mut t, now + Duration::from_millis(50), 128., 128.)
        .rasterize()
        .unwrap();
    assert!(actual != old);
    assert!(old == pin.rasterize().unwrap());
}

#[test]
fn a_text_shadow_patch_during_a_shadow_pulse_matches_both_ordinary_edits() {
    let field = |u| shadow(12. * u, 12. * u - 12., [15, 23, 42, 96]);
    let child = |offset: Option<f64>| {
        let fields = [text("Hello")[2..].to_vec(), number(16, 16.)];
        block(
            &fields
                .into_iter()
                .chain(offset.map(|x| {
                    [52, 1]
                        .into_iter()
                        .chain([x, 3., 8., 4.].into_iter().flat_map(f64::to_be_bytes))
                        .chain([2, 0, 3, b'r', b'e', b'd', 0])
                        .collect()
                }))
                .collect::<Vec<_>>(),
        )
    };
    for pulse in [false, true] {
        let doc = |f, a| {
            let parent = if pulse {
                node(1, 4, block(&[px(1, 120.), px(2, 64.), f]), &[2])
            } else {
                node(1, 3, block(&[]), &[2])
            };
            upload(&[parent, node(2, 5, a, &[])])
        };
        let offset = if pulse { 7. } else { 5. };
        for before in [None, Some(0.)] {
            let start = Instant::now();
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(80);
            p.apply(
                &doc(spec(&[field(0.), field(1.)], 100., &[1]), child(before)),
                1.,
            )
            .unwrap()
            .install_at(&mut t, start);
            present_initial(&mut t, start, 800., 600., 1.);
            let initial = frame(&mut t, start, 800., 600.);
            let id = t.elements.ids[&2];
            let r = t.layers.frames[id];
            let now = start + Duration::from_millis(25);
            p.apply(&set(2, 5, child(Some(offset))), 1.)
                .unwrap()
                .install_at(&mut t, now);
            let after = frame(&mut t, now, 800., 600.);
            assert_eq!(t.layers.frames[id], r);
            assert_eq!(t.motion_active(), pulse);
            // First-time shadow storage may require a new workspace.
            if before.is_some() {
                assert_paint_only(&t);
            }
            let literal = |u, x| {
                let mut fresh = Tree::default();
                fresh.upload(&doc(field(u), child(x))).unwrap();
                frame(&mut fresh, now, 800., 600.).rasterize().unwrap()
            };
            let pixels = after.rasterize().unwrap();
            assert!(pixels == literal(0.25, Some(offset)));
            assert!(pixels != literal(0.25, before));
            assert!(pixels != initial.rasterize().unwrap());
            // Withdrawal and re-addition both fit the already funded storage.
            for (ms, next) in [(50, None), (125, Some(offset))] {
                let now = start + Duration::from_millis(ms);
                p.apply(&set(2, 5, child(next)), 1.)
                    .unwrap()
                    .install_at(&mut t, now);
                let update = frame(&mut t, now, 800., 600.);
                assert_paint_only(&t);
                assert_eq!(t.layers.frames[id], r);
                assert!(update.rasterize().unwrap() == literal((ms % 100) as f64 / 100., next));
            }
            assert!(after.rasterize().unwrap() == pixels);
        }
    }
}

#[test]
fn halfway_tint_matches_an_ordinary_edit_of_every_stop_and_angle() {
    use super::super::images::{image_loader, load, path};
    let stops = [
        [[0, 0, 0, 255], [20, 40, 60, 0], [255, 0, 0, 255]],
        [[255, 255, 255, 255], [40, 80, 120, 200], [0, 0, 255, 255]],
    ];
    let mid = [[128, 128, 128, 255], [30, 60, 90, 100], [128, 0, 128, 255]];
    let doc = |field| {
        upload(&[node(
            1,
            9,
            block(&[
                path("test_assets/gradient_mask.svg"),
                vec![64, 1],
                px(1, 80.),
                px(2, 40.),
                field,
            ]),
            &[],
        )])
    };
    let start = Instant::now();
    let mut t = Tree::for_session(0);
    let fields = [gradient(&stops[0], -90.), gradient(&stops[1], 450.)];
    let mut p = Publisher::new(0);
    p.apply(&doc(spec(&fields, 100., &[0])), 1.)
        .unwrap()
        .install_at(&mut t, start);
    present_initial(&mut t, start, 80., 40., 1.);
    let bad = doc(spec(
        &[fields[0].clone(), gradient(&stops[1][..2], 0.)],
        100.,
        &[0],
    ));
    assert!(p.apply(&bad, 1.).is_err());
    assert!(Tree::default().upload(&bad).is_err());
    let mut l = image_loader(true, 0);
    load(&mut t, &mut l);
    for (ms, ink) in [
        (0, fields[0].clone()),
        (50, gradient(&mid, 180.)),
        (100, fields[1].clone()),
    ] {
        let mut d = Tree::default();
        d.upload(&doc(ink)).unwrap();
        load(&mut d, &mut l);
        let actual = frame(&mut t, start + Duration::from_millis(ms), 80., 40.);
        assert!(actual.rasterize().unwrap() == frame(&mut d, start, 80., 40.).rasterize().unwrap());
    }
}

#[test]
fn regular_solid_background_and_inherited_text_ink_match_ordinary_edits() {
    let fields = |c: [u8; 4], d: [u8; 4]| {
        vec![
            [vec![12, 0, 1], c.to_vec()].concat(),
            [vec![17, 1], d.to_vec()].concat(),
        ]
    };
    let scene = |a: Vec<Bytes>| {
        upload(&[
            node(
                1,
                4,
                block(&[vec![px(1, 90.), px(2, 30.)], a].concat()),
                &[2],
            ),
            node(2, 5, text("Ink"), &[]),
        ])
    };
    let rows = [
        block(&fields([0, 80, 40, 255], [240, 0, 0, 255])),
        block(&fields([80, 160, 40, 127], [40, 200, 0, 127])),
    ];
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    Publisher::new(0)
        .apply(&scene(vec![keyframes(&rows, 100., "linear", &[0])]), 1.)
        .unwrap()
        .install_at(&mut t, at);
    present_initial(&mut t, at, 90., 30., 1.);
    let first = frame(&mut t, at, 90., 30.);
    let mid = frame(&mut t, at + Duration::from_millis(50), 90., 30.);
    let mut d = Tree::default();
    d.upload(&scene(fields([40, 120, 40, 191], [140, 100, 0, 191])))
        .unwrap();
    let target = frame(&mut d, at, 90., 30.).rasterize().unwrap();
    assert!(first.rasterize().unwrap() != target);
    assert!(mid.rasterize().unwrap() == target);
    assert!(target.as_chunks::<4>().0.iter().any(|p| p != &target[..4]));
}

#[test]
fn signed_text_gaps_reflow_and_repaint_at_the_owning_scale() {
    let at = Instant::now();
    let gaps = |u: f64| vec![number(49, -1. + 5. * u), number(50, 8. * u)];
    let spec = keyframes(&[block(&gaps(0.)), block(&gaps(1.))], 100., "linear", &[0]);
    for direct in [true, false] {
        for scale in [1., 2.] {
            let doc = |fields: &[Bytes]| {
                let attrs = |leaf| {
                    let base = if leaf {
                        vec![text("ab  cd 猫")[2..].to_vec()]
                    } else {
                        vec![vec![1, 1], px(2, 20.), color([120, 40, 0]), vec![40, 1]]
                    };
                    block(
                        &base
                            .into_iter()
                            .chain(fields.iter().filter(|_| leaf == direct).cloned())
                            .collect::<Vec<_>>(),
                    )
                };
                upload(&[
                    node(1, 1, block(&[px(1, 160.), px(2, 24.)]), &[2, 4]),
                    node(2, 4, attrs(false), &[3]),
                    node(3, 5, attrs(true), &[]),
                    node(
                        4,
                        4,
                        block(&[vec![1, 0], vec![2, 0], color([0, 40, 120]), vec![40, 1]]),
                        &[],
                    ),
                ])
            };
            let mut t = Tree::for_session(0);
            Publisher::new(0)
                .apply(&doc(std::slice::from_ref(&spec)), scale)
                .unwrap()
                .install_at(&mut t, at);
            present_initial(&mut t, at, 160. * scale, 24. * scale, scale);
            let mut prev = 0.;
            let pins = [0, 25, 50, 75, 100].map(|ms| {
                let mut d = Tree::default();
                d.upload_scaled(&doc(&gaps(ms as f64 / 100.)), scale)
                    .unwrap();
                t.sample_motion(at + Duration::from_millis(ms));
                let w = 160. * scale;
                let h = 24. * scale;
                t.refresh(w, h, scale).unwrap();
                d.refresh(w, h, scale).unwrap();
                let next = t.layers.frames[t.elements.ids[&4]].x;
                assert!(next > prev);
                prev = next;
                let s = t.seal().unwrap();
                let expected = d.seal().unwrap();
                assert_eq!(s.hits.target_at(s.viewport, next + 5., 3.).unwrap().1, 4);
                (s, expected.rasterize().unwrap())
            });
            for (s, want) in pins {
                assert!(s.rasterize().unwrap() == want);
            }
        }
    }
}

#[test]
fn border_samples_keep_each_corner_side_and_child_inset_on_the_same_frame() {
    let quad = |tag, u: f64, q: bool| {
        if q {
            [tag, 1]
                .into_iter()
                .chain(
                    [8., 4., 12., 16.]
                        .into_iter()
                        .flat_map(|x| (x * u).to_be_bytes()),
                )
                .collect::<Bytes>()
        } else {
            [tag, 0].into_iter().chain((8. * u).to_be_bytes()).collect()
        }
    };
    let at = Instant::now();
    for q in [false, true] {
        for track_pad in [false, true] {
            let fields = |u| {
                let color = [15, 0, (240. * u) as u8, 16, 20].to_vec();
                let mut f = vec![quad(13, u, q), quad(14, u, q), color];
                if track_pad {
                    f.push(quad(3, u, false));
                }
                f
            };
            let plain = |extra: &[Bytes]| {
                let common = vec![px(1, 56.), px(2, 42.), color([20, 220, 0]), vec![40, 1]];
                let fixed_pad = (!track_pad).then(|| quad(3, 0.5, false));
                upload(&[
                    node(
                        1,
                        4,
                        block(
                            &common
                                .into_iter()
                                .chain(fixed_pad)
                                .chain(extra.iter().cloned())
                                .collect::<Vec<_>>(),
                        ),
                        &[2],
                    ),
                    node(
                        2,
                        4,
                        block(&[vec![1, 0], vec![2, 0], color([0, 24, 200]), vec![40, 1]]),
                        &[],
                    ),
                ])
            };
            let mut last = fields(1.);
            last.reverse();
            let spec = keyframes(&[block(&fields(0.)), block(&last)], 100., "linear", &[0]);
            let mut t = Tree::for_session(0);
            Publisher::new(0)
                .apply(&plain(&[spec]), 1.)
                .unwrap()
                .install_at(&mut t, at);
            present_initial(&mut t, at, 56., 42., 1.);
            let pins = [0, 25, 50, 75, 100].map(|ms| {
                let s = frame(&mut t, at + Duration::from_millis(ms), 56., 42.);
                let mut d = Tree::default();
                d.upload(&plain(&fields(ms as f64 / 100.))).unwrap();
                let target = frame(&mut d, at, 56., 42.);
                for (x, y) in [(0.5, 0.5), (4., 6.), (14., 21.), (48., 30.)] {
                    assert_eq!(
                        s.hits.target_at(s.viewport, x, y).map(|p| (p.1, p.2, p.3)),
                        target
                            .hits
                            .target_at(target.viewport, x, y)
                            .map(|p| (p.1, p.2, p.3))
                    );
                }
                (s, target.rasterize().unwrap())
            });
            assert!(pins[0].1 != pins[4].1);
            for (s, want) in pins {
                assert!(s.rasterize().unwrap() == want);
            }
        }
    }
}

#[test]
fn background_border_and_inherited_font_gradients_match_each_plain_three_stop_frame() {
    let at = Instant::now();
    for tag in [12, 15, 17] {
        let field = |u: f64| {
            let v = |a: f64, b: f64| (a + (b - a) * u).round() as u8;
            let mut f = gradient(
                &[
                    [v(0., 255.); 4],
                    [v(20., 40.), v(40., 80.), v(60., 120.), v(0., 200.)],
                    [v(255., 0.), 0, v(0., 255.), 255],
                ],
                -90. + 540. * u,
            );
            f[0] = tag;
            if tag == 12 {
                f.insert(1, 0);
            }
            f
        };
        let doc = |f: Bytes| {
            upload(&[
                node(
                    1,
                    4,
                    block(&[
                        px(1, 120.),
                        px(2, 32.),
                        [vec![14, 0], 4f64.to_be_bytes().to_vec()].concat(),
                        f,
                    ]),
                    &[2],
                ),
                node(2, 5, text("Gradient ink"), &[]),
            ])
        };
        let mut t = Tree::for_session(0);
        Publisher::new(0)
            .apply(&doc(spec(&[field(0.), field(1.)], 100., &[0])), 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, 120., 32., 1.);
        let pins = [0, 25, 50, 75, 100].map(|ms| {
            let s = frame(&mut t, at + Duration::from_millis(ms), 120., 32.);
            let mut d = Tree::default();
            d.upload(&doc(field(ms as f64 / 100.))).unwrap();
            let target = frame(&mut d, at, 120., 32.).rasterize().unwrap();
            (s, target)
        });
        assert!(pins[0].1 != pins[2].1);
        for (s, want) in pins {
            assert!(s.rasterize().unwrap() == want, "tag {tag}");
        }
    }
}

#[test]
fn standalone_materials_keep_their_phase_under_independent_state_ink() {
    for shape in [1, 2, 3, 4, 7, 8, 14] {
        material_styles(shape);
    }
}

fn material_styles(shape: u8) {
    use interaction::styles::{Inbox, Selection};
    let at = Instant::now();
    for tag in [12, 15, 17, 52] {
        let material = |x: u8| {
            if tag == 52 {
                return shadow(f64::from(x) / 16., 2., [0, 0, 180, 255]);
            }
            let mut field = gradient(&[[x, 0, 0, 255], [0, x, 0, 255]], 90.);
            field[0] = tag;
            if tag == 12 {
                field.insert(1, 0);
            }
            field
        };
        let solid = |tag, v| {
            if tag == 12 {
                color([v, 0, 255])
            } else {
                vec![tag, 0, v, 0, 255]
            }
        };
        let ink = |v| solid(if tag == 12 { 17 } else { 12 }, v);
        let attrs = |fields: Vec<Bytes>| {
            block(
                &[
                    vec![
                        px(1, 48.),
                        px(2, 24.),
                        [vec![14, 0], 3f64.to_be_bytes().to_vec()].concat(),
                        vec![40, 1],
                    ],
                    fields,
                ]
                .concat(),
            )
        };
        let doc = |fields| {
            upload(&[
                node(1, shape, attrs(fields), &[2]),
                node(2, 5, text("Ink"), &[]),
            ])
        };
        let run = spec(&[material(0), material(160)], 100., &[0]);
        let wire = doc(vec![
            ink(40),
            state(46, &[ink(80)]),
            state(59, &[number(35, 0.5)]),
            state(60, &[ink(200)]),
            run.clone(),
        ]);
        for headroom in [0, 80] {
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            present_initial(&mut t, at, 64., 36., 1.);
            let first = frame(&mut t, at, 64., 36.);
            let id = first.hits.target_at(first.viewport, 5., 5.).unwrap().0;
            let inbox = Inbox::default();
            if tag != 52 {
                let unsupported = attrs(vec![run.clone(), state(60, &[material(100)])]);
                assert!(p.apply(&set(1, shape, unsupported), 1.).is_err());
            }
            let pins =
                [(25, 1, 80), (50, 3, 80), (75, 7, 200), (75, 0, 40)].map(|(ms, mask, v)| {
                    let mut selected = Selection::default();
                    if mask & 1 != 0 {
                        selected.over.push(id);
                    }
                    if mask & 2 != 0 {
                        selected.focus = Some(id);
                    }
                    if mask & 4 != 0 {
                        selected.down = Some(id);
                    }
                    inbox.post(&selected);
                    assert!(inbox.collect(&mut t, false));
                    let mut d = Tree::with_headroom(headroom);
                    d.upload(&doc(vec![
                        material((ms * 8 / 5) as u8),
                        ink(v),
                        number(35, if mask & 2 != 0 { 0.5 } else { 1. }),
                    ]))
                    .unwrap();
                    (
                        frame(&mut t, at + Duration::from_millis(ms), 64., 36.),
                        frame(&mut d, at, 64., 36.).rasterize().unwrap(),
                    )
                });
            for (scene, want) in pins {
                assert!(scene.rasterize().unwrap() == want, "tag {tag}");
                assert_eq!(scene.hits.target_at(scene.viewport, 5., 5.).unwrap().0, id);
            }
            let mut d = Tree::with_headroom(headroom);
            d.upload(&wire).unwrap();
            assert!(first.rasterize().unwrap() == frame(&mut d, at, 64., 36.).rasterize().unwrap());
        }
    }
}

#[test]
fn lifted_slider_gradients_preserve_step_and_value_through_sparse_edits() {
    let at = Instant::now();
    let field = |step: u8| {
        if step == 0 {
            return color([0, 0, 0]);
        }
        let mut ramp = gradient(&[[step * 50, 0, 0, 255], [0, step * 50, 0, 255]], 90.);
        ramp[0] = 12;
        ramp.insert(1, 0);
        ramp
    };
    let run = spec(&[field(0), field(4)], 400., &[0]);
    let attrs = |value, f| {
        block(&[
            px(1, 80.),
            px(2, 36.),
            number(80, 10.),
            number(81, 50.),
            number(82, value),
            number(83, 5.),
            f,
        ])
    };
    let doc = |value, f| {
        upload(&[
            node(1, 13, attrs(value, f), &[2, 3, 4]),
            node(2, 4, block(&[px(2, 4.), color([60; 3])]), &[]),
            node(3, 4, block(&[px(2, 4.), color([130; 3])]), &[]),
            node(4, 4, block(&[px(1, 12.), px(2, 12.), color([255; 3])]), &[]),
        ])
    };
    let wire = doc(24., run.clone());
    for headroom in [0, 80] {
        let mut t = Tree::for_session(headroom);
        let mut p = Publisher::new(headroom);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        present_initial(&mut t, at, 100., 48., 1.);
        let mut d = Tree::with_headroom(headroom);
        d.upload(&wire).unwrap();
        let first = frame(&mut d, at, 100., 48.).rasterize().unwrap();
        let pins = [0, 1, 2, 3, 4].map(|step| {
            let time = at + Duration::from_millis(100 * u64::from(step));
            if step == 2 {
                p.apply(&set(1, 13, attrs(41., run.clone())), 1.)
                    .unwrap()
                    .install_at(&mut t, time);
            }
            let value = if step < 2 { 25. } else { 40. };
            let s = disjoint::ordinary_pose(&mut t, time, doc(value, field(step)), [100., 48.]);
            let k = t.elements.ids[&1];
            assert_eq!(
                t.elements.attrs[k]
                    .slider_params(t.elements.raw(k))
                    .unwrap()
                    .1,
                value
            );
            let rgba = s.rasterize().unwrap();
            (s, rgba)
        });
        assert!(pins[0].1 == first && pins[0].1 != pins[4].1);
        for (s, pixels) in pins {
            assert!(s.rasterize().unwrap() == pixels);
        }
    }
}

#[test]
fn each_covered_ramp_advances_without_repainting_or_hiding_other_channels() {
    use interaction::styles::{Inbox, Selection};
    let at = Instant::now();
    let field = |tag, v, solid| {
        let prefix = if tag == 12 { vec![12, 0] } else { vec![tag] };
        let ink = if solid {
            vec![0, 255, v, 0]
        } else {
            gradient(&[[v, 0, 0, 255], [0, v, 0, 255]], 90.)[1..].to_vec()
        };
        [prefix, ink].concat()
    };
    let fields = |v, mask| {
        [
            field(12, if mask & 1 != 0 { 20 } else { v }, mask & 1 != 0),
            field(15, if mask & 2 != 0 { 40 } else { v }, mask & 2 != 0),
            field(17, if mask & 4 != 0 { 60 } else { v }, mask & 4 != 0),
        ]
    };
    let doc = |keys: &[Bytes]| {
        upload(&[
            node(
                1,
                4,
                block(
                    &[
                        &[
                            px(1, 64.),
                            px(2, 32.),
                            vec![40, 1],
                            [vec![14, 0], 4f64.to_be_bytes().to_vec()].concat(),
                        ][..],
                        keys,
                    ]
                    .concat(),
                ),
                &[2],
            ),
            node(2, 5, text("Ink"), &[]),
        ])
    };
    let [bg, border, font] = fields(0, 7);
    let wire = doc(&[
        keyframes(
            &[block(&fields(0, 0)), block(&fields(160, 0))],
            100.,
            "linear",
            &[0],
        ),
        state(46, &[bg]),
        state(59, &[border]),
        state(60, &[font]),
    ]);
    for headroom in [0, 80] {
        let mut t = Tree::for_session(headroom);
        Publisher::new(headroom)
            .apply(&wire, 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, 64., 32., 1.);
        let first = frame(&mut t, at, 64., 32.);
        let key = first.hits.target_at(first.viewport, 5., 5.).unwrap().0;
        let inbox = Inbox::default();
        let pins = [(25, 1), (50, 7), (75, 2), (75, 0)].map(|(ms, mask)| {
            let mut selection = Selection::default();
            if mask & 1 != 0 {
                selection.over.push(key);
            }
            if mask & 2 != 0 {
                selection.focus = Some(key);
            }
            if mask & 4 != 0 {
                selection.down = Some(key);
            }
            inbox.post(&selection);
            assert!(inbox.collect(&mut t, false));
            let time = at + Duration::from_millis(ms);
            if mask == 7 {
                assert!(!t.sample_motion(time));
            }
            let mut d = Tree::with_headroom(headroom);
            d.upload(&doc(&fields((ms * 8 / 5) as u8, mask))).unwrap();
            (
                frame(&mut t, time, 64., 32.),
                frame(&mut d, at, 64., 32.).rasterize().unwrap(),
            )
        });
        for (i, (scene, expected)) in pins.into_iter().enumerate() {
            assert!(scene.rasterize().unwrap() == expected, "sample {i}");
        }
    }
}

#[test]
fn interaction_owns_only_selected_ink_and_reveals_the_current_regular_phase() {
    use crate::tree::interaction::styles;
    let at = Instant::now();
    let ink = |rgb: [u8; 3]| [vec![17, 0], rgb.to_vec()].concat();
    let bg = |u: f64| [(240. * (1. - u)) as u8, 16, (240. * u) as u8];
    let fg = |u: f64| [(200. * u) as u8; 3];
    let green = [0, 255, 0];
    let yellow = [255, 255, 0];
    let red = [255, 0, 0];
    let doc = |fields: Vec<Bytes>| {
        upload(&[
            node(
                1,
                4,
                block(&[vec![px(1, 84.), px(2, 30.), vec![40, 1]], fields].concat()),
                &[2],
            ),
            node(2, 5, text("Ink"), &[]),
        ])
    };
    let animated = doc(vec![
        color(green),
        state(46, &[color(green)]),
        state(59, &[ink(yellow)]),
        state(60, &[color(red)]),
        keyframes(
            &[
                block(&[color(bg(0.)), ink(fg(0.))]),
                block(&[color(bg(1.)), ink(fg(1.))]),
            ],
            100.,
            "linear",
            &[0],
        ),
    ]);
    let mut t = Tree::for_session(0);
    Publisher::new(0)
        .apply(&animated, 1.)
        .unwrap()
        .install_at(&mut t, at);
    present_initial(&mut t, at, 84., 30., 1.);
    let first = frame(&mut t, at, 84., 30.);
    let id = first.hits.target_at(first.viewport, 5., 5.).unwrap().0;
    let styles = styles::Inbox::default();
    for (ms, mask) in [
        (25, 0),
        (25, 1),
        (50, 1),
        (50, 3),
        (50, 7),
        (75, 7),
        (75, 3),
        (75, 2),
        (75, 0),
        (100, 0),
    ] {
        let u = ms as f64 / 100.;
        let mut sel = styles::Selection::default();
        if mask & 1 != 0 {
            sel.over.push(id);
        }
        if mask & 2 != 0 {
            sel.focus = Some(id);
        }
        if mask & 4 != 0 {
            sel.down = Some(id);
        }
        styles.post(&sel);
        styles.collect(&mut t, false);
        let time = at + Duration::from_millis(ms);
        let advanced = t.sample_motion(time);
        if ms == 75 && mask == 7 {
            assert!(
                !advanced,
                "covered color channels are not an effective change"
            );
        }
        t.refresh(84., 30., 1.).unwrap();
        let s = t.seal().unwrap();
        let mut d = Tree::default();
        d.upload(&doc(vec![
            color(if mask & 4 != 0 {
                red
            } else if mask & 1 != 0 {
                green
            } else {
                bg(u)
            }),
            ink(if mask & 2 != 0 { yellow } else { fg(u) }),
        ]))
        .unwrap();
        assert!(
            s.rasterize().unwrap() == frame(&mut d, time, 84., 30.).rasterize().unwrap(),
            "at {ms} mask={mask}"
        );
    }
}

#[test]
fn mixed_stop_encodings_keep_all_channels_angles_and_pinned_materials() {
    for headroom in [0, 80] {
        check_mixed_stops(headroom, "black", "white", vec![1, 128, 128, 128, 255]);
        // Clear black to shade 400: interpolate straight RGBA before paint.
        check_mixed_stops(headroom, "transparent", "sky", vec![1, 0, 94, 128, 128]);
    }
}

fn check_mixed_stops(headroom: u16, from: &str, to: &str, middle: Bytes) {
    let at = Instant::now();
    let named = |s: &str| [vec![2, 0, s.len() as u8], s.as_bytes().to_vec()].concat();
    let bg = |stops: [Bytes; 3], angle: f64| {
        [
            vec![12, 0, 3, 0, 0, 0, 3],
            stops.concat(),
            angle.to_be_bytes().to_vec(),
        ]
        .concat()
    };
    let a = bg([named(from), vec![1, 20, 40, 60, 0], named("red")], -90.);
    let b = bg([named(to), vec![1, 40, 80, 120, 200], named("blue")], 450.);
    let mid = bg(
        [middle, vec![1, 30, 60, 90, 100], vec![1, 128, 0, 128, 255]],
        180.,
    );
    let doc = |f| {
        upload(&[node(
            1,
            4,
            block(&[f, px(1, 80.), px(2, 40.), vec![40, 1]]),
            &[],
        )])
    };
    let mut t = Tree::for_session(headroom);
    let mut p = Publisher::new(headroom);
    p.apply(
        &doc(spec(&[a.clone(), b.clone(), a.clone()], 200., &[0])),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    present_initial(&mut t, at, 80., 40., 1.);
    let pins = [(0, &a), (50, &mid), (100, &b), (150, &mid), (200, &a)].map(|(n, f)| {
        let s = frame(&mut t, at + Duration::from_millis(n), 80., 40.);
        let mut d = Tree::default();
        d.upload(&doc(f.clone())).unwrap();
        (s, frame(&mut d, at, 80., 40.).rasterize().unwrap())
    });
    assert!(pins[0].1 != pins[1].1 && pins[2].1 != pins[1].1);
    for (s, want) in pins {
        assert!(s.rasterize().unwrap() == want);
        assert_eq!(s.hits.target_at(s.viewport, 12., 6.).unwrap().1, 1);
    }
    let invalid = bg([named("black"), vec![3, 0, 0, 0, 0], named("red")], 90.);
    assert!(
        p.apply(&set(1, 4, block(&[spec(&[a, invalid], 100., &[0])])), 1.)
            .is_err()
    );
}

#[test]
fn a_solid_lifts_to_every_gradient_stop_without_losing_the_gradient_angle() {
    let at = Instant::now();
    let solid = vec![0, 0, 0, 0];
    let g = |s: &[[u8; 4]]| gradient(s, 90.)[1..].to_vec();
    let end = g(&[[255, 0, 0, 255], [0, 255, 0, 128], [0, 0, 255, 0]]);
    let mid = g(&[[128, 0, 0, 255], [0, 128, 0, 192], [0, 0, 128, 128]]);
    for tag in [12, 15, 17] {
        let field = |rgb: &Bytes| {
            [
                vec![tag],
                if tag == 12 { vec![0] } else { vec![] },
                rgb.clone(),
            ]
            .concat()
        };
        let doc = |f: Bytes| {
            upload(&[
                node(
                    1,
                    4,
                    block(&[
                        px(1, 96.),
                        px(2, 32.),
                        [vec![14, 0], 4f64.to_be_bytes().to_vec()].concat(),
                        f,
                    ]),
                    &[2],
                ),
                node(2, 5, text("Lifted"), &[]),
            ])
        };
        for reverse in [false, true] {
            let (first, last) = if reverse {
                (&end, &solid)
            } else {
                (&solid, &end)
            };
            let motion = spec(&[field(first), field(last), field(first)], 200., &[0]);
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            p.apply(&doc(motion.clone()), 1.)
                .unwrap()
                .install_at(&mut t, at);
            present_initial(&mut t, at, 96., 32., 1.);
            let mut still = Tree::default();
            still.upload(&doc(motion)).unwrap();
            let still = frame(&mut still, at, 96., 32.).rasterize().unwrap();
            let pins = [
                (0, first),
                (50, &mid),
                (100, last),
                (150, &mid),
                (200, first),
            ]
            .map(|(n, f)| {
                let s = frame(&mut t, at + Duration::from_millis(n), 96., 32.);
                let mut plain = Tree::default();
                plain.upload(&doc(field(f))).unwrap();
                (s, frame(&mut plain, at, 96., 32.).rasterize().unwrap())
            });
            assert!(still == pins[0].1 && pins[2].1 != still);
            for (s, expected) in pins {
                assert!(
                    s.rasterize().unwrap() == expected,
                    "tag {tag} reverse {reverse}"
                );
            }
            assert!(
                p.apply(
                    &doc(spec(
                        &[field(&end), field(&solid), field(&g(&[[0; 4]; 2]))],
                        200.,
                        &[0]
                    )),
                    1.
                )
                .is_err()
            );
        }
    }
}

#[test]
fn each_shadow_lifts_its_own_stops_and_keeps_its_inset_until_the_endpoint() {
    let at = Instant::now();
    let solid = vec![0, 0, 0, 0];
    let g = |s: &[[u8; 4]]| gradient(s, 90.)[1..].to_vec();
    let end = g(&[[255, 0, 0, 255], [0, 255, 0, 128], [0, 0, 255, 0]]);
    let mid = g(&[[128, 0, 0, 255], [0, 128, 0, 192], [0, 0, 128, 128]]);
    let shadows = |x: f64, a: &Bytes, b: &Bytes, inset: u8| {
        [
            vec![52, 2],
            [x, 4., 4., 2.]
                .into_iter()
                .flat_map(f64::to_be_bytes)
                .collect(),
            a.clone(),
            vec![0],
            [-x, 1., 2., 3.]
                .into_iter()
                .flat_map(f64::to_be_bytes)
                .collect(),
            b.clone(),
            vec![inset],
        ]
        .concat()
    };
    let first = shadows(5., &solid, &end, 1);
    let last = shadows(11., &end, &solid, 0);
    let middle = shadows(8., &mid, &mid, 1);
    let doc = |f: Bytes| {
        upload(&[node(
            1,
            4,
            block(&[px(1, 96.), px(2, 32.), f, color([80, 90, 100])]),
            &[],
        )])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&doc(spec(&[first.clone(), last.clone()], 100., &[0])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    present_initial(&mut t, at, 116., 48., 1.);
    let pins = [(0, &first), (50, &middle), (100, &last)].map(|(n, f)| {
        let s = frame(&mut t, at + Duration::from_millis(n), 116., 48.);
        let mut plain = Tree::default();
        plain.upload(&doc(f.clone())).unwrap();
        (s, frame(&mut plain, at, 116., 48.).rasterize().unwrap())
    });
    assert!(pins[0].1 != pins[1].1 && pins[2].1 != pins[1].1);
    for (s, want) in pins {
        assert!(s.rasterize().unwrap() == want);
    }
    let bad = shadows(8., &g(&[[0; 4]; 2]), &solid, 0);
    let invalid = spec(&[first, last, bad], 100., &[0]);
    assert_eq!(
        p.apply(&set(1, 4, block(&[invalid])), 1.).err().as_deref(),
        Some("inconsistent shadow gradient stops")
    );
}

#[test]
fn the_last_mixed_shadow_slot_is_sampled_and_validated_like_the_first() {
    use super::super::boundaries::shadow;
    let at = Instant::now();
    let black = vec![2, 0, 5, b'b', b'l', b'a', b'c', b'k'];
    let ramp = |v| gradient(&[[v, 0, 0, 255], [0, 0, v, 255]], 90.)[1..].to_vec();
    for (count, paired) in [(9, false), (9, true), (255, false), (255, true)] {
        let fields = |ink: &[u8], w: f64| {
            let stack = [52, count]
                .into_iter()
                .chain((1..count).flat_map(|_| shadow([0.; 4], &[1, 0, 0, 0, 0], false)))
                .chain(shadow([6., 2., 0., 1.], ink, false))
                .collect::<Vec<_>>();
            let border = [vec![14, 0], w.to_be_bytes().to_vec()].concat();
            if paired {
                vec![stack, border]
            } else {
                vec![stack]
            }
        };
        let first = fields(&black, 0.);
        let mid = fields(&ramp(64), 1.);
        let last = fields(&ramp(128), 2.);
        let attrs = |keys: &[Bytes]| {
            block(
                &[
                    vec![px(1, 24.), px(2, 16.), color([0, 255, 0]), vec![40, 1]],
                    keys.to_vec(),
                ]
                .concat(),
            )
        };
        let doc = |keys: &[Bytes]| upload(&[node(1, 4, attrs(keys), &[])]);
        let run = |end: &[Bytes]| {
            keyframes(
                &[block(&first), block(&last), block(end)],
                200.,
                "linear",
                &[0],
            )
        };
        let tree = doc(&[run(&first)]);
        for headroom in [0, 80] {
            let mut p = Publisher::new(headroom);
            let mut t = Tree::for_session(headroom);
            p.apply(&tree, 1.).unwrap().install_at(&mut t, at);
            present_initial(&mut t, at, 36., 24., 1.);
            let mut d = Tree::with_headroom(headroom);
            d.upload(&tree).unwrap();
            let start = frame(&mut d, at, 36., 24.).rasterize().unwrap();
            let pins = [
                (0, &first),
                (50, &mid),
                (100, &last),
                (150, &mid),
                (200, &first),
            ]
            .map(|(ms, f)| {
                let scene = frame(&mut t, at + Duration::from_millis(ms), 36., 24.);
                let mut plain = Tree::default();
                plain.upload(&doc(f)).unwrap();
                (scene, frame(&mut plain, at, 36., 24.).rasterize().unwrap())
            });
            assert!(start == pins[0].1 && start != pins[1].1 && pins[1].1 != pins[2].1);
            let bad = run(&fields(&gradient(&[[0; 4]; 3], 90.)[1..], 0.));
            let failed = p
                .apply(&set(1, 4, attrs(std::slice::from_ref(&bad))), 1.)
                .err();
            assert_eq!(
                failed.as_deref(),
                Some("inconsistent shadow gradient stops")
            );
            assert!(Tree::default().upload(&doc(&[bad])).is_err());
            for (scene, want) in pins {
                assert!(scene.rasterize().unwrap() == want);
                assert!(scene.hits.target_at(scene.viewport, 26., 8.).is_none());
            }
        }
    }
}

#[test]
fn regular_shadow_credit_preserves_rgb_and_covers_lifted_slots_across_rows() {
    use super::super::boundaries::shadow;
    let stops = gradient(&[[32, 40, 60, 255]; 256], 90.);
    let row = |parity: Option<usize>| {
        [52, 255]
            .into_iter()
            .chain((0..255).flat_map(|i| {
                let ink = if parity == Some(i % 2) {
                    &stops[1..]
                } else {
                    &[0, 0, 0, 0]
                };
                shadow([0.; 4], ink, false)
            }))
            .collect::<Vec<_>>()
    };
    let credit = |a, b| {
        let mut t = Tree::for_session(0);
        let wire = upload(&[node(
            1,
            4,
            block(&[spec(&[row(a), row(b)], 100., &[0])]),
            &[],
        )]);
        Publisher::new(0).apply(&wire, 1.).unwrap().install(&mut t);
        t.elements
            .attrs
            .authored(t.elements.ids[&1])
            .material_bytes()
    };
    assert_eq!(credit(None, None), 1 + 255 * (33 + 4));
    assert_eq!(credit(Some(0), Some(1)), 1 + 255 * (33 + 13 + 5 * 256));
}

#[test]
fn a_constant_file_backdrop_uses_ordinary_artwork_while_alpha_changes() {
    use super::super::images::{GRID, WIDE, load, loader, path};
    let at = Instant::now();
    let image = |name, fit| [vec![12, 2], path(name)[1..].to_vec(), vec![fit]].concat();
    let img = image(GRID, 2);
    let policy = |first: Bytes, last: Bytes| {
        keyframes(
            &[
                block(&[first, number(35, 0.2)]),
                block(&[number(35, 1.), last]),
            ],
            100.,
            "linear",
            &[0],
        )
    };
    let doc = |attrs: Bytes| upload(&[node(1, 4, attrs, &[])]);
    let attrs = |fields: &[Bytes]| {
        block(&[vec![px(1, 80.), px(2, 32.), vec![40, 1]], fields.to_vec()].concat())
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let mut l = loader();
    let anim = policy(img.clone(), img.clone());
    p.apply(&doc(attrs(&[anim.clone(), color([25, 80, 40])])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    load(&mut t, &mut l);
    present_initial(&mut t, at, 80., 32., 1.);
    let pins = [(0, 0.2), (50, 0.6), (100, 1.)].map(|(ms, a)| {
        let s = frame(&mut t, at + Duration::from_millis(ms), 80., 32.);
        let mut plain = Tree::default();
        plain
            .upload(&doc(attrs(&[img.clone(), number(35, a)])))
            .unwrap();
        load(&mut plain, &mut l);
        (s, frame(&mut plain, at, 80., 32.).rasterize().unwrap())
    });
    assert!(pins[0].1 != pins[1].1 && pins[2].1 != pins[1].1);
    let mut still = Tree::default();
    still
        .upload(&doc(attrs(&[color([25, 80, 40]), anim])))
        .unwrap();
    load(&mut still, &mut l);
    assert!(frame(&mut still, at, 80., 32.).rasterize().unwrap() == pins[0].1);
    for wrong in [image(WIDE, 2), image(GRID, 0), color([1, 2, 3])] {
        let bad = set(1, 4, attrs(&[policy(img.clone(), wrong)]));
        assert!(p.apply(&bad, 1.).is_err() && still.patch(&bad).is_err());
    }
    p.apply(&set(1, 4, attrs(&[color([25, 80, 40])])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    assert!(!t.motion_active());
    let removed = frame(&mut t, at, 80., 32.).rasterize().unwrap();
    p.apply(
        &set(1, 4, attrs(&[spec(&[img.clone(), img], 100., &[1])])),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    load(&mut t, &mut l);
    assert!(!t.motion_active(), "identical artwork alone needs no pulse");
    assert!(frame(&mut t, at, 80., 32.).rasterize().unwrap() == pins[2].1);
    for (s, want) in pins {
        assert!(s.rasterize().unwrap() == want && want != removed);
        assert_eq!(s.hits.target_at(s.viewport, 12., 6.).unwrap().1, 1);
    }
}

#[test]
fn a_constant_file_with_or_without_regular_ink_keeps_the_installed_change_clock() {
    use super::super::images::{GRID, load, loader, path};
    let art = |fit| [vec![12, 2], path(GRID)[1..].to_vec(), vec![fit]].concat();
    let at = Instant::now();
    let mut l = loader();
    for (kind, field, headroom) in [(4, "width", 0), (1, "move_x", 80)] {
        let attrs = |dx: f64, fields: &[Bytes]| {
            let (w, x) = if kind == 4 { (40. + dx, 0.) } else { (40., dx) };
            block(
                &[
                    &[px(1, w), px(2, 24.), number(31, x), vec![40, 1]][..],
                    fields,
                ]
                .concat(),
            )
        };
        let doc = |a| {
            upload(&[
                node(1, 1, block(&[px(1, 96.), px(2, 32.)]), &[2]),
                node(2, kind, a, &[]),
            ])
        };
        for fade in [true, false] {
            let policy = |fit| {
                let rows = if fade {
                    [
                        block(&[art(2), number(35, 1.)]),
                        block(&[number(35, 0.5), art(fit)]),
                    ]
                } else {
                    [block(&[art(2)]), block(&[art(fit)])]
                };
                vec![
                    keyframes(&rows, 100., "linear", if fade { &[0] } else { &[1] }),
                    sidebar::policy(field, 100., "linear"),
                ]
            };
            let mut p = Publisher::new(headroom);
            let mut t = Tree::for_session(headroom);
            p.apply(&doc(attrs(0., &policy(2))), 1.)
                .unwrap()
                .install_at(&mut t, at);
            load(&mut t, &mut l);
            frame(&mut t, at, 96., 32.).size_frame.observe(at);
            t.motion_endpoints().observe(at);
            assert_eq!(t.motion_active(), fade, "unchanging artwork needs no pulse");
            // Retarget a quarter of the way through regular ink, not at key zero.
            let start = at + Duration::from_millis(25);
            let goal = attrs(32., &policy(2));
            p.apply(&set(2, kind, goal.clone()), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let mut ordinary = |a| {
                let mut d = Tree::default();
                d.upload(&doc(a)).unwrap();
                load(&mut d, &mut l);
                frame(&mut d, at, 96., 32.).rasterize().unwrap()
            };
            assert!(ordinary(goal) == ordinary(attrs(32., &[art(2)])));
            let pins = [0, 25, 50, 75, 100].map(|ms| {
                let time = start + Duration::from_millis(ms);
                let s = frame(&mut t, time, 96., 32.);
                s.size_frame.observe(time);
                t.motion_endpoints().observe(time);
                let dx = 32. * ms as f64 / 100.;
                let alpha = if fade {
                    1. - 0.5 * (25 + ms).min(100) as f64 / 100.
                } else {
                    1.
                };
                let plain = ordinary(attrs(dx, &[art(2), number(35, alpha)]));
                (s, plain, dx as f32)
            });
            assert!(!t.motion_active());
            let bad = attrs(32., &policy(0));
            assert!(p.apply(&set(2, kind, bad.clone()), 1.).is_err());
            assert!(Tree::default().upload(&doc(bad)).is_err());
            for (s, plain, dx) in pins {
                assert!(s.rasterize().unwrap() == plain, "{field} {fade} {dx}");
                let (_, id, x, y) = s.hits.target_at(s.viewport, dx + 4., 3.).unwrap();
                assert_eq!(
                    (id, x, y),
                    (2, if kind == 4 { f64::from(dx) + 4. } else { 4. }, 3.)
                );
            }
        }
    }
}

#[test]
fn a_file_table_turns_with_its_host_and_freezes_at_the_installed_resize_cut() {
    use super::super::images::{GRID, load, loader, path};
    let art = [vec![12, 2], path(GRID)[1..].to_vec(), vec![2]].concat();
    let fields = |u: f64| {
        vec![
            art.clone(),
            number(31, 16. * u),
            number(32, 8. * u),
            number(33, 180. * u),
            number(34, 1. - 0.5 * u),
            number(35, 1. - 0.5 * u),
        ]
    };
    let motion = keyframes(
        &[block(&fields(0.)), block(&fields(1.))],
        100.,
        "linear",
        &[0],
    );
    let mut resize = keyframes(
        &[block(&[px(1, 40.)]), block(&[px(1, 20.)])],
        100.,
        "linear",
        &[0],
    );
    resize[0] = 67;
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let mut l = loader();
    for (kind, headroom) in [(4, 0), (1, 80)] {
        let doc = |w, attrs: Vec<Bytes>| {
            upload(&[
                node(1, 1, block(&[px(1, 100.), px(2, 56.)]), &[2, 3]),
                node(
                    2,
                    kind,
                    block(&[vec![px(1, w), px(2, 24.), vec![40, 1]], attrs].concat()),
                    &[],
                ),
                node(
                    3,
                    4,
                    block(&[vec![1, 0], px(2, 8.), color([0, 255, 0]), vec![40, 1]]),
                    &[],
                ),
            ])
        };
        let mut p = Publisher::new(headroom);
        let mut t = Tree::for_session(headroom);
        let wire = doc(40., vec![motion.clone(), resize.clone()]);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        load(&mut t, &mut l);
        let mut ordinary = |wire: &[u8]| {
            let mut d = Tree::default();
            d.upload(wire).unwrap();
            load(&mut d, &mut l);
            frame(&mut d, at, 100., 56.)
        };
        let first = frame(&mut t, at, 100., 56.);
        assert!(first.rasterize().unwrap() == ordinary(&wire).rasterize().unwrap());
        t.motion_endpoints().observe(at);
        let live = frame(&mut t, ms(50), 100., 56.);
        let front = live.rasterize().unwrap();
        let expected = ordinary(&doc(40., fields(0.5)));
        assert!(front == expected.rasterize().unwrap());
        let (id, _, x, y) = live.hits.target_at(live.viewport, 28., 16.).unwrap();
        let (_, owner, a, b) = expected
            .hits
            .target_at(expected.viewport, 28., 16.)
            .unwrap();
        assert_eq!((owner, x, y), (2, a, b));
        assert!(frame(&mut t, ms(100), 100., 56.).rasterize().unwrap() != front);
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, live.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(110));
        for (now, w) in [(110, 40.), (160, 30.), (210, 20.)] {
            let s = frame(&mut t, ms(now), 100., 56.);
            let plain = ordinary(&doc(w, fields(0.5)));
            assert!(
                s.rasterize().unwrap() == plain.rasterize().unwrap(),
                "{kind} at {now}"
            );
            assert!(!s.hits.has_target(id));
            assert_eq!(
                s.hits.target_at(s.viewport, w as f32 + 2., 3.).unwrap().1,
                3
            );
            t.motion_endpoints().observe(ms(now));
        }
        assert!(live.rasterize().unwrap() == front);
    }
}

#[test]
fn detached_type_sizes_validate_unseen_rows_and_only_regular_tables_admit_a_live_clock() {
    use super::super::attribute_table::{record, table};
    let seal = |t: &mut Tree| {
        t.refresh(160., 64., 2.).unwrap();
        t.seal().unwrap()
    };
    let policy = |tag, last| {
        let mut b = spec(&[number(16, 24.), number(16, last)], 100., &[0]);
        b[0] = tag;
        b
    };
    for tag in [65, 66] {
        let fields = |last| block(&[policy(tag, last), px(1, 80.), px(2, 32.), number(16, 12.)]);
        let doc = |attrs: Bytes| {
            table(
                0,
                1,
                &[(4, attrs), (5, text("Type"))],
                &[record(1, 0, 4, &[2]), record(2, 1, 5, &[])],
            )
        };
        let mut t = Tree::default();
        t.upload_scaled(&doc(fields(36.)), 2.).unwrap();
        let shown = seal(&mut t);
        let want = shown.rasterize().unwrap();
        let mut plain = Tree::default();
        plain
            .upload_scaled(
                &doc(block(&[
                    px(1, 80.),
                    px(2, 32.),
                    number(16, if tag == 65 { 24. } else { 12. }),
                ])),
                2.,
            )
            .unwrap();
        assert!(seal(&mut plain).rasterize().unwrap() == want);
        assert_eq!(
            Publisher::new(0).apply(&doc(fields(36.)), 2.).is_ok(),
            tag == 65
        );
        let saved = t.encode();
        for bad in [-1., f64::NAN, f64::MAX] {
            assert!(t.patch(&set(1, 4, fields(bad))).is_err());
            assert!(t.encode() == saved && shown.rasterize().unwrap() == want);
        }
    }
}

#[test]
fn a_shadow_and_size_clock_funds_sampled_strikes_but_does_not_authorize_an_entrance() {
    let fields = |step: f64| {
        [
            number(16, 10. + step * 4.),
            shadow(step, 3., [0, 0, 0, 128]),
            number(35, 1. - 0.125 * step),
        ]
    };
    let mut run = keyframes(
        &[block(&fields(0.)), block(&fields(4.))],
        400.,
        "linear",
        &[0],
    );
    let doc = |attrs: &[Bytes]| {
        upload(&[
            node(1, 4, block(&[&[px(1, 72.)][..], attrs].concat()), &[2]),
            node(2, 7, block(&[vec![1, 0]]), &[3]),
            node(3, 5, text("one two three"), &[]),
        ])
    };
    let at = Instant::now();
    for headroom in [0, 80] {
        let mut t = Tree::for_session(headroom);
        Publisher::new(headroom)
            .apply(&doc(std::slice::from_ref(&run)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, 100., 140., 1.);
        assert!(
            t.elements.attrs[t.elements.ids[&1]]
                .motion_effect
                .samples_font_size()
        );
        for step in 0..=4 {
            let plain = doc(&fields(step as f64));
            disjoint::ordinary_pose(
                &mut t,
                at + Duration::from_millis(100 * step),
                plain,
                [100., 140.],
            );
        }
    }
    run[0] = 66;
    let entrance = doc(&[run]);
    assert!(Publisher::new(0).apply(&entrance, 1.).is_err());
    assert!(Tree::default().upload(&entrance).is_err());
}

#[test]
fn unequal_solid_rows_keep_their_ink_and_translation_at_each_segment() {
    let at = Instant::now();
    let a = vec![12, 0, 2, 0, 3, b'r', b'e', b'd'];
    let b = vec![12, 0, 0, 0, 0, 255];
    let c = vec![12, 0, 1, 0, 255, 0, 127];
    let rows = [
        block(&[a.clone(), number(31, 0.)]),
        block(&[number(31, 8.), b.clone()]),
        block(&[c.clone(), number(31, 16.)]),
    ];
    let doc = |fields: &[Bytes]| {
        upload(&[node(
            1,
            4,
            block(&[vec![px(1, 20.), px(2, 8.), vec![40, 1]], fields.to_vec()].concat()),
            &[],
        )])
    };
    for headroom in [0, 80] {
        for count in [32, 33, 40, 65] {
            let mut keys = rows
                .iter()
                .cycle()
                .take(count - 2)
                .chain(&rows[..2])
                .cloned()
                .collect::<Vec<_>>();
            let mut p = Publisher::new(headroom);
            let mut t = Tree::for_session(headroom);
            let duration = 20 * (count - 1) as u64;
            let run = |keys: &[Bytes]| keyframes(keys, duration as f64, "linear", &[0]);
            let edit = |keys: &[Bytes]| {
                set(
                    1,
                    4,
                    block(&[px(1, 20.), px(2, 8.), vec![40, 1], run(keys)]),
                )
            };
            let tree = doc(&[run(&keys)]);
            p.apply(&tree, 1.).unwrap().install_at(&mut t, at);
            present_initial(&mut t, at, 40., 8., 1.);
            let mut detached = Tree::with_headroom(headroom);
            detached.upload(&tree).unwrap();
            let first = frame(&mut detached, at, 40., 8.).rasterize().unwrap();
            let pin = frame(&mut t, at, 40., 8.);
            // Reordering a late key must not restart the clock or lose the
            // adjacent row offsets. Use integral half-segments below.
            keys[count - 1] = block(&[b.clone(), number(31, 8.)]);
            p.apply(&edit(&keys), 1.)
                .unwrap()
                .install_at(&mut t, at + Duration::from_millis(400));
            let delta = Duration::from_millis(duration - 10);
            let late = frame(&mut t, at + delta, 40., 8.);
            let mut plain = Tree::default();
            plain
                .upload(&doc(&[number(31, 4.), color([128, 0, 128])]))
                .unwrap();
            assert!(
                late.rasterize().unwrap() == frame(&mut plain, at, 40., 8.).rasterize().unwrap(),
                "{count} keys"
            );
            assert_eq!(late.hits.target_at(late.viewport, 7., 4.).unwrap().2, 3.);
            assert!(pin.rasterize().unwrap() == first);
            keys[count - 1] = block(&[vec![12, 0, 2, 0, 3, b'b', b'a', b'd'], number(31, 8.)]);
            assert!(p.apply(&edit(&keys), 1.).is_err());
            assert!(Tree::default().upload(&doc(&[run(&keys)])).is_err());
        }
    }
    for tag in [65, 66] {
        let mut run = keyframes(&rows, 100., "linear", &[0]);
        run[0] = tag;
        let base = color([40, 40, 40]);
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(&doc(&[base.clone(), run.clone()]), 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, 40., 8., 1.);
        let pins = [
            (0, 0., &a),
            (25, 4., &color([128, 0, 128])),
            (50, 8., &b),
            (75, 12., &vec![12, 0, 1, 0, 128, 128, 191]),
            (
                100,
                if tag == 66 { 0. } else { 16. },
                if tag == 66 { &base } else { &c },
            ),
        ]
        .map(|(n, x, f)| {
            let s = frame(&mut t, at + Duration::from_millis(n), 40., 8.);
            let mut d = Tree::default();
            d.upload(&doc(&[f.clone(), number(31, x)])).unwrap();
            (s, frame(&mut d, at, 40., 8.), x as f32)
        });
        let mut d = Tree::default();
        d.upload(&doc(&[run, base])).unwrap();
        let still = frame(&mut d, at, 40., 8.).rasterize().unwrap();
        assert!(still == pins[if tag == 66 { 4 } else { 0 }].1.rasterize().unwrap());
        for (s, plain, x) in pins {
            assert!(s.rasterize().unwrap() == plain.rasterize().unwrap());
            assert_eq!(s.hits.target_at(s.viewport, x + 3., 4.).unwrap().2, 3.);
        }
    }
}

#[test]
fn a_compound_material_and_box_pose_matches_ordinary_rows_and_independent_focus_ink() {
    use interaction::styles::{Inbox, Selection};
    let at = Instant::now();
    let scale = 1.5;
    let rgba = |v| [v, 0, 0, 255];
    let bg = |stops: [[u8; 4]; 2], deg| [&[12, 0][..], &gradient(&stops, deg)[1..]].concat();
    let quad = |tag, u: f64| [&[tag, 0][..], &u.to_be_bytes()].concat();
    let fields = |u: f64| {
        vec![
            bg([rgba((200. * u) as u8), rgba((80. * u) as u8)], 90.),
            shadow(6. * u, 2. * u, [127, 0, 200, 255]),
            quad(14, 2. + 4. * u),
            quad(13, 2. + 4. * u),
            quad(3, 3. + 4. * u),
            number(4, 4. * u),
        ]
    };
    let doc = |mut attrs: Vec<Bytes>, focus: bool| {
        attrs.extend([
            px(1, 63.),
            px(2, 30.),
            vec![40, 1],
            if focus {
                vec![15, 0, 0, 255, 0]
            } else {
                vec![15, 0, 0, 0, 255]
            },
        ]);
        upload(&[
            node(1, 1, block(&attrs), &[2, 3]),
            node(
                2,
                4,
                block(&[px(1, 8.), px(2, 8.), color([255, 255, 255]), vec![40, 1]]),
                &[],
            ),
            node(
                3,
                4,
                block(&[px(1, 6.), px(2, 6.), color([255, 255, 255])]),
                &[],
            ),
        ])
    };
    let mut first = fields(0.);
    first[0] = color([0, 0, 0]);
    let mut last = fields(1.);
    last.reverse();
    let run = keyframes(
        &[block(&first), block(&fields(0.5)), block(&last)],
        800.,
        "linear",
        &[0],
    );
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(
        &doc(
            vec![run.clone(), state(59, &[vec![15, 0, 0, 255, 0]])],
            false,
        ),
        scale,
    )
    .unwrap()
    .install_at(&mut t, at);
    let expected = |attrs, focus| {
        let mut d = Tree::default();
        d.upload_scaled(&doc(attrs, focus), scale).unwrap();
        d.refresh(140., 80., scale).unwrap();
        d.seal().unwrap()
    };
    t.refresh(140., 80., scale).unwrap();
    let pin = t.seal().unwrap();
    let ink = pin.rasterize().unwrap();
    assert!(expected(first, false).rasterize().unwrap() == ink);
    t.motion_endpoints().observe(at);
    let selection = Selection {
        focus: pin
            .hits
            .match_at(pin.viewport, 12., 24., u32::MAX)
            .map(|h| h.key),
        ..Default::default()
    };
    let inbox = Inbox::default();
    assert!(inbox.post(&selection) && inbox.collect(&mut t, false));
    for (ms, u) in [(200, 0.25), (400, 0.5), (800, 1.)] {
        t.sample_motion(at + Duration::from_millis(ms));
        t.refresh(140., 80., scale).unwrap();
        let actual = t.seal().unwrap();
        let plain = expected(fields(u), true);
        assert!(
            actual.rasterize().unwrap() == plain.rasterize().unwrap(),
            "at {ms}"
        );
        for x in 0..95 {
            let pick = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, x as f32 + 0.5, 13.)
                    .map(|(_, i, x, y)| (i, x, y))
            };
            assert_eq!(pick(&actual), pick(&plain));
        }
    }
    assert!(
        p.apply(
            &set(
                1,
                1,
                block(&[run, state(60, &[bg([rgba(10), rgba(40)], 90.)])])
            ),
            scale
        )
        .is_err()
    );
    assert!(pin.rasterize().unwrap() == ink);
}

#[test]
fn material_keys_supply_pixel_sizes_to_ordinary_text_and_sibling_layout() {
    let at = Instant::now();
    let fields = |u: f64| {
        let v = (160. * u) as u8;
        let ramp = |tag| {
            let mut field = gradient(&[[v, 0, 0, 255], [0, 0, v, 255]], 90.);
            field[0] = tag;
            if tag == 12 {
                field.insert(1, 0);
            }
            field
        };
        vec![
            px(1, 32. + 64. * u),
            px(2, 20. + 24. * u),
            if u == 0. { color([0; 3]) } else { ramp(12) },
            ramp(15),
            ramp(17),
            shadow(4. * u, 2., [0, 0, 0, 128]),
        ]
    };
    let attrs = |keys: Vec<Bytes>| {
        block(
            &[
                vec![
                    [vec![14, 0], 2f64.to_be_bytes().to_vec()].concat(),
                    vec![40, 1],
                ],
                keys,
            ]
            .concat(),
        )
    };
    let scene = |keys| {
        upload(&[
            node(1, 1, block(&[px(1, 144.), px(2, 60.)]), &[2, 5]),
            node(2, 4, attrs(keys), &[3]),
            node(3, 7, block(&[vec![1, 0], number(16, 12.)]), &[4]),
            node(4, 5, text("one two three four"), &[]),
            node(
                5,
                4,
                block(&[vec![1, 0], px(2, 12.), color([120, 180, 60]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let spec = |mut end: Vec<Bytes>| {
        end.reverse();
        keyframes(
            &[block(&fields(0.)), block(&fields(0.5)), block(&end)],
            100.,
            "linear",
            &[0],
        )
    };
    let wire = scene(vec![px(1, 32.), px(2, 20.), spec(fields(1.))]);
    for headroom in [0, 80] {
        let mut t = Tree::for_session(headroom);
        let mut p = Publisher::new(headroom);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        present_initial(&mut t, at, 144., 60., 1.);
        let k = t.elements.ids[&2];
        for axis in [0, 1] {
            assert!(t.elements.attrs.motion.sizes_axis(k, axis));
        }
        // A material table that owns width is not an independent paint clock
        // for attaching a change, even if its first key matches the target.
        let attach = attrs(vec![
            px(1, 32.),
            px(2, 20.),
            sidebar::policy("width", 100., "linear"),
            scalar_spec(31, &[0., 4.], 100., "linear", &[0]),
        ]);
        assert!(p.apply(&set(2, 4, attach), 1.).is_err());
        let mut d = Tree::with_headroom(headroom);
        d.upload(&wire).unwrap();
        let first = frame(&mut d, at, 144., 60.).rasterize().unwrap();
        let pins = [0, 25, 50, 75, 100].map(|ms| {
            let s = disjoint::ordinary_pose(
                &mut t,
                at + Duration::from_millis(ms),
                scene(fields(ms as f64 / 100.)),
                [144., 60.],
            );
            assert_eq!(
                s.hits
                    .target_at(s.viewport, 34. + ms as f32 * 0.64, 4.)
                    .unwrap()
                    .1,
                5
            );
            let bytes = s.rasterize().unwrap();
            (s, bytes)
        });
        assert!(pins[0].1 == first && pins[0].1 != pins[4].1);
        let accepted = t.encode();
        for bad in [vec![1, 0], vec![1, 1], px(1, f64::NAN), px(1, f64::MAX)] {
            let mut end = fields(1.);
            end[0] = bad;
            let run = spec(end);
            assert!(p.apply(&set(2, 4, attrs(vec![run.clone()])), 1.).is_err());
            assert!(Tree::default().upload(&scene(vec![run])).is_err());
        }
        assert!(accepted == t.encode());
        for (s, bytes) in pins {
            assert!(s.rasterize().unwrap() == bytes);
        }
    }
}

#[test]
fn regular_materials_and_paint_transforms_share_a_phase_not_a_layout() {
    let at = Instant::now();
    let fields = |u: f64| {
        let ink = |tag| {
            let mut field = gradient(
                &[[(200. * u) as u8, 24, 80, 255], [108, 12, 72, 152]],
                180. * u,
            );
            field[0] = tag;
            if tag == 12 {
                field.insert(1, 0);
            }
            field
        };
        vec![
            ink(12),
            ink(15),
            ink(17),
            shadow(4. * u, 2., [0, 0, 0, 128]),
            number(31, 24. * u),
            number(32, 12. * u),
            number(33, 450. * u),
            number(34, 1. - 0.5 * u),
            number(35, 1. - 0.75 * u),
        ]
    };
    let doc = |attrs: Vec<Bytes>| {
        let base = [
            px(1, 72.),
            px(2, 32.),
            vec![40, 1],
            [vec![14, 0], 4f64.to_be_bytes().to_vec()].concat(),
        ];
        upload(&[
            node(1, 1, block(&[px(1, 140.), px(2, 80.)]), &[2, 4]),
            node(2, 4, block(&[base.to_vec(), attrs].concat()), &[3]),
            node(3, 5, text("Ink"), &[]),
            node(
                4,
                4,
                block(&[px(1, 8.), px(2, 48.), vec![40, 1], color([255, 0, 0])]),
                &[],
            ),
        ])
    };
    let mut last = fields(1.);
    last.reverse();
    let run = keyframes(&[block(&fields(0.)), block(&last)], 1000., "linear", &[0]);
    let wire = doc(vec![run]);
    let ordinary = |wire: &[u8]| {
        let mut d = Tree::default();
        d.upload(wire).unwrap();
        frame(&mut d, at, 140., 80.)
    };
    let detached = ordinary(&wire);
    for headroom in [0, 80] {
        let mut p = Publisher::new(headroom);
        let mut t = Tree::for_session(headroom);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        present_initial(&mut t, at, 140., 80., 1.);
        let pins = [0, 250, 500, 750, 1000].map(|ms| {
            let live = frame(&mut t, at + Duration::from_millis(ms), 140., 80.);
            assert_eq!(t.layers.frames[t.elements.ids[&4]].x, 72.);
            let expected = ordinary(&doc(fields(ms as f64 / 1000.)));
            for x in 0..106 {
                let hit = |s: &paint::Scene| {
                    s.hits
                        .target_at(s.viewport, x as f32 + 0.5, 18.5)
                        .map(|(_, i, x, y)| (i, x, y))
                };
                assert_eq!(hit(&live), hit(&expected), "at {ms}, x={x}");
            }
            (live, expected.rasterize().unwrap())
        });
        assert!(pins[0].1 == detached.rasterize().unwrap());
        for (i, (s, expected)) in pins.into_iter().enumerate() {
            assert!(s.rasterize().unwrap() == expected, "quarter {i}");
        }
    }
}

#[test]
fn a_late_compound_segment_keeps_its_opacity_phase_across_selection_and_failed_edits() {
    use interaction::styles::{Inbox, Selection};
    let at = Instant::now();
    let base = [px(1, 28.), px(2, 20.), vec![40, 1]];
    let attrs = |fields: Vec<Bytes>| block(&[base.to_vec(), fields].concat());
    let doc = |fields| upload(&[node(1, 4, attrs(fields), &[])]);
    let rows = |last: Bytes| {
        let rows = (0..=64u8)
            .map(|i| {
                let c = [2 * i, 32, 48, 255];
                let bg = if i % 2 == 0 {
                    color([2 * i, 32, 48])
                } else {
                    [vec![12, 0], gradient(&[c, c], 0.)[1..].to_vec()].concat()
                };
                block(&[
                    number(31, i as f64),
                    bg,
                    number(35, 1. - i as f64 / 128.),
                    if i == 64 {
                        last.clone()
                    } else {
                        number(34, 1.)
                    },
                ])
            })
            .collect::<Vec<_>>();
        keyframes(&rows, 640., "linear", &[0])
    };
    let wire = doc(vec![
        rows(number(34, 1.)),
        state(46, &[number(35, 0.25)]),
        state(59, &[number(35, 0.75)]),
        state(60, &[number(35, 1.)]),
    ]);
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
    present_initial(&mut t, at, 100., 20., 1.);
    let first = frame(&mut t, at, 100., 20.);
    let id = first.hits.target_at(first.viewport, 4., 4.).unwrap().0;
    let inbox = Inbox::default();
    for (ms, mask, opacity) in [
        (400, 1, 0.25),
        (500, 3, 0.75),
        (620, 7, 1.),
        (620, 0, 1. - 62. / 128.),
        (640, 0, 0.5),
    ] {
        if ms == 500 {
            for field in [number(34, f64::NAN), number(34, f64::MAX)] {
                let invalid = rows(field);
                assert!(Tree::default().upload(&doc(vec![invalid.clone()])).is_err());
                assert!(p.apply(&set(1, 4, attrs(vec![invalid])), 1.).is_err());
            }
        }
        let mut selected = Selection::default();
        if mask & 1 != 0 {
            selected.over.push(id);
        }
        selected.focus = (mask & 2 != 0).then_some(id);
        selected.down = (mask & 4 != 0).then_some(id);
        inbox.post(&selected);
        inbox.collect(&mut t, false);
        let live = frame(&mut t, at + Duration::from_millis(ms), 100., 20.);
        let x = ms as f64 / 10.;
        let mut d = Tree::default();
        d.upload(&doc(vec![
            number(31, x),
            number(35, opacity),
            color([2 * x as u8, 32, 48]),
        ]))
        .unwrap();
        let ordinary = frame(&mut d, at, 100., 20.);
        assert!(
            live.rasterize().unwrap() == ordinary.rasterize().unwrap(),
            "at {ms} mask {mask}"
        );
    }
}

#[test]
fn long_single_material_rows_sample_the_indexed_segment_and_validate_the_last_key() {
    let at = Instant::now();
    for tag in [12, 15, 17] {
        let prefix = if tag == 12 { vec![12, 0] } else { vec![tag] };
        let solid = [prefix.clone(), vec![0, 0, 0, 0]].concat();
        let ramp = |v: u8| {
            [
                prefix.clone(),
                vec![3, 0, 0, 0, 2, 1, v, 0, 0, 255, 1, 0, 0, v, 255],
                90f64.to_be_bytes().to_vec(),
            ]
            .concat()
        };
        let (mid, last) = (ramp(64), ramp(128));
        let attrs = |f| {
            block(&[
                px(1, 48.),
                px(2, 24.),
                vec![40, 1],
                number(16, 16.),
                [vec![14, 0], 3f64.to_be_bytes().to_vec()].concat(),
                f,
            ])
        };
        let doc = |f| upload(&[node(1, 4, attrs(f), &[2]), node(2, 5, text("Ink"), &[])]);
        let keys = |end: Bytes| {
            (0..64)
                .map(|i| {
                    if i == 1 || i == 62 {
                        last.clone()
                    } else {
                        solid.clone()
                    }
                })
                .chain([end])
                .collect::<Vec<_>>()
        };
        let wire = doc(spec(&keys(last.clone()), 640., &[0]));
        for headroom in [0, 80] {
            let mut p = Publisher::new(headroom);
            let mut t = Tree::for_session(headroom);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            present_initial(&mut t, at, 48., 24., 1.);
            let mut detached = Tree::with_headroom(headroom);
            detached.upload(&wire).unwrap();
            let first = frame(&mut detached, at, 48., 24.).rasterize().unwrap();
            let pins = [
                (0, &solid),
                (620, &last),
                (630, &solid),
                (635, &mid),
                (640, &last),
            ]
            .map(|(ms, f)| {
                let scene = frame(&mut t, at + Duration::from_millis(ms), 48., 24.);
                let mut d = Tree::default();
                d.upload(&doc(f.clone())).unwrap();
                (scene, frame(&mut d, at, 48., 24.).rasterize().unwrap())
            });
            assert!(first == pins[0].1 && first != pins[3].1 && pins[3].1 != pins[4].1);
            let accepted = t.encode();
            let mut invalid = last.clone();
            invalid.truncate(invalid.len() - 8);
            invalid.extend(f64::NAN.to_be_bytes());
            let bad = spec(&keys(invalid), 640., &[0]);
            assert!(p.apply(&set(1, 4, attrs(bad.clone())), 1.).is_err());
            assert!(Tree::default().upload(&doc(bad)).is_err());
            assert!(accepted == t.encode());
            for (scene, want) in pins {
                assert!(scene.rasterize().unwrap() == want, "tag {tag}");
                assert_eq!(scene.hits.target_at(scene.viewport, 12., 6.).unwrap().1, 1);
            }
        }
    }
}

#[test]
fn a_variable_material_directory_is_shared_but_larger_blends_still_need_room() {
    let at = Instant::now();
    let attrs = |n| {
        let fields = |i: usize| {
            let bg = if i.is_multiple_of(3) {
                color([i as u8, 0, 0])
            } else {
                [
                    &[12, 0][..],
                    &gradient(&vec![[i as u8, 0, 0, 255]; n], 90.)[1..],
                ]
                .concat()
            };
            block(&[bg, shadow(i as f64 / 32., 1., [0, 0, 0, 255])])
        };
        let rows = (0..65).map(fields).collect::<Vec<_>>();
        block(&[
            px(1, 16.),
            px(2, 8.),
            vec![40, 1],
            keyframes(&rows, 640., "linear", &[0]),
        ])
    };
    use attribute_table::{record, table};
    let full = table(
        0,
        1,
        &[(1, block(&[])), (4, attrs(2))],
        &[
            record(1, 0, 1, &[2, 3]),
            record(2, 1, 4, &[]),
            record(3, 1, 4, &[]),
        ],
    );
    let roomy = storage::Storage::default();
    let cap = {
        let mut p = Publisher::with_storage(0, roomy.clone());
        let _cold = p.apply(&full, 1.).unwrap();
        roomy.workspace.bytes().0
    };
    let mut t = Tree::for_session(0);
    let mut p =
        Publisher::with_storage(0, storage::Storage::with_limits(1 << 20, 2 * cap, 1 << 20));
    p.apply(&full, 1.).unwrap().install_at(&mut t, at);
    assert_eq!(
        t.elements.raw(t.elements.ids[&2]).as_ptr(),
        t.elements.raw(t.elements.ids[&3]).as_ptr()
    );
    present_initial(&mut t, at, 40., 12., 1.);
    t.sample_motion(at + Duration::from_millis(615));
    t.refresh(40., 12., 1.).unwrap();
    let pin = t.seal().unwrap();
    let pixels = pin.rasterize().unwrap();
    let accepted = t.encode();
    assert_eq!(&pixels[(4 * 40 + 4) * 4..][..4], &[62, 0, 0, 255]);
    assert_eq!(
        p.apply(&set(2, 4, attrs(128)), 1.).err().as_deref(),
        Some(storage::LIMIT)
    );
    assert!(t.encode() == accepted);
    assert!(pin.rasterize().unwrap() == pixels);
}

#[test]
fn replacing_an_svg_backdrop_changes_ink_without_restarting_the_owners_width() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for moving in [false, true] {
        let first = if moving { px(1, 100.) } else { vec![1, 0] };
        let run = spec(&[first, vec![1, 0]], 1000., &[0]);
        let complete = |t: &mut Tree| {
            use crate::raster_assets::{Input, Request, digest};
            let (ticket, Request::Open(Input::Logical(name), _)) = t.next_image().unwrap() else {
                panic!("expected a file open")
            };
            // Supply the requested file through the real SVG decoder.
            let fill = name.strip_suffix(".svg").unwrap();
            let xml = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="20"><rect width="80" height="20" fill="{fill}"/></svg>"#
            );
            let data = xml.as_bytes();
            let bytes = Input::Bytes(digest(data), t.input_budget.copy(data).unwrap());
            assert!(
                images::loader()
                    .fulfill(Request::Open(bytes, true), |s| t.complete_image(&ticket, s))
            );
        };
        let art = |file: &str, width, policy: Option<Bytes>| {
            block(
                &[
                    [vec![12, 2], images::path(file)[1..].to_vec(), vec![0]].concat(),
                    width,
                    vec![2, 0],
                    vec![40, 1],
                ]
                .into_iter()
                .chain(policy)
                .collect::<Vec<_>>(),
            )
        };
        let wire = |kind, raw| {
            upload(&[
                node(1, 1, block(&[px(1, 600.), px(2, 60.)]), &[2, 3]),
                node(2, kind, raw, &[]),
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
        // A regular fill width cannot be owned by a bare Image. Use an El
        // that owns BOTH the SVG source and the width, not an animated peer.
        let bare = block(&[images::path("red.svg"), vec![1, 0], vec![2, 0], run.clone()]);
        assert_eq!(
            p.apply(&wire(9, bare), 1.).err().as_deref(),
            Some("unsupported animation keyframe field: expected pixel length")
        );
        let live = |file| art(file, vec![1, 0], Some(run.clone()));
        p.apply(&wire(4, live("red.svg")), 1.)
            .unwrap()
            .install_at(&mut t, start);
        complete(&mut t);
        present_initial(&mut t, start, 600., 60., 1.);
        let check = |t: &mut Tree, ms, ink: [u8; 4]| {
            let s = frame(t, at(ms), 600., 60.);
            let edge = if moving {
                100. + ms.min(1000) as f32 / 5.
            } else {
                300.
            };
            assert_eq!(t.layers.frames[t.elements.ids[&2]].width, edge);
            assert_eq!(t.layers.frames[t.elements.ids[&3]].x, edge);
            let (_, id, x, y) = s.hits.target_at(s.viewport, edge + 1., 30.).unwrap();
            assert_eq!((id, x, y), (3, 1., 30.));
            let (_, id, x, y) = s.hits.target_at(s.viewport, edge / 2., 30.).unwrap();
            assert_eq!((id, x, y), (2, f64::from(edge / 2.), 30.));
            let pixels = s.rasterize().unwrap();
            let scan = &pixels.as_chunks::<4>().0[30 * 600..31 * 600];
            assert_eq!(scan[edge as usize / 2], ink);
            assert!(scan[edge as usize..].iter().all(|p| *p == [0, 0, 255, 255]));
            (s, pixels)
        };
        let red = [255, 0, 0, 255];
        let green = [0, 255, 0, 255];
        let (old, original) = check(&mut t, 250, red);
        t.motion_endpoints().observe(at(250));
        p.apply(&set(2, 4, live("lime.svg")), 1.)
            .unwrap()
            .install_at(&mut t, at(500));
        let (_, pending) = check(&mut t, 500, red);
        complete(&mut t);
        let (changed, replacement) = check(&mut t, 500, green);
        assert!(pending != replacement);
        let mut cold = Tree::default();
        let width = if moving { 200. } else { 300. };
        cold.upload(&wire(4, art("lime.svg", px(1, width), None)))
            .unwrap();
        complete(&mut cold);
        assert!(replacement == frame(&mut cold, start, 600., 60.).rasterize().unwrap());
        t.motion_endpoints().observe(at(500));
        check(&mut t, 750, green);
        assert!(t.motion_active());
        check(&mut t, 1000, green); // lost terminal handoff
        assert!(t.motion_active());
        check(&mut t, 1000, green);
        t.motion_endpoints().observe(at(1000));
        assert!(!t.motion_active());
        check(&mut t, 1200, green);
        assert!(old.rasterize().unwrap() == original);
        assert!(changed.rasterize().unwrap() == replacement);
    }
}
