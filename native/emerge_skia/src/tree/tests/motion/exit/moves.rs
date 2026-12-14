//! An accepted move changes the offer, not the occurrence or its timeline.
use super::*;
use crate::tree::tests::{images, scrolling};

fn run(axis: u8, from: f64, to: f64, ms: f64) -> Bytes {
    keyframes(
        &[block(&[px(axis, from)]), block(&[px(axis, to)])],
        ms,
        "linear",
        &[0],
    )
}
fn draw(t: &mut Tree, at: Instant, scale: f32) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(200. * scale, 240. * scale, scale).unwrap();
    t.seal().unwrap()
}
fn install(t: &Tree, s: &paint::Scene, at: Instant) {
    s.size_frame.observe(at);
    t.motion_endpoints().observe(at);
}
fn cleanup(p: &mut Publisher, t: &mut Tree, at: Instant, scale: f32) -> paint::Scene {
    assert!(p.has_finished_exit());
    let mut d = p.cleanup(scale, None).unwrap();
    while !d.apply_slice() {}
    d.check_extent().unwrap();
    let next = d.publish();
    p.release(d, true);
    next.install_at(t, at);
    p.collected();
    let scene = draw(t, at, scale);
    assert!(!t.motion_active());
    assert!(!p.has_finished_exit());
    scene
}
fn start(wire: Bytes, at: Instant, scale: f32) -> (Tree, Publisher) {
    let (mut t, mut p) = (Tree::for_session(0), Publisher::new(0));
    p.apply(&wire, scale).unwrap().install_at(&mut t, at);
    let first = draw(&mut t, at, scale);
    install(&t, &first, at);
    (t, p)
}
fn ordinary(wire: Bytes, scale: f32) -> paint::Scene {
    let mut plain = Tree::default();
    plain.upload(&wire).unwrap();
    draw(&mut plain, Instant::now(), scale)
}
fn compare(actual: &paint::Scene, expected: &paint::Scene, scale: f32, removed: &[u64]) {
    let pixels = actual.rasterize().unwrap();
    let plain = expected.rasterize().unwrap();
    assert_eq!(pixels.len(), plain.len());
    if let Some(i) = pixels.iter().zip(&plain).position(|(a, b)| a != b) {
        panic!(
            "first pixel difference at byte {i}, scale {scale}: {} rather than {}",
            pixels[i], plain[i]
        );
    }
    for y in 0..(240. * scale) as usize {
        for x in 0..(200. * scale) as usize {
            let pick = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, x as f32 + 0.5, y as f32 + 0.5)
                    .map(|(_, i, u, v)| (i, u, v))
            };
            assert_eq!(
                pick(actual),
                pick(expected).filter(|(id, ..)| !removed.contains(id)),
                "at {x},{y}"
            );
        }
    }
}
fn marker(id: u64) -> Bytes {
    node(
        id,
        4,
        block(&[px(1, 32.), px(2, 8.), color([0, 0, 255]), vec![40, 1]]),
        &[],
    )
}

#[test]
fn a_running_box_becomes_a_float_or_switches_documents_at_its_deadline() {
    for axis in [1, 2] {
        for due in [false, true] {
            let card = |length, left: bool| {
                let a = [length, px(3 - axis, 40.), color([255, 0, 0]), vec![40, 1]];
                block(
                    &a.into_iter()
                        .chain(left.then_some(vec![5, 0]))
                        .collect::<Vec<_>>(),
                )
            };
            let doc = |length, edited: bool| {
                let (before, after): (&[u64], &[u64]) = match (due, edited) {
                    (false, _) => (&[2, 3, 5], &[]),
                    (true, false) => (&[2], &[3, 5]),
                    (true, true) => (&[], &[2, 3, 5]),
                };
                let paper = block(&[px(1, 128.), number(16, 12.)]);
                upload(&[
                    node(1, 3, block(&[]), &[10, 20]),
                    node(10, 8, paper.clone(), before),
                    node(2, 4, card(length, due || edited), &[]),
                    node(20, 8, paper, after),
                    node(3, 7, block(&[vec![1, 0], vec![40, 1]]), &[4]),
                    node(4, 5, text("AA BB CC DD EE FF GG HH II JJ KK"), &[]),
                    marker(5),
                ])
            };
            let at = Instant::now();
            let ms = |m| at + Duration::from_millis(m);
            let motion = run(axis, 20., 60., 1000.);
            let (mut t, mut p) = start(doc(motion.clone(), false), at, 1.);

            let shown = draw(&mut t, ms(500), 1.);
            install(&t, &shown, ms(500));
            let edit = if due {
                patch(
                    1,
                    1,
                    &[
                        edges(1, 3, &[10, 20]),
                        edges(10, 8, &[]),
                        edges(20, 8, &[2, 3, 5]),
                    ],
                )
            } else {
                set(2, 4, card(motion, true))
            };
            let when = if due { 1000 } else { 600 };
            p.apply(&edit, 1.).unwrap().install_at(&mut t, ms(when));
            drop(draw(&mut t, ms(when), 1.));
            drop(t.motion_endpoints());
            assert!(t.motion_active());
            compare(&shown, &ordinary(doc(px(axis, 40.), false), 1.), 1., &[]);
            let samples: &[(u64, f64)] = if due {
                &[(1050, 60.)]
            } else {
                &[(650, 46.), (1000, 60.)]
            };
            for &(m, length) in samples {
                let s = draw(&mut t, ms(m), 1.);
                compare(&s, &ordinary(doc(px(axis, length), true), 1.), 1., &[]);
                install(&t, &s, ms(m));

                assert_eq!(t.motion_active(), m < 1000);
            }
        }
    }
}

fn reparent() -> Bytes {
    patch(
        1,
        1,
        &[
            edges(1, 3, &[10, 20]),
            edges(10, 3, &[]),
            edges(20, 3, &[2, 5]),
        ],
    )
}
fn parents(moved: bool, align: u8) -> [Bytes; 3] {
    [
        node(1, 3, block(&[]), &[10, 20]),
        node(
            10,
            3,
            block(&[
                px(1, 190.),
                [vec![3, 0], 4f64.to_be_bytes().to_vec()].concat(),
                vec![30, align],
            ]),
            if moved { &[] } else { &[2] },
        ),
        node(
            20,
            3,
            block(&[px(1, 190.), vec![30, 2]]),
            if moved { &[2, 5] } else { &[5] },
        ),
    ]
}
fn inline(moved: bool, align: u8, width: Option<f64>) -> Bytes {
    let [root, left, right] = parents(moved, align);
    let paragraph = match width {
        None => block(&[
            px(1, 160.),
            run(1, 80., 160., 1000.),
            exit(run(1, 160., 80., 250.)),
            vec![40, 1],
        ]),
        Some(w) => block(&[px(1, w), vec![40, 1]]),
    };
    let uniform = |tag, v: f64| [vec![tag, 0], v.to_be_bytes().to_vec()].concat();
    let decoration = block(&[
        uniform(3, 3.),
        uniform(14, 2.),
        vec![15, 0, 0, 0, 255],
        uniform(13, 5.),
        color([255, 255, 255]),
        materials::shadow(3., 2., [255, 0, 0, 160]),
        vec![40, 1],
    ]);
    upload(&[
        root,
        left,
        right,
        node(2, 4, paragraph, &[6]),
        node(6, 7, block(&[vec![1, 0]]), &[3]),
        node(3, 4, decoration, &[4]),
        node(4, 5, text("AA BB CC DD EE FF GG HH II JJ KK LL"), &[]),
        marker(5),
    ])
}

#[test]
fn moving_a_decorated_paragraph_realigns_every_continuation_through_exit() {
    for (scale, align) in [(0.5, 0), (2., 1)] {
        let at = Instant::now();
        let ms = |m| at + Duration::from_millis(m);
        let (mut t, mut p) = start(inline(false, align, None), at, scale);
        let old = draw(&mut t, ms(500), scale);
        // A Paragraph cannot itself own this regular width. A refused edit
        // must not interrupt the enclosing El or replace the inline routes.
        install(&t, &old, ms(500));
        assert!(
            p.apply(&set(6, 7, block(&[run(1, 80., 160., 1000.)])), scale)
                .err()
                .unwrap()
                .contains("unsupported regular animation owner")
        );
        p.apply(&reparent(), scale)
            .unwrap()
            .install_at(&mut t, ms(600));
        drop(draw(&mut t, ms(600), scale));
        let plain = |moved, w| ordinary(inline(moved, align, Some(w)), scale);
        compare(&old, &plain(false, 120.), scale, &[]);
        let retry = draw(&mut t, ms(650), scale);
        compare(&retry, &plain(true, 132.), scale, &[]);
        let pixels = retry.rasterize().unwrap();
        assert!(pixels.as_chunks::<4>().0.contains(&[255, 255, 255, 255]));
        // A real continuation, not a single box stretched across the lines.
        let span_at = |y: usize| {
            (0..(160. * scale) as usize).any(|x| {
                retry
                    .hits
                    .target_at(retry.viewport, x as f32 + 0.5, y as f32 + 0.5)
                    .is_some_and(|h| h.1 == 3)
            })
        };
        assert!(span_at((12. * scale) as usize) && span_at((72. * scale) as usize));

        install(&t, &retry, ms(650));
        drop(retry);
        let end = draw(&mut t, ms(1000), scale);
        compare(&end, &plain(true, 160.), scale, &[]);
        install(&t, &end, ms(1000));
        assert!(!t.motion_active());
        p.apply_with_frame(&patch(2, 0, &[]), scale, None, end.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(1100));
        for (m, w) in [(1100, 160.), (1225, 120.), (1350, 80.), (1360, 80.)] {
            let ghost = draw(&mut t, ms(m), scale);
            compare(&ghost, &plain(true, w), scale, &[2, 3]);
            assert!(!p.has_finished_exit());
            if m == 1350 {
                drop(t.motion_endpoints());
            } else {
                install(&t, &ghost, ms(m));
            }
        }
        let clean = cleanup(&mut p, &mut t, ms(1361), scale);
        assert_eq!(
            clean
                .hits
                .target_at(clean.viewport, scale * 2., scale * 10.)
                .unwrap()
                .1,
            5
        );
        compare(&old, &plain(false, 120.), scale, &[]);
    }
}

fn pane(moved: bool, width: Option<f64>, value: &str) -> Bytes {
    let [root, left, right] = parents(moved, 0);
    let owner = match width {
        None => block(&[px(1, 160.), run(1, 80., 160., 1000.), fade()]),
        Some(w) => block(&[px(1, w)]),
    };
    upload(&[
        root,
        left,
        right,
        node(2, 4, owner, &[6]),
        node(
            6,
            3,
            block(&[vec![1, 0], px(2, 64.), vec![7, 1]]),
            &[3, 4, 7],
        ),
        node(
            3,
            9,
            block(&[
                images::path(images::GRID),
                vec![1, 0],
                px(2, 40.),
                vec![40, 1],
            ]),
            &[],
        ),
        node(
            4,
            10,
            block(&[vec![1, 0], px(2, 24.), text(value)[2..].to_vec()]),
            &[],
        ),
        node(
            7,
            4,
            block(&[vec![1, 0], px(2, 60.), color([0, 255, 0]), vec![40, 1]]),
            &[],
        ),
        marker(5),
    ])
}

#[test]
fn a_moved_pane_retries_with_current_image_editor_scroll_and_scale() {
    for scale in [0.5, 2.] {
        let at = Instant::now();
        let ms = |m| at + Duration::from_millis(m);
        let (mut t, mut p) = start(pane(false, None, "abc"), at, 1.);
        let old = draw(&mut t, ms(500), 1.);
        install(&t, &old, ms(500));
        let key = t.elements.ids[&4];
        let editor = Attachment(key, t.elements.slots[key].attachment);
        let endpoint = old.navigation.as_ref().unwrap().editor(editor).unwrap();
        let inbox = editor::Inbox::default();
        assert!(
            inbox
                .append(editor, endpoint, "!", ms(550), true, |_| ())
                .unwrap()
        );
        let (job, request) = t.next_image().unwrap();
        p.apply(&reparent(), scale)
            .unwrap()
            .install_at(&mut t, ms(600));
        assert!(inbox.collect(&mut t));
        assert_eq!(t.elements.editors[&key].value, "abc!");
        let mut loader = images::loader();
        assert!(loader.fulfill(request, |source| {
            assert!(source.dimensions().is_some());
            t.complete_image(&job, source)
        }));
        let scroll = |t: &mut Tree| assert!(scrolling::set_input(t, 6, [0., 0.2], 1, None));
        scroll(&mut t);
        drop(draw(&mut t, ms(600), scale));
        let before = ordinary(pane(false, Some(120.), "abc"), 1.);
        compare(&old, &before, 1., &[]);
        let retry = draw(&mut t, ms(750), scale);
        let mut cold = Tree::for_session(0);
        let mut writer = Publisher::new(0);
        writer
            .apply(&pane(true, Some(140.), "abc!"), scale)
            .unwrap()
            .install_at(&mut cold, at);
        images::load(&mut cold, &mut loader);
        drop(draw(&mut cold, at, scale));
        scroll(&mut cold);
        let expected = draw(&mut cold, at, scale);
        compare(&retry, &expected, scale, &[]);
        let nav = retry.navigation.as_ref().unwrap();
        assert!(std::sync::Arc::ptr_eq(
            endpoint,
            nav.editor(editor).unwrap()
        ));
        assert!(matches!(
            nav.pick(editor, [155., 5.], false, false),
            Some(editor::Pick::Caret(4, false))
        ));
        assert_eq!(
            t.layers.scroll.view(t.elements.ids[&6]).offset()[1],
            12. * scale
        );
        install(&t, &retry, ms(750));
        p.apply_with_frame(&patch(2, 0, &[]), scale, None, retry.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(760));
        let ghost = draw(&mut t, ms(760), scale);
        compare(&ghost, &expected, scale, &[3, 7]);
        assert!(
            ghost
                .navigation
                .as_ref()
                .is_none_or(|n| n.editor(editor).is_none())
        );
        assert!(ghost.hits.captured(editor, 0., 0.).is_none());
        compare(&old, &before, 1., &[]);
    }
}

#[test]
fn a_moved_fill_retries_the_cut_and_terminal_from_its_new_installed_lane() {
    for (axis, kind) in [(1, 1), (2, 3)] {
        let root = 4 - kind;
        let cross = px(3 - axis, 24.);
        let fill = vec![axis, 0];
        let card = |length, policy| {
            block(&[
                length,
                cross.clone(),
                color([255, 0, 0]),
                vec![40, 1],
                policy,
            ])
        };
        let peer = block(&[fill.clone(), cross.clone(), color([0, 0, 255]), vec![40, 1]]);
        let doc = |moved: bool, owner: Option<Bytes>| {
            let first: &[u64] = if moved { &[3] } else { &[2, 3] };
            let second: &[u64] = if moved && owner.is_some() {
                &[2, 5]
            } else {
                &[5]
            };
            let rows = [
                node(
                    1,
                    root,
                    block(&[px(axis, 200.), px(3 - axis, 48.)]),
                    &[10, 20],
                ),
                node(10, kind, block(&[px(axis, 200.), cross.clone()]), first),
                node(20, kind, block(&[px(axis, 120.), cross.clone()]), second),
                node(3, 4, peer.clone(), &[]),
                node(5, 4, peer.clone(), &[]),
            ];
            upload(
                &rows
                    .into_iter()
                    .chain(owner.map(|a| node(2, 4, a, &[])))
                    .collect::<Vec<_>>(),
            )
        };
        for scale in [0.5, 2.] {
            let expected =
                |moved, w| ordinary(doc(moved, Some(card(px(axis, w), number(35, 1.)))), scale);
            let at = Instant::now();
            let ms = |m| at + Duration::from_millis(m);
            let keys = keyframes(
                &[block(&[px(axis, 40.)]), block(std::slice::from_ref(&fill))],
                1000.,
                "linear",
                &[0],
            );
            // Install an exit owner before replacing its fade with a shrink.
            let live = block(&[
                fill.clone(),
                cross.clone(),
                color([255, 0, 0]),
                vec![40, 1],
                keys,
                fade(),
            ]);
            let (mut t, mut p) = start(doc(false, Some(live)), at, scale);
            let old = draw(&mut t, ms(500), scale);
            install(&t, &old, ms(500));
            let edit = patch(
                1,
                1,
                &[
                    edges(1, root, &[10, 20]),
                    edges(10, kind, &[3]),
                    edges(20, kind, &[2, 5]),
                ],
            );
            p.apply(&edit, scale).unwrap().install_at(&mut t, ms(600));
            let moved = draw(&mut t, ms(600), scale);
            // Phase 0.6 against 60, not 100 or the last installed 70.
            compare(&moved, &expected(true, 52.), scale, &[]);
            install(&t, &moved, ms(600));
            let shrink = card(px(axis, 1.), exit(run(axis, 1., 0., 400.)));
            p.apply(&set(2, 4, shrink), scale)
                .unwrap()
                .install_at(&mut t, ms(650));
            p.apply_with_frame(&patch(2, 0, &[]), scale, None, moved.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, ms(700));
            let mut shown = moved;
            for (m, w) in [(700, 52.), (900, 26.), (1100, 0.)] {
                if m != 900 {
                    t.sample_motion(ms(m));
                    assert!(t.layout(200. * scale, 240. * scale, f32::MAX).is_err());
                    let (previous, hidden): (_, &[u64]) =
                        if m == 700 { (52., &[]) } else { (26., &[2]) };
                    compare(&shown, &expected(true, previous), scale, hidden);
                    assert!(!p.has_finished_exit());
                }
                shown = draw(&mut t, ms(m), scale);
                compare(&shown, &expected(true, w), scale, &[2]);
                assert!(!p.has_finished_exit());
                install(&t, &shown, ms(m));
            }
            let clean = cleanup(&mut p, &mut t, ms(1101), scale);
            compare(&clean, &ordinary(doc(true, None), scale), scale, &[]);
            compare(&old, &expected(false, 70.), scale, &[]);
        }
    }
}

#[test]
fn a_moved_document_can_retire_into_a_same_name_run_after_failed_cleanup_layout() {
    use crate::tree::tests::nearby::{chip, mounted};
    for kind in [2, 8] {
        let doc = |moved: bool, pose: Option<(f64, f64)>| {
            let [root, left, right] = parents(moved, 0);
            let owner = match pose {
                None => block(&[px(1, 160.), px(2, 80.), run(1, 80., 160., 1000.), fade()]),
                Some((width, alpha)) => block(&[px(1, width), px(2, 80.), number(35, alpha)]),
            };
            let picture = [
                images::path("test_assets/single_axis_wide.svg"),
                px(1, 40.),
                px(2, 20.),
                vec![40, 1],
            ];
            let picture = block(
                &picture
                    .into_iter()
                    .chain((kind == 8).then_some(vec![5, 0]))
                    .collect::<Vec<_>>(),
            );
            upload(&[
                root,
                left,
                right,
                mounted(node(2, 4, owner, &[6]), &[(6, 7)]),
                node(6, kind, block(&[vec![1, 0], number(16, 12.)]), &[3, 4, 8]),
                node(3, 9, picture, &[]),
                node(
                    4,
                    5,
                    block(&[text("First label")[2..].to_vec(), vec![40, 1]]),
                    &[],
                ),
                node(
                    8,
                    5,
                    block(&[text("Second label")[2..].to_vec(), vec![40, 1]]),
                    &[],
                ),
                node(7, 4, chip(10., 10., [255, 0, 255], true), &[]),
                marker(5),
            ])
        };
        for scale in [0.5, 2.] {
            let at = Instant::now();
            let ms = |m| at + Duration::from_millis(m);
            let plain = |alpha| {
                let mut t = Tree::default();
                t.upload_scaled(&doc(true, Some((128., alpha))), scale)
                    .unwrap();
                images::load(&mut t, &mut images::loader());
                draw(&mut t, at, scale)
            };
            let (mut t, mut p) = start(doc(false, None), at, scale);
            images::load(&mut t, &mut images::loader());
            let old = draw(&mut t, ms(500), scale);
            install(&t, &old, ms(500));
            p.apply(&reparent(), scale)
                .unwrap()
                .install_at(&mut t, ms(600));
            let moved = draw(&mut t, ms(600), scale);
            install(&t, &moved, ms(600));
            let full = plain(1.);
            compare(&moved, &full, scale, &[]);
            let prior = t.elements.ids[&2];
            let ids = [3, 4, 8, 7];
            let targets = ids.map(|id| {
                let k = t.elements.ids[&id];
                Attachment(k, t.elements.slots[k].attachment)
            });
            assert!(targets.iter().all(|&a| moved.hits.has_target(a)));
            assert!(
                moved
                    .rasterize()
                    .unwrap()
                    .as_chunks::<4>()
                    .0
                    .contains(&[255, 0, 0, 255])
            );
            // An open issued while the picture was live finishes during the fade.
            t.refresh_images();
            let (ticket, _) = t.next_image().unwrap();
            p.apply_with_frame(&patch(2, 0, &[]), scale, None, moved.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, ms(700));
            assert!(t.layout(200. * scale, 240. * scale, f32::MAX).is_err());
            let mut shown = moved.clone();
            for (m, alpha, observe) in [
                (700, 1., true),
                (790, 0.5, true),
                (835, 0.25, true),
                (880, 0., false),
                (880, 0., true),
            ] {
                let ghost = draw(&mut t, ms(m), scale);
                compare(&ghost, &plain(alpha), scale, &ids);
                assert!(targets.iter().all(|&a| !ghost.hits.has_target(a)));
                assert!(!p.has_finished_exit());
                if observe {
                    install(&t, &ghost, ms(m));
                    shown = ghost;
                } else {
                    drop(t.motion_endpoints());
                    compare(&shown, &plain(0.25), scale, &ids);
                }
                if m == 790 {
                    use crate::raster_assets::{Input, Request, digest};
                    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="20"><rect width="80" height="20" fill="lime"/></svg>"#;
                    let bytes = Input::Bytes(digest(svg), t.input_budget.copy(svg).unwrap());
                    assert!(!images::loader().fulfill(Request::Open(bytes, true), |s| {
                        assert_eq!(s.dimensions(), Some((80., 20.)));
                        t.complete_image(&ticket, s)
                    }));
                    t.refresh_images();
                    assert!(t.next_image().is_none());
                }
            }
            assert!(p.has_finished_exit());
            let fresh = |length| {
                node(
                    2,
                    4,
                    block(&[length, px(2, 24.), color([0, 255, 0]), vec![40, 1]]),
                    &[],
                )
            };
            let mount = patch(
                20,
                20,
                &[edges(20, 3, &[2, 5]), fresh(run(1, 80., 160., 1000.))],
            );
            p.apply(&mount, scale).unwrap().install_at(&mut t, ms(881));
            assert_ne!(t.elements.ids[&2], prior);
            assert!(t.layout(200. * scale, 240. * scale, f32::MAX).is_err());
            compare(&shown, &plain(0.), scale, &ids);
            for (m, w) in [(1000, 80.), (1500, 120.), (2000, 160.)] {
                let s = draw(&mut t, ms(m), scale);
                let [root, left, right] = parents(true, 0);
                let wire = upload(&[root, left, right, fresh(px(1, w)), marker(5)]);
                compare(&s, &ordinary(wire, scale), scale, &[]);
                assert!(targets.iter().all(|&a| !s.hits.has_target(a)));
                install(&t, &s, ms(m));
                assert_eq!(t.motion_active(), m < 2000);
                assert!(!p.has_finished_exit());
            }
            compare(&moved, &full, scale, &[]);
        }
    }
}
