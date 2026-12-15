use super::*;

fn row(ids: &[u64], rgb: [u8; 3], duration: f64) -> Bytes {
    let mut enter = scalar_spec(35, &[0., 1.], duration, "linear", &[0]);
    enter[0] = 66;
    let leave = exit(scalar_spec(35, &[1., 0.], 100., "linear", &[0]));
    let card = block(&[px(1, 8.), px(2, 8.), vec![40, 1], enter, leave]);
    let child = nearby::chip(8., 8., rgb, true);
    let root = node(1, 1, block(&[px(1, 72.), px(2, 8.)]), ids);
    upload(
        &std::iter::once(root)
            .chain(ids.iter().flat_map(|&id| {
                [
                    node(id, 4, card.clone(), &[100 + id]),
                    node(100 + id, 4, child.clone(), &[]),
                ]
            }))
            .collect::<Vec<_>>(),
    )
}

fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(72., 8., 1.).unwrap();
    t.seal().unwrap()
}

fn expect(s: &paint::Scene, groups: &[(usize, [u8; 4], Option<u64>)]) {
    let pixels = s.rasterize().unwrap();
    let slots = groups
        .iter()
        .flat_map(|&(count, ink, first)| {
            (0..count).map(move |i| (ink, first.map(|id| id + i as u64)))
        })
        .chain(std::iter::repeat(([0; 4], None)));
    for (i, (ink, id)) in slots.take(9).enumerate() {
        let x = i * 8 + 3;
        assert_eq!(pixels.as_chunks::<4>().0[3 * 72 + x], ink, "slot {i}");
        let picked = s
            .hits
            .target_at(s.viewport, x as f32, 3.)
            .map(|(_, id, u, v)| (id, u, v));
        assert_eq!(picked, id.map(|id| (id, 3., 3.)), "slot {i}");
    }
}

fn cleanup(p: &mut Publisher, t: &mut Tree, at: Instant) {
    assert!(p.has_finished_exit());
    let mut d = p.cleanup(1., None).unwrap();
    while !d.apply_slice() {}
    d.check_extent().unwrap();
    let clean = d.publish();
    p.release(d, true);
    clean.install_at(t, at);
    p.collected();
    assert!(!p.has_finished_exit());
}

#[test]
fn replacing_64_font_sizes_retains_the_exiting_text_until_presentation() {
    let labels = |first: u64| {
        let ids = (first..first + 64).collect::<Vec<_>>();
        let root = node(1, 1, block(&[px(1, 2048.), px(2, 32.)]), &ids);
        upload(
            &std::iter::once(root)
                .chain(ids.iter().flat_map(|&id| {
                    let attrs = block(&[
                        px(1, 16.),
                        px(2, 32.),
                        number(16, 8. + id as f64 / 8.),
                        vec![40, 1],
                        fade(),
                    ]);
                    [
                        node(id, 4, attrs, &[id + 200]),
                        node(id + 200, 5, text("i"), &[]),
                    ]
                }))
                .collect::<Vec<_>>(),
        )
    };
    let frame = |t: &mut Tree, at| {
        t.sample_motion(at);
        t.refresh(2048., 32., 1.).unwrap();
        t.seal().unwrap()
    };
    let hit = |s: &Scene, x| s.hits.target_at(s.viewport, x, 3.).map(|(_, id, _, _)| id);
    let start = Instant::now();
    let end = start + Duration::from_millis(180);
    for headroom in [0, 80] {
        let mut p = Publisher::new(headroom);
        let mut t = Tree::for_session(headroom);
        p.apply(&labels(2), 1.).unwrap().install_at(&mut t, start);
        let old = frame(&mut t, start);
        let original = old.rasterize().unwrap();
        assert_eq!(t.layers.text.strikes.resident(), 64);
        assert!(original.iter().any(|&v| v != 0));
        t.motion_endpoints().observe(start);
        let next = labels(66);
        p.apply_with_frame(&at(next.clone(), 1), 1., None, old.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, start);
        let both = frame(&mut t, start);
        assert_eq!(t.layers.text.strikes.resident(), 128);
        t.motion_endpoints().observe(start);
        let half = frame(&mut t, start + Duration::from_millis(90));
        let terminal = frame(&mut t, end);
        t.motion_endpoints().observe(end);
        cleanup(&mut p, &mut t, end);
        let after = frame(&mut t, end);
        // The current table needs only the new readers and its bounded warm set.
        assert!((64..=72).contains(&t.layers.text.strikes.resident()));
        let mut cold = Tree::with_headroom(headroom);
        cold.upload(&next).unwrap();
        let replacement = frame(&mut cold, end).rasterize().unwrap();
        assert!(after.rasterize().unwrap() == replacement);
        assert!(old.rasterize().unwrap() == original);
        assert_eq!(hit(&old, 3.), Some(2));
        assert_eq!(hit(&after, 3.), Some(66));
        for (s, alpha) in [(&both, 255), (&half, 128), (&terminal, 0)] {
            let pixels = s.rasterize().unwrap();
            assert_eq!(hit(s, 3.), None);
            assert_eq!(hit(s, 1027.), Some(66));
            for ((row, old), new) in pixels
                .chunks_exact(8192)
                .zip(original.chunks_exact(8192))
                .zip(replacement.chunks_exact(8192))
            {
                assert!(row[4096..] == new[..4096]);
                assert!(
                    row[..4096]
                        .iter()
                        .zip(old)
                        .all(|(&v, &a)| (v as i32 - (i32::from(a) * alpha + 127) / 255).abs() <= 1)
                );
            }
        }
    }
}

#[test]
fn multiline_forms_fit_cold_and_during_replacement_with_pinned_readers() {
    let form = |first, n, exits: bool| {
        let ids = (first..first + n).collect::<Vec<_>>();
        let root = node(1, 3, block(&[px(1, 80.), px(2, 48.), vec![7, 1]]), &ids);
        let value = if exits {
            "a long line\n".repeat(32)
        } else {
            "a".to_owned()
        };
        let fields = [
            vec![1, 0],
            px(2, 24.),
            vec![56, 1],
            text(&value)[2..].to_vec(),
        ];
        let attrs = block(
            &fields
                .into_iter()
                .chain(exits.then(fade))
                .collect::<Vec<_>>(),
        );
        upload(
            &std::iter::once(root)
                .chain(ids.iter().map(|&id| node(id, 12, attrs.clone(), &[])))
                .collect::<Vec<_>>(),
        )
    };
    let start = Instant::now();
    let frame = |t: &mut Tree, ms| {
        t.sample_motion(start + Duration::from_millis(ms));
        t.refresh(80., 48., 1.).unwrap();
        t.seal().unwrap()
    };
    for (n, exits) in [(6, false), (8, false), (4, true)] {
        for headroom in [0, 80] {
            let mut p = Publisher::new(headroom);
            let mut t = Tree::for_session(headroom);
            let full = form(2, n, exits);
            p.apply_at(&full, 1., Some(48.))
                .unwrap()
                .install_at(&mut t, start);
            let old = frame(&mut t, 0);
            let pixels = old.rasterize().unwrap();
            t.motion_endpoints().observe(start);
            let next = form(20, n, exits);
            p.apply_with_frame(&at(next.clone(), 1), 1., Some(48.), old.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, start);
            let both = frame(&mut t, 0);
            t.motion_endpoints().observe(start);
            let half = frame(&mut t, 90);
            let terminal = frame(&mut t, 180);
            t.motion_endpoints()
                .observe(start + Duration::from_millis(180));
            if exits {
                cleanup(&mut p, &mut t, start + Duration::from_millis(180));
            }
            let after = frame(&mut t, 180);
            let mut cold = Tree::with_headroom(headroom);
            cold.upload(&next).unwrap();
            assert!(after.rasterize().unwrap() == frame(&mut cold, 0).rasterize().unwrap());
            assert!(old.rasterize().unwrap() == pixels);
            for s in [&both, &half, &terminal, &after] {
                assert_eq!(
                    s.navigation.as_ref().unwrap().tab(None, false).unwrap().id,
                    20
                );
            }
            if exits {
                assert!(half.rasterize().unwrap() != pixels);
                assert!(both.rasterize().unwrap() == pixels);
            }
        }
    }
}

#[test]
fn one_receipt_anchors_every_enter_and_exit_but_recycled_names_retire_independently() {
    let start = Instant::now();
    let ms = |n| start + Duration::from_millis(n);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&row(&[2, 3, 4, 5], [255, 0, 0], 100.), 1.)
        .unwrap()
        .install_at(&mut t, start);
    present_initial(&mut t, start, 72., 8., 1.);
    let old = draw(&mut t, ms(50));
    expect(&old, &[(4, [128, 0, 0, 128], Some(102))]);
    let cut = order(1, 1, &[]);
    p.apply_with_frame(&cut, 1., None, old.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(50));
    p.apply(&at(row(&[2, 3, 4, 5, 6], [0, 0, 255], 100.), 1), 1.)
        .unwrap()
        .install_at(&mut t, ms(50));
    let lost = draw(&mut t, ms(50));
    drop(t.motion_endpoints());
    let ready = draw(&mut t, ms(300));
    assert!(lost.rasterize().unwrap() == ready.rasterize().unwrap());
    let receipt = t.motion_endpoints();
    receipt.observe(ms(400));
    receipt.observe(ms(416));
    let half = draw(&mut t, ms(450));
    expect(
        &half,
        &[(4, [64, 0, 0, 64], None), (5, [0, 0, 128, 128], Some(102))],
    );
    for x in [3., 11., 19., 27.] {
        let old_key = old.hits.target_at(old.viewport, x, 3.).unwrap().0;
        assert!(!half.hits.has_target(old_key));
        assert!(half.hits.captured(old_key, x, 3.).is_none());
    }
    p.apply_with_frame(&cut, 1., None, half.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(450));
    let both = draw(&mut t, ms(450));
    expect(
        &both,
        &[(4, [64, 0, 0, 64], None), (5, [0, 0, 128, 128], None)],
    );
    t.motion_endpoints().observe(ms(450));
    let terminal = draw(&mut t, ms(500));
    expect(&terminal, &[(4, [0; 4], None), (5, [0, 0, 64, 64], None)]);
    assert!(!p.has_finished_exit());
    t.motion_endpoints().observe(ms(500));
    cleanup(&mut p, &mut t, ms(500));
    expect(&draw(&mut t, ms(500)), &[(5, [0, 0, 64, 64], None)]);
    assert!(t.motion_active());
    expect(&draw(&mut t, ms(550)), &[]);
    t.motion_endpoints().observe(ms(550));
    cleanup(&mut p, &mut t, ms(550));
    expect(&draw(&mut t, ms(600)), &[]);
    assert!(!t.motion_active());
    expect(&old, &[(4, [128, 0, 0, 128], Some(102))]);
    expect(
        &half,
        &[(4, [64, 0, 0, 64], None), (5, [0, 0, 128, 128], Some(102))],
    );
}

#[test]
fn retrying_a_refused_batch_preserves_the_survivors_captured_entrance() {
    let start = Instant::now();
    let ms = |n| start + Duration::from_millis(n);
    let storage = storage::Storage::default();
    let mut p = Publisher::with_storage(0, storage.clone());
    let mut t = Tree::for_session(0);
    let red = [255, 0, 0];
    p.apply(&row(&[2], red, 100.), 1.)
        .unwrap()
        .install_at(&mut t, start);
    present_initial(&mut t, start, 72., 8., 1.);
    let accepted = t.encode();
    let retry = at(row(&[2, 3, 4], red, 200.), 1);
    let quota = &storage.workspace;
    let pin = quota
        .reserve_inline(2 * quota.single_limit() - quota.bytes().0)
        .unwrap();
    for (n, a) in [(25, 64), (50, 128)] {
        assert_eq!(p.apply(&retry, 1.).err().as_deref(), Some(storage::BUSY));
        assert!(t.encode() == accepted);
        expect(&draw(&mut t, ms(n)), &[(1, [a, 0, 0, a], Some(102))]);
    }
    drop(pin);
    p.apply(&retry, 1.).unwrap().install_at(&mut t, ms(50));
    draw(&mut t, ms(50));
    t.motion_endpoints().observe(ms(80));
    for (n, a) in [(100, 26), (180, 128), (280, 255)] {
        expect(
            &draw(&mut t, ms(n)),
            &[
                (1, [255, 0, 0, 255], Some(102)),
                (2, [a, 0, 0, a], Some(103)),
            ],
        );
        t.motion_endpoints().observe(ms(n));
        assert_eq!(t.motion_active(), n < 280);
    }
}

#[test]
fn adjacent_fades_release_individual_column_slots_in_receipt_order() {
    let start = Instant::now();
    let ms = |m| start + Duration::from_millis(m);
    let ids = [2, 3, 4, 5, 6, 7, 8, 9];
    let root = node(1, 3, block(&[px(1, 100.), vec![2, 1]]), &ids);
    let rows = ids.map(|id| {
        let duration = match id {
            3 => 200.,
            4 => 100.,
            5 => 400.,
            _ => 1000.,
        };
        let policy = exit(scalar_spec(35, &[1., 0.], duration, "linear", &[0]));
        let owner = block(&[px(1, 100.), px(2, 20.), vec![40, 1], policy]);
        let rgb = match id {
            3 => [255, 0, 0],
            4 => [0, 255, 0],
            5 => [0, 0, 255],
            _ => [id as u8; 3],
        };
        [
            node(id, 4, owner, &[100 + id]),
            node(100 + id, 4, nearby::chip(80., 20., rgb, true), &[]),
        ]
    });
    let wire = upload(
        &std::iter::once(root)
            .chain(rows.into_iter().flatten())
            .collect::<Vec<_>>(),
    );
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
    let frame = |t: &mut Tree, at| {
        t.sample_motion(at);
        t.refresh(100., 180., 1.).unwrap();
        t.seal().unwrap()
    };
    let shown = frame(&mut t, start);
    t.motion_endpoints().observe(start);
    let pin = shown.rasterize().unwrap();
    let survivors = [2, 6, 7, 8, 9];
    p.apply_with_frame(&order(1, 3, &survivors), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, start);
    let check = |t: &Tree, s: &paint::Scene, departures: &[[u8; 4]]| {
        let live = |id: u64| ([id as u8, id as u8, id as u8, 255], Some(id));
        let slots = std::iter::once(live(2))
            .chain(departures.iter().map(|&ink| (ink, None)))
            .chain((6..=9).map(live))
            .chain(std::iter::repeat(([0; 4], None)));
        let pixels = s.rasterize().unwrap();
        assert_eq!(
            t.layers.frames[t.elements.ids[&1]].height,
            20. * (5 + departures.len()) as f32
        );
        for (i, (ink, id)) in slots.take(9).enumerate() {
            let y = 20 * i + 5;
            assert_eq!(pixels.as_chunks::<4>().0[y * 100 + 5], ink, "row {i}");
            if let Some(id) = id {
                assert_eq!(t.layers.frames[t.elements.ids[&id]].y, (20 * i) as f32);
            }
            for (x, delta) in [(5., 100), (95., 0)] {
                let hit = s
                    .hits
                    .target_at(s.viewport, x, y as f32)
                    .map(|(_, n, u, v)| (n, u, v));
                assert_eq!(hit, id.map(|n| (n + delta, x.into(), 5.)), "row {i}");
            }
        }
        for y in [25., 45., 65.] {
            for x in [5., 95.] {
                let key = shown.hits.target_at(shown.viewport, x, y).unwrap().0;
                assert!(!s.hits.has_target(key));
                assert!(s.hits.captured(key, x, y).is_none());
            }
        }
    };
    let parked = frame(&mut t, start);
    assert!(parked.rasterize().unwrap() == pin);
    check(
        &t,
        &parked,
        &[[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]],
    );
    t.motion_endpoints().observe(start);
    let red = [128, 0, 0, 128];
    let blue = [0, 0, 191, 191];
    let half = [0, 0, 128, 128];
    let gone = [0; 4];
    for (time, before, after) in [
        (100, &[red, gone, blue][..], &[red, blue][..]),
        (200, &[gone, half][..], &[half][..]),
        (400, &[gone][..], &[][..]),
    ] {
        let lost = frame(&mut t, ms(time));
        drop(t.motion_endpoints());
        check(&t, &lost, before);
        assert!(!p.has_finished_exit());
        let retry = frame(&mut t, ms(time));
        check(&t, &retry, before);
        t.motion_endpoints().observe(ms(time));
        cleanup(&mut p, &mut t, ms(time));
        let released = frame(&mut t, ms(time));
        check(&t, &released, after);
        assert_eq!(t.motion_active(), !after.is_empty());
        assert!(lost.rasterize().unwrap() == retry.rasterize().unwrap());
    }
    assert!(shown.rasterize().unwrap() == pin);
    assert!(parked.rasterize().unwrap() == pin);
}
