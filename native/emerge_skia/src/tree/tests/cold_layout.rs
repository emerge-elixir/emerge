use super::*;

fn compare(actual: &Tree, reference: &Tree) {
    assert_eq!(actual.frames().count(), reference.frames().count());
    for (id, frame) in actual.frames() {
        assert_eq!(frame, reference.frame_by_id(id), "frame {id}");
        actual.layers.assert_same_mount(
            actual.elements.ids[&id],
            &reference.layers,
            reference.elements.ids[&id],
        );
    }
}

#[test]
fn first_passes_publish_every_chip_without_rescheduling_the_mounts() {
    for stride in [0, 8, 1] {
        let wire = wrapped_width::chips_with_fills(1000, |i| stride > 0 && i % stride == 0);
        compare_first_passes(&wire);
    }
}

fn compare_first_passes(wire: &[u8]) {
    let mut actual = Tree::default();
    let mut reference = Tree::default();
    reference.layers.incremental_mount = true;
    reference.layers.intrinsic.exhaustive = true;
    reference.layers.force_general_wrap = true;
    for t in [&mut actual, &mut reference] {
        t.upload(wire).unwrap();
        let mut work = LayoutWork::default();
        t.layout_with_work(960., 4000., 1., Some(&mut work))
            .unwrap();
        assert_eq!((work.measures, work.placements), (1001, 1001));
        assert!(!work.reused_measure && !work.reused_placement);
        assert!(t.layers.worksets_empty());
    }
    assert_eq!(actual.layers.trace, reference.layers.trace);
    assert_eq!(actual.layers.layout_wakes, [0; 5]);
    let memo = &actual.layers.intrinsic;
    assert_eq!((memo.hits, memo.misses), (0, 0));
    for p in [Context, Measure, Reflow] {
        assert!(reference.layers.layout_wakes[p as usize] >= 1000);
    }
    compare(&actual, &reference);
    for t in [&mut actual, &mut reference] {
        t.layout(960., 4000., 1.).unwrap();
        assert!(t.layers.trace.is_empty());
    }
}

#[test]
fn empty_box_demand_keeps_padding_floors_and_turns_on_the_authored_axes() {
    let empty = |width, turn| {
        block(&[
            width,
            px(2, 13.25),
            [3, 2]
                .into_iter()
                .chain([1., 5.25, 2., 4.5].into_iter().flat_map(f64::to_be_bytes))
                .collect(),
            number(79, turn),
            color([60, 120, 180]),
            vec![40, 1],
        ])
    };
    let wire = upload(&[
        node(
            1,
            2,
            block(&[vec![1, 0], number(4, -0.5)]),
            &[2, 3, 4, 5, 6],
        ),
        node(2, 4, empty(vec![1, 0], 0.), &[]),
        node(3, 1, empty(wrapped_width::two_rates(3., 25., 1.), 0.), &[]),
        node(4, 3, empty(bounded::bound(1, 5, 15., None, false), 0.), &[]),
        node(5, 6, empty(wrapped_width::two_floors(8., 1.), 0.), &[]),
        node(6, 4, empty(weighted::weight(1, 2.), 90.), &[]),
    ]);
    let mut actual = Raster::default();
    actual.tree.upload(&wire).unwrap();
    let mut publisher = Publisher::new(0);
    let mut live = Tree::for_session(0);
    publisher.apply(&wire, 1.25).unwrap().install(&mut live);
    for (width, scale) in [(96., 1.25), (39., 1.25), (120., 1.5), (96., 1.25)] {
        let mut reference = Raster::default();
        reference.tree.layers.incremental_mount = true;
        reference.tree.layers.intrinsic.exhaustive = true;
        reference.tree.layers.force_general_wrap = true;
        reference.tree.upload(&wire).unwrap();
        assert!(
            actual.draw(width, 120., scale).unwrap() == reference.draw(width, 120., scale).unwrap()
        );
        compare(&actual.tree, &reference.tree);
        live.refresh(width, 120., scale).unwrap();
        assert!(live.seal().unwrap().rasterize().unwrap() == actual.pixels());
        let f = bounds(&actual, 2);
        assert_eq!(actual.hit_at(f.x + scale, f.y + scale), Some((2, 1., 1.)));
    }
}

#[test]
fn first_layout_keeps_inherited_inputs_and_later_mount_ranks_distinct() {
    let tile = || nearby::chip(12., 8., [100, 40, 90], true);
    let wire = upload(&[
        node(1, 1, block(&[number(16, 11.)]), &[2, 3]),
        node(2, 3, block(&[number(78, 0.75)]), &[4, 5]),
        node(3, 3, block(&[number(78, 1.5)]), &[6, 7]),
        node(4, 4, tile(), &[]),
        node(5, 5, text("ink"), &[]),
        nearby::mounted(node(6, 4, tile(), &[]), &[(4, 8)]),
        node(7, 5, text("ink"), &[]),
        node(8, 3, block(&[vec![1, 0]]), &[9]),
        node(9, 4, block(&[px(1, 7.), px(2, 3.), number(79, 90.)]), &[]),
    ]);
    let mut r = Raster::default();
    let mut reference = Raster::default();
    reference.tree.layers.incremental_mount = true;
    let mut publisher = Publisher::new(0);
    let mut live = Tree::for_session(0);
    for change in [
        wire,
        set(1, 1, block(&[number(16, 14.)])),
        set(3, 3, block(&[number(78, 1.)])),
    ] {
        for raster in [&mut r, &mut reference] {
            raster.tree.patch(&change).unwrap();
            raster.draw(180., 170., 1.25).unwrap();
        }
        publisher.apply(&change, 1.25).unwrap().install(&mut live);
        live.refresh(180., 170., 1.25).unwrap();
        compare(&r.tree, &reference.tree);
        assert_eq!(r.pixels(), reference.pixels());
        assert!(live.seal().unwrap().rasterize().unwrap() == r.pixels());
        assert_ne!(bounds(&r, 4).width, bounds(&r, 6).width);
        for id in [4, 6] {
            let f = bounds(&r, id);
            let unit = f.width / 12.;
            assert_eq!(r.hit_at(f.x + unit, f.y + unit), Some((id, 1., 1.)));
        }
    }
}

#[test]
fn a_new_root_can_have_warm_descendants_and_a_new_sibling() {
    let mut r = Raster::default();
    r.tree
        .upload(&wrapped_width::content_bound(
            wrapped_width::two_floors(50., 3.),
            16.,
        ))
        .unwrap();
    draw(&mut r);
    let old = r.tree.elements.ids[&5];
    r.tree
        .patch(&patch(
            1,
            7,
            &[
                node(7, 3, block(&[number(78, 0.5)]), &[1, 8]),
                node(8, 4, wrapped_width::chip(36.), &[]),
            ],
        ))
        .unwrap();
    draw(&mut r);
    assert_eq!(r.tree.elements.ids[&5], old);
    assert_eq!(bounds(&r, 5).width, 8.);
    assert_eq!(bounds(&r, 8).width, 18.);
    assert!(r.tree.layers.layout_wakes[Context as usize] > 0);
    check_fresh(&r);
    r.tree.patch(&set(5, 6, wrapped_width::chip(17.))).unwrap();
    draw(&mut r);
    check_fresh(&r);
}
