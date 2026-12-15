//! Check paragraph spacing against the actual face, not a mock glyph width.
use super::*;

fn words(parts: &[&str]) -> Raster {
    let ids = (10..10 + parts.len() as u64).collect::<Vec<_>>();
    let nodes = [
        node(1, 3, block(&[number(16, 16.)]), &[2, 3]),
        node(2, 7, block(&[vec![1, 0]]), &ids),
        node(
            3,
            4,
            block(&[px(1, 8.), px(2, 4.), color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ];
    let wire = upload(
        &nodes
            .into_iter()
            .chain(
                ids.into_iter()
                    .zip(parts)
                    .map(|(id, s)| node(id, 5, text(s), &[])),
            )
            .collect::<Vec<_>>(),
    );
    let mut r = Raster::default();
    r.tree.upload(&wire).unwrap();
    r
}
fn origins(r: &Raster) -> Vec<[f32; 2]> {
    r.tree
        .layers
        .paragraphs
        .fragments(r.tree.elements.ids[&2])
        .iter()
        .filter(|f| f.width > 0.)
        .map(|f| f.baseline)
        .collect()
}
fn right_edge(r: &Raster) -> f32 {
    let f = r
        .tree
        .layers
        .paragraphs
        .fragments(r.tree.elements.ids[&2])
        .last()
        .unwrap();
    f.baseline[0] + f.width
}
fn layout(r: &mut Raster, w: f32) {
    r.draw(w, 100., 1.).unwrap();
}
#[test]
fn zero_width_anchors_keep_two_spaces_and_an_inkless_line() {
    let mut single = words(&["X"]);
    layout(&mut single, 180.);
    let height = bounds(&single, 3).y;
    let run = single.tree.layers.runs[single.tree.elements.ids[&10]];
    let indent = 2. * single.tree.layers.text.space_width(run);
    let mut translated = words(&["X"]);
    translated
        .tree
        .patch(&set(2, 7, block(&[vec![1, 0], number(31, indent.into())])))
        .unwrap();
    let mut anchored = words(&["\u{200b} \u{200b}\u{200b} \u{200b}", "X\u{200b}"]);
    for w in [180., (indent + right_edge(&single)).ceil()] {
        layout(&mut anchored, w);
        layout(&mut translated, w);
        let line = ..height.floor() as usize * w as usize * 4;
        assert!(anchored.pixels()[line] == translated.pixels()[line]);
        assert_eq!(origins(&anchored), [[indent, origins(&single)[0][1]]]);
        assert_eq!(bounds(&anchored, 3).y, height);
        assert_eq!(right_edge(&anchored), indent + right_edge(&single));
    }
    let mut blank = words(&["\u{200b}"]);
    layout(&mut blank, 180.);
    assert!(height > 0.);
    assert_eq!(bounds(&blank, 3).y, height);
    assert!(origins(&blank).is_empty());
    assert!(
        blank.pixels()[..height.floor() as usize * 180 * 4]
            .iter()
            .all(|&b| b == 0)
    );
    assert_eq!(blank.hit_at(2., height + 1.), Some((3, 2., 1.)));
}
#[test]
fn leading_spaces_on_separate_runs_wrap_like_the_joined_phrase() {
    let mut split = words(&["Hello", " World", " End"]);
    let mut joined = words(&["Hello World End"]);
    layout(&mut joined, 180.);
    let line = bounds(&joined, 3).y;
    let fit = right_edge(&joined).ceil();
    let mut closed = words(&["HelloWorldEnd"]);
    layout(&mut closed, 180.);
    assert!(fit > right_edge(&closed).ceil());
    for w in [fit + 1., fit, fit - 1., fit] {
        layout(&mut split, w);
        layout(&mut joined, w);
        let positions = origins(&split);
        assert_eq!(positions.len(), 3);
        assert_eq!(positions, origins(&joined));
        assert_eq!(positions[0][1], positions[1][1]);
        assert_eq!(positions[2][1] > positions[0][1], w < fit);
        assert_eq!(bounds(&split, 3), bounds(&joined, 3));
        assert_eq!(bounds(&split, 3).y, if w < fit { 2. * line } else { line });
        assert!(split.pixels() == joined.pixels());
    }
}

#[test]
fn inherited_strike_reaches_every_continuation_and_default_ink_stays_black() {
    let paper = |strike| block(&[vec![48, strike]]);
    let doc = upload(&[
        node(
            1,
            3,
            block(&[px(1, 180.), px(2, 170.), color([255; 3]), number(16, 24.)]),
            &[2, 6],
        ),
        node(2, 4, paper(0), &[3]),
        node(3, 7, block(&[px(1, 100.)]), &[4]),
        node(4, 4, block(&[color([240, 240, 240]), vec![40, 1]]), &[5]),
        node(5, 5, text("Todo Todo Todo"), &[]),
        node(6, 5, text("Default"), &[]),
    ]);
    let mut r = Raster::default();
    r.tree.upload(&doc).unwrap();
    let plain = draw(&mut r).to_vec();
    let control = bounds(&r, 6);
    let start = control.y.ceil() as usize * 180 * 4;
    assert!(plain[start..].as_chunks::<4>().0.contains(&[0, 0, 0, 255]));
    let boxes = r
        .tree
        .layers
        .paragraphs
        .fragments(r.tree.elements.ids[&3])
        .iter()
        .map(|f| f.bounds)
        .collect::<Vec<_>>();
    assert_eq!(boxes.len(), 3);
    assert!(boxes.windows(2).all(|p| p[0].y < p[1].y));
    r.tree.patch(&set(2, 4, paper(1))).unwrap();
    let struck = draw(&mut r).to_vec();
    check_fresh(&r);
    assert_eq!(bounds(&r, 6), control);
    assert!(plain[start..] == struck[start..]);
    for b in boxes {
        let rows = (b.y.ceil() as usize..(b.y + b.height).floor() as usize).map(|y| {
            (0..100)
                .filter(|x| {
                    let i = 4 * (y * 180 + x);
                    struck[i] < plain[i]
                })
                .count()
        });
        assert!(rows.max().unwrap() > 20, "missing rule at y={}", b.y);
    }
    r.tree.patch(&set(2, 4, paper(0))).unwrap();
    assert!(draw(&mut r) == plain);
    check_fresh(&r);
}

#[test]
fn bare_empty_text_adds_no_glyphs_or_indent_and_removing_all_spans_clears_the_line() {
    let mut r = words(&["", "Hello"]);
    let mut plain = words(&["Hello"]);
    for width in [200., 40., 200.] {
        layout(&mut r, width);
        layout(&mut plain, width);
        assert!(r.pixels() == plain.pixels());
        assert_eq!(bounds(&r, 3), bounds(&plain, 3));
        let fragments = r.tree.layers.paragraphs.fragments(r.tree.elements.ids[&2]);
        assert_eq!(fragments.len(), 1);
        assert_eq!(fragments[0].baseline[0], 0.);
        assert_eq!(fragments[0].source, r.tree.elements.ids[&11]);
    }
    let line = bounds(&r, 3).y;
    assert!(line > 0.);
    // Empty Text still supplies the minimum line height, unlike an absent run.
    for (ids, parts, y) in [(&[10][..], &[""][..], line), (&[][..], &[][..], 0.)] {
        r.tree.patch(&order(2, 7, ids)).unwrap();
        layout(&mut r, 200.);
        let mut cold = words(parts);
        layout(&mut cold, 200.);
        assert!(r.pixels() == cold.pixels());
        assert!(
            r.tree
                .layers
                .paragraphs
                .fragments(r.tree.elements.ids[&2])
                .is_empty()
        );
        assert!(r.pixels().as_chunks::<4>().0.iter().all(|p| p[2] == p[3]));
        assert_eq!(bounds(&r, 3).y, y);
        assert_eq!(r.hit_at(2., y + 1.), Some((3, 2., 1.)));
    }
}

#[test]
fn an_inline_row_advances_the_pen_and_only_the_tallest_item_sets_line_height() {
    let mut r = words(&["Hi", "There"]);
    layout(&mut r, 200.);
    let ink = r.pixels().to_vec();
    let positions = origins(&r);
    assert_eq!(positions.len(), 2);
    let marker = bounds(&r, 3);
    let row = |height| nearby::chip(50., height, [255, 0, 0], true);
    r.tree
        .patch(&patch(
            2,
            2,
            &[edges(2, 7, &[10, 12, 11]), node(12, 1, row(20.), &[])],
        ))
        .unwrap();
    for height in [20., 50., 10.] {
        r.tree.patch(&set(12, 1, row(height))).unwrap();
        layout(&mut r, 200.);
        let [x, y] = positions[1];
        assert_eq!(origins(&r), [positions[0], [x + 50., y]]);
        assert_eq!(bounds(&r, 3).y, marker.y.max(height as f32));
        assert_eq!(
            bounds(&r, 12),
            Rect {
                x,
                y: 0.,
                width: 50.,
                height: height as f32
            }
        );
        assert_eq!(
            r.pixels().as_chunks::<4>().0[400 + x as usize + 2],
            [255, 0, 0, 255]
        );
        assert_eq!(r.hit_at(x + 2., 2.), Some((12, 2., 2.)));
        assert_eq!(r.hit_at(2., bounds(&r, 3).y + 1.), Some((3, 2., 1.)));
    }
    r.tree.patch(&order(2, 7, &[10, 11])).unwrap();
    layout(&mut r, 200.);
    assert!(r.pixels() == ink);
}

#[test]
fn a_tall_inline_item_fits_the_whole_line_against_stacked_floats_or_waits_below_them() {
    let float = |id, w, h| node(id, 4, block(&[px(1, w), px(2, h), vec![5, 0]]), &[]);
    let row = |w| nearby::chip(w, 40., [255, 0, 0], true);
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 7, block(&[px(1, 100.)]), &[2, 3, 4, 5]),
            float(2, 20., 20.),
            float(3, 60., 40.),
            node(
                4,
                4,
                block(&[px(1, 10.), px(2, 10.), vec![6, 2], vec![40, 1]]),
                &[],
            ),
            node(5, 1, row(30.), &[]),
        ]))
        .unwrap();
    for (w, first, second) in [
        (30., (60., 30.), (70., 0.)),
        (31., (20., 0.), (60., 10.)),
        (41., (20., 0.), (0., 60.)),
        (30., (60., 30.), (70., 0.)),
    ] {
        r.tree.patch(&set(5, 1, row(w))).unwrap();
        draw(&mut r);
        check_fresh(&r);
        for (id, (x, y)) in [(4, first), (5, second)] {
            let b = bounds(&r, id);
            assert_eq!((b.x, b.y), (x, y));
            assert_eq!(r.hit_at(x + 2., y + 3.), Some((id, 2., 3.)));
        }
    }
}

#[test]
fn color_only_edits_repaint_just_the_selected_span_and_preserve_black_by_default() {
    let mut r = words(&["Red", " Default"]);
    layout(&mut r, 200.);
    let initial = r.pixels().to_vec();
    let marker = bounds(&r, 3);
    let positions = origins(&r);
    let split = positions[1][0].floor() as usize;
    let recolor = |name, red| block(&[text(name)[2..].to_vec(), vec![17, 0, red, 0, 0]]);
    for (id, name, left) in [(10, "Red", true), (11, " Default", false)] {
        r.tree.patch(&set(id, 5, recolor(name, 255))).unwrap();
        layout(&mut r, 200.);
        assert_eq!(positions, origins(&r));
        assert_eq!(bounds(&r, 3), marker);
        assert!(!ran(&r, Reflow, 2));
        let count = 200 * marker.y.floor() as usize;
        let old = &initial.as_chunks::<4>().0[..count];
        let changed = &r.pixels().as_chunks::<4>().0[..count];
        assert!(changed.contains(&[255, 0, 0, 255]));
        assert!(changed.contains(&[0, 0, 0, 255]));
        for (i, (&[rr, g, b, a], &pixel)) in old.iter().zip(changed).enumerate() {
            assert_eq!([rr, g, b], [0, 0, 0]);
            if (i % 200 < split) == left {
                // Glyph antialiasing can depend on foreground color.
                assert_eq!(pixel, [pixel[3], 0, 0, pixel[3]], "pixel {i}");
            } else {
                assert_eq!(pixel, [0, 0, 0, a], "pixel {i}");
            }
        }
        r.tree.patch(&set(id, 5, text(name))).unwrap();
        layout(&mut r, 200.);
        assert!(!ran(&r, Reflow, 2));
        assert!(r.pixels() == initial);
    }
}
