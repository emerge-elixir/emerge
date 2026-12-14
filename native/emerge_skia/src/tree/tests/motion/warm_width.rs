use super::*;

#[derive(Clone, Copy, Debug)]
enum Host {
    Finite,
    Loop,
    Row,
    Fixed,
}

impl Host {
    fn wire(self, width: Bytes) -> Bytes {
        let attrs = block(&[
            width,
            px(2, if matches!(self, Self::Loop) { 64. } else { 20. }),
            color([255, 0, 0]),
            vec![40, 1],
        ]);
        let tile = node(2, 4, attrs, &[]);
        match self {
            Self::Finite | Self::Loop => upload(&[tile]),
            Self::Row => upload(&[
                node(1, 1, block(&[]), &[2, 3]),
                tile,
                node(
                    3,
                    5,
                    block(&[text("Sibling")[2..].to_vec(), vec![40, 1]]),
                    &[],
                ),
            ]),
            Self::Fixed => upload(&[node(1, 4, el_child::demand(100., 100.), &[2]), tile]),
        }
    }
}

#[test]
fn width_samples_place_the_moving_boundary_but_keep_the_siblings_strike() {
    let start = Instant::now();
    for (host, from, to) in [
        (Host::Finite, 10., 20.),
        (Host::Loop, 120., 160.),
        (Host::Row, 20., 60.),
        (Host::Fixed, 20., 60.),
    ] {
        let repeats = !matches!(host, Host::Finite);
        let spec = keyframes(
            &[block(&[px(1, from)]), block(&[px(1, to)])],
            100.,
            "linear",
            &[repeats as u8],
        );
        let mut t = Tree::for_session(0);
        Publisher::new(0)
            .apply(&host.wire(spec), 1.)
            .unwrap()
            .install_at(&mut t, start);
        t.refresh(240., 120., 1.).unwrap();
        let pin = t.seal().unwrap();
        pin.size_frame.observe(start);
        t.motion_endpoints().observe(start);
        let pixels = pin.rasterize().unwrap();
        let shapes = t.layers.text.shapes;
        for ms in [1, 25, 50, 75, 100] {
            let now = start + Duration::from_millis(ms);
            let width = if ms == 100 && repeats {
                from
            } else {
                from + (to - from) * ms as f64 / 100.
            };
            let before = t.layers.intrinsic.fixed;
            t.sample_motion(now);
            let mut work = LayoutWork::default();
            t.layout_with_work(240., 120., 1., Some(&mut work)).unwrap();
            t.collect_output();
            let s = t.seal().unwrap();
            // Visits, not historical cache stores. A fixed El answers its
            // Measure visit directly, without placing the parent again.
            let expected = match host {
                Host::Finite | Host::Loop => (1, 1, 1),
                Host::Row => (2, 3, 1),
                Host::Fixed => (2, 1, 2),
            };
            assert_eq!(
                (
                    work.measures,
                    work.placements,
                    t.layers.intrinsic.fixed - before
                ),
                expected,
                "{host:?} at {ms}ms"
            );
            assert!(t.layers.trace.contains(&(Place, 2, Outputs::Both)));
            assert!(
                !t.layers
                    .trace
                    .iter()
                    .any(|&(p, id, _)| id == 3 && matches!(p, Measure | Reflow | Flow))
            );
            assert_eq!(work.reused_placement, matches!(host, Host::Fixed));
            assert_eq!(t.layers.text.shapes, shapes);
            let mut cold = Raster::default();
            cold.tree.upload(&host.wire(px(1, width))).unwrap();
            assert_eq!(s.rasterize().unwrap(), cold.draw(240., 120., 1.).unwrap());
            for (id, frame) in cold.tree.frames() {
                assert_eq!(t.layers.frames[t.elements.ids[&id]], frame);
            }
            for x in [width as f32 - 0.25, width as f32 + 0.25] {
                assert_eq!(
                    s.hits.target_at(s.viewport, x, 3.).map(|h| h.1),
                    if x < width as f32 {
                        Some(2)
                    } else if matches!(host, Host::Row) {
                        Some(3)
                    } else {
                        None
                    }
                );
            }
            s.size_frame.observe(now);
            t.motion_endpoints().observe(now);
            assert_eq!(t.motion_active(), repeats || ms < 100);
        }
        assert_eq!(pin.rasterize().unwrap(), pixels);
    }
}

#[test]
fn a_label_edit_cannot_replace_the_width_imposed_by_a_running_slot() {
    let label = |s| block(&[vec![1, 0], text(s)[2..].to_vec(), vec![40, 1]]);
    let doc = |s, width| {
        upload(&[
            node(
                1,
                1,
                block(&[px(1, 240.), px(2, 40.), number(16, 18.)]),
                &[2, 4],
            ),
            node(2, 4, block(&[width, px(2, 40.)]), &[3]),
            node(3, 5, label(s), &[]),
            node(4, 4, nearby::chip(20., 20., [0, 0, 255], true), &[]),
        ])
    };
    for scale in [0.5, 1., 2.] {
        let at = Instant::now();
        let (w, h) = (240. * scale, 40. * scale);
        let run = keyframes(
            &[block(&[px(1, 40.)]), block(&[px(1, 120.)])],
            100.,
            "linear",
            &[0],
        );
        let mut r = Raster::with_tree(Tree::for_session(0));
        let mut p = Publisher::new(0);
        p.apply(&doc("a", run), scale)
            .unwrap()
            .install_at(&mut r.tree, at);
        r.draw(w, h, scale).unwrap();
        r.tree.motion_endpoints().observe(at);
        for (ms, s) in [
            (50, "a"),
            (50, "a wider label again"),
            (75, "b"),
            (100, "changed"),
        ] {
            let now = at + Duration::from_millis(ms);
            let width = 40. + 80. * ms as f32 / 100.;
            if s != "a" {
                p.apply(&set(3, 5, label(s)), scale)
                    .unwrap()
                    .install_at(&mut r.tree, now);
            }
            r.tree.sample_motion(now);
            let mut plain = Raster::default();
            plain
                .tree
                .upload_scaled(&doc(s, px(1, width.into())), scale)
                .unwrap();
            assert!(r.draw(w, h, scale).unwrap() == plain.draw(w, h, scale).unwrap());
            assert_eq!(bounds(&r, 3).width, width * scale);
            assert_eq!(bounds(&r, 4).x, width * scale);
            let run = r.tree.layers.runs[r.tree.elements.ids[&3]];
            assert_eq!(
                run.metrics.width > width * scale,
                s == "a wider label again"
            );
            assert_eq!(
                r.hit_at((width - 1.) * scale, 3. * scale),
                Some((3, (width - 1.).into(), 3.))
            );
            assert_eq!(
                r.hit_at((width + 1.) * scale, 3. * scale),
                Some((4, 1., 3.))
            );
            r.tree.motion_endpoints().observe(now);
        }
        assert!(!r.tree.motion_active());
    }
}

#[test]
fn a_loop_places_right_aligned_text_without_remeasuring_or_replacing_its_strike() {
    let doc = |width| {
        upload(&[
            node(1, 4, block(&[width, px(2, 60.)]), &[2]),
            node(
                2,
                5,
                block(&[text("Aligned")[2..].to_vec(), vec![5, 2], vec![40, 1]]),
                &[],
            ),
        ])
    };
    let spec = keyframes(
        &[block(&[px(1, 80.)]), block(&[px(1, 240.)])],
        100.,
        "linear",
        &[1],
    );
    let start = Instant::now();
    let mut t = Tree::for_session(0);
    Publisher::new(0)
        .apply(&doc(spec), 1.)
        .unwrap()
        .install_at(&mut t, start);
    t.refresh(240., 60., 1.).unwrap();
    let first = t.seal().unwrap();
    first.size_frame.observe(start);
    t.motion_endpoints().observe(start);
    let pixels = first.rasterize().unwrap();
    let id = t.elements.ids[&2];
    let initial = t.layers.frames[id];
    assert!(initial.width > 0. && initial.width < 80.);
    let strike = t.layers.text.strike(t.layers.runs[id]).clone();
    assert_eq!(t.layers.text.shapes, 1);
    for (ms, width) in [(75, 200.), (100, 80.), (175, 200.)] {
        let at = start + Duration::from_millis(ms);
        text::take_queries();
        t.sample_motion(at);
        t.refresh(240., 60., 1.).unwrap();
        let s = t.seal().unwrap();
        assert_eq!(text::take_queries(), (0, 0));
        assert_eq!(t.layers.text.shapes, 1);
        assert!(std::sync::Arc::ptr_eq(
            &strike,
            t.layers.text.strike(t.layers.runs[id])
        ));
        assert!(t.layers.trace.contains(&(Place, 2, Outputs::Both)));
        assert!(
            !t.layers
                .trace
                .iter()
                .any(|&(p, id, _)| id == 2 && matches!(p, Measure | Flow | Reflow))
        );
        let x = width as f32 - initial.width;
        assert_eq!(t.layers.frames[id], Rect { x, ..initial });
        let mut cold = Raster::default();
        cold.tree.upload(&doc(px(1, width))).unwrap();
        let actual = s.rasterize().unwrap();
        assert_eq!(actual, cold.draw(240., 60., 1.).unwrap());
        assert_eq!(actual == pixels, ms == 100);
        for left in [initial.x, 200. - initial.width] {
            let pick = s
                .hits
                .target_at(s.viewport, left + 1., 2.)
                .map(|h| (h.1, h.2, h.3));
            assert_eq!(pick, (left == x).then_some((2, 1., 2.)));
        }
        s.size_frame.observe(at);
        t.motion_endpoints().observe(at);
        assert!(t.motion_active());
    }
    assert_eq!(first.rasterize().unwrap(), pixels);
}
