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
