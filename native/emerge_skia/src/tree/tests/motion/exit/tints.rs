use super::*;
use crate::tree::tests::images::{inline_source, load, loader, path};
use materials::gradient;

const MASK: &str = "test_assets/gradient_mask.svg";
const OVERLAP: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="4"><rect width="6" height="4" fill="red" opacity="0.5"/><rect x="2" width="6" height="4" fill="blue" opacity="0.5"/></svg>"#;
fn solid(rgba: [u8; 4]) -> Bytes {
    [vec![63, 1], rgba.to_vec()].concat()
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
fn art(src: Bytes, fields: &[Bytes]) -> Bytes {
    block(
        &[
            &[src, px(1, 40.), px(2, 32.), vec![40, 1]][..],
            fields,
            &[vec![64, 1]],
        ]
        .concat(),
    )
}
fn doc(attrs: Bytes) -> Bytes {
    upload(&[node(1, 3, block(&[]), &[2]), node(2, 9, attrs, &[])])
}
fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(40., 32., 1.).unwrap();
    t.seal().unwrap()
}
fn still(attrs: Bytes) -> paint::Scene {
    let mut t = Tree::default();
    t.upload(&doc(attrs)).unwrap();
    load(&mut t, &mut loader());
    draw(&mut t, Instant::now())
}
fn check_blend(frame: &paint::Scene, from: &[u8], to: &[u8], quarters: u16) {
    for (i, ((a, b), c)) in from
        .iter()
        .zip(to)
        .zip(frame.rasterize().unwrap())
        .enumerate()
    {
        let expected = ((4 - quarters) * u16::from(*a) + quarters * u16::from(*b) + 2) / 4;
        assert!(
            expected.abs_diff(u16::from(c)) <= 2,
            "channel {i}: {a} -> {b} at {quarters}/4: {c} instead of {expected}"
        );
    }
}
#[test]
fn untinted_exits_blend_the_composited_picture_once_and_pin_its_installed_source() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let tint = gradient(&[[255, 0, 100, 255], [0, 255, 255, 95]], 90.);
    for headroom in [0, 80] {
        for (src, to, extra) in [
            (path(MASK), tint.clone(), vec![]),
            (
                inline_source(OVERLAP, true),
                solid([0, 200, 0, 110]),
                vec![],
            ),
            (
                inline_source(OVERLAP, true),
                tint.clone(),
                vec![number(35, 0.5), color([50, 10, 20]), vec![54, 1]],
            ),
        ] {
            let refreshable = src == path(MASK);
            let front = still(art(src.clone(), &extra));
            let end = still(art(
                src.clone(),
                &[extra.clone(), vec![to.clone()]].concat(),
            ));
            let before = front.rasterize().unwrap();
            let after = end.rasterize().unwrap();
            assert_ne!(before, after);
            let policy = exit(table(&[solid([255; 4]), to]));
            let attrs = art(src, &[extra, vec![policy]].concat());
            assert_eq!(still(attrs.clone()).rasterize().unwrap(), before);
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            p.apply(&doc(attrs), 1.).unwrap().install_at(&mut t, at);
            load(&mut t, &mut loader());
            let shown = draw(&mut t, at);
            t.refresh_images();
            let stale = t.next_image();
            assert_eq!(stale.is_some(), refreshable);
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            if let Some((ticket, _)) = stale {
                assert!(!t.complete_image(&ticket, crate::raster_assets::Source::Failed));
            }
            let first = draw(&mut t, at);
            t.motion_endpoints().observe(at);
            let quarter = draw(&mut t, ms(25));
            let half = draw(&mut t, ms(50));
            let last = draw(&mut t, ms(100));
            assert_eq!(first.rasterize().unwrap(), before);
            assert_eq!(last.rasterize().unwrap(), after);
            check_blend(&quarter, &before, &after, 1);
            check_blend(&half, &before, &after, 2);
            assert_eq!(
                first.dither_policy().unwrap(),
                front.dither_policy().unwrap()
            );
            assert_eq!(last.dither_policy().unwrap(), end.dither_policy().unwrap());
            if refreshable {
                assert_eq!(
                    half.dither_policy().unwrap(),
                    front.dither_policy().unwrap()
                );
            }
            assert!(shown.hits.target_at(shown.viewport, 10., 10.).is_some());
            assert!(half.hits.target_at(half.viewport, 10., 10.).is_none());
            assert_eq!(shown.rasterize().unwrap(), before);
        }
    }
}

#[test]
fn a_parent_cut_keeps_the_installed_untinted_share_and_ignores_later_samples() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let tint = solid([0, 200, 0, 110]);
    let policy = exit(table(&[solid([255; 4]), tint.clone()]));
    let svg = art(inline_source(OVERLAP, true), &[policy]);
    let tree = upload(&[
        node(1, 3, block(&[]), &[2]),
        node(2, 4, block(&[fade()]), &[3]),
        node(3, 9, svg, &[]),
    ]);
    p.apply(&tree, 1.).unwrap().install_at(&mut t, at);
    load(&mut t, &mut loader());
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    drop(draw(&mut t, at));
    t.motion_endpoints().observe(at);
    let half = draw(&mut t, ms(50));
    let end = still(art(inline_source(OVERLAP, true), &[tint]));
    check_blend(
        &half,
        &shown.rasterize().unwrap(),
        &end.rasterize().unwrap(),
        2,
    );
    let pixels = half.rasterize().unwrap();
    assert_ne!(draw(&mut t, ms(75)).rasterize().unwrap(), pixels);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(80));
    assert_eq!(draw(&mut t, ms(80)).rasterize().unwrap(), pixels);
    assert_eq!(half.rasterize().unwrap(), pixels);
}

#[test]
fn a_new_tint_policy_cannot_recolor_an_installed_image_or_an_oversized_gradient() {
    let at = Instant::now();
    let mut t = Tree::for_session(80);
    let mut p = Publisher::new(80);
    let mut d = Tree::default();
    let large = gradient(&[[255, 0, 0, 255]; 257], 0.);
    let valid = gradient(&[[255, 0, 0, 255]; 256], 0.);
    let tint = solid([0, 0, 200, 255]);
    let policy = exit(table(&[solid([255; 4]), tint.clone()]));
    let initial = doc(block(&[path(MASK), px(1, 40.), px(2, 32.), fade()]));
    d.upload(&initial).unwrap();
    p.apply(&initial, 1.).unwrap().install_at(&mut t, at);
    load(&mut t, &mut loader());
    let image = draw(&mut t, at);
    let before = image.rasterize().unwrap();
    for fields in [
        vec![policy.clone(), large.clone()],
        vec![state(46, std::slice::from_ref(&large)), policy.clone()],
        vec![exit(table(&[tint.clone(), large.clone()]))],
    ] {
        let bad = set(2, 9, art(path(MASK), &fields));
        assert!(
            p.apply(&bad, 1.)
                .err()
                .unwrap()
                .contains("exceeds 256 stops")
        );
        assert!(d.patch(&bad).unwrap_err().contains("exceeds 256 stops"));
        assert_eq!(d.encode(), initial);
    }
    let show = |p: &mut Publisher, t: &mut Tree, fields: &[Bytes]| {
        p.apply(&set(2, 9, art(path(MASK), fields)), 1.)
            .unwrap()
            .install_at(t, at);
        if t.needs_images() {
            load(t, &mut loader());
        }
        draw(t, at)
    };
    let oversized = show(&mut p, &mut t, &[large, fade()]);
    let accepted = show(&mut p, &mut t, &[valid, policy]);
    let remove = patch(2, 0, &[]);
    for (scene, reason) in [
        (&image, "requires svg/2"),
        (&oversized, "exceeds 256 stops"),
    ] {
        assert!(
            p.apply_with_frame(&remove, 1., None, scene.exit_frame.clone())
                .err()
                .unwrap()
                .contains(reason)
        );
    }
    p.apply_with_frame(&remove, 1., None, accepted.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    assert_eq!(
        draw(&mut t, at).rasterize().unwrap(),
        accepted.rasterize().unwrap()
    );
    t.motion_endpoints().observe(at);
    let half = still(art(path(MASK), &[solid([128, 0, 100, 255])]));
    assert_eq!(
        draw(&mut t, at + Duration::from_millis(50))
            .rasterize()
            .unwrap(),
        half.rasterize().unwrap()
    );
    assert_eq!(image.rasterize().unwrap(), before);
}

#[test]
fn long_tints_validate_every_row_and_only_the_first_segment_uses_original_colors() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let red = solid([200, 0, 0, 255]);
    let blue = gradient(&[[0, 0, 200, 255]; 256], 0.);
    let tree = |index, ink| {
        let mut keys = vec![red.clone(); 33];
        keys[index] = ink;
        let rows = keys.into_iter().map(|k| block(&[k])).collect::<Vec<_>>();
        doc(art(
            path(MASK),
            &[exit(keyframes(&rows, 320., "linear", &[0]))],
        ))
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let mut d = Tree::default();
    let bad = tree(1, blue.clone());
    assert!(p.apply(&bad, 1.).err().unwrap().contains("stride"));
    assert!(d.upload(&bad).unwrap_err().contains("stride"));
    let valid = tree(32, blue.clone());
    d.upload(&valid).unwrap();
    p.apply(&valid, 1.).unwrap().install_at(&mut t, at);
    load(&mut t, &mut loader());
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    drop(draw(&mut t, at));
    t.motion_endpoints().observe(at);
    let first = draw(&mut t, ms(5));
    let key = draw(&mut t, ms(10));
    let last = draw(&mut t, ms(315));
    let end = draw(&mut t, ms(320));
    let reference = |ink| still(art(path(MASK), &[ink])).rasterize().unwrap();
    let expected = reference(red);
    check_blend(&first, &shown.rasterize().unwrap(), &expected, 2);
    assert_eq!(key.rasterize().unwrap(), expected);
    assert_eq!(
        last.rasterize().unwrap(),
        reference(solid([100, 0, 100, 255]))
    );
    assert_eq!(end.rasterize().unwrap(), reference(blue));
}

#[test]
fn an_interrupted_solid_tint_lifts_to_every_destination_stop_even_when_transparent() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let end = gradient(&[[200, 0, 0, 200], [0, 200, 0, 200], [0, 0, 200, 200]], 90.);
    for alpha in [0, 100] {
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        let run = table(&[solid([0, 0, 0, alpha]), solid([0, 0, 200, alpha])]);
        let policy = exit(table(&[solid([255; 4]), end.clone()]));
        p.apply(&doc(art(path(MASK), &[run, policy])), 1.)
            .unwrap()
            .install_at(&mut t, at);
        load(&mut t, &mut loader());
        present_initial(&mut t, at, 40., 32., 1.);
        let shown = draw(&mut t, ms(50));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(50));
        assert_eq!(
            draw(&mut t, ms(50)).rasterize().unwrap(),
            shown.rasterize().unwrap()
        );
        t.motion_endpoints().observe(ms(50));
        let a = 100 + alpha / 2;
        let mid = gradient(&[[100, 0, 50, a], [0, 100, 50, a], [0, 0, 150, a]], 90.);
        assert_eq!(
            draw(&mut t, ms(100)).rasterize().unwrap(),
            still(art(path(MASK), &[mid])).rasterize().unwrap()
        );
    }
}

#[test]
fn interrupted_tints_follow_the_installed_gradient_then_crossfade_unlike_keys() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let a = gradient(&[[200, 0, 0, 255], [0, 200, 0, 155]], 0.);
    let b = gradient(&[[0, 0, 200, 255], [200, 0, 0, 255]], 90.);
    let c = gradient(
        &[[255, 0, 0, 255], [0, 255, 0, 155], [0, 0, 255, 255]],
        180.,
    );
    let reference = |ink: Bytes| still(art(path(MASK), &[ink])).rasterize().unwrap();
    let displayed = reference(gradient(&[[100, 0, 100, 255], [100, 100, 0, 205]], 45.));
    let mid = reference(gradient(&[[50, 0, 150, 255], [150, 50, 0, 230]], 67.5));
    let next = reference(b.clone());
    let end = reference(c.clone());
    for headroom in [0, 80] {
        let mut t = Tree::for_session(headroom);
        let mut p = Publisher::new(headroom);
        let initial = art(path(MASK), &[table(&[a.clone(), b.clone()]), fade()]);
        p.apply(&doc(initial), 1.).unwrap().install_at(&mut t, at);
        load(&mut t, &mut loader());
        present_initial(&mut t, at, 40., 32., 1.);
        let shown = draw(&mut t, ms(50));
        assert_eq!(shown.rasterize().unwrap(), displayed);
        assert_ne!(draw(&mut t, ms(75)).rasterize().unwrap(), displayed);
        let policy = exit(table(&[a.clone(), b.clone(), c.clone()]));
        p.apply(&set(2, 9, art(path(MASK), &[solid([255; 4]), policy])), 1.)
            .unwrap()
            .install_at(&mut t, ms(80));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(90));
        let first = draw(&mut t, ms(90));
        t.motion_endpoints().observe(ms(100));
        let matching = draw(&mut t, ms(125));
        let cross = draw(&mut t, ms(175));
        let last = draw(&mut t, ms(200));
        assert_eq!(first.rasterize().unwrap(), displayed);
        assert_eq!(matching.rasterize().unwrap(), mid);
        check_blend(&cross, &next, &end, 2);
        assert_eq!(last.rasterize().unwrap(), end);
        assert_eq!(shown.rasterize().unwrap(), displayed);
    }
}
