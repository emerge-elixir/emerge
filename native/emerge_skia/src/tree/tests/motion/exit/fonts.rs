use super::*;

fn solid([r, g, b]: [u8; 3]) -> Bytes {
    vec![17, 0, r, g, b]
}
fn ramp(colors: &[[u8; 4]], angle: f64) -> Bytes {
    let mut ink = materials::gradient(colors, angle);
    ink[0] = 17;
    ink
}
fn table(keys: &[Bytes]) -> Bytes {
    keyframes(
        &keys
            .iter()
            .map(|k| block(std::slice::from_ref(k)))
            .collect::<Vec<_>>(),
        100.,
        "linear",
        &[0],
    )
}
fn doc(parent: &[Bytes], fields: &[Bytes]) -> Bytes {
    upload(&[
        node(1, 4, block(parent), &[2]),
        node(2, 1, block(fields), &[3, 4]),
        node(3, 5, text("Hello"), &[]),
        node(4, 4, block(&[solid([0, 200, 0])]), &[5]),
        node(5, 5, text("fixed"), &[]),
    ])
}
fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(120., 28., 1.).unwrap();
    t.seal().unwrap()
}
fn reference(ink: Bytes) -> Bytes {
    let mut t = Tree::default();
    t.upload(&doc(&[], &[ink])).unwrap();
    draw(&mut t, Instant::now()).rasterize().unwrap()
}
#[test]
fn font_exits_start_at_black_or_installed_inherited_ink_and_keep_descendant_overrides() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let blue = solid([0, 0, 200]);
    let end = reference(blue.clone());
    assert!(end.chunks_exact(4).any(|p| p[1] > 100));
    assert!(end.chunks_exact(4).any(|p| p[2] > 100));
    for headroom in [0, 80] {
        for (parent, red) in [(vec![], 0), (vec![solid([200, 0, 0])], 200)] {
            let mut p = Publisher::new(headroom);
            let mut t = Tree::for_session(headroom);
            let policy = exit(table(&[solid([255; 3]), blue.clone()]));
            p.apply(&doc(&parent, &[policy]), 1.)
                .unwrap()
                .install_at(&mut t, at);
            let shown = draw(&mut t, at);
            let start = reference(solid([red, 0, 0]));
            assert_eq!(shown.rasterize().unwrap(), start);
            p.apply(&set(1, 4, block(&[solid([255; 3])])), 1.)
                .unwrap()
                .install_at(&mut t, ms(10));
            drop(draw(&mut t, ms(10)));
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, ms(20));
            let first = draw(&mut t, ms(20));
            t.motion_endpoints().observe(ms(20));
            let mid = draw(&mut t, ms(70));
            let last = draw(&mut t, ms(120));
            assert_eq!(first.rasterize().unwrap(), start);
            assert_eq!(
                mid.rasterize().unwrap(),
                reference(solid([red / 2, 0, 100]))
            );
            assert_eq!(last.rasterize().unwrap(), end);
            assert_eq!(shown.rasterize().unwrap(), start);
        }
    }
}

#[test]
fn a_fade_keeps_sampled_font_and_background_even_when_neither_is_an_exit_key() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for tag in [65, 66] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let mut run = keyframes(
            &[
                block(&[solid([200, 0, 0]), color([0, 200, 0])]),
                block(&[solid([0, 200, 0]), color([0, 0, 200])]),
            ],
            100.,
            "linear",
            &[0],
        );
        run[0] = tag;
        p.apply(&doc(&[], &[run, fade()]), 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, 120., 28., 1.);
        let shown = draw(&mut t, ms(50));
        assert_ne!(
            draw(&mut t, ms(75)).rasterize().unwrap(),
            shown.rasterize().unwrap()
        );
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(80));
        assert_eq!(
            draw(&mut t, ms(80)).rasterize().unwrap(),
            shown.rasterize().unwrap()
        );
    }
}

#[test]
fn font_background_and_border_have_independent_ink_when_a_local_run_is_cut() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let inks = |r, g, b| [solid([r, g, b]), color([b, r, g]), vec![15, 0, g, b, r]];
    let width = [vec![14, 0], 2f64.to_be_bytes().to_vec()].concat();
    let plain = |colors: [Bytes; 3]| {
        let mut t = Tree::default();
        let [fg, bg, border] = colors;
        t.upload(&doc(&[], &[width.clone(), fg, bg, border]))
            .unwrap();
        draw(&mut t, at).rasterize().unwrap()
    };
    let policy = exit(keyframes(
        &[block(&inks(0, 0, 0)), block(&inks(0, 0, 200))],
        100.,
        "linear",
        &[0],
    ));
    for tag in [65, 66] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let mut run = keyframes(
            &[block(&inks(200, 0, 0)), block(&inks(0, 200, 0))],
            100.,
            "linear",
            &[0],
        );
        run[0] = tag;
        p.apply(
            &doc(&[solid([255; 3])], &[width.clone(), run, policy.clone()]),
            1.,
        )
        .unwrap()
        .install_at(&mut t, at);
        present_initial(&mut t, at, 120., 28., 1.);
        let shown = draw(&mut t, ms(50));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(50));
        let first = draw(&mut t, ms(50));
        t.motion_endpoints().observe(ms(50));
        let half = draw(&mut t, ms(100));
        assert_eq!(
            draw(&mut t, ms(150)).rasterize().unwrap(),
            plain(inks(0, 0, 200))
        );
        assert_eq!(half.rasterize().unwrap(), plain(inks(50, 50, 100)));
        assert_eq!(first.rasterize().unwrap(), plain(inks(100, 100, 0)));
        assert_eq!(shown.rasterize().unwrap(), first.rasterize().unwrap());
    }
}

#[test]
fn inherited_stop_limits_are_rechecked_at_removal_and_can_be_retried() {
    let at = Instant::now();
    let mut p = Publisher::new(80);
    let mut t = Tree::for_session(80);
    let large = ramp(&[[200, 0, 0, 255]; 257], 0.);
    let valid = ramp(&[[200, 0, 0, 255]; 256], 0.);
    let policy = exit(table(&[solid([255; 3]), solid([0, 0, 200])]));
    let initial = doc(std::slice::from_ref(&large), std::slice::from_ref(&policy));
    let mut d = Tree::default();
    d.upload(&initial).unwrap();
    p.apply(&initial, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    for ink in [large.clone(), state(46, &[large])] {
        let bad = set(2, 1, block(&[ink, policy.clone()]));
        assert!(
            p.apply(&bad, 1.)
                .err()
                .unwrap()
                .contains("exceeds 256 stops")
        );
        assert!(d.patch(&bad).unwrap_err().contains("exceeds 256 stops"));
        assert_eq!(d.encode(), initial);
    }
    let remove = patch(2, 0, &[]);
    assert!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap()
            .contains("exceeds 256 stops")
    );
    p.apply(&set(1, 4, block(&[valid])), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let accepted = draw(&mut t, at);
    p.apply_with_frame(&remove, 1., None, accepted.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    assert_eq!(
        draw(&mut t, at).rasterize().unwrap(),
        shown.rasterize().unwrap()
    );
    t.motion_endpoints().observe(at);
    assert_eq!(
        draw(&mut t, at + Duration::from_millis(50))
            .rasterize()
            .unwrap(),
        reference(ramp(&[[100, 0, 100, 255]; 2], 0.))
    );
}

#[test]
fn enclosing_removal_freezes_a_departing_label_mid_crossfade() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let source = ramp(&[[255, 0, 0, 255], [255, 255, 0, 255]], 0.);
    let dest = ramp(
        &[[0, 0, 255, 255], [0, 255, 255, 255], [0, 0, 255, 255]],
        90.,
    );
    let policy = exit(table(&[solid([0; 3]), dest]));
    let tree = upload(&[
        node(1, 3, block(&[]), &[2]),
        node(2, 4, block(&[source, fade()]), &[3]),
        node(3, 4, block(&[policy]), &[4]),
        node(4, 5, text("Hello"), &[]),
    ]);
    p.apply(&tree, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    drop(draw(&mut t, at));
    t.motion_endpoints().observe(at);
    let half = draw(&mut t, ms(50));
    let pixels = half.rasterize().unwrap();
    assert!(pixels.chunks_exact(4).any(|p| p[0] > 100 && p[2] > 100));
    drop(draw(&mut t, ms(75)));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(80));
    assert_eq!(draw(&mut t, ms(80)).rasterize().unwrap(), pixels);
    assert_eq!(half.rasterize().unwrap(), pixels);
}

#[test]
fn an_inherited_animated_gradient_uses_the_installed_clock_even_for_a_new_exit_policy() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let a = ramp(&[[200, 0, 0, 255], [0, 200, 0, 255]], 0.);
    let b = ramp(&[[0, 0, 200, 255], [200, 0, 0, 255]], 90.);
    let c = ramp(
        &[[200, 200, 0, 255], [0, 100, 200, 255], [100, 0, 0, 255]],
        180.,
    );
    let displayed = reference(ramp(&[[100, 0, 100, 255], [100, 100, 0, 255]], 45.));
    let next = reference(b.clone());
    let end = reference(c.clone());
    for headroom in [0, 80] {
        let mut p = Publisher::new(headroom);
        let mut t = Tree::for_session(headroom);
        p.apply(&doc(&[table(&[a.clone(), b.clone()])], &[fade()]), 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, 120., 28., 1.);
        let shown = draw(&mut t, ms(50));
        assert_eq!(shown.rasterize().unwrap(), displayed);
        assert_ne!(draw(&mut t, ms(75)).rasterize().unwrap(), displayed);
        let policy = exit(table(&[a.clone(), b.clone(), c.clone()]));
        p.apply(&set(2, 1, block(&[solid([255; 3]), policy])), 1.)
            .unwrap()
            .install_at(&mut t, ms(80));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(90));
        let first = draw(&mut t, ms(90));
        t.motion_endpoints().observe(ms(100));
        let mid = draw(&mut t, ms(125));
        let cross = draw(&mut t, ms(175));
        let last = draw(&mut t, ms(200));
        assert_eq!(first.rasterize().unwrap(), displayed);
        assert_eq!(
            mid.rasterize().unwrap(),
            reference(ramp(&[[50, 0, 150, 255], [150, 50, 0, 255]], 67.5))
        );
        assert_eq!(last.rasterize().unwrap(), end);
        // Skia adjusts edge coverage for glyph contrast. Check paint where
        // the mask is opaque, not a blend of separately rasterized masks.
        let pixels = cross.rasterize().unwrap();
        let opaque = next
            .chunks_exact(4)
            .zip(end.chunks_exact(4))
            .zip(pixels.chunks_exact(4))
            .filter(|((a, b), c)| a[3] == 255 && b[3] == 255 && c[3] == 255 && a != b);
        assert!(opaque.clone().count() > 10);
        for ((a, b), c) in opaque {
            for i in 0..3 {
                let expected = (u16::from(a[i]) + u16::from(b[i])) / 2;
                assert!(
                    expected.abs_diff(u16::from(c[i])) <= 2,
                    "{a:?} -> {b:?}: {c:?}"
                );
            }
        }
        assert_eq!(shown.rasterize().unwrap(), displayed);
    }
}
