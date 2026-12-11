//! The ordinary wrapped layout at each pixel pose is the placement oracle.
use super::*;
mod labels;
mod shares;

fn cell(width: Bytes, rgb: [u8; 3], run: Option<Bytes>) -> Bytes {
    block(
        &[width, px(2, 10.), color(rgb), vec![40, 1]]
            .into_iter()
            .chain(run)
            .collect::<Vec<_>>(),
    )
}
fn pool(widths: [Bytes; 2], animate: bool, fixed: f64) -> Bytes {
    let run = |start, ms| {
        animate.then(|| {
            keyframes(
                &[block(&[px(1, start)]), block(&[vec![1, 0]])],
                ms,
                "linear",
                &[0],
            )
        })
    };
    let [a, b] = widths;
    upload(&[
        node(
            1,
            2,
            block(&[px(1, 100.), px(2, 50.), number(4, 2.)]),
            &[2, 3, 4, 5, 6],
        ),
        node(2, 4, cell(a, [255, 0, 0], run(80., 1000.)), &[]),
        node(3, 4, cell(px(1, fixed), [0, 255, 0], None), &[]),
        node(4, 4, cell(b, [0, 0, 255], run(4., 2000.)), &[]),
        node(5, 4, cell(px(1, 70.), [255, 0, 255], None), &[]),
        node(6, 4, cell(vec![1, 0], [0, 255, 255], None), &[]),
    ])
}
fn compare(t: &mut Tree, at: Instant, scale: f32, plain: Bytes) -> paint::Scene {
    let mut reference = Tree::default();
    reference.upload_scaled(&plain, scale).unwrap();
    compare_tree(t, at, scale, reference)
}
fn compare_tree(t: &mut Tree, at: Instant, scale: f32, mut reference: Tree) -> paint::Scene {
    let (w, h) = (scale * 100., scale * 50.);
    reference.refresh(w, h, scale).unwrap();
    t.sample_motion(at);
    t.refresh(w, h, scale).unwrap();
    for (id, r) in reference.frames() {
        assert_eq!(t.layers.frames[t.elements.ids[&id]], r, "frame {id}");
    }
    let scene = t.seal().unwrap();
    let expected = reference.seal().unwrap();
    assert!(expected.rasterize().unwrap() == scene.rasterize().unwrap());
    for y in [2., 14., 26.] {
        for x in 0..w as usize {
            let pick = |s: &paint::Scene| {
                s.hits
                    .target_at(s.viewport, x as f32 + 0.5, y * scale)
                    .map(|(_, id, u, v)| (id, u, v))
            };
            assert_eq!(pick(&scene), pick(&expected));
        }
    }
    scene
}
#[test]
fn a_wrap_break_moves_between_two_running_fills_without_resetting_either_clock() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for scale in [1., 1.5] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&pool([vec![1, 0], vec![1, 0]], true, 40.), scale)
            .unwrap()
            .install_at(&mut t, start);
        let pose = |t: &mut Tree, ms, a, b, f| {
            compare(t, at(ms), scale, pool([px(1, a), px(1, b)], false, f))
        };
        shapes::FillShares::take_wrap_edges();
        let pin = pose(&mut t, 0, 80., 4., 40.);
        assert_eq!(shapes::FillShares::take_wrap_edges(), 17);
        let saved = pin.rasterize().unwrap();
        t.motion_endpoints().observe(start);
        for (ms, a, b, y3, y4) in [
            (500, 54., 10., 0., 12.),
            (1000, 28., 16., 0., 0.),
            (1250, 28., 19., 0., 0.),
        ] {
            if ms == 1000 {
                // A new block (same charge, different ink) is not a new operand.
                let update = set(3, 4, cell(px(1, 40.), [1, 255, 0], None));
                p.apply(&update, scale).unwrap().install_at(&mut t, at(ms));
                t.sample_motion(at(ms));
                t.refresh(100. * scale, 50. * scale, scale).unwrap();
                let s = t.seal().unwrap();
                assert_eq!(
                    &s.rasterize().unwrap()[4 * (33. * scale) as usize..][..4],
                    &[1, 255, 0, 255]
                );
                p.apply(&set(3, 4, cell(px(1, 40.), [0, 255, 0], None)), scale)
                    .unwrap()
                    .install_at(&mut t, at(ms));
            }
            drop(pose(&mut t, ms, a, b, 40.));
            assert_eq!(t.layers.frames[t.elements.ids[&3]].y, y3 * scale);
            assert_eq!(t.layers.frames[t.elements.ids[&4]].y, y4 * scale);
            t.motion_endpoints().observe(at(ms));
            assert!(t.motion_active());
        }
        assert_eq!(shapes::FillShares::take_wrap_edges(), 0);
        // Reoffer the line: goal (100-32-4)/2=32. The early finisher uses
        // only its peer's remaining 750ms. No new entrance or start receipt.
        p.apply(&set(3, 4, cell(px(1, 32.), [0, 255, 0], None)), scale)
            .unwrap()
            .install_at(&mut t, at(1250));
        for (ms, a, b) in [(1250, 28., 19.), (1625, 30., 25.5), (2000, 32., 32.)] {
            drop(pose(&mut t, ms, a, b, 32.));
            t.motion_endpoints().observe(at(ms));
        }
        assert!(!t.motion_active());
        drop(compare(
            &mut t,
            at(2100),
            scale,
            pool([vec![1, 0], vec![1, 0]], false, 32.),
        ));
        assert!(pin.rasterize().unwrap() == saved);
    }
}

#[test]
fn terminal_wrap_uses_fill_minima_not_the_sum_of_rounded_pixel_shares() {
    // Adding eleven f32 shares of 100 / 11 exceeds 100 by one ulp.
    let doc = |run: bool| {
        let ids: Vec<_> = (2..13).collect();
        let policy = keyframes(
            &[block(&[px(1, 1.)]), block(&[vec![1, 0]])],
            500.,
            "linear",
            &[0],
        );
        upload(
            &std::iter::once(node(1, 2, block(&[px(1, 100.)]), &ids))
                .chain(ids.iter().map(|&id| {
                    node(
                        id,
                        4,
                        cell(vec![1, 0], [100, id as u8, 0], run.then(|| policy.clone())),
                        &[],
                    )
                }))
                .collect::<Vec<_>>(),
        )
    };
    let epoch = Instant::now();
    let mut t = Tree::for_session(0);
    Publisher::new(0)
        .apply(&doc(true), 1.)
        .unwrap()
        .install_at(&mut t, epoch);
    present_initial(&mut t, epoch, 100., 50., 1.);
    drop(compare(
        &mut t,
        epoch + Duration::from_millis(500),
        1.,
        doc(false),
    ));
    assert_eq!(t.layers.frames[t.elements.ids[&12]].y, 0.);
}

#[test]
fn a_sparse_edit_cannot_add_a_dependent_or_unfunded_participant() {
    let full = pool([vec![1, 0], vec![1, 0]], true, 40.);
    let measured = storage::Storage::default();
    let cap = {
        let mut p = Publisher::with_storage(0, measured.clone());
        let _cold = p.apply(&full, 1.).unwrap();
        measured.workspace.bytes().0
    };
    let mut p =
        Publisher::with_storage(0, storage::Storage::with_limits(8 << 20, 2 * cap, 8 << 20));
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    p.apply(&full, 1.).unwrap().install_at(&mut t, start);
    let pin = compare(&mut t, start, 1., pool([px(1, 80.), px(1, 4.)], false, 40.));
    let saved = pin.rasterize().unwrap();
    let at = start + Duration::from_secs(2);
    // Dropping scenes until the first receipt must leave both clocks at zero.
    drop(compare(
        &mut t,
        at,
        1.,
        pool([px(1, 80.), px(1, 4.)], false, 40.),
    ));
    t.motion_endpoints().observe(at);
    assert!(
        p.apply(&set(3, 4, block(&[vec![1, 1], vec![2, 0]])), 1.)
            .is_err()
    );
    let third = keyframes(
        &[block(&[px(1, 40.)]), block(&[vec![1, 0]])],
        700.,
        "linear",
        &[0],
    );
    assert_eq!(
        p.apply(&set(3, 4, cell(vec![1, 0], [0, 255, 0], Some(third))), 1.)
            .err()
            .as_deref(),
        Some(storage::LIMIT)
    );
    assert!(t.encode() == full);
    drop(compare(
        &mut t,
        at + Duration::from_millis(500),
        1.,
        pool([px(1, 54.), px(1, 10.)], false, 40.),
    ));
    assert!(pin.rasterize().unwrap() == saved);
}

#[test]
fn a_sparse_charge_can_split_the_goal_line_without_restarting_either_run() {
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_millis(ms);
    p.apply(&pool([vec![1, 0], vec![1, 0]], true, 40.), 1.)
        .unwrap()
        .install_at(&mut t, epoch);
    present_initial(&mut t, epoch, 100., 50., 1.);
    // One joint goal of 28/28. Freeze the current 54/10 widths before the
    // edit separates the two goals: one full line, then a 13/13 split beside 70.
    let pin = compare(
        &mut t,
        at(500),
        1.,
        pool([px(1, 54.), px(1, 10.)], false, 40.),
    );
    let saved = pin.rasterize().unwrap();
    p.apply(&set(3, 4, cell(px(1, 110.), [0, 255, 0], None)), 1.)
        .unwrap()
        .install_at(&mut t, at(500));
    for (ms, a, b) in [
        (500, 54., 10.),
        (750, 77., 10.5),
        (1000, 100., 11.),
        (1500, 100., 12.),
        (2000, 100., 13.),
    ] {
        drop(compare(
            &mut t,
            at(ms),
            1.,
            pool([px(1, a), px(1, b)], false, 110.),
        ));
        t.motion_endpoints().observe(at(ms));
    }
    assert!(!t.motion_active());
    assert!(saved == pin.rasterize().unwrap());
}

#[test]
fn a_wrap_reoffer_preserves_the_remaining_easing_through_a_display_rebase() {
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&pool([vec![1, 0], vec![1, 0]], true, 40.), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let cubic = keyframes(
        &[block(&[px(1, 4.)]), block(&[vec![1, 0]])],
        2000.,
        "ease_in",
        &[0],
    );
    p.apply(&set(4, 4, cell(vec![1, 0], [0, 0, 255], Some(cubic))), 1.)
        .unwrap()
        .install_at(&mut t, start);
    present_initial(&mut t, start, 100., 50., 1.);
    // Quarter of B's time is only 1/64 of its eased width interval.
    let sample = |t: &mut Tree, ms, scale, a, b, f| {
        compare(t, at(ms), scale, pool([px(1, a), px(1, b)], false, f))
    };
    let pin = sample(&mut t, 500, 1., 54., 4.375, 40.);
    let pixels = pin.rasterize().unwrap();
    p.apply(&set(3, 4, cell(px(1, 110.), [0, 255, 0], None)), 1.)
        .unwrap()
        .install_at(&mut t, at(500));
    drop(sample(&mut t, 500, 2., 54., 4.375, 110.));
    // At halfway, the remaining eased fraction is (1/8 - 1/64)/(1 - 1/64).
    drop(sample(
        &mut t,
        1000,
        2.,
        100.,
        4.375 + (13. - 4.375) / 9.,
        110.,
    ));
    drop(sample(&mut t, 2000, 2., 100., 13., 110.));
    assert!(pin.rasterize().unwrap() == pixels);
}

#[test]
fn a_bound_image_charges_its_wrap_line_without_taking_a_fill_clock() {
    use crate::tree::tests::images::{GRID, WIDE, load, loader, path};
    const INVERSE: &str = "test_assets/alpha_inverse.png";
    let image = |file, h, pad: f64| {
        block(&[
            path(file),
            h,
            [3, 0].into_iter().chain(pad.to_be_bytes()).collect(),
            vec![40, 1],
        ])
    };
    let doc = |run: bool, a, b, file, h, pad| {
        let owner = |id, w, start, ms, color| {
            node(
                id,
                4,
                cell(
                    w,
                    color,
                    run.then(|| {
                        keyframes(
                            &[block(&[px(1, start)]), block(&[vec![1, 0]])],
                            ms,
                            "linear",
                            &[0],
                        )
                    }),
                ),
                &[],
            )
        };
        upload(&[
            node(
                1,
                2,
                block(&[px(1, 100.), px(2, 50.), number(4, 2.)]),
                &[2, 3, 4],
            ),
            owner(2, a, 80., 1000., [255, 0, 0]),
            node(3, 9, image(file, px(2, h), pad), &[]),
            owner(4, b, 4., 2000., [0, 0, 255]),
        ])
    };
    let epoch = Instant::now();
    let at = |ms| epoch + Duration::from_millis(ms);
    for scale in [1., 1.5] {
        let (mut t, mut p) = (Tree::for_session(0), Publisher::new(0));
        let mut l = loader();
        p.apply(&doc(true, vec![1, 0], vec![1, 0], GRID, 16., 2.), scale)
            .unwrap()
            .install_at(&mut t, epoch);
        let check = |t: &mut Tree, ms, a, b, file, bound, height, pad| {
            let mut plain = Tree::default();
            plain
                .upload_scaled(&doc(false, px(1, a), px(1, b), file, height, pad), scale)
                .unwrap();
            if bound {
                load(&mut plain, &mut loader());
            }
            compare_tree(t, at(ms), scale, plain)
        };
        let pin = check(&mut t, 0, 80., 4., GRID, false, 16., 2.);
        let pixels = pin.rasterize().unwrap();
        load(&mut t, &mut l);
        drop(check(&mut t, 0, 80., 4., GRID, true, 16., 2.));
        t.motion_endpoints().observe(epoch);
        // 12px of image at 5:3 plus 4px inset charges 24. Both fill goals are 36.
        drop(check(&mut t, 500, 58., 12., GRID, true, 16., 2.));
        shapes::FillShares::take_wrap_edges();
        p.apply(&set(3, 9, image(INVERSE, px(2, 16.), 2.)), scale)
            .unwrap()
            .install_at(&mut t, at(500));
        load(&mut t, &mut l);
        drop(check(&mut t, 500, 58., 12., INVERSE, true, 16., 2.));
        assert_eq!(
            shapes::FillShares::take_wrap_edges(),
            0,
            "same extent, new ink"
        );
        p.apply(&set(3, 9, image(GRID, px(2, 16.), 2.)), scale)
            .unwrap()
            .install_at(&mut t, at(550));
        let (ticket, req) = t.next_image().unwrap();
        p.apply(&set(3, 9, image(WIDE, px(2, 16.), 2.)), scale)
            .unwrap()
            .install_at(&mut t, at(600));
        assert!(!l.fulfill(req, |s| t.complete_image(&ticket, s)));
        drop(check(&mut t, 1000, 36., 20., INVERSE, true, 16., 2.));
        assert_eq!(
            shapes::FillShares::take_wrap_edges(),
            0,
            "requests do not change the charge"
        );
        t.motion_endpoints().observe(at(1000));
        load(&mut t, &mut l);
        // 2:1 replacement charges 28; the early finisher holds only until B's deadline.
        drop(check(&mut t, 1000, 36., 20., WIDE, true, 16., 2.));
        assert!(shapes::FillShares::take_wrap_edges() > 0);
        drop(check(&mut t, 1500, 35., 27., WIDE, true, 16., 2.));
        assert_eq!(shapes::FillShares::take_wrap_edges(), 0);
        // New independent height: 20px of image plus 4px inset charges 44.
        p.apply(&set(3, 9, image(WIDE, px(2, 24.), 2.)), scale)
            .unwrap()
            .install_at(&mut t, at(1500));
        drop(check(&mut t, 1500, 35., 27., WIDE, true, 24., 2.));
        drop(check(&mut t, 1750, 30.5, 26.5, WIDE, true, 24., 2.));
        assert!(
            p.apply(&set(3, 9, image(WIDE, vec![2, 0], 2.)), scale)
                .is_err()
        );
        drop(check(&mut t, 2000, 26., 26., WIDE, true, 24., 2.));
        t.motion_endpoints().observe(at(2000));
        assert!(!t.motion_active());
        assert!(pin.rasterize().unwrap() == pixels);
    }
}
