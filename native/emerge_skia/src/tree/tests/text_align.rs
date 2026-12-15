use super::*;
mod preformatted;

pub(super) fn host(align: Option<u8>) -> Bytes {
    let fields = [
        px(1, 100.),
        px(2, 40.),
        number(4, 4.),
        [vec![3, 0], 4f64.to_be_bytes().to_vec()].concat(),
        vec![40, 1],
    ];
    block(
        &fields
            .into_iter()
            .chain(align.map(|v| vec![30, v]))
            .collect::<Vec<_>>(),
    )
}
pub(super) fn label(align: Option<u8>) -> Bytes {
    block(
        &[vec![21, 0, 2, b'H', b'i'], vec![40, 1]]
            .into_iter()
            .chain(align.map(|v| vec![30, v]))
            .collect::<Vec<_>>(),
    )
}
pub(super) fn line() -> Bytes {
    upload(&[node(1, 4, host(None), &[2]), node(2, 5, label(None), &[])])
}

#[test]
fn inherited_text_alignment_consumes_the_offer_not_a_new_glyph_run() {
    let mut r = Raster::default();
    r.tree.upload(&line()).unwrap();
    let left = draw(&mut r).to_vec();
    let natural = bounds(&r, 2).width;
    assert!(natural > 14. && natural < 17.);
    for (parent, own, wide) in [
        (1, None, true),
        (2, None, true),
        (2, Some(0), false),
        (2, None, true),
        (0, None, false),
    ] {
        let n = r.tree.layers.invalidation_passes;
        let was_wide = bounds(&r, 2).width == 92.;
        r.tree.patch(&set(1, 4, host(Some(parent)))).unwrap();
        r.tree.patch(&set(2, 5, label(own))).unwrap();
        assert!(r.tree.layers.worksets_empty());
        draw(&mut r);
        assert_eq!(r.tree.layers.invalidation_passes, n + 1);
        assert_eq!(bounds(&r, 2).width, if wide { 92. } else { natural });
        assert!(!ran(&r, Measure, 2));
        assert_eq!(ran(&r, Flow, 2), wide != was_wide);
        if wide && was_wide {
            assert!(r.tree.layers.trace.contains(&(Compose, 2, Outputs::Draw)));
        }
        assert_eq!(
            r.hit_at(90., 10.),
            if wide {
                Some((2, 86., 6.))
            } else {
                Some((1, 90., 10.))
            }
        );
        check_fresh(&r);
    }
    assert_eq!(r.pixels(), left);
    assert_eq!(r.tree.layers.text.shapes, 1);
}

#[test]
fn a_sealed_text_box_owns_hits_even_after_another_alignment_is_accepted() {
    let mut r = Raster::default();
    r.tree.upload(&line()).unwrap();
    let a = draw(&mut r).to_vec();
    let center = set(1, 4, host(Some(1)));
    let off = set(1, 4, host(None));
    r.tree.patch(&center).unwrap();
    assert!(
        r.prepare(180., 170., 1.)
            .unwrap()
            .submit(|_, _| Err("handoff".into()))
            .is_err()
    );
    assert_eq!(r.pixels(), a);
    assert_eq!(r.hit_at(90., 10.), Some((1, 90., 10.)));
    r.settle(180., 170., 1.).unwrap();
    r.tree.patch(&off).unwrap();
    let pending = r.tree.encode();
    assert_eq!(
        r.tree.patch(&set(1, 4, host(Some(3)))).unwrap_err(),
        "invalid text alignment 3"
    );
    assert_eq!(
        r.tree.patch(&set(2, 5, block(&[vec![30]]))).unwrap_err(),
        "truncated EMRG data"
    );
    assert_eq!(r.tree.encode(), pending);
    r.install();
    assert_eq!(r.hit_at(90., 10.), Some((2, 86., 6.)));
    assert_eq!(draw(&mut r), a);
    assert_eq!(r.hit_at(90., 10.), Some((1, 90., 10.)));
}

#[test]
fn font_context_stops_at_an_override_and_a_cancelled_edit_schedules_no_text_work() {
    let mut r = Raster::default();
    let whole = upload(&[
        node(1, 3, host(None), &[2, 3]),
        node(2, 5, label(None), &[]),
        node(3, 4, host(Some(0)), &[4]),
        node(4, 5, label(None), &[]),
    ]);
    r.tree.upload(&whole).unwrap();
    let left = draw(&mut r).to_vec();
    let center = set(1, 3, host(Some(1)));
    r.tree.patch(&center).unwrap();
    r.tree.patch(&set(1, 3, host(None))).unwrap();
    assert_eq!(draw(&mut r), left);
    assert!(r.tree.layers.trace.is_empty());
    assert_eq!(r.tree.encode(), whole); // explicit left remains on the nested El
    r.tree.patch(&center).unwrap();
    draw(&mut r);
    assert_eq!(bounds(&r, 2).width, 92.);
    assert!(bounds(&r, 4).width < 17.);
    assert!(!ran(&r, Context, 3) && !ran(&r, Context, 4));
    assert_eq!(r.tree.layers.text.shapes, 1); // two independent sites, one glyph value
    check_fresh(&r);
}

#[test]
fn auto_text_reads_a_real_zero_offer_and_a_promoted_root_reads_the_viewport() {
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 4, block(&[px(1, 0.)]), &[2]),
            node(2, 5, label(Some(2)), &[]),
        ]))
        .unwrap();
    draw(&mut r);
    assert_eq!(bounds(&r, 2).width, 0.);
    assert!(r.pixels().iter().all(|v| *v == 0));
    r.tree.patch(&patch(1, 2, &[])).unwrap();
    for width in [180., 125., 180.] {
        r.draw(width, 50., 1.).unwrap();
        assert_eq!(bounds(&r, 2).width, width);
        assert_eq!(
            r.hit_at(width - 10., 9.),
            Some((2, f64::from(width) - 10., 9.))
        );
    }
    assert_eq!(r.tree.layers.text.shapes, 1);
}

pub(super) fn packed(width: Bytes) -> Bytes {
    upload(&[
        node(1, 1, block(&[px(1, 100.)]), &[2, 5]),
        node(2, 14, block(&[width, px(2, 24.), number(4, 4.)]), &[3, 4]),
        node(3, 5, label(None), &[]),
        node(4, 6, block(&[px(1, 30.), px(2, 20.)]), &[]),
        node(5, 6, block(&[vec![1, 0]]), &[]),
    ])
}
#[test]
fn aligned_text_can_change_the_content_cap_of_a_width_share() {
    let mut r = Raster::default();
    r.tree.upload(&packed(vec![1, 4, 1, 0])).unwrap(); // min(content(), fill())
    draw(&mut r);
    let cap = bounds(&r, 3).width + 4. + 30.;
    assert!(cap < 50.);
    for (mode, w) in [(0, cap), (1, 50.), (2, 50.), (0, cap)] {
        r.tree.patch(&set(3, 5, label(Some(mode)))).unwrap();
        draw(&mut r);
        assert_eq!((bounds(&r, 2).width, bounds(&r, 5).width), (w, 100. - w));
        check_fresh(&r);
    }
}

#[test]
fn auto_text_width_in_a_packed_column_is_known_before_its_peer_flows() {
    let mut r = Raster::default();
    r.tree.upload(&packed(vec![1, 1])).unwrap(); // content()
    draw(&mut r);
    let natural = bounds(&r, 3).width;
    for (mode, width) in [(1, 30.), (2, 30.), (0, natural)] {
        r.tree.patch(&set(3, 5, label(Some(mode)))).unwrap();
        draw(&mut r);
        assert_eq!(bounds(&r, 3).width, width);
        let packed = width + 4. + 30.;
        assert_eq!(
            (bounds(&r, 2).width, bounds(&r, 5).x, bounds(&r, 5).width),
            (packed, packed, 100. - packed)
        );
        assert_eq!(ran(&r, Measure, 2), mode != 2);
        check_fresh(&r);
    }
}

#[test]
fn detached_editor_measures_and_paints_the_inherited_padded_run_without_mutating_authored_text() {
    let mut field = Raster::default();
    let mut label = Raster::default();
    let attrs = |s: &str| {
        block(&[
            text(s)[2..].to_vec(),
            [vec![3, 0], 3f64.to_be_bytes().to_vec()].concat(),
        ])
    };
    for (r, kind) in [(&mut field, 10), (&mut label, 5)] {
        let wire = upload(&[
            node(1, 4, block(&[number(16, 22.)]), &[2]),
            node(2, kind, attrs("cat"), &[]),
        ]);
        r.tree.upload(&wire).unwrap();
        draw(r);
        assert_eq!(r.tree.encode(), wire);
    }
    assert_eq!(bounds(&field, 2), bounds(&label, 2));
    assert_eq!(field.pixels(), label.pixels());
    assert_eq!(
        field.tree.layers.runs[field.tree.elements.ids[&2]]
            .metrics
            .size,
        22.
    );
    field.tree.patch(&set(2, 10, attrs(""))).unwrap();
    draw(&mut field);
    assert!(bounds(&field, 2).height >= bounds(&label, 2).height);
    assert!(bounds(&field, 2).width >= 7.);
}

#[test]
fn multiline_reflows_at_viewport_width_and_same_length_edits_match_cold_frames() {
    let attrs = |value: &str| block(&[text(value)[2..].to_vec(), vec![1, 0], vec![47, 1]]);
    let full = upload(&[
        node(1, 3, block(&[vec![1, 0], number(16, 16.)]), &[2, 3]),
        node(2, 12, attrs("a aaa aa\n"), &[]),
        node(3, 5, text("marker"), &[]),
    ]);
    let mut r = Raster::default();
    r.tree.upload(&full).unwrap();
    let check = |r: &mut Raster, w: f32| {
        r.draw(w, 180., 1.).unwrap();
        let mut cold = Raster::default();
        cold.tree.upload(&r.tree.encode()).unwrap();
        assert_eq!(cold.draw(w, 180., 1.).unwrap(), r.pixels());
        let h = bounds(r, 2).height;
        assert_eq!(bounds(r, 3).y, h);
        h
    };
    let wide = check(&mut r, 160.);
    let narrow = check(&mut r, 36.);
    assert!(narrow > wide);
    assert_eq!(check(&mut r, 160.), wide);
    // Same advance total and scalar count, different wrap opportunities.
    for value in ["aaaaaa  \n", "\n\n", "", "a aaa aa\n"] {
        r.tree.patch(&set(2, 12, attrs(value))).unwrap();
        check(&mut r, 36.);
    }
    let invalid = block(&[vec![21, 0, 1, 0xff]]);
    let bad = set(2, 12, invalid);
    let mut w = Publisher::new(0);
    let mut t = Tree::for_session(0);
    w.apply(&full, 1.).unwrap().install(&mut t);
    assert!(r.tree.patch(&bad).is_err());
    assert!(w.apply(&bad, 1.).is_err());
    assert_eq!(r.tree.encode(), full);
    assert_eq!(t.encode(), full);
}

#[test]
fn five_revealed_carets_pick_their_own_installed_row_without_reshaping() {
    let full = upload(&[node(
        1,
        12,
        block(&[
            px(1, 80.),
            px(2, 12.),
            number(16, 16.),
            text("A\n猫\n\nB\nC")[2..].to_vec(),
        ]),
        &[],
    )]);
    let mut t = Tree::for_session(0);
    Publisher::new(0).apply(&full, 1.5).unwrap().install(&mut t);
    let k = t.elements.ids[&1];
    let key = Attachment(k, t.elements.slots[k].attachment);
    let field = t.elements.editors[&k].input.clone();
    let inbox = editor::Inbox::default();
    inbox.focus(Some(key));
    let rows = [0, 2, 4, 5, 7];
    let scenes = rows.map(|start| {
        inbox.pick(key, &field, editor::Pick::Caret(start, false));
        assert!(inbox.collect(&mut t));
        t.refresh(120., 60., 1.5).unwrap();
        (t.layers.text.shapes, t.seal().unwrap())
    });
    for (row, (shapes, s)) in rows.into_iter().zip(&scenes) {
        assert_eq!(*shapes, scenes[0].0);
        assert!(
            matches!(s.navigation.as_ref().unwrap().pick(key,[0.,5.],false,false),Some(editor::Pick::Caret(i,false)) if i==row)
        );
    }
}

#[test]
fn a_content_only_patch_recenters_the_whole_slide_label_inside_its_column() {
    let slide = |s| {
        upload(&[
            node(
                1,
                3,
                block(&[
                    px(1, 400.),
                    px(2, 200.),
                    [vec![3, 0], 48f64.to_be_bytes().to_vec()].concat(),
                ]),
                &[2],
            ),
            node(
                2,
                4,
                block(&[vec![5, 1], number(16, 48.), vec![40, 1]]),
                &[3],
            ),
            node(3, 5, text(s), &[]),
        ])
    };
    let mut r = Raster::default();
    r.tree.upload(&slide("Say")).unwrap();
    let initial = r.draw(400., 200., 1.).unwrap().to_vec();
    let first = bounds(&r, 2);
    for value in [
        "Say intro",
        "Say intro here",
        "Second slide notes",
        "Say intro",
        "Say",
    ] {
        let previous = bounds(&r, 2);
        r.tree.patch(&set(3, 5, text(value))).unwrap();
        r.draw(400., 200., 1.).unwrap();
        let frame = bounds(&r, 2);
        assert_eq!(frame.x + frame.width / 2., 200.);
        assert_eq!(frame.y, 48.);
        if value == "Second slide notes" {
            assert!(frame.width > previous.width && frame.x < previous.x);
        }
        if value != "Say" {
            assert!(frame.width > first.width && frame.x < first.x);
            assert!(r.pixels() != initial);
        } else {
            assert_eq!(frame, first);
            assert!(r.pixels() == initial);
        }
        let mut cold = Raster::default();
        cold.tree.upload(&slide(value)).unwrap();
        assert!(cold.draw(400., 200., 1.).unwrap() == r.pixels());
        assert_eq!(bounds(&cold, 2), frame);
        for x in [
            frame.x - 1.,
            frame.x + 1.,
            1.,
            200.,
            399.,
            frame.x + frame.width - 1.,
        ] {
            let pick = r.hit_at(x, 54.);
            assert_eq!(pick, cold.hit_at(x, 54.));
            let inside = (0.0..400.).contains(&x) && (frame.x..=frame.x + frame.width).contains(&x);
            assert_eq!(pick, inside.then_some((2, (x - frame.x).into(), 6.)));
        }
    }
}

#[test]
fn a_nested_row_label_moves_the_peer_only_when_its_advance_changes() {
    let row = |value| {
        upload(&[
            node(
                1,
                1,
                block(&[
                    px(1, 180.),
                    number(4, 4.),
                    b"\x12\x00\x00\x09monospace".to_vec(),
                ]),
                &[2, 4],
            ),
            node(2, 4, block(&[vec![40, 1]]), &[3]),
            node(3, 5, text(value), &[]),
            node(4, 4, nearby::chip(20., 20., [255, 0, 0], true), &[]),
        ])
    };
    let mut r = Raster::default();
    r.tree.upload(&row("Value: a")).unwrap();
    let original = draw(&mut r).to_vec();
    let start = bounds(&r, 4).x;
    for value in ["Value: ab", "Value: ac", "Value: a"] {
        let previous = r.pixels().to_vec();
        let old = bounds(&r, 4).x;
        r.tree.patch(&set(3, 5, text(value))).unwrap();
        draw(&mut r);
        assert!(r.pixels() != previous);
        let x = bounds(&r, 4).x;
        assert_eq!(x, bounds(&r, 2).width + 4.);
        assert_eq!(r.hit_at(x - 1., 5.), None);
        assert_eq!(r.hit_at(x + 1., 5.), Some((4, 1., 5.)));
        assert_eq!(
            r.pixels().as_chunks::<4>().0[5 * 180 + x.ceil() as usize],
            [255, 0, 0, 255]
        );
        match value {
            "Value: ab" => assert!(x > start && ran(&r, Measure, 2)),
            "Value: ac" => assert_eq!(x, old),
            _ => assert!(x == start && r.pixels() == original),
        }
        check_fresh(&r);
    }
}

#[test]
fn a_bare_front_label_reads_each_new_host_font_without_resizing_the_host() {
    let box_fields = [px(1, 100.), px(2, 50.), color([0; 3])];
    let white = vec![17, 0, 255, 255, 255];
    let mono = b"\x12\x00\x00\x09monospace".to_vec();
    let style = |size, spacing, fixed: bool| {
        [white.clone(), number(16, size), number(49, spacing)]
            .into_iter()
            .chain(fixed.then(|| mono.clone()))
            .collect::<Vec<_>>()
    };
    let host = |fields: &[Bytes]| block(&[&box_fields[..], fields].concat());
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            nearby::mounted(node(1, 4, host(&style(24., 0., false)), &[]), &[(6, 2)]),
            node(2, 5, text("Hi"), &[]),
        ]))
        .unwrap();
    draw(&mut r);
    let frame = bounds(&r, 1);
    let first = r.pixels().to_vec();
    for (size, spacing, fixed) in [
        (16., 0., false),
        (16., 0., true),
        (16., 4., true),
        (24., 4., true),
        (24., 0., false),
    ] {
        let fields = style(size, spacing, fixed);
        let previous = r.pixels().to_vec();
        r.tree.patch(&set(1, 4, host(&fields))).unwrap();
        draw(&mut r);
        let mut plain = Raster::default();
        let label = block(&[&fields[..], &[text("Hi")[2..].to_vec()]].concat());
        plain
            .tree
            .upload(&upload(&[
                node(1, 4, host(&[]), &[2]),
                node(2, 5, label, &[]),
            ]))
            .unwrap();
        assert!(draw(&mut plain) == r.pixels());
        assert!(previous != r.pixels());
        assert_eq!(bounds(&r, 1), frame);
        assert_eq!(bounds(&r, 2), bounds(&plain, 2));
        assert_eq!(
            r.tree.layers.runs[r.tree.elements.ids[&2]].metrics.size,
            size as f32
        );
        assert!(r.pixels().as_chunks::<4>().0.iter().any(|p| p[0] > 200));
    }
    assert!(r.pixels() == first);
}
