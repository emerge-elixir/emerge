use super::*;

#[test]
fn a_label_takes_the_widest_line_even_under_a_narrow_offer() {
    let mut r = Raster::default();
    let widest = "  Wide   label  ";
    r.tree
        .upload(&upload(&[
            node(1, 3, block(&[px(1, 40.)]), &[2, 3]),
            node(2, 5, text(widest), &[]),
            node(3, 5, text("tail"), &[]),
        ]))
        .unwrap();
    draw(&mut r);
    let single = bounds(&r, 2);
    assert!(single.width > 40.);
    for (value, n) in [
        ("  Wide   label  \n", 1),
        ("X\r  Wide   label  ", 2),
        ("\r\n  Wide   label  \n\nX", 4),
        ("  Wide   label  \r\n\r\n", 2),
        (widest, 1),
    ] {
        r.tree.patch(&set(2, 5, text(value))).unwrap();
        draw(&mut r);
        assert_eq!(bounds(&r, 2).width, single.width);
        assert_eq!(bounds(&r, 2).height, n as f32 * single.height);
        assert_eq!(bounds(&r, 3).y, n as f32 * single.height);
        check_fresh(&r);
    }
}

#[test]
fn alignment_and_decorations_match_independent_lines_on_edit_and_rescale() {
    let doc = |labels: &[&str], align| {
        let host = block(&[
            px(1, 110.),
            vec![30, align],
            vec![47, 1],
            vec![48, 1],
            number(49, 0.75),
            number(50, 1.),
        ]);
        let children = (2..2 + labels.len() as u64).collect::<Vec<_>>();
        upload(
            &std::iter::once(node(1, 3, host, &children))
                .chain(children.iter().zip(labels).map(|(&id, s)| {
                    // Use the same clip for every line. A separate natural-width
                    // label would round its own right edge before drawing rules.
                    node(id, 5, block(&[px(1, 110.), text(s)[2..].to_vec()]), &[])
                }))
                .collect::<Vec<_>>(),
        )
    };
    let lines = [" A  B ", "", "猫", "two"];
    let label = lines.join("\r\n");
    let mut r = Raster::default();
    r.tree.upload(&doc(&[&label], 0)).unwrap();
    for (align, scale) in [(0, 1.), (1, 1.), (2, 1.), (2, 1.5), (0, 1.)] {
        r.tree.patch(&at(doc(&[&label], align), 1)).unwrap();
        let mut reference = Raster::default();
        reference.tree.upload(&doc(&lines, align)).unwrap();
        assert!(
            r.draw(180., 170., scale).unwrap() == reference.draw(180., 170., scale).unwrap(),
            "alignment {align} at {scale}"
        );
    }
}

#[test]
fn decorated_hard_breaks_fit_the_existing_row_window_with_old_readers() {
    let mut p = Publisher::new(0);
    let mut live = Tree::for_session(0);
    let mut cold = Tree::with_headroom(0);
    cold.layers.scroll.exhaustive = true;
    let wire = scrolling::hit_storage::document(256, true, true, true);
    let style = set(
        1,
        3,
        block(&[
            px(1, 320.),
            px(2, 176.),
            vec![7, 1],
            vec![47, 1],
            vec![48, 1],
        ]),
    );
    let pins = [
        wire,
        style,
        set(3, 5, text("A\nB")),
        set(3, 5, text(&"x\n".repeat(128))),
        set(3, 5, text("new")),
    ]
    .into_iter()
    .map(|edit| {
        p.apply(&edit, 1.).unwrap().install(&mut live);
        cold.patch(&edit).unwrap();
        for t in [&mut live, &mut cold] {
            t.refresh(320., 176., 1.).unwrap();
        }
        assert!(live.layers.parts.compact());
        let expected = cold.seal().unwrap().rasterize().unwrap();
        let sealed = live.seal().unwrap();
        assert!(sealed.rasterize().unwrap() == expected);
        (sealed, expected)
    })
    .collect::<Vec<_>>();
    for (pin, expected) in pins {
        assert!(pin.rasterize().unwrap() == expected);
    }
}
