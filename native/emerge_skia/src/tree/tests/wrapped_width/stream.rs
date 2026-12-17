use super::*;

fn compare(actual: &Tree, reference: &Tree) {
    assert_eq!(actual.frames().count(), reference.frames().count());
    for (id, frame) in actual.frames() {
        assert_eq!(frame, reference.frame_by_id(id));
        actual.layers.assert_same_layout(
            actual.elements.ids[&id],
            &reference.layers,
            reference.elements.ids[&id],
        );
    }
}

fn jobs(t: &Tree, pass: layers::Pass) -> usize {
    t.layers.trace.iter().filter(|(p, _, _)| *p == pass).count()
}

#[test]
fn unweighted_widths_are_read_and_assigned_once_even_when_a_break_moves() {
    let wire = chips(1000);
    let mut actual = Tree::default();
    let mut reference = Tree::default();
    reference.layers.force_general_wrap = true;
    actual.upload(&wire).unwrap();
    reference.upload(&wire).unwrap();
    for (width, lines, placed) in [
        (960., 115, 1001),
        (961., 115, 1),
        (1280., 86, 991),
        (960., 115, 991),
    ] {
        actual.layout(width, 4000., 1.).unwrap();
        reference.layout(width, 4000., 1.).unwrap();
        compare(&actual, &reference);
        let w = &actual.layers.width_work;
        assert_eq!((w.line_reads.get(), w.width_reads.get()), (1000, 1000));
        assert_eq!((w.assignments, w.splits), (1000, 0));
        assert_eq!(reference.layers.width_work.splits, lines);
        assert_eq!(jobs(&actual, Place), placed);
        if placed != 1001 {
            assert_eq!([Measure, Flow, Reflow].map(|p| jobs(&actual, p)), [0, 1, 1]);
        }
    }
    // Growing past the line maximum moves all later lines. Shrinking below
    // it changes just the child. Neither transition should revisit widths.
    for (height, placed) in [(40., 992), (24., 992), (16., 2), (24., 2)] {
        let edit = set(2, 4, block(&[px(1, 60.), px(2, height)]));
        for tree in [&mut actual, &mut reference] {
            tree.patch(&edit).unwrap();
            tree.layout(960., 4000., 1.).unwrap();
        }
        compare(&actual, &reference);
        assert_eq!([Flow, Place].map(|p| jobs(&actual, p)), [0, placed]);
    }
}

#[test]
fn one_fill_at_either_end_keeps_the_split_without_duplicate_nonfill_reads() {
    let mut t = Tree::default();
    t.upload(&chips(8)).unwrap();
    t.layout(960., 200., 1.).unwrap();
    for id in [2, 9] {
        t.patch(&set(id, 4, block(&[vec![1, 0], px(2, 24.)])))
            .unwrap();
        t.layout(960., 200., 1.).unwrap();
        let w = &t.layers.width_work;
        assert_eq!((w.assignments, w.splits), (8, 1));
        // The seven non-fills pay once. A plain fill needs only its minimum.
        assert_eq!(w.width_reads.get(), 7);
        t.patch(&set(id, 4, block(&[px(1, 60.), px(2, 24.)])))
            .unwrap();
        t.layout(960., 200., 1.).unwrap();
        assert_eq!(t.layers.width_work.splits, 0);
    }
}

#[test]
fn only_lines_with_fills_split_and_never_reread_the_fixed_charges() {
    for indices in [
        vec![0],
        vec![500],
        vec![999],
        (0..1000).step_by(64).collect(),
    ] {
        let wire = chips_with_fills(1000, |i| indices.contains(&i));
        let mut actual = Tree::default();
        let mut reference = Tree::default();
        reference.layers.force_general_wrap = true;
        actual.upload(&wire).unwrap();
        reference.upload(&wire).unwrap();
        for width in [960., 1280., 960., 120_000., 128_000., 960.] {
            actual.layout(width, 4000., 1.).unwrap();
            reference.layout(width, 4000., 1.).unwrap();
            compare(&actual, &reference);
            let work = &actual.layers.width_work;
            let count = indices.len();
            let lines = if width < 2000. { count } else { 1 };
            assert_eq!((work.assignments, work.splits), (1000, lines));
            assert_eq!(work.width_reads.get(), 1000 - count);
            // Greedy reads each basis once. Plain fills need only the weight
            // to publish the final offer.
            assert_eq!(work.line_reads.get(), 1000);
            if width < 2000. {
                assert!(reference.layers.width_work.splits > 80);
            }
            for pass in [Measure, Place] {
                assert_eq!(jobs(&actual, pass), jobs(&reference, pass), "{pass:?}");
            }
            let expected = if jobs(&actual, Measure) > 0 { 1001 } else { 1 };
            assert_eq!([Flow, Reflow].map(|p| jobs(&actual, p)), [expected; 2]);
        }
    }
}

#[test]
fn dense_fill_resize_keeps_the_leaf_height_but_places_every_changed_box() {
    for (stride, narrow, wide) in [(1, 38_010., 70_010.), (2, 960., 1282.), (8, 960., 1280.)] {
        let wire = chips_with_fills(1000, |i| i % stride == 0);
        let mut actual = Tree::default();
        let mut reference = Tree::default();
        reference.layers.force_general_wrap = true;
        for tree in [&mut actual, &mut reference] {
            tree.upload(&wire).unwrap();
            tree.layout(narrow, 4000., 1.).unwrap();
        }
        for width in [wide, narrow] {
            for tree in [&mut actual, &mut reference] {
                tree.layout(width, 4000., 1.).unwrap();
            }
            compare(&actual, &reference);
            let visits = |t: &Tree| [Measure, Flow, Reflow, Place].map(|p| jobs(t, p));
            assert_eq!(visits(&actual), [0, 1, 1, 1001]);
            let work = &actual.layers.width_work;
            assert_eq!((work.line_reads.get(), work.assignments), (1000, 1000));
            if stride == 1 {
                assert_eq!((work.width_reads.get(), work.splits), (0, 1));
                let placed = &actual.layers.placement_work;
                assert_eq!((placed.solves, placed.resizes, placed.moves), (1, 1000, 0));
                assert_eq!(visits(&reference), [0, 1001, 1001, 1001]);
            }
            actual.layout(width, 4000., 1.).unwrap();
            assert!(actual.layers.trace.is_empty());
        }
    }
}

#[test]
fn one_share_only_covers_a_contiguous_run_of_equal_unbounded_weights() {
    for weight in [1.5, f64::MAX, f64::from_bits(1)] {
        let same = || weighted::weight(1, weight);
        let ids = [2, 3, 4, 5, 6];
        let wire = upload(&[
            node(1, 2, block(&[vec![1, 0], number(4, -0.5)]), &ids),
            node(2, 4, chip(12.), &[]),
            node(3, 4, weighted::size(1, same()), &[]),
            node(4, 4, weighted::size(1, same()), &[]),
            node(5, 4, weighted::size(1, same()), &[]),
            node(6, 4, chip(16.), &[]),
        ]);
        let mut actual = Tree::default();
        actual.upload(&wire).unwrap();
        for middle in [same(), px(1, 17.), weighted::weight(1, 3.), same()] {
            actual.patch(&set(4, 4, weighted::size(1, middle))).unwrap();
            for width in [95., 117., 95.] {
                actual.layout(width, 120., 1.25).unwrap();
                let mut reference = Tree::default();
                reference.layers.force_general_wrap = true;
                reference.upload(&actual.encode()).unwrap();
                reference.layout(width, 120., 1.25).unwrap();
                compare(&actual, &reference);
            }
        }
    }
}

#[test]
fn changed_shares_do_not_mask_other_inputs_or_skip_child_and_nearby_offers() {
    let tile = |h, pad: f64, turn| {
        block(&[
            vec![1, 0],
            px(2, h),
            [3, 0].into_iter().chain(pad.to_be_bytes()).collect(),
            number(79, turn),
            color([180, 0, 0]),
        ])
    };
    for kind in [1, 2] {
        let wire = upload(&[
            node(
                1,
                kind,
                block(&[vec![1, 0], number(4, -0.5)]),
                &[2, 3, 4, 5],
            ),
            node(2, 4, tile(20., 2., 0.), &[]),
            node(3, 4, tile(20., 0., 0.), &[]),
            node(4, 4, tile(20., 0., 0.), &[6]),
            node(6, 4, weighted::panel(1, 3, vec![1, 0]), &[]),
            nearby::mounted(node(5, 4, tile(20., 0., 0.), &[]), &[(4, 7)]),
            node(7, 4, weighted::panel(1, 3, vec![1, 0]), &[]),
        ]);
        let mut actual = Raster::default();
        let mut reference = Raster::default();
        reference.tree.layers.force_general_wrap = true;
        for r in [&mut actual, &mut reference] {
            r.tree.upload(&wire).unwrap();
            r.draw(160., 80., 1.25).unwrap();
        }
        for (w, height, pad, turn) in [
            (100., 28., 0., 0.), // competing Reflow
            (180., 28., 3., 0.), // competing Flow
            (90., 28., 3., 90.),
            (160., 28., 3., 90.), // a settled turn still projects the new width
            (100., 20., 0., 0.),
            (160., 20., 0., 0.),
        ] {
            let patch = set(3, 4, tile(height, pad, turn));
            for r in [&mut actual, &mut reference] {
                r.tree.patch(&patch).unwrap();
                r.draw(w, 80., 1.25).unwrap();
            }
            compare(&actual.tree, &reference.tree);
            assert_eq!(actual.pixels(), reference.pixels());
            assert!(!ran(&actual, Flow, 2) && !ran(&actual, Reflow, 2));
            assert!(ran(&actual, Flow, 4) && ran(&actual, Flow, 6));
            assert!(ran(&actual, Flow, 7));
            assert_eq!(bounds(&actual, 5).width, bounds(&actual, 7).width);
        }
    }
}

#[test]
fn bounded_shares_still_reflow_prose_at_the_final_width_and_scale() {
    let wire = upload(&[
        node(1, 2, block(&[vec![1, 0]]), &[2, 3, 4]),
        node(2, 4, weighted::panel(1, 2, two_rates(3., 40., 1.)), &[]),
        node(3, 7, block(&[vec![1, 0], px(2, 64.)]), &[5]),
        node(5, 5, text("one two"), &[]),
        node(
            4,
            4,
            weighted::panel(1, 3, bounded::bound(1, 5, 15., None, false)),
            &[],
        ),
    ]);
    let mut actual = Raster::default();
    actual.tree.upload(&wire).unwrap();
    for (width, scale) in [
        (360., 1.),
        (150., 1.),
        (200., 1.25),
        (400., 1.25),
        (360., 1.),
    ] {
        let mut reference = Raster::default();
        reference.tree.layers.force_general_wrap = true;
        reference.tree.upload(&wire).unwrap();
        assert!(
            actual.draw(width, 120., scale).unwrap() == reference.draw(width, 120., scale).unwrap()
        );
        compare(&actual.tree, &reference.tree);
        assert!(
            ran(&actual, Reflow, 3),
            "{width} @ {scale}: {:?}",
            bounds(&actual, 3)
        );
        if width == 150. || width == 400. {
            assert!(actual.tree.layers.placement_work.resizes > 0);
        }
    }
}

#[test]
fn a_weight_only_edit_repositions_peers_but_installs_hits_only_on_handoff() {
    for kind in [1, 2] {
        let mut r = Raster::default();
        r.tree
            .upload(&upload(&[
                node(1, kind, block(&[px(1, 120.)]), &[2, 3]),
                node(2, 4, weighted::panel(1, 2, vec![1, 0]), &[]),
                node(3, 4, weighted::panel(1, 3, vec![1, 0]), &[]),
            ]))
            .unwrap();
        let original = draw(&mut r).to_vec();
        assert_eq!(r.hit_at(70., 4.), Some((3, 10., 4.)));
        r.tree.patch(&weighted::edit(1, 2, 3.)).unwrap();
        r.prepare(180., 170., 1.)
            .unwrap()
            .submit(|_, _| Err("refused".into()))
            .unwrap_err();
        assert_eq!(bounds(&r, 3).x, 90.);
        assert_eq!(r.tree.layers.placement_work.resizes, 2);
        assert_eq!(r.pixels(), original);
        assert_eq!(r.hit_at(70., 4.), Some((3, 10., 4.)));
        assert_ne!(draw(&mut r), original);
        check_fresh(&r);
        assert_eq!(r.hit_at(70., 4.), Some((2, 70., 4.)));
        assert_eq!(r.hit_at(95., 4.), Some((3, 5., 4.)));
        r.tree.patch(&weighted::edit(1, 2, 1.)).unwrap();
        assert_eq!(draw(&mut r), original);
    }
}

#[test]
fn an_oversized_first_chip_pays_the_signed_gap_before_adding_the_next_width() {
    // In f32, (big - big) + 0.5 is 0.5 but big + (-big + 0.5) is zero.
    let big = 16_777_216.;
    let gaps = [number(36, -big), 4f64.to_be_bytes().to_vec()].concat();
    let mut t = Tree::default();
    t.upload(&upload(&[
        node(1, 2, block(&[vec![1, 0], gaps]), &[2, 3]),
        node(2, 4, chip(big), &[]),
        node(3, 4, chip(0.5), &[]),
    ]))
    .unwrap();
    for (width, y) in [(0.5, 0.), (0., 16.), (0.5, 0.)] {
        t.layout(width, 80., 1.).unwrap();
        assert_eq!(t.frame_by_id(2).y, 0.);
        assert_eq!(t.frame_by_id(3).y, y);
    }
}

#[test]
fn a_fill_charges_fixed_widths_before_gaps_not_the_greedy_cursor() {
    // big + 1 rounds to big, while (big - 1 - 1) + 1 is big - 1.
    // Using the cursor as the debit would give the fill one pixel, not two.
    let big = 16_777_216.;
    let mut t = Tree::default();
    t.upload(&upload(&[
        node(1, 2, block(&[vec![1, 0], number(4, -1.)]), &[2, 3, 4]),
        node(2, 4, chip(big), &[]),
        node(3, 4, weighted::size(1, vec![1, 0]), &[]),
        node(4, 4, chip(1.), &[]),
    ]))
    .unwrap();
    for (width, expected) in [(big, 2.), (big - 1., 1.), (big - 2., big - 2.), (big, 2.)] {
        t.layout(width as f32, 80., 1.).unwrap();
        assert_eq!(t.frame_by_id(3).width, expected as f32);
        assert_eq!(t.frame_by_id(3).y, if width == big - 2. { 11. } else { 0. });
    }
}

#[test]
fn the_same_size_row_installs_changed_breaks_and_hits_only_on_handoff() {
    for middle in [px(1, 20.), bounded::bound(1, 5, 20., None, false)] {
        check_break_handoff(middle);
    }
}

fn check_break_handoff(middle: Bytes) {
    let tile = |id: u8, width| block(&[width, px(2, 12.), color([id * 60, 0, 0]), vec![40, 1]]);
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 2, block(&[px(1, 44.), number(4, 4.)]), &[2, 3, 4]),
            node(2, 4, tile(2, px(1, 20.)), &[]),
            node(3, 4, tile(3, middle), &[]),
            node(4, 4, tile(4, px(1, 20.)), &[]),
        ]))
        .unwrap();
    let original = draw(&mut r).to_vec();
    let host = bounds(&r, 1);
    assert_eq!(r.hit_at(1., 17.), Some((4, 1., 1.)));
    // [20, 20 | 20] -> [21 | 20, 20], both exactly two lines.
    r.tree.patch(&set(2, 4, tile(2, px(1, 21.)))).unwrap();
    r.prepare(180., 170., 1.)
        .unwrap()
        .submit(|_, _| Err("refused".into()))
        .unwrap_err();
    assert_eq!(bounds(&r, 1), host);
    assert_eq!((bounds(&r, 3).x, bounds(&r, 4).x), (0., 24.));
    assert_eq!(r.pixels(), original);
    assert_eq!(r.hit_at(1., 17.), Some((4, 1., 1.)));
    assert_ne!(draw(&mut r), original);
    check_fresh(&r);
    assert_eq!(r.hit_at(1., 17.), Some((3, 1., 1.)));
    assert_eq!(r.hit_at(25., 17.), Some((4, 1., 1.)));
    assert_eq!(r.hit_at(25., 1.), None);
    r.tree.patch(&set(2, 4, tile(2, px(1, 20.)))).unwrap();
    assert_eq!(draw(&mut r), original);
    check_fresh(&r);
    assert_eq!(r.hit_at(1., 17.), Some((4, 1., 1.)));
}

#[test]
fn streamed_and_split_offers_match_fresh_general_layout_through_edits_and_reorders() {
    let host = |gap, even| block(&[vec![1, 0], px(2, 32.), number(4, gap), vec![37, even]]);
    let fill = || block(&[vec![1, 0], px(2, 12.)]);
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 2, host(4., 0), &[2, 3, 4, 5, 6]),
            node(2, 4, chip(20.), &[]),
            node(3, 4, chip(0.), &[]),
            node(4, 3, block(&[]), &[7]), // auto Column claims the available line
            node(7, 4, fill(), &[]),
            node(5, 4, block(&[px(1, 10.), vec![2, 0], number(79, 90.)]), &[]),
            node(6, 4, chip(20.), &[]),
        ]))
        .unwrap();
    let check = |r: &mut Raster, width, scale, split| {
        r.draw(width, 128., scale).unwrap();
        let mut reference = Raster::default();
        reference.tree.layers.force_general_wrap = true;
        reference.tree.upload(&r.tree.encode()).unwrap();
        assert_eq!(reference.draw(width, 128., scale).unwrap(), r.pixels());
        compare(&r.tree, &reference.tree);
        assert_eq!(r.tree.layers.width_work.splits > 0, split);
    };
    check(&mut r, 44., 1., false);
    for id in [2, 6] {
        r.tree.patch(&set(id, 4, fill())).unwrap();
        check(&mut r, 44., 1., true);
        r.tree.patch(&set(id, 4, chip(20.))).unwrap();
        check(&mut r, 44., 1., false);
    }
    for split in [false, true] {
        if split {
            // A weight on each side of a fixed run. The auto Column is a
            // charge, not a third fill, even at signed gaps and local turns.
            let fast = two_rates(f64::MAX, 10., 1.);
            let slow = weighted::weight(1, f64::from_bits(1));
            for (id, policy) in [(2, fast), (6, slow)] {
                r.tree
                    .patch(&set(id, 4, weighted::size(1, policy)))
                    .unwrap();
            }
        }
        for (gap, even, width, scale) in [
            (4., 1, 24., 1.),
            (-4., 0, 16., 1.),
            (-0.5, 0, 61., 1.5),
            (4., 0, 44., 1.),
        ] {
            r.tree.patch(&set(1, 2, host(gap, even))).unwrap();
            check(&mut r, width, scale, split);
        }
        for ids in [[4, 2, 5, 3, 6], [5, 3, 6, 2, 4], [2, 3, 4, 5, 6]] {
            r.tree.patch(&order(1, 2, &ids)).unwrap();
            check(&mut r, 44., 1., split);
        }
    }
    for id in [2, 6] {
        r.tree.patch(&set(id, 4, chip(20.))).unwrap();
    }
    check(&mut r, 44., 1., false);
}
