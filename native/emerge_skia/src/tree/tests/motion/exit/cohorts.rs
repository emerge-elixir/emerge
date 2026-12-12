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
