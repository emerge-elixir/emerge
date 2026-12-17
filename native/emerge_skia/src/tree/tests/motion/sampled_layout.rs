//! Independent ordinary publications at the same time and display scale. Neither
//! reference curve uses the native sampler to calculate its expected value.
use super::*;

fn document(parent: Bytes, child: Bytes) -> Bytes {
    upload(&[
        node(
            1,
            1,
            block(&[px(1, 240.), px(2, 120.), number(16, 14.)]),
            &[2, 7],
        ),
        node(2, 3, block(&[px(1, 64.), px(2, 70.), parent]), &[3, 5]),
        node(3, 7, block(&[vec![1, 0], vec![40, 1]]), &[4]),
        node(4, 5, text("Alpha bravo"), &[]),
        node(5, 4, block(&[px(1, 60.), px(2, 26.), child]), &[6]),
        node(
            6,
            10,
            block(&[
                vec![1, 0],
                vec![2, 0],
                number(16, 12.),
                text("Measure me")[2..].to_vec(),
            ]),
            &[],
        ),
        node(
            7,
            4,
            block(&[px(1, 16.), px(2, 12.), color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ])
}
fn select(t: &mut Tree) -> Attachment {
    let k = t.elements.ids[&6];
    let key = Attachment(k, t.elements.slots[k].attachment);
    let inbox = editor::Inbox::default();
    inbox.focus(Some(key));
    assert!(inbox.pick(key, &t.elements.editors[&k].input, editor::Pick::Word(1)));
    assert!(inbox.collect(t));
    assert!(!t.elements.editors[&k].selection.range().is_empty());
    key
}
fn carets(s: &paint::Scene, key: Attachment) -> Vec<usize> {
    (0..100)
        .map(|x| {
            match s
                .navigation
                .as_ref()
                .unwrap()
                .pick(key, [x as f64, 5.], false, false)
            {
                Some(editor::Pick::Caret(i, false)) => i,
                _ => panic!("missing installed editor"),
            }
        })
        .collect()
}
#[test]
fn a_scaled_paragraph_rewraps_and_editor_picks_follow_the_selected_run() {
    let at = Instant::now();
    let scale = 1.25;
    for reverse in [false, true] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(
            &document(
                scalar_spec(78, &[1., 2.], 1000., "linear", &[0]),
                scalar_spec(78, &[1., 0.75], 500., "linear", &[0]),
            ),
            scale,
        )
        .unwrap()
        .install_at(&mut t, at);
        let key = select(&mut t);
        present_initial(&mut t, at, 300., 150., scale);
        let pinned = t.seal().unwrap();
        let ink = pinned.rasterize().unwrap();
        let picks = carets(&pinned, key);
        let lines = |t: &Tree| {
            t.layers
                .paragraphs
                .fragments(t.elements.ids[&3])
                .last()
                .unwrap()
                .bounds
                .y
        };
        let old_line = lines(&t);
        if reverse {
            t.elements.attrs.motion.reverse_active();
        }
        for (ms, a, b) in [(250, 1.25, 0.875), (500, 1.5, 0.75), (1000, 2., 0.75)] {
            t.sample_motion(at + Duration::from_millis(ms));
            let mut plain = Tree::for_session(0);
            Publisher::new(0)
                .apply(&document(number(78, a), number(78, b)), scale)
                .unwrap()
                .install(&mut plain);
            let other = select(&mut plain);
            for tree in [&mut t, &mut plain] {
                tree.refresh(300., 150., scale).unwrap();
            }
            let scene = t.seal().unwrap();
            let reference = plain.seal().unwrap();
            for id in 1..=7 {
                assert_eq!(
                    t.layers.frames[t.elements.ids[&id]],
                    plain.layers.frames[plain.elements.ids[&id]],
                    "frame {id} at {ms}ms"
                );
            }
            assert_eq!(lines(&t), lines(&plain));
            assert!(
                scene.rasterize().unwrap() == reference.rasterize().unwrap(),
                "ink at {ms}ms"
            );
            assert_eq!(carets(&scene, key), carets(&reference, other));
        }
        assert!(
            lines(&t) < old_line,
            "second word must actually move to the first line"
        );
        assert_eq!(carets(&pinned, key), picks);
        assert!(pinned.rasterize().unwrap() == ink);
    }
}

#[test]
fn fractional_samples_bound_custom_metrics_while_earlier_scenes_are_pinned() {
    for (tag, values) in [(78, [0.8, 1.8, 0.8]), (16, [11.2, 25.2, 11.2])] {
        let at = Instant::now();
        let storage = storage::Storage::default();
        let mut p = Publisher::with_storage(0, storage.clone());
        let mut t = Tree::for_session(0);
        let wire = upload(&[
            node(
                1,
                3,
                block(&[
                    scalar_spec(tag, &values, 991., "linear", &[1]),
                    b"\x12\x01\x00\x05local".to_vec(),
                ]),
                &[2],
            ),
            node(
                2,
                10,
                block(&[
                    px(1, 96.),
                    px(2, 20.),
                    if tag == 78 {
                        number(16, 14.)
                    } else {
                        number(49, -0.5)
                    },
                    text("Quarter turns")[2..].to_vec(),
                ]),
                &[],
            ),
        ]);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        let mut catalog = p.fonts().clone();
        catalog
            .register(
                "local",
                400,
                false,
                include_bytes!("../../../../../../priv/test_assets/Lobster-Regular.ttf"),
                &storage.media,
            )
            .unwrap();
        let mut draft = p.prepare_fonts(catalog, 1., Some(60.)).unwrap();
        while !draft.apply_slice() {}
        draft.check_extent().unwrap();
        let publication = draft.publish();
        p.release(draft, true);
        publication.install_at(&mut t, at);
        present_initial(&mut t, at, 200., 60., 1.);
        let key = Attachment(
            t.elements.ids[&2],
            t.elements.slots[t.elements.ids[&2]].attachment,
        );
        let frame = |t: &mut Tree, ms| {
            t.sample_motion(at + Duration::from_millis(ms));
            t.refresh(200., 60., 1.).unwrap();
            t.seal().unwrap()
        };
        let pins = [7, 13, 31, 43].map(|ms| {
            let s = frame(&mut t, ms);
            let ink = s.rasterize().unwrap();
            let stops = carets(&s, key);
            (s, ink, stops)
        });
        let grants = (storage.workspace.bytes(), storage.media.bytes());
        let base = t.layers.text.strikes.resident();
        for i in 0..192 {
            drop(frame(&mut t, 100 + i * 37));
            assert!(t.layers.text.samples.resident() <= 1);
            assert_eq!(t.layers.text.strikes.resident(), base);
        }
        assert_eq!((storage.workspace.bytes(), storage.media.bytes()), grants);
        for (s, ink, stops) in pins {
            assert!(s.rasterize().unwrap() == ink);
            assert_eq!(carets(&s, key), stops);
        }
    }
}

#[test]
fn a_scrolled_box_and_its_front_attachment_match_ordinary_scale_edits() {
    use super::super::{
        nearby::{chip, mounted},
        scrolling::set_input,
    };
    let at = Instant::now();
    let attrs = |value| block(&[px(1, 40.), px(2, 20.), vec![8, 1], value]);
    let doc = |value| {
        upload(&[
            node(1, 1, block(&[px(1, 120.), px(2, 48.)]), &[2, 5]),
            mounted(node(2, 4, attrs(value), &[3]), &[(6, 4)]),
            node(3, 4, chip(100., 16., [0, 255, 0], true), &[]),
            node(4, 4, chip(6., 8., [255, 0, 0], true), &[]),
            node(5, 4, chip(12., 16., [0, 0, 255], true), &[]),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut plain = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let mut q = Publisher::new(0);
    p.apply(&doc(scalar_spec(78, &[1., 2.], 100., "linear", &[0])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    q.apply(&doc(number(78, 1.)), 1.)
        .unwrap()
        .install_at(&mut plain, at);
    for tree in [&mut t, &mut plain] {
        present_initial(tree, at, 120., 48., 1.);
        assert!(set_input(tree, 2, [0.25, 0.], 1, None));
        tree.refresh(120., 48., 1.).unwrap();
    }
    for (ms, scale) in [(25, 1.25), (50, 1.5), (100, 2.)] {
        let now = at + Duration::from_millis(ms);
        t.sample_motion(now);
        q.apply(&set(2, 4, attrs(number(78, scale))), 1.)
            .unwrap()
            .install_at(&mut plain, now);
        for tree in [&mut t, &mut plain] {
            tree.refresh(120., 48., 1.).unwrap();
        }
        let s = t.seal().unwrap();
        let r = plain.seal().unwrap();
        assert!(s.rasterize().unwrap() == r.rasterize().unwrap());
        let pick =
            |s: &paint::Scene, x, y| s.hits.target_at(s.viewport, x, y).map(|p| (p.1, p.2, p.3));
        for (x, y, id) in [
            (2., 2., Some(4)),
            (20., 4., Some(3)),
            (40. * scale as f32 + 2., 2., Some(5)),
            (115., 45., None),
        ] {
            let got = pick(&s, x, y);
            assert_eq!(got, pick(&r, x, y));
            assert_eq!(got.map(|v| v.0), id);
        }
        assert_eq!(
            t.layers.scroll.view(t.elements.ids[&2]).range[0],
            (60. * scale) as f32
        );
    }
}

#[cfg(all(
    target_os = "linux",
    any(
        feature = "vulkan",
        all(feature = "opengl", any(feature = "wayland", feature = "drm"))
    )
))]
#[test]
fn a_sampled_custom_outline_matches_ordinary_geometry_replay() {
    let quota = storage::Storage::default();
    let mut fonts = Catalog::new(true);
    fonts
        .register(
            "local",
            400,
            false,
            include_bytes!("../../../../../../priv/test_assets/Lobster-Regular.ttf"),
            &quota.media,
        )
        .unwrap();
    let at = Instant::now();
    let picture = |transform: Bytes| {
        let mut p = Publisher::with_storage(0, quota.clone());
        p.set_fonts(fonts.clone());
        let mut t = Tree::for_session(0);
        p.apply(
            &upload(&[node(
                1,
                5,
                block(&[
                    transform,
                    number(16, 18.),
                    b"\x12\x01\x00\x05local".to_vec(),
                    text("Outline")[2..].to_vec(),
                ]),
                &[],
            )]),
            1.,
        )
        .unwrap()
        .install_at(&mut t, at);
        present_initial(&mut t, at, 160., 48., 1.);
        t.sample_motion(at + Duration::from_millis(250));
        t.refresh(160., 48., 1.).unwrap();
        t.seal().unwrap()
    };
    let a = picture(scalar_spec(78, &[1., 2.], 1000., "linear", &[0]));
    let b = picture(number(78, 1.25));
    let mut painter = GeometryPainter::default();
    let mut draw = |s: &paint::Scene| {
        let mut surface = skia_safe::surfaces::raster_n32_premul((160, 48)).unwrap();
        painter.record(surface.canvas(), s).unwrap();
        surface.peek_pixels().unwrap().bytes().unwrap().to_vec()
    };
    let pixels = draw(&a);
    assert!(pixels.iter().any(|&v| v != 0));
    assert!(pixels == draw(&b));
    assert!(pixels == draw(&a));
}

#[test]
fn a_joint_curve_installs_pixel_attributes_before_geometry_changes() {
    let at = Instant::now();
    let scale = 1.25;
    for (i, shape) in [(0, 1), (1, 3)] {
        let axis = i as u8 + 1;
        let leaf = |ms| {
            block(&[
                vec![axis, 0],
                px(3 - axis, 12.),
                keyframes(
                    &[block(&[px(axis, 40.)]), block(&[vec![axis, 0]])],
                    ms,
                    "linear",
                    &[0],
                ),
            ])
        };
        let doc = upload(&[
            node(
                1,
                shape,
                block(&[px(axis, 600.), px(3 - axis, 12.)]),
                &[2, 3],
            ),
            node(2, 4, leaf(1000.), &[]),
            node(3, 4, leaf(2000.), &[]),
        ]);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&doc, scale).unwrap().install_at(&mut t, at);
        present_initial(&mut t, at, 750., 750., scale);
        t.elements.attrs.motion.reverse_active();
        t.sample_motion(at + Duration::from_secs(1));
        t.elements.fit_length_curves([750.; 2]);
        for (id, px) in [(2, 300.), (3, 170.)] {
            let k = t.elements.ids[&id];
            assert_eq!(t.elements.attrs[k].sizing.axis(i), Length::Px(px));
            assert_eq!(t.elements.attrs.authored(k).sizing.axis(i), Length::Fill);
            let f = t.layers.frames[k];
            assert_eq!([f.width, f.height][i], 40. * scale);
        }
        t.refresh(750., 750., scale).unwrap();
        for (id, px) in [(2, 300.), (3, 170.)] {
            let f = t.layers.frames[t.elements.ids[&id]];
            assert_eq!([f.width, f.height][i], px * scale);
        }
    }
}

#[test]
fn borrowed_fill_fields_withdraw_without_an_edit_or_clock_on_the_children() {
    let at = Instant::now();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&viewport::distribution::doc(1, false, "linear"), 1.)
        .unwrap()
        .install_at(&mut t, at);
    present_initial(&mut t, at, 640., 8., 1.);
    let mid = at + Duration::from_millis(500);
    t.sample_motion(mid);
    t.elements.fit_length_curves([640., 8.]);
    for (id, w) in [(1, 320.), (2, 90.), (3, 90.)] {
        let k = t.elements.ids[&id];
        assert_eq!(t.elements.attrs[k].sizing.width, Length::Px(w));
    }
    t.refresh(640., 8., 1.).unwrap();
    let pin = t.seal().unwrap();
    let old = pin.rasterize().unwrap();
    // Asset binding can read this new declaration before the next layout.
    let cell = block(&[vec![1, 0], px(2, 8.), color([0, 255, 255]), vec![40, 1]]);
    p.apply(&set(2, 4, cell), 1.)
        .unwrap()
        .install_at(&mut t, mid);
    let k = t.elements.ids[&2];
    assert_eq!(
        t.elements.attrs[k].background,
        t.elements.attrs.authored(k).background
    );
    t.refresh(640., 8., 1.).unwrap();
    assert_eq!(t.elements.attrs[k].sizing.width, Length::Px(90.));
    p.apply(&set(1, 1, block(&[px(1, 600.), px(2, 8.)])), 1.)
        .unwrap()
        .install_at(&mut t, mid);
    t.refresh(640., 8., 1.).unwrap();
    assert!(!t.motion_active());
    for id in [2, 3] {
        let k = t.elements.ids[&id];
        assert_eq!(t.elements.attrs[k].sizing.width, Length::Fill);
        assert_eq!(t.layers.frames[k].width, 300.);
    }
    assert!(old == pin.rasterize().unwrap());
}

#[test]
fn nested_curve_samples_are_independent_effective_lengths() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let policy = |from, to, ms, repeat| {
        keyframes(
            &[block(&[px(1, from)]), block(&[vec![1, to]])],
            ms,
            "linear",
            &[repeat],
        )
    };
    let parent = block(&[px(1, 200.), px(2, 12.), policy(200., 1, 1000., 0)]);
    let child = block(&[px(1, 40.), px(2, 12.), policy(40., 0, 2000., 1)]);
    p.apply(
        &upload(&[node(1, 1, parent, &[2]), node(2, 4, child, &[])]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    present_initial(&mut t, at, 240., 12., 1.);
    t.elements.attrs.motion.reverse_active();
    t.sample_motion(at + Duration::from_millis(500));
    t.elements.fit_length_curves([240., 12.]);
    let [a, b] = [1, 2].map(|id| t.elements.ids[&id]);
    assert_eq!(
        [a, b].map(|k| t.elements.attrs[k].sizing.width),
        [Length::Px(120.), Length::Px(60.)]
    );
    assert_eq!([a, b].map(|k| t.layers.frames[k].width), [200., 40.]);
    t.refresh(240., 12., 1.).unwrap();
    assert_eq!([a, b].map(|k| t.layers.frames[k].width), [120., 60.]);
}

#[test]
fn showcase_scale_measures_only_the_two_labels_glyphs_at_each_fractional_size() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let wire = upload(&[
        node(
            1,
            3,
            block(&[
                px(1, 160.),
                px(2, 64.),
                scalar_spec(78, &[0.92, 1.18, 0.92], 1600., "ease_in_out", &[1]),
            ]),
            &[2, 4],
        ),
        node(2, 4, block(&[number(16, 14.)]), &[3]),
        node(3, 5, text("Animated"), &[]),
        node(4, 4, block(&[number(16, 11.)]), &[5]),
        node(5, 5, text("scale + rotate"), &[]),
    ]);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
    present_initial(&mut t, at, 320., 120., 1.);
    for i in 1..=24 {
        text::take_queries();
        t.sample_motion(at + Duration::from_millis(i * 13));
        t.refresh(320., 120., 1.).unwrap();
        // Each strike measures only characters in that label.
        assert_eq!(text::take_queries(), (2, 18));
    }
}

#[test]
fn finite_readers_share_glyphs_and_extend_only_missing_metrics_on_text_edits() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let wire = upload(&[
        node(
            1,
            3,
            block(&[
                number(16, 14.),
                scalar_spec(78, &[1., 2.], 1000., "linear", &[1]),
            ]),
            &[2, 3],
        ),
        node(2, 5, text("abc"), &[]),
        node(3, 5, text("bcd"), &[]),
    ]);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
    present_initial(&mut t, at, 320., 120., 1.);
    let mid = at + Duration::from_millis(233);
    text::take_queries();
    t.sample_motion(mid);
    t.refresh(320., 120., 1.).unwrap();
    assert_eq!(text::take_queries(), (1, 4));
    let pin = t.seal().unwrap();
    let ink = pin.rasterize().unwrap();
    // Same sampled size: re-map this reader, retain a/b/c/d, query only x.
    p.apply(&set(3, 5, text("cdx")), 1.)
        .unwrap()
        .install_at(&mut t, mid);
    text::take_queries();
    t.refresh(320., 120., 1.).unwrap();
    assert_eq!(text::take_queries(), (1, 1));
    assert_ne!(t.seal().unwrap().rasterize().unwrap(), ink);
    assert!(ink == pin.rasterize().unwrap());
}

/// Point SHOWCASE_LAYOUT_WIRE at the unmodified Showcase Layout publication
/// exported by plans/checkpoints/animation/layout_card.exs. Time tree layout,
/// not rasterization, installation, vsync, or physical presentation.
#[test]
#[ignore = "needs the external emerge_demo Showcase wire"]
fn showcase_layout_glyph_workload() {
    let wire = std::fs::read(std::env::var("SHOWCASE_LAYOUT_WIRE").unwrap()).unwrap();
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
    let publication = start.elapsed();
    let start = Instant::now();
    t.layout(1440., 900., 1.).unwrap();
    let cold = start.elapsed();
    t.collect_if_available();
    let _scene = t.seal().unwrap();
    t.motion_endpoints().observe(at);
    eprintln!("cold apply/install {publication:?}, layout {cold:?}");
    let mut warm = Vec::new();
    let mut tails = Vec::new();
    let mut counts = None;
    for i in 1..=24 {
        text::take_queries();
        t.sample_motion(at + Duration::from_millis(i * 13));
        t.layers.scroll.counts = Default::default();
        let start = Instant::now();
        t.layout(1440., 900., 1.).unwrap();
        if i > 1 {
            warm.push(start.elapsed());
            counts = Some(t.layers.scroll.counts);
        }
        assert_eq!(text::take_queries(), (2, 18));
        let start = Instant::now();
        t.collect_if_available();
        let _scene = t.seal().unwrap();
        if i > 1 {
            tails.push(start.elapsed());
        }
    }
    warm.sort();
    tails.sort();
    eprintln!("collect/seal warm p50/p95 {:?}/{:?}", tails[11], tails[21]);
    eprintln!(
        "Showcase Layout: warm tree p50/p95 {:?}/{:?}; 2 queries / 18 glyphs; last projection {:?}",
        warm[11],
        warm[21],
        counts.unwrap()
    );
    // Trace an extra untimed tick; never put the snapshot or diagnostic I/O
    // between the timestamps above. Show a fitting declaration edit separately.
    let mid = at + Duration::from_millis(25 * 13);
    WORK_TRACE.set(std::env::var_os("RETAINED_WORK_TRACE").is_some());
    let old = t.frames().collect::<std::collections::BTreeMap<_, _>>();
    BAND_PROBES.take();
    BINDING_VISITS.take();
    t.sample_motion(mid);
    t.layout(1440., 900., 1.).unwrap();
    eprintln!(
        "projection folded-band probes={} binding visits={}",
        BAND_PROBES.take(),
        BINDING_VISITS.take()
    );
    t.collect_if_available();
    let _scene = t.seal().unwrap();
    WORK_TRACE.set(false);
    eprintln!(
        "changed boxes {}/{}",
        t.frames().filter(|(id, r)| old.get(id) != Some(r)).count(),
        old.len()
    );
    text::take_queries();
    t.sample_motion(mid);
    t.refresh(1440., 900., 1.).unwrap();
    assert_eq!(text::take_queries(), (0, 0));
    let (key, n) = t
        .elements
        .slots
        .iter()
        .find(|(k, n)| n.shape == Shape::Text && t.elements.text(*k) == "scale + rotate")
        .unwrap();
    // Preserve every other authored operand and the wire size. Only one cmap
    // input changes, '+' -> '!'. Do not replace the label's whole style.
    let mut raw = t.elements.raw(key).to_vec();
    let at = raw
        .windows(b"scale + rotate".len())
        .position(|w| w == b"scale + rotate")
        .unwrap();
    raw[at + 6] = b'!';
    let edit = set(n.id, 5, raw);
    let start = Instant::now();
    p.apply(&edit, 1.).unwrap().install_at(&mut t, mid);
    let publication = start.elapsed();
    let start = Instant::now();
    t.layout(1440., 900., 1.).unwrap();
    eprintln!(
        "one label edit: apply/install {publication:?} layout {:?}, metric queries {:?}",
        start.elapsed(),
        text::take_queries()
    );
}

#[test]
fn a_large_finite_alphabet_queries_each_used_glyph_once_not_the_face() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let alphabet: String = (32..0x400).filter_map(char::from_u32).collect();
    let doc = |scale| {
        upload(&[
            node(1, 4, block(&[scale]), &[2]),
            node(2, 5, text(&alphabet), &[]),
        ])
    };
    p.apply(&doc(scalar_spec(78, &[1., 2.], 1000., "linear", &[0])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    present_initial(&mut t, at, 320., 64., 1.);
    let run = t.layers.runs[t.elements.ids[&2]];
    let ids = t
        .layers
        .text
        .glyphs
        .get(&run.span)
        .iter()
        .map(|g| g.id)
        .chain([0])
        .collect::<std::collections::BTreeSet<_>>();
    assert!(ids.len() > text::SLOTS);
    text::take_queries();
    t.sample_motion(at + Duration::from_millis(250));
    t.refresh(320., 64., 1.).unwrap();
    assert_eq!(
        text::take_queries(),
        (ids.len().div_ceil(text::SLOTS), ids.len())
    );
    let mut plain = Tree::for_session(0);
    Publisher::new(0)
        .apply(&doc(number(78, 1.25)), 1.)
        .unwrap()
        .install(&mut plain);
    plain.refresh(320., 64., 1.).unwrap();
    assert!(t.seal().unwrap().rasterize().unwrap() == plain.seal().unwrap().rasterize().unwrap());
}

#[test]
fn a_finite_sample_and_plain_text_can_share_a_face_size_without_sharing_glyph_demand() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let doc = |pose, plain_text: &str| {
        upload(&[
            node(1, 3, block(&[]), &[2, 4]),
            node(2, 4, block(&[number(16, 14.), pose]), &[3]),
            node(3, 5, text("abc"), &[]),
            node(4, 4, block(&[number(16, 21.)]), &[5]),
            node(5, 5, text(plain_text), &[]),
        ])
    };
    p.apply(
        &doc(scalar_spec(78, &[1., 2.], 1000., "linear", &[0]), "xyz"),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    present_initial(&mut t, at, 320., 120., 1.);
    let mid = at + Duration::from_millis(500);
    t.sample_motion(mid);
    t.refresh(320., 120., 1.).unwrap();
    p.apply(&set(5, 5, text("wxy")), 1.)
        .unwrap()
        .install_at(&mut t, mid);
    t.refresh(320., 120., 1.).unwrap();
    let mut plain = Tree::for_session(0);
    Publisher::new(0)
        .apply(&doc(number(78, 1.5), "wxy"), 1.)
        .unwrap()
        .install(&mut plain);
    plain.refresh(320., 120., 1.).unwrap();
    assert!(t.seal().unwrap().rasterize().unwrap() == plain.seal().unwrap().rasterize().unwrap());
}

#[test]
fn exact_device_metrics_cross_the_path_boundary_without_rounding_or_querying_history() {
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let doc = |pose| {
        upload(&[
            node(1, 4, block(&[pose, number(16, 256.)]), &[2]),
            node(2, 5, text("jA"), &[]),
        ])
    };
    p.apply(
        &doc(scalar_spec(78, &[0.75, 1.25], 1000., "linear", &[0])),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    present_initial(&mut t, at, 440., 290., 1.);
    for (ms, scale, calls) in [
        (250, 0.875, 1),
        (500, 1., 0),
        (501, 1.0005, 1),
        (750, 1.125, 0),
        (750, 1.125, 0),
        (999, 1.2495, 0),
    ] {
        text::take_queries();
        t.sample_motion(at + Duration::from_millis(ms));
        t.refresh(440., 290., 1.).unwrap();
        assert_eq!(text::take_queries(), (calls, 2 * calls), "at {ms}");
        let mut plain = Tree::for_session(0);
        Publisher::new(0)
            .apply(&doc(number(78, scale)), 1.)
            .unwrap()
            .install(&mut plain);
        plain.refresh(440., 290., 1.).unwrap();
        assert_eq!(
            t.layers.frames[t.elements.ids[&2]],
            plain.layers.frames[plain.elements.ids[&2]]
        );
        assert!(
            t.seal().unwrap().rasterize().unwrap() == plain.seal().unwrap().rasterize().unwrap()
        );
    }
}

#[test]
fn inherited_type_curves_rewrap_and_move_installed_carets() {
    let at = Instant::now();
    let scale = 1.25;
    let metric = |size, gap| [number(16, size), number(49, gap), number(50, 2. * gap)];
    let doc = |fields: &[Bytes]| {
        upload(&[
            node(
                1,
                3,
                block(&[vec![px(1, 78.)], fields.to_vec()].concat()),
                &[3, 6, 7],
            ),
            node(3, 7, block(&[vec![1, 0]]), &[4]),
            node(4, 5, text("Alpha bravo"), &[]),
            node(
                6,
                10,
                block(&[px(1, 76.), px(2, 26.), text("Measure me")[2..].to_vec()]),
                &[],
            ),
            node(
                7,
                4,
                block(&[px(1, 12.), px(2, 5.), color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let mut t = Tree::for_session(0);
    let run = keyframes(
        &[block(&metric(10., -0.5)), block(&metric(22., 1.5))],
        800.,
        "linear",
        &[1],
    );
    Publisher::new(0)
        .apply(&doc(&[run]), scale)
        .unwrap()
        .install_at(&mut t, at);
    let key = select(&mut t);
    present_initial(&mut t, at, 160., 160., scale);
    let pin = t.seal().unwrap();
    let ink = pin.rasterize().unwrap();
    let start = carets(&pin, key);
    let y = t.layers.frames[t.elements.ids[&7]].y;
    for (ms, size, gap) in [(200, 13., 0.), (600, 19., 1.), (800, 10., -0.5)] {
        let mut d = Tree::for_session(0);
        Publisher::new(0)
            .apply(&doc(&metric(size, gap)), scale)
            .unwrap()
            .install(&mut d);
        let other = select(&mut d);
        t.sample_motion(at + Duration::from_millis(ms));
        for tr in [&mut t, &mut d] {
            tr.refresh(160., 160., scale).unwrap();
        }
        let (s, r) = (t.seal().unwrap(), d.seal().unwrap());
        assert!(s.rasterize().unwrap() == r.rasterize().unwrap());
        assert_eq!(carets(&s, key), carets(&r, other));
        if ms == 600 {
            assert!(t.layers.frames[t.elements.ids[&7]].y > y);
            assert_ne!(carets(&s, key), start);
        }
    }
    assert!(pin.rasterize().unwrap() == ink);
    assert_eq!(carets(&pin, key), start);
}

#[test]
fn font_metrics_and_solid_paint_reflow_before_translation_and_mask_only_selected_channels() {
    use interaction::styles;
    let at = Instant::now();
    let fields = |step: u8, mask: u8| {
        let u = f64::from(step);
        let bg = if mask & 1 != 0 {
            color([220, 200, 40])
        } else {
            color([50 * step, 90, 120])
        };
        let alpha = if mask & 2 != 0 { 0.5 } else { 1. - u / 16. };
        let ink = if mask & 4 != 0 {
            vec![17, 0, 20, 255, 90]
        } else {
            vec![17, 0, 230, 200 - step * 50, 70]
        };
        vec![
            number(16, 12. + 2. * u),
            number(49, u / 2. - 1.),
            number(50, u),
            number(31, 2. * u),
            bg,
            ink,
            number(35, alpha),
        ]
    };
    let doc = |attrs: &[Bytes]| {
        upload(&[
            node(1, 3, block(&[px(1, 90.)]), &[2, 4]),
            node(
                2,
                7,
                block(&[&[vec![1, 0], vec![40, 1]][..], attrs].concat()),
                &[3],
            ),
            node(3, 5, text("one two three four five"), &[]),
            node(
                4,
                4,
                block(&[vec![1, 0], px(2, 8.), color([120, 180, 60]), vec![40, 1]]),
                &[],
            ),
        ])
    };
    let mut last = fields(4, 0);
    last.reverse();
    let run = keyframes(&[block(&fields(0, 0)), block(&last)], 400., "linear", &[0]);
    let wire = doc(&[
        run.clone(),
        state(46, &[color([220, 200, 40])]),
        state(59, &[number(35, 0.5)]),
        state(60, &[vec![17, 0, 20, 255, 90]]),
    ]);
    for headroom in [0, 80] {
        let mut t = Tree::for_session(headroom);
        let mut publisher = Publisher::new(headroom);
        publisher.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        present_initial(&mut t, at, 120., 180., 1.);
        let k = t.elements.ids[&2];
        let a = &t.elements.attrs[k];
        assert!(a.motion_effect.samples_font_size() && a.priced_group());
        let owner = Attachment(k, t.elements.slots[k].attachment);
        let styles = styles::Inbox::default();
        let pins = [(0, 0), (1, 1), (2, 3), (3, 7), (3, 0)].map(|(step, mask)| {
            let mut active = styles::Selection::default();
            if mask & 1 != 0 {
                active.over.push(owner);
            }
            active.focus = (mask & 2 != 0).then_some(owner);
            active.down = (mask & 4 != 0).then_some(owner);
            styles.post(&active);
            styles.collect(&mut t, false);
            let frame = disjoint::ordinary_pose(
                &mut t,
                at + Duration::from_millis(100 * u64::from(step)),
                doc(&fields(step, mask)),
                [120., 180.],
            );
            let bytes = frame.rasterize().unwrap();
            (frame, bytes, t.layers.frames[t.elements.ids[&4]].y)
        });
        assert!(pins[0].2 != pins[3].2 && pins[3].2 == pins[4].2 && pins[3].1 != pins[4].1);
        let mut enter = run.clone();
        enter[0] = 66;
        let mut wide = fields(4, 0);
        wide[3] = number(31, 65_537.);
        let out_of_bounds = keyframes(&[block(&fields(0, 0)), block(&wide)], 400., "linear", &[0]);
        for invalid in [enter, out_of_bounds] {
            let rejected = set(2, 7, block(&[vec![1, 0], vec![40, 1], invalid.clone()]));
            assert!(publisher.apply(&rejected, 1.).is_err());
            assert!(Tree::default().upload(&doc(&[invalid])).is_err());
        }
        for (frame, bytes, _) in pins {
            assert!(frame.rasterize().unwrap() == bytes);
        }
    }
}

#[test]
fn one_typography_clock_keeps_its_metrics_while_states_mask_the_sampled_color() {
    typography_clock(false, false);
}

#[test]
fn a_gradient_font_reflows_inherited_text_and_editor_carets_behind_solid_states() {
    typography_clock(true, false);
}

#[test]
fn a_paint_change_keeps_the_regular_strike_and_carets_behind_solid_states() {
    for ramp in [false, true] {
        typography_clock(ramp, true);
    }
}

fn typography_clock(ramp: bool, paired: bool) {
    use interaction::styles;
    let ink = |r, g, b| vec![17, 0, r, g, b];
    let fields = |step: u8, mask| {
        let color = match mask {
            1 => ink(0, 200, 0),
            3 => ink(20, 20, 200),
            7 => ink(200, 100, 0),
            _ if ramp && step != 0 => {
                let mut field = materials::gradient(
                    &[
                        [step * 50, 0, 200 - step * 50, 255],
                        [0, step * 50, 200 - step * 50, 255],
                    ],
                    90.,
                );
                field[0] = 17;
                field
            }
            _ => ink(step * 50, 0, 200 - step * 50),
        };
        let u = f64::from(step);
        [
            number(16, 10. + 3. * u),
            color,
            number(49, u / 2. - 1.),
            number(50, u),
        ]
        .into_iter()
        .chain(paired.then(|| number(35, 1. - u / 8.)))
        .collect::<Vec<_>>()
    };
    let doc = |attrs: &[Bytes], label| {
        upload(&[
            node(1, 3, block(&[&[px(1, 82.)][..], attrs].concat()), &[2, 6]),
            node(2, 7, block(&[vec![1, 0]]), &[3]),
            node(3, 5, text(label), &[]),
            node(
                6,
                10,
                block(&[px(1, 78.), px(2, 28.), text("Measure me")[2..].to_vec()]),
                &[],
            ),
        ])
    };
    let mut last = fields(4, 0);
    last.reverse();
    let owner_fields = |x| {
        let regular = [
            keyframes(&[block(&fields(0, 0)), block(&last)], 800., "linear", &[0]),
            state(46, &[ink(0, 200, 0)]),
            state(59, &[ink(20, 20, 200)]),
            state(60, &[ink(200, 100, 0)]),
        ];
        if paired {
            [
                &regular[..],
                &[number(31, x), sidebar::policy("move_x", 400., "linear")],
            ]
            .concat()
        } else {
            regular.to_vec()
        }
    };
    let wire = doc(&owner_fields(0.), "Alpha bravo");
    let at = Instant::now();
    for headroom in [0, 80] {
        let mut p = Publisher::new(headroom);
        let mut t = Tree::for_session(headroom);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        let key = select(&mut t);
        let k = t.elements.ids[&1];
        let owner = Attachment(k, t.elements.slots[k].attachment);
        t.refresh(120., 160., 1.).unwrap();
        t.seal().unwrap().size_frame.observe(at);
        t.motion_endpoints().observe(at);
        let authored = t.elements.attrs.authored(k);
        assert!(authored.motion_effect.samples_font_size());
        assert_eq!(authored.motion_effect.font_material(), ramp);
        if paired {
            assert!(authored.priced_group());
            let attrs = block(&[&[px(1, 82.)][..], &owner_fields(12.)].concat());
            p.apply(&set(1, 3, attrs), 1.)
                .unwrap()
                .install_at(&mut t, at);
        }
        let styles = styles::Inbox::default();
        let pins = [(0, 0), (1, 1), (2, 3), (3, 7), (3, 0)].map(|(step, mask)| {
            let time = at + Duration::from_millis(u64::from(step) * 200);
            let label = if step >= 2 {
                "Alpha gamma"
            } else {
                "Alpha bravo"
            };
            if step == 2 {
                p.apply(&set(3, 5, text(label)), 1.)
                    .unwrap()
                    .install_at(&mut t, time);
            }
            let mut active = styles::Selection::default();
            if mask & 1 != 0 {
                active.over.push(owner);
            }
            active.focus = (mask & 2 != 0).then_some(owner);
            active.down = (mask & 4 != 0).then_some(owner);
            styles.post(&active);
            styles.collect(&mut t, false);
            t.sample_motion(time);
            let mut plain = Tree::for_session(0);
            let sampled = fields(step, mask)
                .into_iter()
                .chain(paired.then(|| number(31, f64::from(step.min(2)) * 6.)))
                .collect::<Vec<_>>();
            Publisher::new(0)
                .apply(&doc(&sampled, label), 1.)
                .unwrap()
                .install(&mut plain);
            let other = select(&mut plain);
            for tree in [&mut t, &mut plain] {
                tree.refresh(120., 160., 1.).unwrap();
            }
            let reference = plain.seal().unwrap();
            let frame = t.seal().unwrap();
            frame.size_frame.observe(time);
            t.motion_endpoints().observe(time);
            assert_eq!(
                t.elements.attrs[k].offset, plain.elements.attrs[plain.elements.ids[&1]].offset,
                "{step} {mask} {ramp}"
            );
            (
                frame,
                reference.rasterize().unwrap(),
                carets(&reference, other),
            )
        });
        assert_ne!(pins[0].2, pins[3].2);
        assert_eq!(pins[3].2, pins[4].2);
        if ramp {
            for bad in [
                number(16, -1.),
                number(49, f64::INFINITY),
                number(50, f64::NAN),
            ] {
                let mut end = fields(4, 0);
                let tag = bad[0];
                *end.iter_mut().find(|f| f[0] == tag).unwrap() = bad;
                let run = keyframes(&[block(&fields(0, 0)), block(&end)], 800., "linear", &[0]);
                assert!(
                    p.apply(&set(1, 3, block(&[px(1, 82.), run.clone()])), 1.)
                        .is_err()
                );
                assert!(Tree::default().upload(&doc(&[run], "bad")).is_err());
            }
        }
        assert!(pins[3].1 != pins[4].1);
        for (i, (frame, pixels, picks)) in pins.into_iter().enumerate() {
            assert!(
                frame.rasterize().unwrap() == pixels,
                "sample {i}, gradient {ramp}, paired {paired}"
            );
            assert_eq!(carets(&frame, key), picks);
        }
    }
}

#[test]
fn a_sparse_first_reader_inherits_the_current_sample_without_ticking_an_empty_branch() {
    let at = Instant::now();
    let mid = at + Duration::from_millis(500);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let docs = |font: Bytes, added: bool| {
        let mut nodes = vec![
            node(1, 3, block(&[font]), &[2, 3]),
            node(2, 5, text("visible"), &[]),
            node(3, 3, block(&[]), &[4]),
            node(4, 4, block(&[]), if added { &[5] } else { &[] }),
        ];
        if added {
            nodes.push(node(5, 5, text("new"), &[]))
        }
        upload(&nodes)
    };
    p.apply(
        &docs(scalar_spec(16, &[10., 26.], 1000., "linear", &[0]), false),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    present_initial(&mut t, at, 150., 80., 1.);
    t.sample_motion(mid);
    t.refresh(150., 80., 1.).unwrap();
    assert!(
        !t.layers
            .trace
            .iter()
            .any(|&(p, id, _)| p == Pass::Context && matches!(id, 3 | 4))
    );
    p.apply(
        &patch(4, 4, &[edges(4, 4, &[5]), node(5, 5, text("new"), &[])]),
        1.,
    )
    .unwrap()
    .install_at(&mut t, mid);
    t.refresh(150., 80., 1.).unwrap();
    let mut d = Tree::default();
    d.upload(&docs(number(16, 18.), true)).unwrap();
    d.refresh(150., 80., 1.).unwrap();
    assert!(t.seal().unwrap().rasterize().unwrap() == d.seal().unwrap().rasterize().unwrap());
}

#[test]
fn hover_demand_does_not_leak_into_the_underlying_font_sample() {
    use interaction::styles::{Inbox, Selection};
    let doc = |font, hover| {
        upload(&[
            node(1, 3, block(&[px(1, 180.), px(2, 170.), font]), &[2, 3]),
            node(
                2,
                5,
                block(&[hover, text("text")[2..].to_vec(), vec![40, 1]]),
                &[],
            ),
            node(3, 4, nearby::chip(60., 10., [0, 0, 255], true), &[]),
        ])
    };
    let over = state(46, &[number(16, 64.)]);
    let wire = doc(
        scalar_spec(16, &[16., 48.], 100., "linear", &[0]),
        over.clone(),
    );
    let start = Instant::now();
    let mut r = Raster::with_tree(Tree::for_session(0));
    Publisher::new(0)
        .apply(&wire, 1.)
        .unwrap()
        .install_at(&mut r.tree, start);
    draw(&mut r);
    r.tree.motion_endpoints().observe(start);
    let key = r.target_at(3., 3.).unwrap().0;
    let styles = Inbox::default();
    for (ms, hover, size, reject) in [
        (50, false, 32., false),
        (50, true, 64., true),
        (50, false, 32., false),
        (50, true, 64., false),
        (75, true, 64., false),
        (75, false, 40., false),
        (100, false, 48., false),
    ] {
        let mut selection = Selection::default();
        if hover {
            selection.over.push(key);
        }
        styles.post(&selection);
        styles.collect(&mut r.tree, false);
        let now = start + Duration::from_millis(ms);
        r.tree.sample_motion(now);
        let mut plain = Raster::default();
        plain
            .tree
            .upload(&doc(number(16, size), over.clone()))
            .unwrap();
        draw(&mut plain);
        let y = bounds(&plain, 3).y + 3.;
        if reject {
            let old = r.pixels().to_vec();
            let previous = bounds(&r, 3).y + 3.;
            let result = r
                .prepare(180., 170., 1.)
                .unwrap()
                .submit(|candidate, reused| {
                    assert!(!reused && candidate == plain.pixels());
                    Err("not installed".into())
                });
            assert_eq!(result.unwrap_err(), "not installed");
            drop(r.tree.motion_endpoints());
            assert!(r.pixels() == old);
            assert_eq!(r.hit_at(3., previous), Some((3, 3., 3.)));
            assert_eq!(r.hit_at(3., y), None);
        } else {
            assert!(draw(&mut r) == plain.pixels());
            assert_eq!(bounds(&r, 2), bounds(&plain, 2));
            assert_eq!(r.hit_at(3., y), Some((3, 3., 3.)));
            r.tree.motion_endpoints().observe(now);
        }
        assert_eq!(r.tree.encode(), wire);
    }
    assert!(!r.tree.motion_active());
}
