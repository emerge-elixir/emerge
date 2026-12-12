use super::*;
use motion::materials::{gradient, shadow};

fn scene(t: &mut Tree) -> paint::Scene {
    t.refresh(81., 40., 1.).unwrap();
    t.seal().unwrap()
}
fn mask(s: &paint::Scene) -> Vec<bool> {
    let bits = s
        .dither_policy()
        .unwrap()
        .unwrap_or_else(|| vec![0; (81_usize * 40).div_ceil(8)]);
    (0..81 * 40)
        .map(|i| bits[i / 8] & (128 >> (i % 8)) != 0)
        .collect()
}
fn ramp(tag: u8, v: u8) -> Bytes {
    let mut field = gradient(&[[v, v, v, 255]; 2], 0.);
    field[0] = tag;
    if tag == 12 {
        field.insert(1, 0);
    }
    field
}

#[test]
fn gradient_glyph_and_border_coverage_protect_even_partial_pixels() {
    let mut t = Tree::default();
    t.upload(&upload(&[
        node(
            1,
            4,
            block(&[
                px(1, 81.),
                px(2, 40.),
                ramp(12, 0),
                ramp(15, 255),
                [vec![14, 0], 1f64.to_be_bytes().to_vec()].concat(),
                ramp(17, 255),
                number(16, 29.),
            ]),
            &[2],
        ),
        node(2, 5, text("O"), &[]),
    ]))
    .unwrap();
    let s = scene(&mut t);
    let gray = s.rasterize_gray().unwrap();
    assert!(gray.iter().any(|v| (1..255).contains(v)));
    assert_eq!(mask(&s), gray.iter().map(|&v| v == 0).collect::<Vec<_>>());
}

#[test]
fn only_surviving_shadow_and_translucent_coverage_diffuses() {
    let mut t = Tree::default();
    let card = |opacity| {
        block(&[
            px(1, 30.),
            px(2, 20.),
            color([0; 3]),
            number(35, opacity),
            shadow(6., 0., [0, 0, 0, 255]),
        ])
    };
    t.upload(&upload(&[node(1, 4, card(1.), &[])])).unwrap();
    let bits = mask(&scene(&mut t));
    assert!(!bits[10 * 81 + 10]);
    assert!(bits[10 * 81 + 33]);
    assert!(!bits[10 * 81 + 80]);
    t.patch(&set(1, 4, card(0.5))).unwrap();
    assert!(mask(&scene(&mut t))[10 * 81 + 10]);
}

#[test]
fn pinned_bitmap_and_tinted_vector_replacement_keep_separate_coverage() {
    let mut t = Tree::for_session(0);
    let mut loader = images::loader();
    let image = block(&[images::path(images::WIDE), px(1, 80.), px(2, 40.)]);
    let svg = block(&[
        images::path("test_assets/gradient_mask.svg"),
        px(1, 80.),
        px(2, 40.),
        vec![64, 1],
        ramp(63, 128),
    ]);
    t.upload(&upload(&[
        node(1, 4, block(&[px(1, 81.), px(2, 40.), ramp(12, 128)]), &[2]),
        node(2, 9, image, &[]),
    ]))
    .unwrap();
    let (_, deadline) = t.sample_indicators(std::time::Instant::now());
    let silent = scene(&mut t);
    assert_eq!(t.sample_indicators(deadline.unwrap()), (true, None));
    assert!(!mask(&scene(&mut t))[20 * 81 + 40]); // visible indicator
    assert!(mask(&silent)[20 * 81 + 40]); // the gradient was still exposed
    images::load(&mut t, &mut loader);
    let old = scene(&mut t);
    t.patch(&set(2, 9, svg)).unwrap();
    images::load(&mut t, &mut loader);
    let bits = mask(&scene(&mut t));
    assert!(!bits[20 * 81 + 10]);
    assert!(bits[20 * 81 + 40]); // transparent hole
    assert!(mask(&old).into_iter().all(|v| v));
}

#[test]
fn scrolled_rotated_bitmap_mask_follows_sealed_alpha_and_clips() {
    let mut t = Tree::for_session(0);
    let wire = upload(&[
        node(1, 3, block(&[px(1, 65.), px(2, 30.), vec![7, 1]]), &[2, 3]),
        node(
            2,
            9,
            block(&[
                images::path(images::GRID),
                px(1, 60.),
                px(2, 36.),
                number(33, 25.),
            ]),
            &[],
        ),
        node(3, 4, block(&[px(1, 60.), px(2, 40.)]), &[]),
    ]);
    Publisher::new(0).apply(&wire, 1.).unwrap().install(&mut t);
    images::load(&mut t, &mut images::loader());
    let first = scene(&mut t);
    scrolling::recordings::move_to(&mut t, 1, 18., 1);
    let moved = scene(&mut t);
    assert_ne!(mask(&first), mask(&moved));
    for s in [&first, &moved] {
        let alpha = s.rasterize().unwrap();
        let bits = mask(s);
        assert!(bits.iter().any(|&v| v));
        for (i, &on) in bits.iter().enumerate() {
            assert_eq!(on, alpha[4 * i + 3] != 0, "pixel {i}");
        }
    }
}

#[test]
fn group_opacity_is_inherited_but_not_leaked_to_an_opaque_sibling() {
    let mut t = Tree::default();
    let cell = |alpha| block(&[px(1, 20.), px(2, 20.), color([120; 3]), number(35, alpha)]);
    t.upload(&upload(&[
        node(
            1,
            1,
            block(&[px(1, 81.), px(2, 40.), ramp(12, 120)]),
            &[2, 5],
        ),
        node(
            2,
            1,
            block(&[px(1, 40.), px(2, 20.), number(35, 0.5)]),
            &[3, 4],
        ),
        node(3, 4, cell(0.5), &[]),
        node(4, 4, cell(1.), &[]),
        node(5, 4, cell(1.), &[]),
    ]))
    .unwrap();
    let bits = mask(&scene(&mut t));
    for (x, expected) in [(10, true), (30, true), (50, false), (70, true)] {
        assert_eq!(bits[10 * 81 + x], expected);
    }
}

#[test]
fn rounded_background_protects_only_its_own_shape_after_the_grace_period() {
    let mut t = Tree::for_session(0);
    let file = [&[12, 2][..], &images::path("missing.png")[1..], &[0]].concat();
    t.upload(&upload(&[
        node(1, 4, block(&[px(1, 81.), px(2, 40.), ramp(12, 128)]), &[2]),
        node(
            2,
            4,
            block(&[
                px(1, 80.),
                px(2, 40.),
                file,
                [vec![13, 0], 12f64.to_be_bytes().to_vec()].concat(),
            ]),
            &[],
        ),
    ]))
    .unwrap();
    let (_, due) = t.sample_indicators(std::time::Instant::now());
    assert!(mask(&scene(&mut t)).into_iter().all(|v| v));
    assert_eq!(t.sample_indicators(due.unwrap()), (true, None));
    // The policy draws the full indicator rectangle, so the transparent
    // corners here prove the clip even though the three dots are centered.
    let pending = mask(&scene(&mut t));
    assert!(pending[0] && pending[79] && pending[39 * 81] && pending[39 * 81 + 79]);
    assert!(!pending[40] && !pending[20 * 81 + 40]);
    images::load(&mut t, &mut images::loader());
    assert_eq!(mask(&scene(&mut t)), pending);
}

fn background(stops: &[[u8; 4]], angle: f64) -> Bytes {
    let mut ink = gradient(stops, angle);
    ink[0] = 12;
    ink.insert(1, 0);
    ink
}

#[test]
fn both_policy_planes_keep_each_stop_alpha_after_recoloring() {
    let render = |stops: &[[u8; 4]], protected| {
        let mut t = Tree::default();
        let attrs = block(&[px(1, 1.), px(2, 301.), background(stops, 90.)]);
        let front = node(2, 4, attrs, &[]);
        let bytes = if protected {
            // One fully covering left border: black in Dither and white in Protect.
            let stroke = block(&[
                px(1, 1.),
                px(2, 301.),
                boundaries::corners(14, [0., 0., 0., 1.]),
                vec![15, 0, 255, 255, 255],
            ]);
            upload(&[nearby::mounted(node(1, 4, stroke, &[]), &[(6, 2)]), front])
        } else {
            upload(&[front])
        };
        t.upload(&bytes).unwrap();
        t.refresh(1., 301., 1.).unwrap();
        t.seal().unwrap()
    };
    for alphas in [[0, 128, 255, 255], [255, 32, 192, 0]] {
        let [a, b, c, d] = alphas;
        let stops = [
            [255, 0, 0, a],
            [0, 255, 0, b],
            [0, 0, 255, c],
            [255, 255, 255, d],
        ];
        let pixels = render(&stops, false).rasterize().unwrap();
        let [eligible, protected] = render(&stops, true).policy_planes();
        for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
            assert!(eligible[i].abs_diff(p[3]) <= 1, "eligible {i}");
            assert!(protected[i].abs_diff(255 - p[3]) <= 1, "protected {i}");
        }
        for (i, alpha) in alphas.into_iter().enumerate() {
            assert!(eligible[100 * i].abs_diff(alpha) <= 2);
            assert!(protected[100 * i].abs_diff(255 - alpha) <= 2);
        }
    }
}

#[test]
fn malformed_gradient_stops_and_angles_never_replace_the_installed_swatch() {
    let colors = [[255, 0, 0, 255], [0, 0, 255, 255]];
    let attrs = |ink| block(&[px(1, 10.), px(2, 10.), vec![40, 1], ink]);
    let full = |ink| upload(&[node(1, 4, attrs(ink), &[])]);
    let mut r = Raster::default();
    r.tree.upload(&full(background(&colors, 0.))).unwrap();
    let accepted = r.tree.encode();
    let pixels = r.draw(10., 10., 1.).unwrap().to_vec();
    assert_ne!(pixels[..4], pixels[36..40]);
    let mut truncated = background(&colors, 90.);
    truncated.truncate(truncated.len() - 9);
    for (ink, reason) in [
        (background(&[], 0.), "invalid gradient stop count"),
        (background(&colors[..1], 0.), "invalid gradient stop count"),
        (background(&colors, f64::NAN), "expected finite number"),
        (background(&colors, f64::INFINITY), "expected finite number"),
        (truncated, "truncated EMRG data"),
    ] {
        let mut vacant = Tree::default();
        assert_eq!(vacant.upload(&full(ink.clone())).unwrap_err(), reason);
        assert!(vacant.root.is_none());
        assert_eq!(r.tree.patch(&set(1, 4, attrs(ink))).unwrap_err(), reason);
        assert_eq!(r.tree.encode(), accepted);
        assert_eq!(r.draw(10., 10., 1.).unwrap(), pixels);
        assert_eq!(r.hit_at(5., 5.), Some((1, 5., 5.)));
    }
    r.tree
        .patch(&set(1, 4, attrs(background(&colors, 90.))))
        .unwrap();
    assert_ne!(r.draw(10., 10., 1.).unwrap(), pixels);
}
