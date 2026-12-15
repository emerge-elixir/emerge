use super::*;
mod moves;

fn pixel_spec(axis: u8, endpoints: &[f64]) -> Bytes {
    keyframes(
        &endpoints
            .iter()
            .map(|&v| block(&[px(axis, v)]))
            .collect::<Vec<_>>(),
        1000.,
        "linear",
        &[0],
    )
}

// 600x60 row (or transposed column), clickable red owner, invisible 80x20 child,
// blue fill peer. Derive expected colors/targets from the requested size, not layout.
fn strip(axis: u8, field: Bytes) -> Bytes {
    let cross = 3 - axis;
    upload(&[
        node(
            1,
            if axis == 1 { 1 } else { 3 },
            block(&[px(axis, 600.), px(cross, 60.)]),
            &[2, 3],
        ),
        node(
            2,
            4,
            block(&[field, vec![cross, 0], color([255, 0, 0]), vec![40, 1]]),
            &[4],
        ),
        node(
            3,
            4,
            block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
        node(4, 4, block(&[px(axis, 80.), px(cross, 20.)]), &[]),
    ])
}

#[test]
fn pixel_dimensions_charge_the_row_or_column_like_an_ordinary_edit() {
    let start = Instant::now();
    for axis in [1, 2] {
        for scale in [0.5, 1., 2.] {
            for (from, to) in [(40., 40.), (40., 80.), (80., 40.)] {
                let at = |us| start + Duration::from_micros(us);
                let xy = |p, c| if axis == 1 { (p, c) } else { (c, p) };
                let primary = (600. * scale) as usize;
                let cross = (60. * scale) as usize;
                let (w, h) = xy(primary, cross);
                let wire = strip(axis, pixel_spec(axis, &[from, to]));
                let mut t = Tree::for_session(0);
                let mut p = Publisher::new(0);
                p.apply(&wire, scale).unwrap().install_at(&mut t, start);
                let mut pinned = None;
                for us in [0, 250_000, 500_000, 750_000, 1_000_000] {
                    t.sample_motion(at(us));
                    t.refresh(w as f32, h as f32, scale).unwrap();
                    let s = t.seal().unwrap();
                    let logical = from + (to - from) * us as f64 / 1e6;
                    let extent = (logical * f64::from(scale)) as usize;
                    let pixels = s.rasterize().unwrap();
                    let mut fresh = Tree::default();
                    fresh
                        .upload_scaled(&strip(axis, px(axis, logical)), scale)
                        .unwrap();
                    fresh.refresh(w as f32, h as f32, scale).unwrap();
                    assert!(pixels == fresh.seal().unwrap().rasterize().unwrap());
                    for n in 0..primary {
                        let (x, y) = xy(n, cross / 2);
                        let i = (y * w + x) * 4;
                        assert_eq!(
                            &pixels[i..i + 4],
                            if n < extent {
                                &[255, 0, 0, 255]
                            } else {
                                &[0, 0, 255, 255]
                            }
                        );
                    }
                    for (n, id) in [(extent / 2, 2), ((extent + primary) / 2, 3)] {
                        let (x, y) = xy(n, cross / 2);
                        assert_eq!(
                            s.hits.target_at(s.viewport, x as f32, y as f32).unwrap().1,
                            id
                        );
                    }
                    if us == 0 {
                        pinned = Some((s, pixels));
                    }
                    t.motion_endpoints().observe(at(us));
                    assert_eq!(t.motion_active(), us < 1_000_000);
                }
                let (first, pixels) = pinned.unwrap();
                assert!(pixels == first.rasterize().unwrap());
            }
        }
    }
}

#[test]
fn pixel_fields_interleave_with_transform_fields_and_keep_the_clock_on_reorder() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    // The base has no pixel axes. Both animated axes *are* fixed at every
    // sample, so a layout turn can compose with them in the same row.
    let fields = |u| {
        [
            px(1, 20. + 20. * u),
            number(79, 15. + 30. * u),
            number(31, 8. * u),
            px(2, 30. - 20. * u),
        ]
    };
    let animated = |order| {
        let frames = [0., 1.].map(|u| {
            let mut f = fields(u);
            if order == (u == 0.) {
                f.reverse();
            }
            block(&f)
        });
        block(&[
            vec![1, 0],
            vec![2, 1],
            color([255, 0, 0]),
            vec![40, 1],
            keyframes(&frames, 100., "linear", &[0]),
        ])
    };
    let doc = |raw| {
        upload(&[
            node(1, 1, block(&[]), &[2, 3]),
            node(2, 4, raw, &[]),
            node(
                3,
                4,
                block(&[px(1, 12.), px(2, 10.), color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&doc(animated(false)), 2.)
        .unwrap()
        .install_at(&mut t, start);
    present_initial(&mut t, start, 220., 120., 2.);
    for ms in [0, 25, 50, 100] {
        if ms == 50 {
            p.apply(&set(2, 4, animated(true)), 2.)
                .unwrap()
                .install_at(&mut t, at(ms));
        }
        let u = ms as f64 / 100.;
        t.sample_motion(at(ms));
        t.refresh(220., 120., 2.).unwrap();
        let live = t.seal().unwrap();
        let attrs = block(&[&fields(u)[..], &[color([255, 0, 0]), vec![40, 1]]].concat());
        let mut control = Tree::default();
        control.upload_scaled(&doc(attrs), 2.).unwrap();
        control.refresh(220., 120., 2.).unwrap();
        let s = control.seal().unwrap();
        assert!(live.rasterize().unwrap() == s.rasterize().unwrap());
        for x in (0..145).step_by(4) {
            for y in (0..100).step_by(4) {
                let hit = |s: &paint::Scene| {
                    s.hits
                        .target_at(s.viewport, x as f32, y as f32)
                        .map(|(_, id, x, y)| (id, x, y))
                };
                assert_eq!(hit(&live), hit(&s));
            }
        }
    }
    let plain = block(&[vec![1, 0], vec![2, 1], color([255, 0, 0]), vec![40, 1]]);
    p.apply(&set(2, 4, plain.clone()), 2.)
        .unwrap()
        .install(&mut t);
    t.refresh(220., 120., 2.).unwrap();
    let mut cold = Tree::default();
    cold.upload_scaled(&doc(plain), 2.).unwrap();
    cold.refresh(220., 120., 2.).unwrap();
    assert!(t.seal().unwrap().rasterize().unwrap() == cold.seal().unwrap().rasterize().unwrap());
}

#[test]
fn a_growing_child_reflows_a_wrapped_row_and_an_overflowing_axis_keeps_its_installed_range() {
    let doc = |field| {
        upload(&[
            node(1, 3, block(&[px(1, 100.), px(2, 30.), vec![7, 1]]), &[2, 5]),
            node(2, 2, block(&[vec![1, 0], vec![2, 1]]), &[3, 4]),
            node(3, 4, block(&[field, px(2, 16.), color([255, 0, 0])]), &[]),
            node(
                4,
                4,
                block(&[px(1, 50.), px(2, 16.), color([0, 255, 0]), vec![40, 1]]),
                &[],
            ),
            node(
                5,
                4,
                block(&[px(1, 100.), px(2, 10.), color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let start = Instant::now();
    let mut t = Tree::for_session(0);
    Publisher::new(0)
        .apply(&doc(pixel_spec(1, &[30., 70., 30.])), 1.)
        .unwrap()
        .install_at(&mut t, start);
    present_initial(&mut t, start, 100., 30., 1.);
    let mut pins = Vec::new();
    for (ms, width, range) in [
        (0, 30., 0.),
        (250, 50., 0.),
        (500, 70., 12.),
        (750, 50., 0.),
        (1000, 30., 0.),
    ] {
        t.sample_motion(start + Duration::from_millis(ms));
        t.refresh(100., 30., 1.).unwrap();
        let s = t.seal().unwrap();
        let mut cold = Tree::default();
        cold.upload(&doc(px(1, width))).unwrap();
        cold.refresh(100., 30., 1.).unwrap();
        let fresh = cold.seal().unwrap();
        assert!(s.rasterize().unwrap() == fresh.rasterize().unwrap());
        pins.push((s, range));
    }
    for (s, range) in pins {
        assert_eq!(
            s.hits.keyboard_ports().next().map(|p| p.view.range[1]),
            (range > 0.).then_some(range)
        );
        assert_eq!(
            s.hits.target_at(s.viewport, 4., 19.).unwrap().1,
            if range > 0. { 4 } else { 5 }
        );
    }
}

#[test]
fn malformed_or_unfunded_pixel_rows_never_replace_the_accepted_run() {
    let good = pixel_spec(1, &[40., 80.]);
    let start = Instant::now();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&strip(1, good.clone()), 4.)
        .unwrap()
        .install_at(&mut t, start);
    present_initial(&mut t, start, 800., 240., 4.);
    let mut d = Tree::default();
    d.upload_scaled(&strip(1, good), 4.).unwrap();
    d.refresh(800., 240., 4.).unwrap();
    let saved = d.encode();
    let policy =
        |fields: &[Bytes]| keyframes(&[block(&[px(1, 10.)]), block(fields)], 100., "linear", &[0]);
    for attrs in [
        block(&[policy(&[px(1, -1.)])]),
        block(&[policy(&[px(1, f64::NAN)])]),
        block(&[policy(&[px(1, 1e38)])]),
        block(&[policy(&[px(1, 4.), px(1, 5.)])]),
        block(&[policy(&[px(2, 10.)])]),
        block(&[policy(&[px(1, 15.)]), vec![8, 2]]),
        block(&[policy(&[px(1, 8e37)]), px(2, 8e37), number(79, 45.)]),
    ] {
        for wire in [
            set(2, 4, attrs.clone()),
            patch(2, 2, &[node(2, 4, attrs.clone(), &[4])]),
            upload(&[node(1, 4, attrs, &[])]),
        ] {
            assert!(p.apply(&wire, 4.).is_err());
            assert!(d.patch(&wire).is_err());
            assert_eq!(d.encode(), saved);
        }
    }
    t.sample_motion(start + Duration::from_millis(500));
    t.refresh(800., 240., 4.).unwrap();
    assert_eq!(t.layers.frames[t.elements.ids[&2]].width, 240.);
}

#[test]
fn a_larger_display_rechecks_even_the_unsampled_pixel_endpoint() {
    let doc = strip(1, pixel_spec(1, &[40., 1e38]));
    let mut t = Tree::for_session(0);
    Publisher::new(0).apply(&doc, 1.).unwrap().install(&mut t);
    t.refresh(600., 60., 1.).unwrap();
    let old = t.seal().unwrap();
    let hit = |s: &paint::Scene| {
        s.hits
            .target_at(s.viewport, 42., 20.)
            .map(|(_, id, x, y)| (id, x, y))
    };
    assert_eq!(hit(&old), Some((3, 2., 20.)));
    assert!(
        t.refresh(600., 60., 4.)
            .unwrap_err()
            .contains("scaled length")
    );
    assert_eq!(hit(&old), Some((3, 2., 20.)));
    t.refresh(600., 60., 1.).unwrap();
    let next = t.seal().unwrap();
    assert_eq!(hit(&next), hit(&old));
    assert!(next.rasterize().unwrap() == old.rasterize().unwrap());
}

#[test]
fn row_padding_and_gaps_reflow_like_plain_edits_including_border_insets() {
    let fields = |u: f64| {
        let pad = [2. + u, 4. + u, 6. + u, 8. + u];
        vec![
            [3, 1]
                .into_iter()
                .chain(pad.into_iter().flat_map(f64::to_be_bytes))
                .collect(),
            [
                vec![36],
                // Cross zero in opposite directions, including overlap with fill.
                (u - 4.).to_be_bytes().to_vec(),
                (3. - u).to_be_bytes().to_vec(),
            ]
            .concat(),
        ]
    };
    let doc = |mut f: Vec<Bytes>| {
        f.extend([
            px(1, 180.),
            px(2, 40.),
            [vec![14, 0], 2f64.to_be_bytes().to_vec()].concat(),
        ]);
        upload(&[
            node(1, 1, block(&f), &[2, 3]),
            node(
                2,
                4,
                block(&[px(1, 30.), vec![2, 0], color([255, 0, 0]), vec![40, 1]]),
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
    let now = Instant::now();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let mut last = fields(12.);
    last.reverse();
    let wire = doc(vec![keyframes(
        &[block(&fields(0.)), block(&last)],
        120.,
        "linear",
        &[0],
    )]);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, now);
    present_initial(&mut t, now, 180., 40., 1.);
    for ms in [0, 30, 60, 90, 120] {
        t.sample_motion(now + Duration::from_millis(ms));
        t.refresh(180., 40., 1.).unwrap();
        let s = t.seal().unwrap();
        let mut fresh = Tree::default();
        fresh.upload(&doc(fields(ms as f64 / 10.))).unwrap();
        fresh.refresh(180., 40., 1.).unwrap();
        let control = fresh.seal().unwrap();
        assert!(s.rasterize().unwrap() == control.rasterize().unwrap());
        for x in 0..180 {
            let at = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, x as f32, 21.)
                    .map(|(_, id, x, y)| (id, x, y))
            };
            assert_eq!(at(&s), at(&control));
        }
    }
}

#[test]
fn a_directly_animated_port_preserves_pixel_offset_until_the_edge_clamps_it() {
    for axis in [1, 2] {
        for scale in [0.5, 1., 2.] {
            let at = Instant::now();
            let xy = |x, y| if axis == 1 { (x, y) } else { (y, x) };
            let (w, h) = xy((600. * scale) as usize, (60. * scale) as usize);
            let wire = upload(&[
                node(
                    1,
                    if axis == 1 { 1 } else { 3 },
                    block(&[px(axis, 600.), px(3 - axis, 60.)]),
                    &[2, 3],
                ),
                node(
                    2,
                    4,
                    block(&[
                        vec![9 - axis, 1],
                        vec![3 - axis, 0],
                        pixel_spec(axis, &[40., 120.]),
                        color([255, 0, 0]),
                        vec![40, 1],
                    ]),
                    &[4],
                ),
                node(
                    4,
                    4,
                    block(&[
                        px(axis, 80.),
                        px(3 - axis, 20.),
                        color([0, 255, 0]),
                        vec![40, 1],
                    ]),
                    &[],
                ),
                node(
                    3,
                    4,
                    block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                    &[],
                ),
            ]);
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&wire, scale).unwrap().install_at(&mut t, at);
            t.refresh(w as f32, h as f32, scale).unwrap();
            t.seal().unwrap();
            t.motion_endpoints().observe(at);
            let i = usize::from(axis - 1);
            let mut pos = [0.; 2];
            pos[i] = 15. / 40.;
            assert!(crate::tree::tests::scrolling::set_input(
                &mut t, 2, pos, 1, None
            ));
            for ms in [0, 250, 500, 750, 1000] {
                t.sample_motion(at + Duration::from_millis(ms));
                t.refresh(w as f32, h as f32, scale).unwrap();
                let s = t.seal().unwrap();
                let v = t.layers.scroll.view(t.elements.ids[&2]);
                let port = (40. + 80. * ms as f32 / 1000.) * scale;
                let range = (80. * scale - port).max(0.);
                let offset = (15. * scale).min(range);
                assert_eq!(v.range[i], range);
                assert_eq!(v.offset()[i], offset);
                let green = (80. * scale - offset).min(port);
                let pixels = s.rasterize().unwrap();
                for n in 0..(600. * scale) as usize {
                    let (x, y) = xy(n, (5. * scale) as usize);
                    let (id, rgb) = if (n as f32) < green {
                        (4, [0, 255, 0, 255])
                    } else if (n as f32) < port {
                        (2, [255, 0, 0, 255])
                    } else {
                        (3, [0, 0, 255, 255])
                    };
                    let off = (w * y + x) * 4;
                    assert_eq!(&pixels[off..off + 4], rgb);
                    assert_eq!(
                        s.hits
                            .target_at(s.viewport, x as f32 + 0.5, y as f32 + 0.5)
                            .unwrap()
                            .1,
                        id
                    );
                }
            }
        }
    }
}

#[test]
fn layout_scale_reads_same_frame_pixel_width_and_turn_before_sibling_allocation() {
    let at = Instant::now();
    let field = |u: f64, turn: bool| {
        let v = vec![px(1, 20. + 20. * u), number(78, 1. + u)];
        v.into_iter()
            .chain(turn.then(|| number(79, 90. * u)))
            .collect::<Vec<_>>()
    };
    let doc = |f: Vec<Bytes>, child, host| {
        upload(&[
            node(
                1,
                1,
                block(&[px(1, 150.), px(2, 100.), number(78, host)]),
                &[2, 3],
            ),
            node(
                2,
                4,
                block(&[vec![px(2, 10.), color([255, 0, 0]), vec![40, 1]], f].concat()),
                &[4],
            ),
            node(4, child, block(&[]), &[]),
            node(
                3,
                4,
                block(&[vec![1, 0], vec![2, 0], color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    for turn in [false, true] {
        for (display, host) in [(1., 1.), (2., 0.75)] {
            let spec = keyframes(
                &[block(&field(0., turn)), block(&field(1., turn))],
                100.,
                "linear",
                &[0],
            );
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            p.apply(&doc(vec![spec.clone()], 6, host), display)
                .unwrap()
                .install_at(&mut t, at);
            present_initial(&mut t, at, 240., 160., display);
            assert!(p.apply(&doc(vec![spec], 5, host), display).is_err());
            let pins = [0, 25, 50, 75, 100].map(|ms| {
                let mut d = Tree::default();
                d.upload_scaled(&doc(field(ms as f64 / 100., turn), 6, host), display)
                    .unwrap();
                let w = 240.;
                let h = 160.;
                d.refresh(w, h, display).unwrap();
                t.sample_motion(at + Duration::from_millis(ms));
                t.refresh(w, h, display).unwrap();
                assert_eq!(
                    t.layers.frames[t.elements.ids[&3]],
                    d.layers.frames[d.elements.ids[&3]]
                );
                if !turn && ms == 50 {
                    assert_eq!(
                        t.layers.frames[t.elements.ids[&2]].width,
                        45. * display * host as f32
                    );
                }
                let s = t.seal().unwrap();
                let want = d.seal().unwrap();
                for x in (0..240).step_by(2) {
                    for y in (0..80).step_by(3) {
                        let f = |s: &paint::Scene| {
                            s.hits
                                .target_at(s.viewport, x as f32 + 0.5, y as f32 + 0.5)
                                .map(|p| (p.1, p.2, p.3))
                        };
                        assert_eq!(f(&s), f(&want));
                    }
                }
                (s, want.rasterize().unwrap())
            });
            for (s, want) in pins {
                assert!(s.rasterize().unwrap() == want);
            }
        }
    }
}

#[test]
fn an_unshown_scale_endpoint_is_checked_before_admission_or_display_rebase() {
    let at = Instant::now();
    let attrs = block(&[
        px(1, 1e36),
        px(2, 8.),
        scalar_spec(78, &[1., 2.], 100., "linear", &[0]),
    ]);
    let doc = upload(&[node(1, 4, attrs, &[])]);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
    assert!(p.apply(&doc, 200.).is_err());
    assert!(t.refresh(24., 12., 200.).is_err());
    t.refresh(24., 12., 1.).unwrap();
    t.seal().unwrap();
}

#[test]
fn a_wrapped_label_card_reserves_its_sampled_bounds_and_scales_its_displayed_labels() {
    let at = Instant::now();
    let pair = |s, d| block(&[number(78, s), number(79, d)]);
    let track = keyframes(
        &[pair(0.92, -10.), pair(1.18, 10.), pair(0.92, -10.)],
        1600.,
        "linear",
        &[1],
    );
    let doc = |transform: Vec<Bytes>| {
        upload(&[
            node(1, 2, block(&[vec![1, 0], number(4, 24.)]), &[2, 3, 7]),
            node(2, 4, block(&[px(1, 160.), px(2, 64.)]), &[]),
            node(
                3,
                4,
                block(
                    &[
                        vec![px(1, 160.), px(2, 64.), color([240, 32, 64])],
                        transform,
                    ]
                    .concat(),
                ),
                &[4],
            ),
            node(4, 3, block(&[vec![1, 0], vec![6, 1]]), &[5]),
            node(
                5,
                4,
                block(&[
                    px(1, 60.),
                    px(2, 22.),
                    number(16, 14.),
                    color([0, 200, 0]),
                    vec![40, 1],
                ]),
                &[6],
            ),
            node(6, 5, text("Animated"), &[]),
            node(
                7,
                4,
                block(&[px(1, 160.), px(2, 64.), color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    for scale in [1., 2.] {
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(&doc(vec![track.clone()]), scale)
            .unwrap()
            .install_at(&mut t, at);
        let (w, h) = (528. * scale, 250. * scale);
        present_initial(&mut t, at, w, h, scale);
        let first = t.seal().unwrap();
        let ink = first.rasterize().unwrap();
        let mut plain = Tree::default();
        plain
            .upload_scaled(&doc(vec![number(78, 0.92), number(79, -10.)]), scale)
            .unwrap();
        plain.refresh(w, h, scale).unwrap();
        assert!(ink == plain.seal().unwrap().rasterize().unwrap());
        for (ms, factor, angle) in [
            (0, 0.92, -10.),
            (400, 1.05, 0.),
            (800, 1.18, 10.),
            (1600, 0.92, -10.),
        ] {
            t.sample_motion(at + Duration::from_millis(ms));
            t.refresh(w, h, scale).unwrap();
            let s = t.seal().unwrap();
            let rgba = s.rasterize().unwrap();
            let mut reference = Tree::default();
            reference
                .upload_scaled(
                    &doc(vec![number(78, factor as f64), number(79, angle as f64)]),
                    scale,
                )
                .unwrap();
            reference.refresh(w, h, scale).unwrap();
            assert!(
                rgba == reference.seal().unwrap().rasterize().unwrap(),
                "ordinary card at {ms}ms"
            );
            let d = f32::to_radians(angle);
            let ww = factor * scale * (160. * d.cos().abs() + 64. * d.sin().abs());
            let hh = factor * scale * (64. * d.cos().abs() + 160. * d.sin().abs());
            let frame = |id| t.layers.frames[t.elements.ids[&id]];
            let owner = frame(3);
            assert!(
                (owner.width - ww).abs() < 0.001 && (owner.height - hh).abs() < 0.001,
                "{ms} {owner:?}"
            );
            let follower = frame(7);
            let after = 208. * scale + ww;
            if after + 160. * scale > w {
                assert!(follower.y >= hh);
                assert_eq!(follower.x, 0.);
            } else {
                assert!(
                    (follower.x - after).abs() < 0.001,
                    "{ms} {follower:?} vs {after}"
                );
            }
            let px = (follower.x + 4. * scale) as usize;
            let py = (follower.y + 4. * scale) as usize;
            assert_eq!(&rgba[4 * (py * w as usize + px)..][..4], &[0, 0, 255, 255]);
            let dx = (-80. + 3.) * factor * scale;
            let dy = (-11. + 4.) * factor * scale;
            let x = owner.x + ww / 2. + dx * d.cos() - dy * d.sin();
            let y = owner.y + hh / 2. + dx * d.sin() + dy * d.cos();
            let (_, id, lx, ly) = s
                .hits
                .target_at(s.viewport, x, y)
                .expect("transformed button");
            assert_eq!(id, 5);
            assert!(
                (lx - 3.).abs() < 0.001 && (ly - 4.).abs() < 0.001,
                "{ms}: {lx} {ly}"
            );
        }
        assert!(first.rasterize().unwrap() == ink);
    }
}

#[test]
fn fixed_container_transforms_preserve_ordinary_boxes_ink_and_inverse_picks() {
    let at = Instant::now();
    let button = |w| block(&[px(1, w), px(2, 8.), color([0, 200, 0]), vec![40, 1]]);
    let doc = |kind, transform, w| {
        // El is unary; on each linear owner cross the old eight-label limit.
        let children: Vec<_> = std::iter::once(3)
            .chain((5..15).take(if kind == 4 { 0 } else { 10 }))
            .collect();
        let nodes = [
            node(1, 1, block(&[px(1, 160.), px(2, 100.)]), &[2, 4]),
            node(
                2,
                kind,
                block(&[px(1, 40.), px(2, 24.), color([255, 0, 0]), transform]),
                &children,
            ),
            node(3, 4, button(w), &[]),
            node(
                4,
                4,
                block(&[px(1, 16.), px(2, 10.), color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ]
        .into_iter()
        .chain(children[1..].iter().map(|&id| {
            node(
                id,
                4,
                block(&[px(1, 2.), px(2, 2.), color([0, 200, 0]), vec![40, 1]]),
                &[],
            )
        }))
        .collect::<Vec<_>>();
        upload(&nodes)
    };
    for kind in [4, 1, 3, 2, 14] {
        for (tag, first, last) in [(78, 1., 2.), (79, 0., 90.)] {
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            let wire = doc(
                kind,
                scalar_spec(tag, &[first, last], 1000., "linear", &[0]),
                8.,
            );
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            present_initial(&mut t, at, 160., 100., 1.);
            let pinned = t.seal().unwrap();
            let before = pinned.rasterize().unwrap();
            for (ms, scale, w) in [(500, 1., 8.), (1000, 1.5, 12.)] {
                let now = at + Duration::from_millis(ms);
                if ms == 1000 {
                    p.apply(&set(3, 4, button(w)), scale)
                        .unwrap()
                        .install_at(&mut t, now);
                }
                t.sample_motion(now);
                let value = first + (last - first) * ms as f64 / 1000.;
                let mut ordinary = Tree::default();
                ordinary
                    .upload_scaled(&doc(kind, number(tag, value), w), scale)
                    .unwrap();
                for tree in [&mut t, &mut ordinary] {
                    tree.refresh(160. * scale, 100. * scale, scale).unwrap();
                }
                let s = t.seal().unwrap();
                let target = ordinary.seal().unwrap();
                let got = s.rasterize().unwrap();
                let want = target.rasterize().unwrap();
                assert!(
                    got == want,
                    "kind {kind} tag {tag} ms {ms}: first unequal byte {:?}",
                    got.iter().zip(want).position(|(g, w)| *g != w)
                );
                let frame = |tree: &Tree, id| tree.layers.frames[tree.elements.ids[&id]];
                assert_eq!(frame(&t, 4), frame(&ordinary, 4));
                for y in 0..(60. * scale) as usize {
                    for x in 0..(110. * scale) as usize {
                        let pick = |s: &paint::Scene| {
                            s.hits
                                .target_at(s.viewport, x as f32 + 0.5, y as f32 + 0.5)
                                .map(|p| (p.1, p.2, p.3))
                        };
                        match (pick(&s), pick(&target)) {
                            (Some((a, x, y)), Some((b, u, v))) => {
                                assert!(a == b && (x - u).abs() < 0.001 && (y - v).abs() < 0.001)
                            }
                            (a, b) => assert_eq!(a, b),
                        }
                    }
                }
            }
            assert!(pinned.rasterize().unwrap() == before);
        }
    }
}

#[test]
fn a_sparse_edit_revalidates_the_metric_source_inside_a_running_box() {
    let at = Instant::now();
    let doc = |w: Bytes| {
        upload(&[
            node(
                1,
                1,
                block(&[px(1, 200.), px(2, 60.), number(16, 18.)]),
                &[2],
            ),
            node(
                2,
                3,
                block(&[
                    w,
                    px(2, 30.),
                    scalar_spec(78, &[1., 2.], 1000., "linear", &[0]),
                ]),
                &[3],
            ),
            node(3, 4, block(&[number(16, 12.)]), &[4]),
            node(4, 5, text("local"), &[]),
        ])
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&doc(px(1, 60.)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    present_initial(&mut t, at, 200., 60., 1.);
    p.apply(&set(3, 4, block(&[])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    p.apply(
        &set(
            1,
            1,
            block(&[px(1, 200.), px(2, 60.), number(16, 18.), number(49, 2.)]),
        ),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    let now = at + Duration::from_millis(500);
    p.apply(&set(4, 5, text("changed")), 1.)
        .unwrap()
        .install_at(&mut t, now);
    t.sample_motion(now);
    t.refresh(200., 60., 1.).unwrap();
    assert_eq!(t.layers.frames[t.elements.ids[&2]].width, 90.);
    assert_eq!(t.layers.runs[t.elements.ids[&4]].metrics.size, 18.);
    t.seal().unwrap();
}

#[test]
fn a_dropped_terminal_width_cannot_rewind_hover_metrics_or_new_scroll_input() {
    use interaction::styles::{Inbox, Selection};
    let doc = |width, offset, size| {
        upload(&[
            node(
                1,
                1,
                block(&[px(1, 600.), px(2, 60.), vec![8, 1], number(38, offset)]),
                &[2],
            ),
            node(2, 4, block(&[width, px(2, 40.)]), &[3]),
            node(3, 1, block(&[vec![1, 0], px(2, 40.)]), &[4, 5, 6]),
            node(4, 4, nearby::chip(200., 40., [0, 255, 0], true), &[]),
            node(
                5,
                5,
                block(&[
                    number(16, size),
                    state(46, &[number(16, 20.)]),
                    text("Interaction metrics")[2..].to_vec(),
                    vec![40, 1],
                ]),
                &[],
            ),
            node(
                6,
                4,
                block(&[vec![1, 0], px(2, 40.), color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let start = Instant::now();
    let mut t = Tree::for_session(0);
    Publisher::new(0)
        .apply(&doc(pixel_spec(1, &[600., 900.]), 0., 10.), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let seal = |t: &mut Tree| {
        t.refresh(600., 60., 1.).unwrap();
        t.seal().unwrap()
    };
    let port = t.elements.ids[&1];
    let text_key = t.elements.ids[&5];
    present_initial(&mut t, start, 600., 60., 1.);
    assert_eq!(t.layers.scroll.view(port).range, [0.; 2]);
    t.sample_motion(start + Duration::from_millis(500));
    drop(seal(&mut t));
    assert_eq!(t.layers.scroll.view(port).range, [150., 0.]);
    assert!(scrolling::set_input(&mut t, 1, [0.5, 0.], 1, None));
    let mid = seal(&mut t);
    assert_eq!(t.layers.scroll.view(port).offset(), [75., 0.]);
    let end = start + Duration::from_secs(1);
    t.sample_motion(end - Duration::from_micros(1));
    let before = seal(&mut t);
    let saved = before.rasterize().unwrap();
    let prior = t.layers.frames[text_key].width;
    let key = before.hits.target_at(before.viewport, 52., 3.).unwrap().0;
    let inbox = Inbox::default();
    let mut hover = Selection::default();
    hover.over.push(key);
    assert!(inbox.post(&hover));
    assert!(inbox.collect(&mut t, false));
    for (retry, offset) in [(false, 150.), (true, 75.)] {
        if retry {
            assert!(scrolling::set_input(&mut t, 1, [0.25, 0.], 2, None));
        }
        t.sample_motion(end);
        let s = seal(&mut t);
        let receipt = t.motion_endpoints();
        let mut plain = Tree::default();
        plain.upload(&doc(px(1, 900.), offset, 20.)).unwrap();
        let expected = seal(&mut plain);
        assert!(s.rasterize().unwrap() == expected.rasterize().unwrap());
        assert!(t.layers.frames[text_key].width > prior);
        assert_eq!(t.layers.runs[text_key].metrics.size, 20.);
        assert_eq!(t.layers.scroll.view(port).offset(), [offset as f32, 0.]);
        assert_eq!(
            s.hits.target_at(s.viewport, 202. - offset as f32, 3.),
            Some((key, 5, 2., 3.))
        );
        let x = plain.layers.frames[plain.elements.ids[&6]].x - offset as f32 + 2.;
        let (_, id, u, v) = s.hits.target_at(s.viewport, x, 3.).unwrap();
        assert_eq!((id, u, v), (6, 2., 3.));
        if retry {
            receipt.observe(end);
            assert!(!t.motion_active());
        } else {
            drop(receipt);
            assert!(t.motion_active());
        }
        assert!(before.rasterize().unwrap() == saved);
        assert_eq!(
            before.hits.target_at(before.viewport, 52., 3.).unwrap().0,
            key
        );
        assert_eq!(
            mid.hits.target_at(mid.viewport, 127., 3.),
            Some((key, 5, 2., 3.))
        );
    }
}
