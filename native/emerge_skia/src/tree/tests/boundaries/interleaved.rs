use super::*;

#[test]
fn a_nested_insertion_splits_warm_ink_but_not_its_opacity_group() {
    let first = |rgb| nearby::chip(60., 40., rgb, true);
    for (alpha, a) in [(1., 255), (0.5, 128)] {
        // Actual ink spans 0..60, 10..50 and 30..60. An initially empty
        // middle slot keeps both neighbours in place through insertion.
        let mut r = Raster::default();
        r.tree
            .upload(&upload(&[
                node(
                    1,
                    1,
                    block(&[px(1, 130.), px(2, 40.), number(35, alpha)]),
                    &[2, 3, 4],
                ),
                node(2, 4, first([255, 0, 0]), &[]),
                node(
                    3,
                    4,
                    block(&[px(1, 40.), px(2, 40.), number(31, -50.)]),
                    &[],
                ),
                node(
                    4,
                    4,
                    block(&[
                        px(1, 30.),
                        px(2, 40.),
                        number(31, -70.),
                        color([0, 0, 255]),
                        vec![40, 1],
                    ]),
                    &[],
                ),
            ]))
            .unwrap();
        let check = |r: &mut Raster, middle, yellow| {
            draw(r);
            if middle && yellow {
                assert_paint_only(&r.tree);
                assert!(ran(r, Compose, 2));
                assert!(
                    r.tree
                        .layers
                        .trace
                        .iter()
                        .all(|&(_, id, _)| id == 1 || id == 2),
                    "{:?}",
                    r.tree.layers.trace
                );
            }
            check_fresh(r);
            for (i, &pixel) in r.pixels().as_chunks::<4>().0.iter().enumerate() {
                let (x, y) = (i % 180, i / 180);
                let (ink, hit) = if x >= 60 || y >= 40 {
                    ([0; 4], None)
                } else if x >= 30 {
                    ([0, 0, a, a], Some((4, x - 30)))
                } else if middle && x >= 10 {
                    ([0, a, 0, a], Some((5, x - 10)))
                } else {
                    ([a, if yellow { a } else { 0 }, 0, a], Some((2, x)))
                };
                assert_eq!(pixel, ink, "{x},{y}");
                assert_eq!(
                    r.hit_at(x as f32 + 0.5, y as f32 + 0.5),
                    hit.map(|(id, u)| (id, u as f64 + 0.5, y as f64 + 0.5))
                );
            }
            r.prepare(180., 170., 1.)
                .unwrap()
                .submit(|_, reused| {
                    assert!(reused);
                    Ok(())
                })
                .unwrap();
            assert!(r.tree.layers.trace.is_empty());
        };
        check(&mut r, false, false);
        r.tree
            .patch(&patch(
                3,
                3,
                &[
                    edges(3, 4, &[5]),
                    node(5, 4, nearby::chip(40., 40., [0, 255, 0], true), &[]),
                ],
            ))
            .unwrap();
        check(&mut r, true, false);
        r.tree.patch(&set(2, 4, first([255, 255, 0]))).unwrap();
        check(&mut r, true, true);
        r.tree.patch(&order(3, 4, &[])).unwrap();
        check(&mut r, false, true);
    }
}
