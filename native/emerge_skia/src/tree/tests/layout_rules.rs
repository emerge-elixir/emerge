use super::*;

#[test]
fn a_kept_child_receives_the_whole_width_at_an_existing_independent_site() {
    let host = |w| block(&[px(1, w), px(2, 12.)]);
    let fill = || block(&[vec![1, 0], px(2, 8.)]);
    for kind in [4, 3, 14] {
        // El, Column and WrappedColumn
        let mut r = Raster::default();
        r.tree
            .upload(&upload(&[
                node(1, 3, block(&[]), &[10, 20]),
                node(10, 1, host(32.), &[2, 3]),
                node(20, kind, host(32.), &[]),
                node(2, 4, fill(), &[4]),
                node(4, 6, host(8.), &[]),
                node(3, 6, fill(), &[]),
            ]))
            .unwrap();
        draw(&mut r);
        assert_eq!(bounds(&r, 2).width, 16.);
        let move_to = |from_row| {
            let (row, other): (&[u64], &[u64]) = if from_row {
                (&[3], &[2])
            } else {
                (&[2, 3], &[])
            };
            patch(
                1,
                1,
                &[
                    edges(1, 3, &[10, 20]),
                    edges(10, 1, row),
                    edges(20, kind, other),
                ],
            )
        };
        r.tree.patch(&move_to(true)).unwrap(); // Neither parent's inner width changed.
        for w in [32., 0., 32.] {
            r.tree.patch(&set(20, kind, host(w))).unwrap();
            draw(&mut r);
            assert_eq!(bounds(&r, 2).width, w as f32); // Zero is an offer, not the 8px natural fit.
            check_fresh(&r);
        }
        r.tree.patch(&move_to(false)).unwrap();
        draw(&mut r);
        assert_eq!(bounds(&r, 2).width, 16.);
        check_fresh(&r);
    }
}

#[test]
fn asymmetric_padding_uses_the_host_or_the_wrapped_group_on_the_cross_axis() {
    let host = |right| {
        block(&[
            px(1, 24.),
            px(2, 16.),
            number(78, 1.5),
            [3, 2]
                .into_iter()
                .chain([1., right, 5., 7.].into_iter().flat_map(f64::to_be_bytes))
                .collect(),
        ])
    };
    for kind in [4, 1, 3, 2, 14] {
        let mut r = Raster::default();
        r.tree
            .upload(&upload(&[
                node(1, kind, host(3.), &[2]),
                node(
                    2,
                    4,
                    block(&[
                        px(1, 20.),
                        px(2, 12.),
                        vec![5, 2],
                        vec![6, 2],
                        color([0, 0, 255]),
                    ]),
                    &[],
                ),
            ]))
            .unwrap();
        for (right, end_x) in [(3., 1.5), (20., -19.5), (3., 1.5)] {
            r.tree.patch(&set(1, kind, host(right))).unwrap();
            draw(&mut r);
            let b = bounds(&r, 2);
            assert_eq!(b.x, if kind == 14 { 10.5 } else { end_x });
            assert_eq!(b.y, if kind == 2 { 1.5 } else { -1.5 });
            check_fresh(&r);
        }
    }
}

#[test]
fn packed_cross_extent_charges_only_between_group_maxima_in_device_order() {
    for (kind, main, cross) in [(2, 1, 2), (14, 2, 1)] {
        let item = |along, across| block(&[px(main, along), px(cross, across)]);
        let extent = |r: &Raster| {
            if cross == 1 {
                bounds(r, 1).width
            } else {
                bounds(r, 1).height
            }
        };
        let mut r = Raster::default();
        r.tree
            .upload(&upload(&[
                node(
                    1,
                    kind,
                    block(&[px(main, 12.), vec![cross, 1], number(4, 1.)]),
                    &[2, 3, 4],
                ),
                node(2, 6, item(4., 8.), &[]),
                node(3, 6, item(7., 32.), &[]),
                node(4, 6, item(12., 1.), &[]),
            ]))
            .unwrap();
        // 4 + 1 + 7 fits exactly. The cross extent is (max(8, h) + gap) + 1.
        // At 2^24 each addition of 1 rounds down; adding (gap + 1) would not.
        for (h, want) in [(32., 34.), (16_777_216., 16_777_216.), (32., 34.)] {
            r.tree.patch(&set(3, 6, item(7., h))).unwrap();
            draw(&mut r);
            assert_eq!(extent(&r), want);
            check_fresh(&r);
        }
        for (order_ids, want) in [(&[2][..], 8.), (&[][..], 0.)] {
            r.tree.patch(&order(1, kind, order_ids)).unwrap();
            draw(&mut r);
            assert_eq!(extent(&r), want);
            check_fresh(&r);
        }
    }
}

fn gaps(x: f64, y: f64) -> Bytes {
    [36].into_iter()
        .chain([x, y].into_iter().flat_map(f64::to_be_bytes))
        .collect()
}
fn pair(kind: u8, host: Bytes, width: Bytes, heights: [f64; 2]) -> Raster {
    let item = |height, rgb| block(&[width.clone(), px(2, height), color(rgb), vec![40, 1]]);
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, kind, host, &[2, 3]),
            node(2, 4, item(heights[0], [255, 0, 0]), &[]),
            node(3, 4, item(heights[1], [0, 0, 255]), &[]),
        ]))
        .unwrap();
    r
}
fn check_gap(r: &Raster, x: f32, y: f32) {
    let first = bounds(r, 2);
    let second = bounds(r, 3);
    assert_eq!((first.x, first.y, second.x, second.y), (0., 0., x, y));
    let pixel = |u: f32, v: f32| r.pixels().as_chunks::<4>().0[v as usize * 180 + u as usize];
    assert_eq!(r.hit_at(x + 1., y + 2.), Some((3, 1., 2.)));
    assert_eq!(pixel(x + 1., y + 2.), [0, 0, 255, 255]);
    let (u, v) = if x > 0. { (x - 1., 2.) } else { (1., y - 1.) };
    assert_eq!(pixel(u, v), [0; 4]);
    assert_eq!(r.hit_at(u, v), None);
    check_fresh(r);
}

#[test]
fn unequal_gaps_select_the_occupied_axis_and_switch_with_the_line_break() {
    for (kind, gx, gy) in [(1, 12., 30.), (3, 5., 14.)] {
        let host = |x, y| block(&[vec![1, 1], vec![2, 1], gaps(x, y)]);
        let mut r = pair(kind, host(gx, gy), px(1, 10.), [10.; 2]);
        for (x, y) in [(gx, gy), (gy, gx), (gx, gy)] {
            r.tree.patch(&set(1, kind, host(x, y))).unwrap();
            draw(&mut r);
            let (dx, dy) = if kind == 1 {
                (10. + x as f32, 0.)
            } else {
                (0., 10. + y as f32)
            };
            check_gap(&r, dx, dy);
            assert_eq!(
                (bounds(&r, 1).width, bounds(&r, 1).height),
                (dx + 10., dy + 10.)
            );
        }
    }
    let host = |w, x, y| block(&[px(1, w), vec![2, 1], gaps(x, y)]);
    let mut r = pair(2, host(50., 5., 7.), px(1, 40.), [10.; 2]);
    for (w, x, y, dx, dy) in [
        (50., 5., 7., 0., 17.),
        (85., 5., 7., 45., 0.),
        (84., 5., 7., 0., 17.),
        (85., 7., 5., 0., 15.),
        (87., 7., 5., 47., 0.),
        (50., 5., 7., 0., 17.),
    ] {
        r.tree.patch(&set(1, 2, host(w, x, y))).unwrap();
        draw(&mut r);
        check_gap(&r, dx, dy);
        assert_eq!(bounds(&r, 1).height, dy + 10.);
    }
}

#[test]
fn text_column_stacks_fill_width_blocks_with_only_the_vertical_gap() {
    let host = |gap| block(&[px(1, 100.), gap]);
    let build = |kind| pair(kind, host(number(4, 12.)), vec![1, 0], [20., 30.]);
    let (mut column, mut document) = (build(3), build(8));
    for (gap, y) in [
        (number(4, 12.), 32.),
        (gaps(3., 12.), 32.),
        (gaps(12., 3.), 23.),
        (number(4, 12.), 32.),
    ] {
        for (kind, r) in [(3, &mut column), (8, &mut document)] {
            r.tree.patch(&set(1, kind, host(gap.clone()))).unwrap();
            draw(r);
            check_gap(r, 0., y);
            assert_eq!(bounds(r, 1).height, y + 30.);
            assert_eq!(bounds(r, 2).width, 100.);
            assert_eq!(bounds(r, 3).width, 100.);
            assert_eq!(r.hit_at(99., y + 29.), Some((3, 99., 29.)));
        }
        assert!(column.pixels() == document.pixels());
    }
}
