use super::*;
use crate::tree::tests::boundaries::uniform;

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
            node(
                5,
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
