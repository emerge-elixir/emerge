use super::*;

fn wrapper(width: f64) -> Bytes {
    block(&[
        [vec![14, 0], width.to_be_bytes().to_vec()].concat(),
        vec![15, 0, 0, 0, 255],
        color([255, 255, 255]),
        vec![40, 1],
    ])
}
fn paragraph(w: f64, content: &str, border: Option<f64>) -> Raster {
    let mut r = Raster::default();
    let owner = border.map(|b| node(2, 4, wrapper(b), &[3]));
    let host = node(
        1,
        7,
        block(&[px(1, w)]),
        if owner.is_some() { &[2] } else { &[3] },
    );
    let wire = upload(
        &std::iter::once(host)
            .chain(owner)
            .chain([node(3, 5, text(content), &[])])
            .collect::<Vec<_>>(),
    );
    r.tree.upload(&wire).unwrap();
    draw(&mut r);
    r
}
fn fragments(r: &Raster, id: u64) -> &[paragraph::Fragment] {
    r.tree.layers.paragraphs.fragments(r.tree.elements.ids[&id])
}

#[test]
fn empty_and_oversized_inline_boxes_keep_both_insets_in_one_piece() {
    for content in ["", " ", "AAAAAAA"] {
        let plain = paragraph(180., content, None);
        let mut r = paragraph(20., content, Some(4.));
        let (width, height) = fragments(&plain, 1)
            .first()
            .map_or((0., 0.), |f| (f.width, f.bounds.height));
        let frame = bounds(&r, 2);
        assert_eq!(
            (frame.x, frame.y, frame.width, frame.height),
            (0., 0., width + 8., height + 8.)
        );
        assert_eq!(fragments(&r, 1).len(), 1);
        assert_eq!(frame.width > 20., content == "AAAAAAA");
        if frame.width > 20. {
            // Overflow keeps its full layout width but the paragraph clips both sides.
            assert_eq!(r.hit_at(19., 2.), Some((2, 19., 2.)));
            assert!(r.hit_at(21., 2.).is_none());
            assert_eq!(r.pixels().as_chunks::<4>().0[180 + 21], [0; 4]);
            r.tree.patch(&set(1, 7, block(&[px(1, 120.)]))).unwrap();
            draw(&mut r);
            assert_eq!(bounds(&r, 2), frame);
        }
        for x in [1., frame.width - 2.] {
            assert_eq!(r.hit_at(x, 2.), Some((2, x.into(), 2.)));
            assert_eq!(
                r.pixels().as_chunks::<4>().0[180 + x as usize],
                [0, 0, 255, 255]
            );
        }
        assert!(r.hit_at(frame.width + 0.5, 2.).is_none());
    }
}

#[test]
fn the_last_space_pays_the_closing_border_once_and_never_opens_an_empty_line() {
    let reference = paragraph(180., "AA", None);
    let run = reference.tree.layers.runs[reference.tree.elements.ids[&3]];
    let space = reference.tree.layers.text.space_width(run);
    let word = fragments(&reference, 1)[0].width;
    let height = bounds(&reference, 1).height;
    for border in [None, Some(2.)] {
        let extra = if border.is_some() { 4. } else { 0. };
        let base = word + extra;
        let fit = base + space;
        let mut r = paragraph(180., "AA ", border);
        for w in [fit + 1., fit, fit - 1., base, fit] {
            r.tree.patch(&set(1, 7, block(&[px(1, w.into())]))).unwrap();
            draw(&mut r);
            assert_eq!(fragments(&r, 1).len(), 1);
            assert_eq!(bounds(&r, 1).height, height + extra);
            if border.is_some() {
                let expected = if w >= fit { fit } else { base };
                assert_eq!(bounds(&r, 2).width, expected);
                assert_eq!(r.hit_at(expected - 1., 2.).unwrap().0, 2);
                assert!(r.hit_at(expected + 0.5, 2.).is_none());
            }
            check_fresh(&r);
        }
    }
}

#[test]
fn inline_borders_see_identical_local_and_shared_float_bands() {
    let host = |w| block(&[px(1, w), number(16, 16.)]);
    let build = |shared| {
        let mut r = Raster::default();
        r.tree
            .upload(&upload(&[
                node(1, 8, host(80.), if shared { &[2, 3] } else { &[3] }),
                node(2, 4, document::margin(0, 24., 20.), &[]),
                node(
                    3,
                    7,
                    block(&[vec![1, 0]]),
                    if shared { &[4] } else { &[2, 4] },
                ),
                node(4, 4, wrapper(2.), &[5]),
                node(5, 5, text("AA BB CC DD"), &[]),
            ]))
            .unwrap();
        r
    };
    let (mut local, mut shared) = (build(false), build(true));
    for width in [80., 64., 96., 80.] {
        for r in [&mut local, &mut shared] {
            r.tree.patch(&set(1, 8, host(width))).unwrap();
            draw(r);
            let words = fragments(r, 3);
            assert_eq!(words.len(), 4);
            assert_eq!(words[0].bounds.x, 24.);
            assert!(words.iter().any(|f| f.bounds.y >= 20. && f.bounds.x == 0.));
            assert_eq!(r.hit_at(2., 2.), Some((2, 2., 2.)));
            let owner = bounds(r, 4);
            for f in words {
                let x = f.bounds.x + 1.;
                let y = f.bounds.y + 1.;
                assert_eq!(
                    r.hit_at(x, y),
                    Some((4, (x - owner.x).into(), (y - owner.y).into()))
                );
            }
            check_fresh(r);
        }
        let boxes = |r: &Raster| {
            fragments(r, 3)
                .iter()
                .map(|f| (f.baseline, f.bounds))
                .collect::<Vec<_>>()
        };
        assert_eq!(boxes(&local), boxes(&shared));
        assert!(local.pixels() == shared.pixels());
    }
}
