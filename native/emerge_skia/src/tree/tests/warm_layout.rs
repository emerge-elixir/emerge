use super::*;

fn measure(s: &str) -> Rect {
    let mut r = Raster::default();
    r.tree.upload(&upload(&[node(1, 5, text(s), &[])])).unwrap();
    draw(&mut r);
    bounds(&r, 1)
}

fn visits(r: &Raster, pass: layers::Pass) -> Vec<u64> {
    r.tree
        .layers
        .trace
        .iter()
        .filter_map(|&(p, id, _)| (p == pass).then_some(id))
        .collect()
}

#[test]
fn a_label_resize_reaches_content_boxes_but_stops_at_the_first_fixed_box() {
    let label = |s| block(&[text(s)[2..].to_vec(), vec![40, 1]]);
    let fixed = block(&[px(1, 100.), px(2, 100.), vec![5, 2], vec![6, 2]]);
    let short = measure("Hi");
    let long = measure("Hello!");
    assert!(short.width < long.width);
    for (parents, edge) in [
        (vec![node(1, 1, block(&[]), &[3])], None),
        (vec![node(1, 4, block(&[]), &[3])], None),
        (vec![node(1, 4, fixed.clone(), &[3])], Some(100.)),
        (
            vec![
                node(1, 4, el_child::demand(160., 160.), &[2]),
                node(2, 4, fixed.clone(), &[3]),
            ],
            Some(160.),
        ),
    ] {
        let mut r = Raster::default();
        let parent = parents.len() as u64;
        let nodes = [parents, vec![node(3, 5, label("Hi"), &[])]].concat();
        r.tree.upload(&upload(&nodes)).unwrap();
        let first = draw(&mut r).to_vec();
        for (s, size) in [("Hello!", long), ("Hi", short)] {
            let before = r.tree.layers.intrinsic.fixed;
            r.tree.patch(&set(3, 5, label(s))).unwrap();
            draw(&mut r);
            // Measure visits the immediate parent in both cases. A fixed box
            // returns its literal demand without reading the child's fit.
            assert_eq!(visits(&r, Measure), [3, parent]);
            assert_eq!(
                r.tree.layers.intrinsic.fixed - before,
                usize::from(edge.is_some())
            );
            assert_eq!(visits(&r, Place), [parent, 3]);
            if let Some(n) = edge {
                assert_eq!(
                    bounds(&r, parent),
                    Rect {
                        x: n - 100.,
                        y: n - 100.,
                        width: 100.,
                        height: 100.
                    }
                );
                assert_eq!(visits(&r, Flow), [3]);
                assert_eq!(visits(&r, Reflow), [3]);
            } else {
                assert_eq!(bounds(&r, parent), size);
                assert_eq!(visits(&r, Flow), [parent, 3]);
                assert_eq!(visits(&r, Reflow), [3, parent]);
            }
            assert_eq!(r.pixels() == first, s == "Hi");
            check_fresh(&r);
            let x = edge.map_or(0., |n| n - size.width);
            let y = edge.map_or(0., |n| n - size.height);
            assert_eq!(bounds(&r, 3), Rect { x, y, ..size });
            assert_eq!(r.hit_at(x + 0.5, y + 0.5), Some((3, 0.5, 0.5)));
            assert_eq!(r.hit_at(x - 0.5, y + 0.5), None);
            assert_eq!(r.hit_at(x + size.width + 0.5, y + 0.5), None);
            draw(&mut r);
            assert!(r.tree.layers.trace.is_empty());
        }
    }
}

#[test]
fn a_label_changes_ink_route_and_alignment_independently() {
    let label = |red: bool, click: bool, align| {
        block(
            &[text("Hello")[2..].to_vec(), vec![5, align]]
                .into_iter()
                .chain(red.then(|| color([255, 0, 0])))
                .chain(click.then(|| vec![40, 1]))
                .collect::<Vec<_>>(),
        )
    };
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 3, el_child::demand(160., 40.), &[2]),
            node(2, 5, label(true, true, 0), &[]),
        ]))
        .unwrap();
    let initial = draw(&mut r).to_vec();
    let size = measure("Hello");
    for (red, click, align, output) in [
        (false, true, 0, Outputs::Draw),
        (true, true, 0, Outputs::Draw),
        (true, false, 0, Outputs::Hit),
        (true, true, 0, Outputs::Hit),
        (true, true, 1, Outputs::Both),
        (true, true, 0, Outputs::Both),
    ] {
        r.tree.patch(&set(2, 5, label(red, click, align))).unwrap();
        r.prepare(180., 170., 1.)
            .unwrap()
            .submit(|_, same| {
                assert_eq!(same, output == Outputs::Hit);
                Ok(())
            })
            .unwrap();
        if output == Outputs::Both {
            assert_eq!(visits(&r, Place), [1, 2]);
            for pass in [Measure, Flow, Reflow] {
                assert!(visits(&r, pass).is_empty());
            }
        } else {
            assert_eq!(
                r.tree.layers.trace,
                [(Compose, 2, output), (Compose, 1, output)]
            );
        }
        let x = if align == 0 {
            0.
        } else {
            (160. - size.width) * 0.5
        };
        assert_eq!(bounds(&r, 2), Rect { x, ..size });
        assert_eq!(r.pixels() == initial, red && align == 0);
        assert_eq!(r.hit_at(x + 1., 2.), click.then_some((2, 1., 2.)));
        assert_eq!(r.hit_at(1., 2.).is_some(), click && align == 0);
        check_fresh(&r);
    }
}

#[test]
fn a_keyed_row_reorders_two_labels_without_measuring_either_run() {
    let label = |id, s| node(id, 5, block(&[text(s)[2..].to_vec(), vec![40, 1]]), &[]);
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 1, block(&[]), &[2, 3]),
            label(2, "One"),
            label(3, "Two"),
        ]))
        .unwrap();
    let initial = draw(&mut r).to_vec();
    let host = bounds(&r, 1);
    let attachment = |r: &Raster, id| r.tree.elements.slots[r.tree.elements.ids[&id]].attachment;
    let old = [2, 3].map(|id| attachment(&r, id));
    for ids in [[3, 2], [2, 3]] {
        r.tree.patch(&order(1, 1, &ids)).unwrap();
        draw(&mut r);
        assert_eq!(visits(&r, Measure), [1]);
        assert!(visits(&r, Flow).is_empty() && visits(&r, Reflow).is_empty());
        assert!((1..=3).all(|id| ran(&r, Place, id)));
        assert_eq!([2, 3].map(|id| attachment(&r, id)), old);
        assert_eq!(bounds(&r, 1), host);
        assert_eq!(r.pixels() == initial, ids == [2, 3]);
        let split = bounds(&r, ids[0]).width;
        assert_eq!(bounds(&r, ids[1]).x, split);
        assert_eq!(r.hit_at(1., 2.), Some((ids[0], 1., 2.)));
        assert_eq!(r.hit_at(split + 1., 2.), Some((ids[1], 1., 2.)));
        check_fresh(&r);
    }
}

fn measured(r: &mut Raster) -> LayoutWork {
    let mut work = LayoutWork::default();
    r.tree
        .layout_with_work(180., 170., 1., Some(&mut work))
        .unwrap();
    assert_eq!(work.measures, visits(r, Measure).len() as u64);
    assert_eq!(work.placements, visits(r, Place).len() as u64);
    work
}

fn warm_repeat(r: &mut Raster) {
    let work = measured(r);
    assert!(r.tree.layers.trace.is_empty());
    assert!(work.reused_measure && work.reused_placement);
    draw(r);
    check_fresh(r);
}

#[test]
fn a_taller_control_shifts_a_warm_column_without_remeasuring_its_label() {
    let control = |h| block(&[px(2, h)]);
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 3, block(&[]), &[2, 3]),
            node(2, 4, control(10.), &[]),
            node(3, 3, block(&[vec![40, 1]]), &[4]),
            node(4, 5, text("Body"), &[]),
        ]))
        .unwrap();
    let cold = measured(&mut r);
    assert_eq!((cold.measures, cold.placements), (4, 4));
    warm_repeat(&mut r);
    let first = r.pixels().to_vec();
    for h in [20., 10.] {
        r.tree.patch(&set(2, 4, control(h))).unwrap();
        let shifted = measured(&mut r);
        assert_eq!(shifted.placements, 4);
        assert_eq!(visits(&r, Reflow), [2, 1]);
        assert!(visits(&r, Flow).is_empty());
        assert_eq!(visits(&r, Measure), [2, 1]);
        assert!(!shifted.reused_measure && !shifted.reused_placement);
        warm_repeat(&mut r);
        for id in [3, 4] {
            assert_eq!(bounds(&r, id).y, h as f32);
        }
        assert_eq!(r.hit_at(1., h as f32 + 1.), Some((3, 1., 1.)));
        assert_eq!(r.hit_at(1., h as f32 - 1.), None);
        assert_eq!(r.pixels() == first, h == 10.);
    }
}

#[test]
fn paragraph_fragments_survive_clean_reads_and_follow_width_and_font_in_a_document() {
    for (column, words, width, lines) in [
        (false, "Hello paragraph cache", 120., [3, 3, 3, 3]),
        (
            false,
            "Paragraph inline text stores fragments",
            120.,
            [4, 4, 5, 4],
        ),
        (true, "alpha beta gamma delta", 128., [2, 3, 4, 2]),
    ] {
        let host = |w, size| block(&[px(1, w), number(16, size), number(4, 4.)]);
        let wire = |w, size| {
            let label = node(3, 5, text(words), &[]);
            if column {
                upload(&[
                    node(1, 8, host(w, size), &[2, 4]),
                    node(2, 7, block(&[vec![1, 1]]), &[3]),
                    label,
                    node(4, 5, text("tail"), &[]),
                ])
            } else {
                upload(&[node(1, 7, host(w, size), &[3]), label])
            }
        };
        let paragraph = if column { 2 } else { 1 };
        let fragments = |r: &Raster| {
            r.tree
                .layers
                .paragraphs
                .fragments(r.tree.elements.ids[&paragraph])
                .to_vec()
        };
        let mut r = Raster::default();
        r.tree.upload(&wire(width, 16.)).unwrap();
        for (i, (w, size)) in [(width, 16.), (82., 16.), (82., 19.), (width, 16.)]
            .into_iter()
            .enumerate()
        {
            if i > 0 {
                r.tree
                    .patch(&set(1, if column { 8 } else { 7 }, host(w, size)))
                    .unwrap();
            }
            let work = measured(&mut r);
            assert!(work.placements > 0);
            let f = fragments(&r);
            assert!(ran(&r, Reflow, paragraph));
            assert_eq!(ran(&r, Measure, 3), i != 1); // No new strike demand on width alone.
            assert_eq!(
                f.chunk_by(|a, b| a.baseline[1] == b.baseline[1]).count(),
                lines[i]
            );
            assert_eq!(f.len(), words.split_whitespace().count());
            if column {
                assert_eq!(bounds(&r, 4).y, bounds(&r, 2).height + 4.);
            }
            warm_repeat(&mut r);
            assert_eq!(fragments(&r), f);
            let mut cold = Raster::default();
            cold.tree.upload(&wire(w, size)).unwrap();
            draw(&mut cold);
            assert_eq!(fragments(&cold), f);
        }
    }
}
