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

fn submit(r: &mut Raster, expect_reuse: bool) {
    r.prepare(32., 24., 1.)
        .unwrap()
        .submit(|_, reused| {
            assert_eq!(reused, expect_reuse);
            Ok(())
        })
        .unwrap();
}

#[test]
fn a_dynamic_only_drawing_reuses_pixels_until_the_sample_changes() {
    use std::time::{Duration, Instant};
    let scene = |ink| {
        upload(&[
            node(1, 4, block(&[px(1, 22.), px(2, 16.), ink]), &[2]),
            node(
                2,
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
            ),
        ])
    };
    let rows = [[254, 0, 0], [0, 254, 0]].map(|rgb| block(&[color(rgb)]));
    let mut r = Raster::with_tree(Tree::for_session(0));
    let start = Instant::now();
    Publisher::new(0)
        .apply(&scene(motion::keyframes(&rows, 100., "linear", &[0])), 1.)
        .unwrap()
        .install_at(&mut r.tree, start);
    for (ms, rgb) in [(0, [254, 0, 0]), (50, [127, 127, 0]), (100, [0, 254, 0])] {
        let mut cold = Raster::default();
        cold.tree.upload(&scene(color(rgb))).unwrap();
        let expected = cold.draw(32., 24., 1.).unwrap();
        let now = start + Duration::from_millis(ms);
        for reuse in [false, true] {
            r.tree.sample_motion(now);
            submit(&mut r, reuse);
            assert!(r.pixels() == expected);
            r.tree.motion_endpoints().observe(now);
        }
    }
    assert!(!r.tree.motion_active());
}

#[test]
fn moving_the_fade_across_an_overlap_invalidates_only_the_changed_composite() {
    let scene = |split| {
        let (outer, inner) = if split { (1., 0.5) } else { (0.5, 1.) };
        let card = |id, x, rgb| {
            node(
                id,
                4,
                block(&[
                    px(1, 18.),
                    px(2, 16.),
                    number(31, x),
                    number(35, inner),
                    color(rgb),
                    vec![40, 1],
                ]),
                &[],
            )
        };
        upload(&[
            node(
                1,
                1,
                block(&[px(1, 36.), px(2, 16.), number(35, outer)]),
                &[2, 3],
            ),
            card(2, 0., [255, 0, 0]),
            card(3, -14., [0, 0, 255]),
        ])
    };
    let mut r = Raster::default();
    r.tree.upload(&scene(false)).unwrap();
    submit(&mut r, false);
    let grouped = r.pixels().to_vec();
    for split in [true, false] {
        submit(&mut r, true);
        let old = r.pixels().to_vec();
        r.tree.patch(&at(scene(split), 1)).unwrap();
        let result = r
            .prepare(32., 24., 1.)
            .unwrap()
            .submit(|candidate, reused| {
                assert!(!reused && candidate != old);
                Err("not installed".into())
            });
        assert_eq!(result.unwrap_err(), "not installed");
        assert!(r.pixels() == old);
        submit(&mut r, false);
        for (i, &p) in r.pixels().as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = (i % 32, i / 32);
            let expected = match (x, y) {
                (0..4, 0..16) => [128, 0, 0, 128],
                (4..18, 0..16) if split => [64, 0, 128, 192],
                (4..22, 0..16) => [0, 0, 128, 128],
                _ => [0; 4],
            };
            assert_eq!(p, expected, "{x},{y}");
        }
        assert_eq!(r.hit_at(10., 8.), Some((3, 6., 8.)));
    }
    assert!(r.pixels() == grouped);
}
