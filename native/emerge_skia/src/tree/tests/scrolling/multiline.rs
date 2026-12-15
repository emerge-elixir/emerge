use super::*;

fn field(w: f64, h: f64, y: f64, content: &str) -> Bytes {
    block(&[
        px(1, w),
        px(2, h),
        number(16, 16.),
        vec![7, 1],
        vec![8, 1],
        [3, 0].into_iter().chain(2f64.to_be_bytes()).collect(),
        fraction(86, y),
        text(content)[2..].to_vec(),
    ])
}

#[test]
fn streamed_rows_match_expanded_glyphs_across_batches_breaks_and_pinned_edits() {
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let samples = [
        "W".repeat(editor::INLINE),
        "W".repeat(editor::INLINE + 1),
        "éβ a\n\nXyz\t \r\n".repeat(60),
        "wide word 中 café ".repeat(75),
        "short".to_owned(),
    ];
    let frames = samples
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let attrs = block(&[
                px(1, 111.),
                px(2, 164.),
                number(16, 13.),
                vec![7, 1],
                vec![30, (i % 3) as u8],
                vec![47, 1],
                vec![48, 1],
                number(49, -0.75),
                number(50, 1.25),
                fraction(86, 0.5),
                text(value)[2..].to_vec(),
            ]);
            let full = upload(&[node(1, 12, attrs.clone(), &[])]);
            let edit = if i == 0 {
                full.clone()
            } else {
                set(1, 12, attrs)
            };
            p.apply(&edit, 1.).unwrap().install(&mut t);
            let mut reference = Tree::with_headroom(0);
            reference.upload(&full).unwrap();
            let frame = |t: &mut Tree| {
                t.refresh(128., 180., 1.).unwrap();
                t.seal().unwrap()
            };
            let compact = frame(&mut t);
            let expanded = frame(&mut reference);
            if value.len() > editor::INLINE {
                assert!(compact.packed_counts()[1] < expanded.packed_counts()[1]);
            }
            (compact, expanded.rasterize().unwrap())
        })
        .collect::<Vec<_>>();
    for (scene, pixels) in frames {
        assert!(scene.rasterize().unwrap() == pixels);
    }
}

#[test]
fn shared_bands_keep_partial_selection_edges_across_an_empty_row_and_aligned_rules() {
    // Select four leading/trailing spaces partially, plus the full middle row.
    let value = "    \n\n      \n    ";
    let attrs = block(&[
        px(1, 96.),
        px(2, 112.),
        number(16, 16.),
        vec![30, 2],
        vec![47, 1],
        vec![48, 1],
        text(value)[2..].to_vec(),
    ]);
    let mut t = Tree::for_session(0);
    Publisher::new(0)
        .apply(&upload(&[node(1, 12, attrs, &[])]), 1.)
        .unwrap()
        .install(&mut t);
    let k = t.elements.ids[&1];
    let key = Attachment(k, t.elements.slots[k].attachment);
    let input = t.elements.editors[&k].input.clone();
    let inbox = editor::Inbox::default();
    inbox.focus(Some(key));
    let pins = [(1, 15), (15, 1), (6, 12), (0, 4), (13, 17)].map(|(anchor, cursor)| {
        inbox.pick(key, &input, editor::Pick::Caret(anchor, false));
        inbox.pick(key, &input, editor::Pick::Caret(cursor, true));
        assert!(inbox.collect(&mut t));
        t.refresh(96., 112., 1.).unwrap();
        (
            t.seal().unwrap(),
            anchor.min(cursor)..anchor.max(cursor),
            cursor,
        )
    });
    let src = t.layers.text.lines(t.layers.runs[k]);
    for (scene, selection, cursor) in pins {
        let pixels = scene.rasterize().unwrap();
        for (i, row) in src.rows(96.).enumerate() {
            let y = (i as f32 * src.height + 2.) as usize;
            let a = row.range().start.max(selection.start);
            let b = row.range().end.min(selection.end);
            let x = 96. - row.width;
            let caret = (row.range().start..=row.range().end)
                .contains(&cursor)
                .then(|| (x + src.edge(row, cursor)).min(96. - 1.28));
            for col in 0..96 {
                let left = col as f32;
                if caret.is_some_and(|c| c < left + 1. && c + 1.28 > left) {
                    continue;
                }
                // A fractional space covers only part of its boundary pixel.
                let coverage = if a < b {
                    ((x + src.edge(row, b)).min(left + 1.) - (x + src.edge(row, a)).max(left))
                        .max(0.)
                } else {
                    0.
                };
                let alpha = pixels[4 * (96 * y + col) + 3];
                assert!(
                    alpha.abs_diff((102. * coverage).round() as u8) <= 1,
                    "line {i}, x={col}, alpha={alpha}"
                );
            }
        }
    }
}

#[test]
fn five_viewports_keep_their_ink_picks_and_chrome_through_scroll_wrap_and_replacement() {
    let value = "alpha beta gamma delta\nlast\n";
    for headroom in [0, 80] {
        let mut t = Tree::for_session(0);
        let mut p = Publisher::new(headroom);
        let frames = [
            (72., 40., 0., value, 1.),
            (72., 40., 0.5, value, 1.),
            (72., 40., 1., value, 1.),
            (56., 44., 1., value, 1.5),
            (56., 44., 1., "abc", 1.5),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (w, h, y, content, scale))| {
            let a = field(w, h, y, content);
            let wire = upload(&[node(1, 12, a.clone(), &[])]);
            if i == 0 {
                p.apply(&wire, scale).unwrap().install(&mut t);
            } else if i < 3 {
                assert!(set_input(&mut t, 1, [0., y], i as u64, None));
            } else {
                p.apply(&set(1, 12, a), scale).unwrap().install(&mut t);
            }
            t.refresh(160., 120., scale).unwrap();
            let k = t.elements.ids[&1];
            let key = Attachment(k, t.elements.slots[k].attachment);
            let view = t.layers.scroll.view(k);
            let src = t.layers.text.lines(t.layers.runs[k]);
            let rows = src.rows((w as f32 - 4.) * scale).collect::<Vec<_>>();
            let range = (rows.len() as f32 * src.height - (h as f32 - 4.) * scale).max(0.);
            assert_eq!(view.range, [0., range]);
            assert_eq!(range > 0., i != 4);
            if i == 1 || i == 2 {
                assert!(
                    t.layers
                        .trace
                        .iter()
                        .all(|(p, _, _)| matches!(p, PaintContext | Compose | Project))
                );
            }
            let expected = rows[((view.offset()[1] + scale) / src.height).floor() as usize].start;
            let mut detached = Tree::with_headroom(headroom);
            detached.upload(&wire).unwrap();
            detached.refresh(160., 120., scale).unwrap();
            let pixels = detached.seal().unwrap().rasterize().unwrap();
            let frame = t.seal().unwrap();
            (frame, pixels, key, expected, range, y)
        })
        .collect::<Vec<_>>();
        for (frame, pixels, key, expected, range, y) in frames {
            assert!(frame.rasterize().unwrap() == pixels);
            let pick = frame
                .navigation
                .as_ref()
                .unwrap()
                .pick(key, [2., 3.], false, false);
            assert!(matches!(pick,Some(editor::Pick::Caret(i,false)) if i == expected as usize));
            let port = frame.hits.scroll_port(key);
            assert_eq!(port.is_some(), range > 0.);
            if let Some(port) = port {
                assert_eq!(port.view.range, [0., range]);
                assert_eq!(port.view.axes[1].pos, y);
            }
        }
    }
}

#[test]
fn caret_reveal_retires_stale_scroll_input_but_does_not_override_a_new_app_position() {
    let mut t = Tree::for_session(0);
    let mut publisher = Publisher::new(0);
    let content = "one\ntwo\nthree\nfour\nfive\nsix";
    let attrs = |y| field(80., 48., y, content);
    publisher
        .apply(&upload(&[node(1, 12, attrs(0.), &[])]), 1.)
        .unwrap()
        .install(&mut t);
    let frame = |t: &mut Tree| {
        t.refresh(80., 48., 1.).unwrap();
        t.seal().unwrap()
    };
    let first = frame(&mut t);
    let k = t.elements.ids[&1];
    let key = Attachment(k, t.elements.slots[k].attachment);
    let field = t.elements.editors[&k].input.clone();
    let inbox = editor::Inbox::default();
    let mut old = first.hits.scroll_port(key).unwrap().view.axes;
    old[1].input += 1;
    old[1].pos = 0.2;
    let mut stale = scroll::Update::default();
    stale.record(old, [false, true], None);
    inbox.focus(Some(key));
    assert!(inbox.collect(&mut t));
    let end = frame(&mut t);
    assert_eq!(end.hits.scroll_port(key).unwrap().view.axes[1].pos, 1.);
    assert!(!t.scroll_input(key, stale));
    assert!(inbox.pick(key, &field, editor::Pick::Caret(0, false)));
    assert!(inbox.collect(&mut t));
    publisher
        .apply(&set(1, 12, attrs(0.5)), 1.)
        .unwrap()
        .install(&mut t);
    let middle = frame(&mut t);
    assert_eq!(middle.hits.scroll_port(key).unwrap().view.axes[1].pos, 0.5);
    assert!(inbox.pick(key, &field, editor::Pick::Caret(1, false)));
    assert!(inbox.collect(&mut t));
    let top = frame(&mut t);
    assert_eq!(top.hits.scroll_port(key).unwrap().view.axes[1].pos, 0.);
    #[cfg(all(feature = "wayland", target_os = "linux"))]
    {
        assert!(end.ime_caret.unwrap().1.y > top.ime_caret.unwrap().1.y);
        assert!(middle.ime_caret.is_none());
    }
}
