use super::*;

#[test]
fn pixel_proposals_seed_progress_once_across_viewport_resizes() {
    for (axis, kind, pixels) in [(1, 1, 60.), (2, 3, 40.)] {
        let i = usize::from(axis - 1);
        let xy = |u, v| if i == 0 { [u, v] } else { [v, u] };
        for (start, key, progress) in [
            (100., pixels, pixels / 100.),
            (250., 0., 0.),
            (250., pixels, 0.),
        ] {
            let mut r = Raster::default();
            let [w, h] = xy(200., 50.);
            r.tree
                .upload(&upload(&[
                    node(
                        1,
                        kind,
                        block(&[
                            vec![axis, 0],
                            px(3 - axis, 100.),
                            vec![9 - axis, 1],
                            number(37 + axis, key),
                        ]),
                        &[2],
                    ),
                    node(2, 4, box_attrs(w.into(), h.into()), &[]),
                ]))
                .unwrap();
            for size in [start, start, 100., 150., 200., 250., 100.] {
                let [w, h] = xy(size, 100.);
                r.draw(w, h, 1.).unwrap();
                let range = (200. - size).max(0.);
                let v = view(&r, 1);
                let offset = progress as f32 * range;
                assert_eq!(v.range[i], range);
                assert_eq!(v.axes[i].pos, progress);
                assert!((v.offset()[i] - offset).abs() < 0.0001);
                let [x, y] = xy(offset.round() + 3., 3.);
                assert_eq!(r.hit_at(3., 3.), Some((2, x.into(), y.into())));
            }
        }
    }
}

#[test]
fn withdrawing_one_live_axis_clears_its_bar_and_offset_not_its_peer() {
    let attrs = |x, y| {
        block(&[
            px(1, 100.),
            px(2, 80.),
            vec![8, x],
            vec![7, y],
            number(38, 12.),
            number(39, 15.),
        ])
    };
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let mut publish = |wire: Bytes| {
        p.apply(&wire, 1.).unwrap().install(&mut t);
        t.refresh(120., 100., 1.).unwrap();
        t.seal().unwrap()
    };
    let old = publish(upload(&[
        node(1, 4, attrs(1, 1), &[2]),
        node(2, 4, box_attrs(300., 200.), &[]),
    ]));
    let x = publish(set(1, 4, attrs(1, 0)));
    let none = publish(set(1, 4, attrs(0, 0)));
    let disabled = t.layers.scroll.view(t.elements.ids[&1]);
    assert_eq!(disabled.range, [0.; 2]);
    assert_eq!(disabled.offset(), [0.; 2]);
    for (s, range, offset) in [
        (&old, [200., 120.], [12., 15.]),
        (&x, [200., 0.], [12., 0.]),
        (&none, [0., 0.], [0., 0.]),
    ] {
        let (_, id, u, v) = s.hits.target_at(s.viewport, 5., 6.).unwrap();
        assert_eq!(
            (id, u, v),
            (2, 5. + f64::from(offset[0]), 6. + f64::from(offset[1]))
        );
        let mut ports = s.hits.keyboard_ports();
        if range != [0.; 2] {
            let port = ports.next().unwrap();
            assert_eq!(port.view.range, range);
            assert_eq!(port.view.offset(), offset);
            assert_eq!([0, 1].map(|i| port.bar(i).is_some()), range.map(|v| v > 0.));
        } else {
            assert!(s.hits.region_at(s.viewport, 5., 6.).is_none());
        }
        assert!(ports.next().is_none());
    }
}

#[test]
fn an_el_scrolls_the_stacked_child_frame_not_its_overflowing_grandchild() {
    let mut r = Raster::default();
    let port = |pos| block(&[px(1, 100.), px(2, 30.), vec![7, 1], fraction(86, pos)]);
    let bottom = block(&[px(1, 80.), px(2, 20.), vec![6, 2], vec![40, 1]]);
    r.tree
        .upload(&upload(&[
            node(1, 4, port(0.), &[2]),
            node(2, 3, block(&[number(4, 10.)]), &[3, 4]),
            node(3, 4, box_attrs(80., 20.), &[]),
            node(4, 4, bottom, &[5]),
            node(
                5,
                4,
                block(&[px(1, 80.), px(2, 100.), color([255, 0, 0])]),
                &[],
            ),
        ]))
        .unwrap();
    for pos in [0., 1., 0.] {
        r.tree.patch(&set(1, 4, port(pos))).unwrap();
        draw(&mut r);
        assert_eq!(bounds(&r, 2).height, 50.);
        assert_eq!(bounds(&r, 4).y, 30.);
        assert_eq!(bounds(&r, 5).height, 100.);
        assert_eq!(view(&r, 1).range, [0., 20.]);
        assert_eq!(view(&r, 1).offset(), [0., 20. * pos as f32]);
        assert_eq!(
            r.hit_at(2., 15.),
            if pos == 0. {
                Some((3, 2., 15.))
            } else {
                Some((4, 2., 5.))
            }
        );
        assert_eq!(r.hit_at(2., 35.), None);
        check_fresh(&r);
    }
}

#[test]
fn the_content_cap_lends_only_the_remaining_height_to_the_entries_port() {
    let mut r = Raster::default();
    let tile = |id, h| {
        node(
            id,
            4,
            block(&[vec![1, 0], px(2, h), color([id as u8, 0, 0]), vec![40, 1]]),
            &[],
        )
    };
    let mut nodes = vec![
        node(1, 3, block(&[px(1, 200.), vec![2, 0]]), &[2, 3, 7]),
        tile(2, 50.),
        node(3, 3, block(&[vec![1, 0], vec![2, 4, 1, 0]]), &[4, 5, 6]),
        tile(4, 50.),
        node(
            5,
            3,
            block(&[vec![1, 0], vec![2, 0], vec![7, 1], fraction(86, 1.)]),
            &[8, 9, 10, 11, 12, 13],
        ),
        tile(6, 30.),
        tile(7, 20.),
    ];
    nodes.extend((8..=13).map(|id| tile(id, 50.)));
    r.tree.upload(&upload(&nodes)).unwrap();
    for (height, entries) in [
        (300., 150.),
        (449., 299.),
        (450., 300.),
        (500., 300.),
        (300., 150.),
    ] {
        r.draw(200., height, 1.).unwrap();
        assert_eq!(bounds(&r, 3).height, entries + 80.);
        assert_eq!(bounds(&r, 5).height, entries);
        assert_eq!(bounds(&r, 7).y, entries + 130.);
        assert_eq!(view(&r, 5).range, [0., 300. - entries]);
        assert_eq!(view(&r, 5).offset(), [0., 300. - entries]);
        for (id, y, local) in [
            (2, 5., 5.),
            (4, 55., 5.),
            (13, entries + 99., 49.),
            (6, entries + 100., 0.),
            (7, entries + 130., 0.),
        ] {
            assert_eq!(r.hit_at(5., y), Some((id, 5., local)));
            assert_eq!(
                r.pixels().as_chunks::<4>().0[y as usize * 200 + 5],
                [id as u8, 0, 0, 255]
            );
        }
    }
}
