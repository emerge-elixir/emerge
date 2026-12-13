use super::*;
use crate::tree::tests::boundaries::uniform;

fn inset(id: u64) -> Bytes {
    node(
        id,
        4,
        block(&[
            px(1, 14.),
            px(2, 8.),
            vec![5, 1],
            vec![6, 1],
            uniform(13, 3.),
            color([255; 3]),
        ]),
        &[],
    )
}

#[test]
fn a_fading_moving_card_keeps_its_recorded_child_and_inverse_pick() {
    let root = |alpha| block(&[px(1, 48.), px(2, 32.), number(35, alpha)]);
    for (label, x, angle, scale) in [
        (true, 8., 0., 1.),
        (false, 8.5, 0., 1.),
        (false, 8., 8., 1.),
        (false, 8., 0., 1.08),
    ] {
        let child = if label {
            node(
                5,
                5,
                block(&[
                    text("cache")[2..].to_vec(),
                    number(16, 8.),
                    b"\x13\x00\x04bold".to_vec(),
                    vec![17, 0, 255, 255, 255],
                    vec![6, 1],
                ]),
                &[],
            )
        } else {
            inset(5)
        };
        let doc = |alpha| {
            upload(&[
                node(1, 4, root(alpha), &[2]),
                node(
                    2,
                    3,
                    block(&[px(1, 48.), px(2, 32.), vec![7, 1], vec![89, 0, 16, 2]]),
                    &[3, 4, 6],
                ),
                node(3, 4, block(&[px(2, 25.)]), &[]),
                node(
                    4,
                    4,
                    block(&[
                        px(1, 22.),
                        px(2, 16.),
                        number(31, x),
                        number(33, angle),
                        number(34, scale),
                        uniform(13, if label { 4. } else { 0. }),
                        color([47, 128, 237]),
                        vec![40, 1],
                    ]),
                    &[5],
                ),
                child.clone(),
                node(6, 4, block(&[px(2, 52.)]), &[]),
            ])
        };
        let mut r = Raster::default();
        r.tree.upload(&doc(1.)).unwrap();
        r.draw(48., 32., 1.).unwrap();
        assert!(r.tree.output.recorded()[0] > 0);
        recordings::move_to(&mut r.tree, 2, 20., 1);
        for (alpha, byte) in [(1., 255), (0.48, 122), (0.72, 184), (0.36, 92), (1., 255)] {
            r.tree.patch(&set(1, 4, root(alpha))).unwrap();
            let mut cold = reference(&doc(alpha));
            cold.draw(48., 32., 1.).unwrap();
            recordings::move_to(&mut cold.tree, 2, 20., 1);
            assert!(r.draw(48., 32., 1.).unwrap() == cold.draw(48., 32., 1.).unwrap());
            // Scroll translation and the inverse pose compose in different
            // f32 orders; require the same winner and subpixel local point.
            for i in 0..48 * 32 {
                let point = |r: &Raster| r.hit_at((i % 48) as f32 + 0.5, (i / 48) as f32 + 0.5);
                let (a, b) = (point(&r), point(&cold));
                assert_eq!(a.map(|p| p.0), b.map(|p| p.0));
                if let (Some((_, x, y)), Some((_, u, v))) = (a, b) {
                    assert!((x - u).abs() < 1e-5 && (y - v).abs() < 1e-5);
                }
            }
            assert_paint_only(&r.tree);
            assert_eq!(r.tree.output.recorded(), [0; 2]);
            let pixels = r.pixels().as_chunks::<4>().0;
            assert_eq!(pixels[13 * 48 + 19][3], byte);
            assert!(pixels.iter().any(|p| p[0] > byte / 2 && p[3] == byte));
            assert!(pixels.iter().any(|p| p[0] < byte / 3 && p[3] == byte));
            let (id, dx, dy) = r.hit_at(x as f32 + 11., 13.).unwrap();
            assert_eq!(id, 4);
            assert!((dx - 11.).abs() < 0.001 && (dy - 8.).abs() < 0.001);
        }
    }
}

#[test]
fn a_visible_child_can_outlive_its_parents_viewport_intersection_but_not_its_clip() {
    let tile = |offset, ink| {
        block(&[
            px(1, 12.),
            px(2, 10.),
            number(31, offset),
            number(32, offset),
            color(ink),
            vec![40, 1],
        ])
    };
    let blue = [47, 128, 237];
    let mut flat = Raster::default();
    flat.tree
        .upload(&upload(&[node(2, 4, tile(4., blue), &[])]))
        .unwrap();
    flat.draw(32., 24., 1.).unwrap();
    assert_eq!(flat.hit_at(7., 6.), Some((2, 3., 2.)));
    for kind in [4, 3] {
        let mut r = Raster::default();
        r.tree
            .upload(&upload(&[
                node(1, kind, tile(80., [255, 0, 0]), &[2]),
                node(2, 4, tile(-76., blue), &[]),
            ]))
            .unwrap();
        for _ in 0..2 {
            r.draw(32., 24., 1.).unwrap();
            if kind == 4 {
                assert!(r.pixels() == flat.pixels());
                assert_eq!(r.hit_at(7., 6.), Some((2, 3., 2.)));
            } else {
                assert!(r.pixels().iter().all(|&b| b == 0));
                assert_eq!(r.hit_at(7., 6.), None);
            }
        }
        assert_eq!(r.draws, 1);
    }
}

#[test]
fn a_direct_parent_repaint_keeps_the_inner_ports_recording() {
    let host = |rgb| {
        block(&[
            px(1, 34.),
            px(2, 22.),
            number(31, 8.),
            number(32, 5.),
            color(rgb),
        ])
    };
    let dark = [17, 24, 39];
    let doc = |rgb| {
        upload(&[
            node(1, 4, host(rgb), &[2]),
            node(
                2,
                3,
                block(&[
                    px(1, 22.),
                    px(2, 16.),
                    number(31, 4.),
                    number(32, 3.),
                    vec![7, 1],
                    vec![89, 0, 16, 2],
                ]),
                &[3, 5],
            ),
            node(3, 4, nearby::chip(22., 16., [47, 128, 237], true), &[4]),
            inset(4),
            node(5, 4, block(&[px(2, 40.)]), &[]),
        ])
    };
    let mut r = Raster::default();
    r.tree.upload(&doc(dark)).unwrap();
    let initial = r.draw(56., 40., 1.).unwrap().to_vec();
    assert!(r.tree.output.recorded()[0] > 0);
    for rgb in [[15, 23, 42], dark] {
        r.tree.patch(&set(1, 4, host(rgb))).unwrap();
        twins(&mut r, &mut reference(&doc(rgb)), 56, 40);
        assert_paint_only(&r.tree);
        assert_eq!(r.tree.output.recorded(), [0; 2]);
        assert!(r.tree.layers.trace.iter().all(|&(_, id, _)| id == 1));
        let pixels = r.pixels().as_chunks::<4>().0;
        assert_eq!(pixels[6 * 56 + 9][..3], rgb);
        assert_eq!(pixels[9 * 56 + 13], [47, 128, 237, 255]);
        assert_eq!(pixels[16 * 56 + 23], [255; 4]);
        assert_eq!(r.hit_at(23., 16.), Some((3, 11., 8.)));
        let draws = r.draws;
        r.draw(56., 40., 1.).unwrap();
        assert_eq!(r.draws, draws);
        assert!(r.tree.layers.trace.is_empty());
    }
    assert!(r.pixels() == initial);
}
