use super::*;

fn pens(r: &Raster, id: u64) -> (Vec<f32>, f32) {
    let l = &r.tree.layers;
    let run = l.runs[r.tree.elements.ids[&id]];
    (
        l.text
            .glyphs
            .get(&run.span)
            .iter()
            .map(|g| g.pos.x)
            .collect(),
        l.text.end_advance(&run),
    )
}

#[test]
fn scalar_gaps_inherit_independently_at_the_declaring_scale_and_share_only_equal_runs() {
    let mut r = Raster::default();
    let value = "e\u{301}\u{2003}猫";
    let leaf = |space: f64| block(&[text(value)[2..].to_vec(), number(50, space)]);
    // Same text and strike, four different effective gap pairs, including
    // explicit resets. The child's scale doesn't multiply an inherited gap.
    let doc = upload(&[
        node(
            1,
            3,
            block(&[
                number(78, 2.),
                number(16, 10.),
                number(49, 2.),
                number(50, 3.),
            ]),
            &[2, 3, 4, 5],
        ),
        node(
            2,
            5,
            block(&[text(value)[2..].to_vec(), number(49, 0.), number(50, 0.)]),
            &[],
        ),
        node(3, 5, text(value), &[]),
        node(4, 5, leaf(0.), &[]),
        node(
            5,
            5,
            block(&[number(78, 0.5), number(49, -1.), text(value)[2..].to_vec()]),
            &[],
        ),
    ]);
    r.tree.upload(&doc).unwrap();
    draw(&mut r);
    let (base, end) = pens(&r, 2);
    let verify = |r: &Raster, id, offsets: [f32; 4]| {
        let (actual, advance) = pens(r, id);
        assert_eq!(
            actual,
            base.iter()
                .zip(offsets)
                .map(|(x, d)| x + d)
                .collect::<Vec<_>>()
        );
        assert_eq!(advance, end + offsets[3]);
        assert_eq!(bounds(r, id).width, advance);
    };
    verify(&r, 3, [0., 4., 8., 18.]);
    verify(&r, 4, [0., 4., 8., 12.]);
    verify(&r, 5, [0., -1., -2., 3.]);
    r.tree.patch(&set(4, 5, leaf(-2.))).unwrap();
    draw(&mut r);
    verify(&r, 4, [0., 4., 8., 8.]);
    check_fresh(&r);
}

#[test]
fn invalid_spacing_even_in_a_dormant_style_is_atomic_on_both_ingresses() {
    let doc = upload(&[node(1, 4, block(&[]), &[2]), node(2, 5, text("ink"), &[])]);
    let mut w = Publisher::new(0);
    let mut live = Tree::for_session(0);
    let mut detached = Raster::default();
    w.apply(&doc, 1.).unwrap().install(&mut live);
    detached.tree.upload(&doc).unwrap();
    let expected = draw(&mut detached).to_vec();
    for raw in [
        block(&[number(49, f64::NAN)]),
        block(&[number(50, 1.), number(50, 2.)]),
        block(&[state(59, &[number(49, f64::INFINITY)])]),
        block(&[number(78, 4.), state(60, &[number(50, f32::MAX as f64)])]),
    ] {
        let patch = set(1, 4, raw);
        let err = detached.tree.patch(&patch).unwrap_err();
        assert_eq!(w.apply(&patch, 1.).err(), Some(err));
        assert_eq!(detached.tree.encode(), doc);
        assert_eq!(draw(&mut detached), expected);
    }
    let next = set(1, 4, block(&[number(49, 3.)]));
    w.apply(&next, 1.).unwrap().install(&mut live);
    live.refresh(180., 170., 1.).unwrap();
    detached.tree.patch(&next).unwrap();
    assert_eq!(
        live.seal().unwrap().rasterize().unwrap(),
        draw(&mut detached)
    );
}

#[test]
fn mixed_paragraph_fragments_keep_reference_word_metrics_and_wraps_inside_a_text_column() {
    let mut r = Raster::default();
    let style = |gaps: bool| {
        block(
            &[px(1, 68.)]
                .into_iter()
                .chain(gaps.then_some(number(49, 12.)))
                .chain(gaps.then_some(number(50, 7.)))
                .collect::<Vec<_>>(),
        )
    };
    let doc = upload(&[
        node(1, 8, style(false), &[2]),
        node(2, 7, block(&[px(1, 68.)]), &[3, 4]),
        node(3, 5, text("AA BB "), &[]),
        node(4, 5, text("CC DD"), &[]),
    ]);
    r.tree.upload(&doc).unwrap();
    let base = draw(&mut r).to_vec();
    let words = |r: &Raster| {
        r.tree
            .layers
            .paragraphs
            .fragments(r.tree.elements.ids[&2])
            .to_vec()
    };
    let old = words(&r);
    assert_eq!(old.len(), 4);
    assert!(old[3].baseline[1] > old[0].baseline[1]);
    r.tree.patch(&set(1, 8, style(true))).unwrap();
    assert_eq!(draw(&mut r), base);
    assert_eq!(words(&r), old);
}

#[test]
fn a_whitespace_run_has_no_terminal_gap_and_its_rule_uses_the_measured_width() {
    let mut r = Raster::default();
    let leaf = |s: &str| {
        block(&[
            text(s)[2..].to_vec(),
            number(49, 4.),
            number(50, 5.),
            vec![47, 1],
        ])
    };
    r.tree
        .upload(&upload(&[
            node(1, 1, block(&[]), &[2, 3]),
            node(2, 5, leaf(" "), &[]),
            node(3, 6, block(&[px(1, 5.)]), &[]),
        ]))
        .unwrap();
    draw(&mut r);
    let w = bounds(&r, 3).x;
    assert!(w > 0.);
    assert_eq!(pens(&r, 2).1, w);
    for (s, width) in [("", 0.), ("  ", 2. * w + 9.), ("   ", 3. * w + 18.)] {
        r.tree.patch(&set(2, 5, leaf(s))).unwrap();
        let pixels = draw(&mut r);
        let max_x = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(_, p)| p[3] != 0)
            .map(|(i, _)| i % 180)
            .max();
        assert_eq!(max_x, (width > 0.).then(|| width.ceil() as usize - 1));
        assert_eq!(bounds(&r, 3).x, width);
    }
}

#[test]
fn five_readers_keep_the_spacing_and_wrap_of_the_installed_custom_editor() {
    let mut fonts = Catalog::default();
    fonts
        .register(
            "local",
            400,
            false,
            text::BUNDLED_FONTS[4],
            &storage::Quota::detached_inline(),
        )
        .unwrap();
    let mut w = Publisher::new(0);
    w.set_fonts(fonts);
    let mut t = Tree::for_session(0);
    let style = |gap: f64| {
        block(&[
            b"\x12\x01\x00\x05local".to_vec(),
            number(16, 16.),
            number(49, gap),
            number(50, 2.),
        ])
    };
    let doc = upload(&[
        node(1, 4, style(0.), &[2]),
        node(
            2,
            12,
            block(&[text("ab cc\nxy")[2..].to_vec(), px(1, 50.), px(2, 64.)]),
            &[],
        ),
    ]);
    w.apply(&doc, 1.).unwrap().install(&mut t);
    let k = t.elements.ids[&2];
    let key = Attachment(k, t.elements.slots[k].attachment);
    let stops = |s: &Scene| {
        [4., 24., 44.].map(|y| {
            [0., 8., 15., 20., 30., 42.].map(|x| {
                match s
                    .navigation
                    .as_ref()
                    .unwrap()
                    .pick(key, [x, y], false, false)
                {
                    Some(editor::Pick::Caret(i, false)) => i,
                    _ => panic!("lost editor"),
                }
            })
        })
    };
    let frames = [0., 8., -14., 6., 0.].map(|gap| {
        w.apply(&set(1, 4, style(gap)), 1.).unwrap().install(&mut t);
        t.refresh(80., 64., 1.).unwrap();
        let s = t.seal().unwrap();
        let p = s.rasterize().unwrap();
        let picks = stops(&s);
        (s, p, picks)
    });
    for i in [1, 2, 3] {
        assert_ne!(frames[i].1, frames[0].1);
        assert_ne!(frames[i].2, frames[0].2);
    }
    assert_eq!(frames[0].1, frames[4].1);
    assert_eq!(frames[0].2, frames[4].2);
    for (s, p, picks) in frames {
        assert_eq!(p, s.rasterize().unwrap());
        assert_eq!(picks, stops(&s));
    }
}

#[test]
fn streamed_editor_ink_matches_expanded_detached_runs_across_batches_and_scales() {
    // Put the first visible ink beyond two replay batches. Combining marks,
    // whitespace, synthetic italic, signed gaps and right alignment must use
    // the same uninterrupted pen and bounds as the full glyph buffer.
    let value = format!("{}W e\u{301}猫 iW", " a".repeat(271));
    let mut writer = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let pins = [(1., 0.), (0.5, -1.), (2., 2.), (1., -5.), (1., 0.)].map(|(scale, gap)| {
        let attrs = block(&[
            vec![1, 0],
            vec![2, 0],
            vec![30, 2],
            number(49, gap),
            number(50, gap / 2.),
            number(16, 16.),
            b"\x14\x00\x06italic".to_vec(),
            text(&value)[2..].to_vec(),
        ]);
        let doc = upload(&[node(1, 10, attrs.clone(), &[])]);
        let edit = if t.root.is_none() {
            doc.clone()
        } else {
            set(1, 10, attrs)
        };
        writer.apply(&edit, scale).unwrap().install(&mut t);
        t.refresh(160., 48., scale).unwrap();
        let s = t.seal().unwrap();
        let actual = s.rasterize().unwrap();
        let mut reference = Tree::default();
        reference.upload_scaled(&doc, scale).unwrap();
        reference.refresh(160., 48., scale).unwrap();
        let full = reference.seal().unwrap();
        let run = t.layers.runs[t.root.unwrap()];
        let expanded = reference.layers.runs[reference.root.unwrap()];
        assert_eq!(run.metrics, expanded.metrics);
        assert!(t.layers.text.glyphs.get(&run.span).is_empty());
        let glyphs = reference.layers.text.glyphs.get(&expanded.span);
        assert_eq!(glyphs.len(), value.chars().count());
        let pens = t
            .layers
            .text
            .strike(run)
            .pens
            .positions(&value, run.metrics.spacing);
        assert!(pens.eq(glyphs.iter().map(|g| (g.id, g.pos.x))));
        assert!(actual.as_chunks::<4>().0.iter().any(|p| p[3] != 0));
        assert!(
            actual == full.rasterize().unwrap(),
            "scale={scale} gap={gap}"
        );
        assert!(s.rasterize_gray().unwrap() == full.rasterize_gray().unwrap());
        (s, actual)
    });
    for (s, pixels) in pins {
        assert!(pixels == s.rasterize().unwrap());
    }
}
