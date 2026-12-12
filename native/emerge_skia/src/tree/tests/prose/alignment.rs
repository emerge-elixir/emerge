use super::*;

fn mounted(nodes: &[Bytes]) -> Raster {
    let mut r = Raster::default();
    r.tree.upload(&upload(nodes)).unwrap();
    draw(&mut r);
    r
}

fn positions(r: &Raster, id: u64) -> Vec<(f32, f32)> {
    r.tree
        .layers
        .paragraphs
        .fragments(r.tree.elements.ids[&id])
        .iter()
        .map(|f| (f.baseline[0], f.bounds.y))
        .collect()
}

// Measure an isolated word on the same face without alignment or floats.
fn metrics(size: f64) -> (f32, f32, f32) {
    let r = mounted(&[
        node(1, 7, block(&[number(16, size), px(1, 160.)]), &[2]),
        node(2, 5, text("AA"), &[]),
    ]);
    let run = r.tree.layers.runs[r.tree.elements.ids[&2]];
    let word = bounds(&r, 2);
    (word.width, r.tree.layers.text.space_width(run), word.height)
}

fn aligned(w: f32, a: u8) -> Bytes {
    block(&[px(1, w.into()), vec![30, a], number(16, 16.)])
}

#[test]
fn each_finished_line_uses_only_its_occupied_width() {
    let (word, space, h) = metrics(16.);
    let (big, gap, tall) = metrics(24.);
    let mut r = mounted(&[node(1, 7, aligned(50., 1), &[2]), node(2, 5, text(""), &[])]);
    for (a, factor) in [(1, 0.5), (2, 1.)] {
        r.tree.patch(&set(1, 7, aligned(50., a))).unwrap();
        for (s, x) in [
            ("", None),
            ("AA", Some((50. - word) * factor)),
            ("AAAAAAA", Some(0.)),
        ] {
            r.tree.patch(&set(2, 5, text(s))).unwrap();
            draw(&mut r);
            assert_eq!(
                positions(&r, 1),
                x.map(|x| (x, 0.)).into_iter().collect::<Vec<_>>()
            );
            check_fresh(&r);
        }
    }
    // Leading whitespace takes room. A trailing space that cannot fit does not.
    let pair = word * 2. + space;
    let w = pair + space + 1.;
    r.tree.patch(&set(1, 7, aligned(w, 1))).unwrap();
    for s in [" AA AA ", " AA AA", "AA AA "] {
        r.tree.patch(&set(2, 5, text(s))).unwrap();
        draw(&mut r);
        let x = if s.starts_with(' ') {
            space + 0.5
        } else {
            (w - pair) / 2.
        };
        assert_eq!(positions(&r, 1), [(x, 0.), (x + word + space, 0.)]);
        assert_eq!(bounds(&r, 1).height, h);
        check_fresh(&r);
    }
    // The second span supplies its own space and line height, not the alignment.
    let used = word + gap + big;
    let mut mixed = mounted(&[
        node(1, 7, aligned(used + space, 1), &[2, 3, 4]),
        node(2, 5, text("AA"), &[]),
        node(
            3,
            5,
            block(&[number(16, 24.), vec![30, 2], text(" AA")[2..].to_vec()]),
            &[],
        ),
        node(4, 5, text(" AA "), &[]),
    ]);
    // A space that fits stays on line one; otherwise it indents line two.
    for slack in [space + 1., space, space - 1., space] {
        let w = used + slack;
        mixed.tree.patch(&set(1, 7, aligned(w, 1))).unwrap();
        draw(&mut mixed);
        let x = slack / 2.;
        let indent = if slack < space { space } else { 0. };
        assert_eq!(
            positions(&mixed, 1),
            [
                (x, 0.),
                (x + word + gap, 0.),
                ((w - word + indent) / 2., tall)
            ]
        );
        assert_eq!(bounds(&mixed, 1).height, h + tall);
        check_fresh(&mixed);
    }
}

#[test]
fn two_float_bands_expire_before_the_last_line_is_aligned() {
    let (word, space, h) = metrics(16.);
    let step = word + space;
    let pair = word + step;
    let four = pair + 2. * step;
    let w = four + 10.;
    let side = (w - pair - 6.) / 2.;
    let margin = |side_id, height: f32| document::margin(side_id, side.into(), height.into());
    let mut r = mounted(&[
        node(1, 7, aligned(w, 1), &[2, 3, 4]),
        node(2, 4, margin(0, h + 1.), &[]),
        node(3, 4, margin(2, h + 1.), &[]),
        node(4, 5, text("AA AA AA AA AA AA AA AA"), &[]),
    ]);
    for (a, factor) in [(1, 0.5), (2, 1.), (1, 0.5)] {
        r.tree.patch(&set(1, 7, aligned(w, a))).unwrap();
        for height in [h + 1., 2. * h, h + 1.] {
            r.tree.patch(&set(2, 4, margin(0, height))).unwrap();
            r.tree.patch(&set(3, 4, margin(2, height))).unwrap();
            draw(&mut r);
            let x = side + 6. * factor;
            let open = 10. * factor;
            assert_eq!(
                positions(&r, 1),
                [
                    (x, 0.),
                    (x + step, 0.),
                    (x, h),
                    (x + step, h),
                    (open, 2. * h),
                    (open + step, 2. * h),
                    (open + 2. * step, 2. * h),
                    (open + 3. * step, 2. * h)
                ]
            );
            for (id, left) in [(2, 0.), (3, w - side)] {
                assert_eq!(bounds(&r, id).x, left);
                assert_eq!(r.hit_at(left + 1., 1.), Some((id, 1., 1.)));
                assert_eq!(r.hit_at(left + 1., height + 1.), None);
            }
            check_fresh(&r);
        }
    }
}

#[test]
fn a_late_float_only_narrows_subsequent_lines() {
    let (word, space, h) = metrics(16.);
    let w = 100.;
    let mut r = mounted(&[
        node(1, 7, aligned(w, 1), &[2, 3, 4]),
        node(2, 5, text("AA AA"), &[]),
        node(3, 4, document::margin(0, 24., 16.), &[]),
        node(4, 5, text("AA"), &[]),
    ]);
    let first = (w - word * 2. - space) / 2.;
    for side in [24., 40., 24.] {
        r.tree
            .patch(&set(3, 4, document::margin(0, side.into(), 16.)))
            .unwrap();
        draw(&mut r);
        assert_eq!(
            positions(&r, 1),
            [
                (first, 0.),
                (first + word + space, 0.),
                ((w + side - word) / 2., h)
            ]
        );
        assert_eq!(bounds(&r, 3).y, h);
        assert_eq!(r.hit_at(1., h + 1.), Some((3, 1., 1.)));
        check_fresh(&r);
    }
}

#[test]
fn shared_exclusions_intersect_the_final_centered_box_in_document_space() {
    let (word, space, h) = metrics(16.);
    let mut r = mounted(&[
        node(1, 8, block(&[px(1, 180.), number(16, 16.)]), &[2, 3]),
        node(2, 4, document::margin(2, 84., 48.), &[]),
        node(3, 7, block(&[px(1, 100.), vec![5, 1]]), &[4]),
        node(4, 5, text("AA AA AA"), &[]),
    ]);
    for side in [84., 76., 84.] {
        r.tree
            .patch(&set(2, 4, document::margin(2, side.into(), 48.)))
            .unwrap();
        draw(&mut r);
        assert_eq!(bounds(&r, 3).x, 40.);
        let limit = 180. - side - 40.;
        let first = (limit - 2. * word - space) / 2.;
        assert_eq!(
            positions(&r, 3),
            [
                (first, 0.),
                (first + word + space, 0.),
                ((limit - word) / 2., h)
            ]
        );
        assert_eq!(r.hit_at(180. - side + 2., 2.), Some((2, 2., 2.)));
        check_fresh(&r);
    }
}
