use super::*;

#[test]
fn pixel_proposals_seed_progress_once_across_viewport_resizes() {
    for (axis, kind, pixels) in [(1, 1, 60.), (2, 3, 40.)] {
        let i = usize::from(axis - 1);
        let xy = |u, v| if i == 0 { [u, v] } else { [v, u] };
        for (start, key, progress) in [
            (100., pixels, pixels / 100.),
            (250., 0., 0.),
            (250., pixels, 0.),
        ] {
            let mut r = Raster::default();
            let [w, h] = xy(200., 50.);
            r.tree
                .upload(&upload(&[
                    node(
                        1,
                        kind,
                        block(&[
                            vec![axis, 0],
                            px(3 - axis, 100.),
                            vec![9 - axis, 1],
                            number(37 + axis, key),
                        ]),
                        &[2],
                    ),
                    node(2, 4, box_attrs(w.into(), h.into()), &[]),
                ]))
                .unwrap();
            for size in [start, start, 100., 150., 200., 250., 100.] {
                let [w, h] = xy(size, 100.);
                r.draw(w, h, 1.).unwrap();
                let range = (200. - size).max(0.);
                let v = view(&r, 1);
                let offset = progress as f32 * range;
                assert_eq!(v.range[i], range);
                assert_eq!(v.axes[i].pos, progress);
                assert!((v.offset()[i] - offset).abs() < 0.0001);
                let [x, y] = xy(offset.round() + 3., 3.);
                assert_eq!(r.hit_at(3., 3.), Some((2, x.into(), y.into())));
            }
        }
    }
}

#[test]
fn withdrawing_one_live_axis_clears_its_bar_and_offset_not_its_peer() {
    let attrs = |x, y| {
        block(&[
            px(1, 100.),
            px(2, 80.),
            vec![8, x],
            vec![7, y],
            number(38, 12.),
            number(39, 15.),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let mut publish = |wire: Bytes| {
        p.apply(&wire, 1.).unwrap().install(&mut t);
        t.refresh(120., 100., 1.).unwrap();
        t.seal().unwrap()
    };
    let old = publish(upload(&[
        node(1, 4, attrs(1, 1), &[2]),
        node(2, 4, box_attrs(300., 200.), &[]),
    ]));
    let x = publish(set(1, 4, attrs(1, 0)));
    let none = publish(set(1, 4, attrs(0, 0)));
    let disabled = t.layers.scroll.view(t.elements.ids[&1]);
    assert_eq!(disabled.range, [0.; 2]);
    assert_eq!(disabled.offset(), [0.; 2]);
    for (s, range, offset) in [
        (&old, [200., 120.], [12., 15.]),
        (&x, [200., 0.], [12., 0.]),
        (&none, [0., 0.], [0., 0.]),
    ] {
        let (_, id, u, v) = s.hits.target_at(s.viewport, 5., 6.).unwrap();
        assert_eq!(
            (id, u, v),
            (2, 5. + f64::from(offset[0]), 6. + f64::from(offset[1]))
        );
        let mut ports = s.hits.keyboard_ports();
        if range != [0.; 2] {
            let port = ports.next().unwrap();
            assert_eq!(port.view.range, range);
            assert_eq!(port.view.offset(), offset);
            assert_eq!([0, 1].map(|i| port.bar(i).is_some()), range.map(|v| v > 0.));
        } else {
            assert!(s.hits.region_at(s.viewport, 5., 6.).is_none());
        }
        assert!(ports.next().is_none());
    }
}

#[test]
fn an_el_scrolls_the_stacked_child_frame_not_its_overflowing_grandchild() {
    let mut r = Raster::default();
    let port = |pos| block(&[px(1, 100.), px(2, 30.), vec![7, 1], fraction(86, pos)]);
    let bottom = block(&[px(1, 80.), px(2, 20.), vec![6, 2], vec![40, 1]]);
    r.tree
        .upload(&upload(&[
            node(1, 4, port(0.), &[2]),
            node(2, 3, block(&[number(4, 10.)]), &[3, 4]),
            node(3, 4, box_attrs(80., 20.), &[]),
            node(4, 4, bottom, &[5]),
            node(
                5,
                4,
                block(&[px(1, 80.), px(2, 100.), color([255, 0, 0])]),
                &[],
            ),
        ]))
        .unwrap();
    for pos in [0., 1., 0.] {
        r.tree.patch(&set(1, 4, port(pos))).unwrap();
        draw(&mut r);
        assert_eq!(bounds(&r, 2).height, 50.);
        assert_eq!(bounds(&r, 4).y, 30.);
        assert_eq!(bounds(&r, 5).height, 100.);
        assert_eq!(view(&r, 1).range, [0., 20.]);
        assert_eq!(view(&r, 1).offset(), [0., 20. * pos as f32]);
        assert_eq!(
            r.hit_at(2., 15.),
            if pos == 0. {
                Some((3, 2., 15.))
            } else {
                Some((4, 2., 5.))
            }
        );
        assert_eq!(r.hit_at(2., 35.), None);
        check_fresh(&r);
    }
}

#[test]
fn the_content_cap_lends_only_the_remaining_height_to_the_entries_port() {
    let mut r = Raster::default();
    let tile = |id, h| {
        node(
            id,
            4,
            block(&[vec![1, 0], px(2, h), color([id as u8, 0, 0]), vec![40, 1]]),
            &[],
        )
    };
    let mut nodes = vec![
        node(1, 3, block(&[px(1, 200.), vec![2, 0]]), &[2, 3, 7]),
        tile(2, 50.),
        node(3, 3, block(&[vec![1, 0], vec![2, 4, 1, 0]]), &[4, 5, 6]),
        tile(4, 50.),
        node(
            5,
            3,
            block(&[vec![1, 0], vec![2, 0], vec![7, 1], fraction(86, 1.)]),
            &[8, 9, 10, 11, 12, 13],
        ),
        tile(6, 30.),
        tile(7, 20.),
    ];
    nodes.extend((8..=13).map(|id| tile(id, 50.)));
    r.tree.upload(&upload(&nodes)).unwrap();
    for (height, entries) in [
        (300., 150.),
        (449., 299.),
        (450., 300.),
        (500., 300.),
        (300., 150.),
    ] {
        r.draw(200., height, 1.).unwrap();
        assert_eq!(bounds(&r, 3).height, entries + 80.);
        assert_eq!(bounds(&r, 5).height, entries);
        assert_eq!(bounds(&r, 7).y, entries + 130.);
        assert_eq!(view(&r, 5).range, [0., 300. - entries]);
        assert_eq!(view(&r, 5).offset(), [0., 300. - entries]);
        for (id, y, local) in [
            (2, 5., 5.),
            (4, 55., 5.),
            (13, entries + 99., 49.),
            (6, entries + 100., 0.),
            (7, entries + 130., 0.),
        ] {
            assert_eq!(r.hit_at(5., y), Some((id, 5., local)));
            assert_eq!(
                r.pixels().as_chunks::<4>().0[y as usize * 200 + 5],
                [id as u8, 0, 0, 255]
            );
        }
    }
}

#[test]
fn default_thumb_and_track_widen_together_only_on_the_hovered_axis() {
    for (axis, w, h, cw, ch, offset, mid) in [
        (0, 80., 40., 160., 40., 30., 35.),
        (1, 100., 50., 100., 150., 50., 25.),
    ] {
        let mut t = Tree::for_session(0);
        let port = block(&[
            px(1, w),
            px(2, h),
            vec![8 - axis, 1],
            number(38 + axis, offset),
        ]);
        let bytes = upload(&[node(1, 4, port, &[2]), node(2, 4, box_attrs(cw, ch), &[])]);
        Publisher::new(0).apply(&bytes, 1.).unwrap().install(&mut t);
        let i = usize::from(axis);
        let cross = [h, w][i] as f32;
        let point = |u, v| if i == 0 { [u, v] } else { [v, u] };
        for (hover, width) in [(None, 5.), (Some(i), 7.), (Some(1 - i), 5.), (None, 5.)] {
            let k = t.elements.ids[&1];
            let mut input = scroll::Update::default();
            input.hover = Some(hover);
            t.scroll_input(Attachment(k, t.elements.slots[k].attachment), input);
            t.refresh(100., 50., 1.).unwrap();
            let s = t.seal().unwrap();
            let pixels = s.rasterize().unwrap();
            let bar = s.hits.keyboard_ports().next().unwrap().bar(i).unwrap();
            for depth in 0..10 {
                let v = cross - depth as f32 - 0.5;
                let [x, y] = point(mid + 0.5, v);
                let inside = v >= cross - width;
                assert_eq!(bar.thumb_hit([x, y]), inside);
                assert_eq!(
                    pixels.as_chunks::<4>().0[y as usize * 100 + x as usize] != [1, 2, 3, 255],
                    inside
                );
                let [x, y] = point(1., v);
                assert!(!bar.thumb_hit([x, y]));
                assert_eq!(
                    s.hits.region_at(s.viewport, x, y).unwrap().1,
                    inside.then_some(i)
                );
            }
        }
    }
}

#[test]
fn out_of_range_pixel_keys_stop_at_the_ends_of_the_available_thumb_travel() {
    for (height, content) in [(50., 150.), (50., 5000.), (10., 5000.)] {
        for (key, fraction) in [(-123., 0.), (9999., 1.)] {
            let port = block(&[px(1, 100.), px(2, height), vec![7, 1], number(39, key)]);
            let bytes = upload(&[
                node(1, 4, port, &[2]),
                node(2, 4, box_attrs(100., content), &[]),
            ]);
            let mut t = Tree::for_session(0);
            Publisher::new(0).apply(&bytes, 1.).unwrap().install(&mut t);
            t.refresh(100., 50., 1.).unwrap();
            let s = t.seal().unwrap();
            let p = s.hits.keyboard_ports().next().unwrap();
            assert_eq!(p.view.axes[1].pos, fraction);
            let bar = p.bar(1).unwrap();
            let length = height.min(24.) as f32;
            assert_eq!(bar.length, length);
            let start = 26. * fraction as f32;
            if height == 10. {
                assert_eq!(bar.fraction(5., 0.5), None);
                assert!(bar.thumb_hit([98., 0.5]) && bar.thumb_hit([98., 9.5]));
            } else {
                assert_eq!(bar.travel, 26.);
                assert!(bar.thumb_hit([98., start]));
                assert!(!bar.thumb_hit([98., start - 0.01]));
                assert!(bar.thumb_hit([98., start + length - 0.01]));
                assert!(!bar.thumb_hit([98., start + length + 0.01]));
            }
        }
    }
}

#[test]
fn a_rounded_interaction_panel_keeps_its_top_and_right_edges_through_scrolling() {
    use super::super::boundaries::uniform;
    let mut r = Raster::default();
    let panel = block(&[
        px(1, 188.),
        px(2, 128.),
        vec![7, 1],
        color([238, 243, 255]),
        uniform(13, 24.),
    ]);
    r.tree
        .upload(&upload(&[
            node(
                1,
                4,
                block(&[px(1, 220.), px(2, 160.), uniform(3, 16.)]),
                &[2],
            ),
            node(2, 4, panel, &[3]),
            node(3, 4, block(&[px(1, 188.), px(2, 260.)]), &[]),
        ]))
        .unwrap();
    for (serial, pos) in [0., 1., 0.].into_iter().enumerate() {
        if serial != 0 {
            assert!(set_input(&mut r.tree, 2, [0., pos], serial as u64, None));
        }
        let data = r.draw(220., 160., 1.).unwrap().as_chunks::<4>().0;
        assert_eq!(data[16 * 220 + 16], [0; 4]);
        assert_eq!(data[17 * 220 + 58], [238, 243, 255, 255]);
        let edge = data[58 * 220 + 202];
        assert_eq!(edge[3], 255);
        assert!(edge[..3].iter().all(|v| *v > 180), "{edge:?}");
        assert_eq!(edge == [238, 243, 255, 255], pos == 1.);
        assert_eq!(view(&r, 2).offset(), [0., 132. * pos as f32]);
    }
}

#[test]
fn pixel_and_fraction_proposals_have_distinct_units_and_invalid_fractions_are_atomic() {
    let attrs = |x, y| block(&[px(1, 100.), px(2, 100.), vec![7, 1], vec![8, 1], x, y]);
    let bytes = upload(&[
        node(1, 4, attrs(number(38, 12.), number(39, 34.)), &[2]),
        node(2, 4, box_attrs(180., 170.), &[]),
    ]);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let mut d = Tree::default();
    p.apply(&bytes, 1.).unwrap().install(&mut t);
    d.upload(&bytes).unwrap();
    let check = |t: &mut Tree, offset: [f32; 2]| {
        t.refresh(100., 100., 1.).unwrap();
        let v = t.layers.scroll.view(t.elements.ids[&1]);
        assert_eq!(v.range, [80., 70.]);
        assert_eq!(v.offset(), offset);
        let s = t.seal().unwrap();
        let (_, id, x, y) = s.hits.target_at(s.viewport, 5., 6.).unwrap();
        assert_eq!(
            (id, x, y),
            (2, 5. + f64::from(offset[0]), 6. + f64::from(offset[1]))
        );
    };
    for t in [&mut t, &mut d] {
        check(t, [12., 34.]);
    }
    let update = |x, y| set(1, 4, attrs(fraction(85, x), fraction(86, y)));
    for v in [-0.01, 1.01, 12., 34.] {
        for edit in [update(v, 0.5), update(0.25, v)] {
            assert_eq!(d.patch(&edit).unwrap_err(), "invalid scroll fraction");
            assert_eq!(
                p.apply(&edit, 1.).err().as_deref(),
                Some("invalid scroll fraction")
            );
            for t in [&mut t, &mut d] {
                assert_eq!(t.encode(), bytes);
                check(t, [12., 34.]);
            }
        }
    }
    let valid = update(0.25, 0.5);
    p.apply(&valid, 1.).unwrap().install(&mut t);
    d.patch(&valid).unwrap();
    for t in [&mut t, &mut d] {
        check(t, [20., 35.]);
    }
}

#[test]
fn filtering_a_warm_todo_list_withdraws_gaps_and_overflow_before_placing_controls() {
    let rows = [10, 11, 12, 13];
    let row = |id| {
        node(
            id,
            1,
            block(&[vec![1, 0], px(2, 58.), color([id as u8, 0, 0]), vec![40, 1]]),
            &[],
        )
    };
    let entries = |ids: &[u64]| {
        node(
            4,
            3,
            block(&[vec![1, 0], vec![2, 0], number(4, 1.), vec![7, 1]]),
            ids,
        )
    };
    let full = |ids: &[u64]| {
        upload(
            &[
                node(1, 3, block(&[px(1, 720.), vec![2, 0]]), &[2]),
                node(2, 3, block(&[vec![1, 0], vec![2, 4, 1, 0]]), &[3, 4, 5]),
                node(3, 4, box_attrs(720., 65.), &[]),
                entries(ids),
                node(5, 1, box_attrs(720., 48.), &[]),
            ]
            .into_iter()
            .chain(ids.iter().copied().map(row))
            .collect::<Vec<_>>(),
        )
    };
    for h in [900., 250.] {
        let mut r = Raster::default();
        r.tree.upload(&full(&rows)).unwrap();
        let first = r.draw(760., h, 1.).unwrap().to_vec();
        assert_eq!(view(&r, 4).range, [0., (348. - h).max(0.)]);
        for (n, content) in [(1, 58.), (0, 0.), (4, 235.)] {
            let ids = &rows[..n];
            let edit = if n == 4 {
                patch(
                    4,
                    4,
                    &std::iter::once(edges(4, 3, ids))
                        .chain(ids.iter().copied().map(row))
                        .collect::<Vec<_>>(),
                )
            } else {
                order(4, 3, ids)
            };
            r.tree.patch(&edit).unwrap();
            r.draw(760., h, 1.).unwrap();
            let visible = f32::min(content, h - 113.);
            assert_eq!(bounds(&r, 2).height, 113. + visible);
            assert_eq!((bounds(&r, 4).y, bounds(&r, 4).height), (65., visible));
            assert_eq!(bounds(&r, 5).y, 65. + visible);
            assert_eq!(view(&r, 4).range, [0., content - visible]);
            assert_eq!(r.hit_at(2., 66. + visible), Some((5, 2., 1.)));
            if n > 0 {
                assert_eq!(r.hit_at(2., 66.), Some((10, 2., 1.)));
            }
            if n > 1 {
                assert_eq!(r.hit_at(2., 123.5), None);
            }
            let mut cold = Raster::default();
            cold.tree.upload(&full(ids)).unwrap();
            assert_eq!(r.pixels(), cold.draw(760., h, 1.).unwrap());
            for (id, frame) in cold.tree.frames() {
                assert_eq!(bounds(&r, id), frame);
            }
            assert_eq!(view(&r, 4).range, view(&cold, 4).range);
            assert_eq!(r.pixels() == first, n == 4);
        }
    }
}

#[test]
fn a_thumb_hover_cannot_hide_a_pending_display_scale_change() {
    let full = upload(&[
        node(1, 4, block(&[px(1, 100.), px(2, 50.), vec![7, 1]]), &[2]),
        node(2, 4, box_attrs(100., 150.), &[3]),
        node(3, 5, text("scale"), &[]),
    ]);
    let mount = |scale| {
        let mut t = Tree::for_session(0);
        Publisher::new(0)
            .apply(&full, scale)
            .unwrap()
            .install(&mut t);
        t.refresh(200., 100., scale).unwrap();
        t
    };
    let change = |t: &mut Tree, scale, hover| {
        let k = t.elements.ids[&1];
        let mut input = scroll::Update::default();
        input.hover = Some(hover);
        t.scroll_input(Attachment(k, t.elements.slots[k].attachment), input);
        t.refresh(200., 100., scale).unwrap();
        t.seal().unwrap()
    };
    let mut t = mount(1.);
    let initial = t.seal().unwrap();
    let first = initial.rasterize().unwrap();
    // The automatic 5/7px widths are device pixels; only authored widths scale.
    for (scale, hover, width) in [(2., Some(1), 7.), (1., None, 5.)] {
        let s = change(&mut t, scale, hover);
        let pixels = s.rasterize().unwrap();
        let mut cold = mount(scale);
        let reference = change(&mut cold, scale, hover);
        assert_paint_only(&cold);
        assert!(reference.rasterize().unwrap() == pixels);
        assert_eq!(pixels == first, scale == 1.);
        assert_eq!(t.layers.frames[t.elements.ids[&1]].width, 100. * scale);
        assert_eq!(t.layers.runs[t.elements.ids[&3]].metrics.size, 16. * scale);
        assert!(
            t.layers
                .trace
                .iter()
                .any(|&(p, id, _)| p == Measure && id == 3)
        );
        let bar = s.hits.keyboard_ports().next().unwrap().bar(1).unwrap();
        for x in 0..200 {
            let u = x as f32 + 0.5;
            assert_eq!(
                bar.thumb_hit([u, 10. * scale]),
                (100. * scale - width..100. * scale).contains(&u),
                "x={x} scale={scale}"
            );
        }
        let (_, id, x, y) = s
            .hits
            .target_at(s.viewport, 70. * scale, 30. * scale)
            .unwrap();
        assert_eq!((id, x, y), (2, 70., 30.));
        assert!(initial.rasterize().unwrap() == first);
    }
}

#[test]
fn end_follow_and_live_scroll_do_not_leak_between_dropped_width_samples() {
    let widths = [900., 1200., 700., 1200., 500., 1200.];
    let rows = widths.map(|w| block(&[px(1, w)]));
    let animation = motion::keyframes(&rows, 500., "linear", &[0]);
    let port = |offset, ink| {
        block(&[
            px(1, 600.),
            px(2, 100.),
            vec![8, 1],
            number(38, offset),
            color(ink),
        ])
    };
    let child = |width| block(&[width, px(2, 80.), color([24, 70, 130]), vec![40, 1]]);
    let doc = |width, offset, ink| {
        upload(&[
            node(1, 1, port(offset, ink), &[2]),
            node(2, 4, child(width), &[]),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut w = Publisher::new(0);
    let start = Instant::now();
    let red = [255, 0, 0];
    w.apply(&doc(animation.clone(), 0., red), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let seal = |t: &mut Tree| {
        t.refresh(600., 100., 1.).unwrap();
        t.seal().unwrap()
    };
    drop(seal(&mut t));
    t.motion_endpoints().observe(start);
    assert!(set_input(&mut t, 1, [1., 0.], 1, None));
    let old = seal(&mut t);
    let original = old.rasterize().unwrap();
    let check = |s: &Scene, width: f64, offset: f64, ink| {
        let mut plain = Tree::default();
        plain.upload(&doc(px(1, width), offset, ink)).unwrap();
        assert!(s.rasterize().unwrap() == seal(&mut plain).rasterize().unwrap());
        let (_, id, x, y) = s.hits.target_at(s.viewport, 4., 5.).unwrap();
        assert_eq!((id, x, y), (2, offset + 4., 5.));
        if width > 600. {
            let view = s.hits.keyboard_ports().next().unwrap().view;
            assert_eq!(view.range, [width as f32 - 600., 0.]);
            assert_eq!(view.offset(), [offset as f32, 0.]);
        } else {
            assert!(s.hits.keyboard_ports().next().is_none());
        }
    };
    check(&old, 900., 300., red);
    for (i, width) in widths.into_iter().enumerate().skip(1) {
        let now = start + Duration::from_millis(i as u64 * 100);
        t.sample_motion(now);
        let candidate = seal(&mut t);
        check(&candidate, width, (width - 600.).max(0.), red);
        drop(candidate);
        drop(t.motion_endpoints());
        assert!(t.motion_active());
        assert!(old.rasterize().unwrap() == original);
        assert_eq!(old.hits.target_at(old.viewport, 4., 5.).unwrap().2, 304.);
    }
    let now = start + Duration::from_millis(500);
    t.sample_motion(now);
    let end = seal(&mut t);
    t.motion_endpoints().observe(now);
    assert!(!t.motion_active());
    for (i, offset) in [125., 600., 125.].into_iter().enumerate() {
        let ink = [0, 0, 100 + i as u8];
        assert!(set_input(
            &mut t,
            1,
            [offset / 600., 0.],
            2 + i as u64,
            None
        ));
        // Reach 125px under both a sparse port edit and a full subtree replacement.
        let edit = if i == 2 {
            at(doc(animation.clone(), 0., ink), 1)
        } else {
            set(1, 1, port(0., ink))
        };
        w.apply(&edit, 1.).unwrap().install_at(&mut t, now);
        check(&seal(&mut t), 1200., offset, ink);
        check(&end, 1200., 600., red);
        assert!(!t.motion_active());
    }
    check(&old, 900., 300., red);
}
