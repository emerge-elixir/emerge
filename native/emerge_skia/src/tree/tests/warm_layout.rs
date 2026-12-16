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
    let hot = hot_label(&r, 1);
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
        hot(&r);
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
    let hot = hot_label(&r, 2);
    let host = bounds(&r, 1);
    let attachment = |r: &Raster, id| r.tree.elements.slots[r.tree.elements.ids[&id]].attachment;
    let old = [2, 3].map(|id| attachment(&r, id));
    for ids in [[3, 2], [2, 3]] {
        r.tree.patch(&order(1, 1, &ids)).unwrap();
        draw(&mut r);
        hot(&r);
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
        assert_eq!(shifted.placements, 3);
        assert_eq!(r.tree.layers.placement_work.solves, 2);
        assert_eq!(r.tree.layers.placement_work.moves, 1);
        assert_eq!(r.tree.layers.placement_work.edges, 2);
        assert!(!ran(&r, Place, 4));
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

#[test]
fn a_wrapped_row_changes_lines_without_remeasuring_its_three_labels() {
    let host = |w| {
        block(&[
            px(1, w),
            [number(36, 4.), 6f64.to_be_bytes().to_vec()].concat(),
        ])
    };
    let label = |id, s| node(id, 5, block(&[text(s)[2..].to_vec(), vec![40, 1]]), &[]);
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 2, host(160.), &[2, 3, 4]),
            label(2, "alpha"),
            label(3, "beta"),
            label(4, "gamma"),
        ]))
        .unwrap();
    let cold = measured(&mut r);
    assert_eq!(cold.measures, 4);
    warm_repeat(&mut r);
    let first = r.pixels().to_vec();
    let shapes = r.tree.layers.text.shapes;
    for w in [72., 160.] {
        r.tree.patch(&set(1, 2, host(w))).unwrap();
        let work = measured(&mut r);
        assert_eq!(visits(&r, Measure), [1]);
        assert!(work.placements > 0);
        assert_eq!(r.tree.layers.text.shapes, shapes);
        warm_repeat(&mut r);
        let [a, b, c] = [2, 3, 4].map(|id| bounds(&r, id));
        for (prev, next) in [(a, b), (b, c)] {
            let expected = if w == 72. {
                (0., prev.y + prev.height + 6.)
            } else {
                (prev.x + prev.width + 4., 0.)
            };
            assert_eq!((next.x, next.y), expected);
        }
        assert_eq!(bounds(&r, 1).height, c.y + c.height);
        for (id, f) in [(2, a), (3, b), (4, c)] {
            assert_eq!(r.hit_at(f.x + 1., f.y + 1.), Some((id, 1., 1.)));
        }
        assert_eq!(r.pixels() == first, w == 160.);
    }
}

#[test]
fn every_multiline_caret_follows_the_installed_width_and_strike_after_a_clean_read() {
    let attrs = |w, size| {
        block(&[
            text("alpha beta gamma delta")[2..].to_vec(),
            px(1, w),
            number(16, size),
        ])
    };
    let mount = |w, size| {
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(0);
        p.apply(&upload(&[node(1, 12, attrs(w, size), &[])]), 1.)
            .unwrap()
            .install(&mut t);
        (p, t)
    };
    // Sample the same grid through every resize, including clamping at the
    // right and bottom of the sealed editor (these are not pointer hits).
    let picks = |s: &paint::Scene| {
        let nav = s.navigation.as_ref().unwrap();
        let key = nav.tab(None, false).unwrap().key;
        (0..170)
            .flat_map(|y| {
                (0..120).map(move |x| {
                    match nav.pick(key, [x as f64 + 0.5, y as f64 + 0.5], false, false) {
                        Some(editor::Pick::Caret(i, false)) => i,
                        _ => panic!("missing caret"),
                    }
                })
            })
            .collect::<Vec<_>>()
    };
    let frame = |t: &Tree| t.frame_by_id(1);
    let (mut p, mut t) = mount(72., 16.);
    t.refresh(180., 170., 1.).unwrap();
    let initial = t.seal().unwrap();
    let first = picks(&initial);
    let pixels = initial.rasterize().unwrap();
    for (i, (w, size, rows)) in [
        (72., 16., &[0, 6, 11, 17][..]),
        (120., 16., &[0, 11]),
        (56., 20., &[0, 5, 11, 14, 17]),
        (72., 16., &[0, 6, 11, 17]),
    ]
    .into_iter()
    .enumerate()
    {
        p.apply(&set(1, 12, attrs(w, size)), 1.)
            .unwrap()
            .install(&mut t);
        t.refresh(180., 170., 1.).unwrap();
        let s = t.seal().unwrap();
        let stops = picks(&s);
        if i == 0 {
            assert!(t.layers.trace.is_empty());
        } else {
            for pass in [Measure, Reflow, Place] {
                assert!(t.layers.trace.contains(&(pass, 1, Outputs::Both)));
            }
        }
        let starts = stops.as_chunks::<120>().0;
        assert!(
            starts
                .chunk_by(|a, b| a[0] == b[0])
                .map(|group| group[0][0])
                .eq(rows.iter().copied())
        );
        let shapes = t.layers.text.shapes;
        t.refresh(180., 170., 1.).unwrap();
        assert!(t.layers.trace.is_empty());
        let repeat = t.seal().unwrap();
        assert!(s.same_drawing(&repeat));
        assert_eq!(t.layers.text.shapes, shapes);
        assert_eq!(picks(&repeat), stops);
        let (_, mut cold) = mount(w, size);
        cold.refresh(180., 170., 1.).unwrap();
        assert_eq!(frame(&t), frame(&cold));
        let fresh = cold.seal().unwrap();
        assert_eq!(s.rasterize().unwrap(), fresh.rasterize().unwrap());
        assert_eq!(stops, picks(&fresh));
        assert_eq!(stops == first, w == 72.);
        assert_eq!(picks(&initial), first);
        assert_eq!(initial.rasterize().unwrap(), pixels);
    }
}

#[test]
fn a_clean_label_needs_neither_a_measure_pass_nor_new_glyph_metrics() {
    let label = |red| block(&[text("Hello")[2..].to_vec(), color([red, 0, 0])]);
    for wrapped in [false, true] {
        let mut r = Raster::default();
        let nodes = wrapped
            .then(|| node(1, 3, block(&[]), &[2]))
            .into_iter()
            .chain([node(2, 5, label(200), &[])])
            .collect::<Vec<_>>();
        r.tree.upload(&upload(&nodes)).unwrap();
        let first = draw(&mut r).to_vec();
        let hot = hot_label(&r, 1);
        assert_eq!(visits(&r, Measure).len(), nodes.len());
        let frame = bounds(&r, 2);
        for red in [0, 200] {
            draw(&mut r);
            assert!(r.tree.layers.trace.is_empty());
            assert_eq!(bounds(&r, 2), frame);
            r.tree.patch(&set(2, 5, label(red))).unwrap();
            draw(&mut r);
            hot(&r);
            assert_eq!(r.tree.layers.trace.len(), nodes.len());
            assert!(
                r.tree
                    .layers
                    .trace
                    .iter()
                    .all(|&(p, _, o)| p == Compose && o == Outputs::Draw)
            );
            assert_eq!(bounds(&r, 2), frame);
            assert_eq!(first == r.pixels(), red == 200);
            check_fresh(&r);
        }
    }
}

// Detached dense strikes don't go through the sampled/sparse query counter.
// Track the actual strike and the number of shaped runs instead.
fn hot_label(r: &Raster, shapes: usize) -> impl Fn(&Raster) + use<> {
    let strike = |r: &Raster| {
        let t = &r.tree;
        t.layers
            .text
            .strike(t.layers.runs[t.elements.ids[&2]])
            .clone()
    };
    let first = strike(r);
    let check = move |r: &Raster| {
        assert_eq!(r.tree.layers.text.shapes, shapes);
        assert!(std::sync::Arc::ptr_eq(&first, &strike(r)));
    };
    check(r);
    check
}

#[test]
fn a_changed_root_offer_stops_above_sixty_four_clean_edges() {
    let root = |w| block(&[px(1, w), px(2, 120.)]);
    let col = block(&[
        px(1, 300.),
        px(2, 80.),
        [3, 0].into_iter().chain(1f64.to_be_bytes()).collect(),
    ]);
    let label = |s| block(&[text(s)[2..].to_vec(), vec![40, 1]]);
    let rows = std::iter::once(node(1, 3, root(320.), &[2]))
        .chain((2..65).map(|id| node(id, 3, col.clone(), &[id + 1])))
        .chain([node(65, 5, label("deep retained text"), &[])])
        .collect::<Vec<_>>();
    let mut r = Raster::default();
    r.tree.upload(&upload(&rows)).unwrap();
    let first = draw(&mut r).to_vec();
    assert_eq!(visits(&r, Measure).len(), 65);
    let leaf = bounds(&r, 65);
    assert_eq!((leaf.x, leaf.y), (63., 63.));
    assert!(first.iter().any(|&v| v != 0));
    assert_eq!(r.hit_at(64., 65.), Some((65, 1., 2.)));
    for w in [316., 320.] {
        r.tree.patch(&set(1, 3, root(w))).unwrap();
        draw(&mut r);
        assert!(r.tree.layers.trace.iter().all(|&(_, id, _)| id == 1));
        assert_eq!(bounds(&r, 1).width, w as f32);
        assert_eq!(visits(&r, Measure), [1]);
        assert_eq!(r.tree.layers.text.shapes, 1);
        assert_eq!(bounds(&r, 65), leaf);
        assert_eq!(r.pixels(), first);
        assert_eq!(r.hit_at(64., 65.), Some((65, 1., 2.)));
        check_fresh(&r);
    }
    r.tree.patch(&set(65, 5, label("new"))).unwrap();
    assert_ne!(draw(&mut r), first);
    assert_eq!(visits(&r, Measure), [65, 64]);
    assert_eq!(r.tree.layers.text.shapes, 2);
    assert!(bounds(&r, 65).width < leaf.width);
    check_fresh(&r);
}

#[test]
fn a_label_edit_moves_the_fixed_font_peer_but_only_scale_reshapes_both() {
    let label = |s, size: Option<f64>| {
        block(
            &[text(s)[2..].to_vec(), vec![40, 1]]
                .into_iter()
                .chain(size.map(|v| number(16, v)))
                .collect::<Vec<_>>(),
        )
    };
    let parent = |size| block(&[number(16, size)]);
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 1, parent(16.), &[2, 3]),
            node(2, 5, label("Hi", None), &[]),
            node(3, 5, label("Two", Some(12.)), &[]),
        ]))
        .unwrap();
    draw(&mut r);
    assert_eq!(r.tree.layers.text.shapes, 2);
    let mut previous = bounds(&r, 3).x;
    for (edit, scale, size) in [
        (Some(set(2, 5, label("Hello", None))), 1., 16.),
        (Some(set(1, 1, parent(20.))), 1., 20.),
        (Some(set(2, 5, label("Hello", Some(22.)))), 1., 22.),
        (None, 2., 44.),
        (None, 1., 22.),
    ] {
        let before = r.tree.layers.text.shapes;
        let both = edit.is_none();
        if let Some(edit) = edit {
            r.tree.patch(&edit).unwrap();
        }
        r.draw(180., 170., scale).unwrap();
        let metric = |id| r.tree.layers.runs[r.tree.elements.ids[&id]].metrics.size;
        let peer = bounds(&r, 3);
        let readers: &[u64] = if both { &[2, 3, 1] } else { &[2, 1] };
        assert_eq!(visits(&r, Measure), readers);
        assert_eq!(r.tree.layers.text.shapes, before + readers.len() - 1);
        assert_eq!((metric(2), metric(3)), (size, 12. * scale));
        assert_eq!(peer.x, bounds(&r, 2).width);
        assert_ne!(peer.x, previous);
        previous = peer.x;
        assert_eq!(r.hit_at(peer.x + scale, scale), Some((3, 1., 1.)));
        let mut cold = Raster::default();
        cold.tree.upload_scaled(&r.tree.encode(), scale).unwrap();
        assert_eq!(cold.draw(180., 170., scale).unwrap(), r.pixels());
        for id in 1..=3 {
            assert_eq!(bounds(&r, id), bounds(&cold, id));
        }
        r.draw(180., 170., scale).unwrap();
        assert!(r.tree.layers.trace.is_empty());
        assert_eq!(r.tree.layers.text.shapes, before + readers.len() - 1);
    }
}

#[test]
fn a_nested_label_resize_moves_a_natural_column_peer_but_cannot_widen_a_fixed_clip() {
    let label = |s| block(&[text(s)[2..].to_vec(), vec![40, 1]]);
    let doc = |s, fixed| {
        upload(&[
            node(4, 1, block(&[px(1, 300.), px(2, 60.)]), &[1, 5]),
            node(
                1,
                3,
                block(&[number(16, 18.), if fixed { px(1, 20.) } else { vec![1, 1] }]),
                &[2],
            ),
            node(2, 4, block(&[]), &[3]),
            node(3, 5, label(s), &[]),
            node(5, 4, nearby::chip(20., 20., [0, 0, 255], true), &[]),
        ])
    };
    for scale in [0.5, 1., 2.] {
        let (w, h) = (600., 200.);
        for fixed in [false, true] {
            let mut r = Raster::default();
            r.tree.upload_scaled(&doc("a", fixed), scale).unwrap();
            r.draw(w, h, scale).unwrap();
            let mut previous = bounds(&r, 5).x;
            for (s, grows) in [
                ("a wide label", true),
                ("b", false),
                ("a wider label again", true),
            ] {
                r.tree.patch(&set(3, 5, label(s))).unwrap();
                let mut cold = Raster::default();
                cold.tree.upload_scaled(&doc(s, fixed), scale).unwrap();
                assert!(r.draw(w, h, scale).unwrap() == cold.draw(w, h, scale).unwrap());
                for id in 1..=5 {
                    assert_eq!(bounds(&r, id), bounds(&cold, id));
                }
                let run = r.tree.layers.runs[r.tree.elements.ids[&3]];
                let font = r.tree.layers.text.strike(run).font();
                assert_eq!(font.size(), 18. * scale);
                let (advance, ink) = font.measure_str(s, None);
                let natural = (-ink.left).max(0.) + advance.max(ink.right);
                let edge = if fixed { 20. * scale } else { natural };
                assert_eq!(bounds(&r, 3).width, natural);
                assert_eq!(bounds(&r, 2).width, natural);
                assert_eq!(bounds(&r, 1).width, edge);
                assert_eq!(bounds(&r, 5).x, edge);
                if fixed {
                    assert_eq!(edge, previous);
                } else {
                    assert!(if grows {
                        edge > previous
                    } else {
                        edge < previous
                    });
                }
                previous = edge;
                assert_eq!(r.hit_at(edge + 3. * scale, 4. * scale), Some((5, 3., 4.)));
                if fixed && grows {
                    let x = 45. * scale;
                    assert!(natural > x);
                    assert_eq!(r.hit_at(x, 4. * scale), None);
                    assert!(
                        r.pixels()
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .enumerate()
                            .all(|(i, p)| ((i % 600) as f32) < 40. * scale || p[3] == 0)
                    );
                }
                r.draw(w, h, scale).unwrap();
                assert!(r.tree.layers.trace.is_empty());
            }
        }
    }
}
