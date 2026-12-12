use super::*;

fn page(align: u8, gradient: bool, rules: u8) -> Bytes {
    let ink = if gradient {
        let mut field = motion::materials::gradient(&[[255, 0, 0, 255], [0, 0, 255, 255]], 0.);
        field[0] = 17;
        field
    } else {
        vec![17, 0, 30, 80, 140]
    };
    block(&[
        px(1, 96.),
        [vec![3, 0], 5f64.to_be_bytes().to_vec()].concat(),
        number(16, 20.),
        vec![30, align],
        ink,
        vec![47, rules & 1],
        vec![48, rules >> 1],
    ])
}

// A zero-degree gradient spans the diagonal of the inset paragraph. A
// word-local or line-local gradient has different colors at the same x.
fn check_ink(pixels: &[u8], height: f32, gradient: bool) {
    let span = 86f32.hypot(height - 10.);
    for (i, &[red, green, blue, a]) in pixels.as_chunks::<4>().0.iter().enumerate() {
        if a < 100 {
            continue;
        }
        let x = (i % 180) as f32 + 0.5;
        let t = 0.5 + (x - 48.) / span;
        let expected = if gradient {
            [1. - t, 0., t]
        } else {
            [30. / 255., 80. / 255., 140. / 255.]
        };
        for (c, v) in [red, green, blue].into_iter().zip(expected) {
            assert!(
                (c as f32 - v * a as f32).abs() < 3.,
                "at {x},{}: {c} vs {v} * {a}",
                i / 180
            );
        }
    }
}

#[test]
fn aligned_glyphs_strike_and_underline_share_the_paragraph_brush() {
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 7, page(1, false, 0), &[2]),
            node(2, 5, text("AA BB CC"), &[]),
        ]))
        .unwrap();
    for align in [1, 2] {
        for gradient in [false, true] {
            r.tree.patch(&set(1, 7, page(align, gradient, 0))).unwrap();
            let plain = draw(&mut r).to_vec();
            let height = bounds(&r, 1).height;
            check_ink(&plain, height, gradient);
            let words = r
                .tree
                .layers
                .paragraphs
                .fragments(r.tree.elements.ids[&1])
                .to_vec();
            assert_eq!(words.len(), 3);
            assert_eq!(words[0].baseline[1], words[1].baseline[1]);
            assert!(words[2].baseline[1] > words[1].baseline[1]);
            assert!(words[0].baseline[0] > 5.);
            for rules in [1, 2, 3, 0] {
                r.tree
                    .patch(&set(1, 7, page(align, gradient, rules)))
                    .unwrap();
                draw(&mut r);
                assert!(!ran(&r, Reflow, 1));
                check_fresh(&r);
                let pixels = r.pixels();
                check_ink(pixels, height, gradient);
                // A rule may not bridge the word gap or run to the line edge.
                for (i, (a, b)) in plain
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(pixels.as_chunks::<4>().0.iter())
                    .enumerate()
                {
                    if a != b {
                        let (x, y) = ((i % 180) as f32, (i / 180) as f32);
                        assert!(
                            words.iter().any(|f| {
                                let [left, baseline] = f.baseline;
                                x >= left.floor()
                                    && x < left + f.width
                                    && [(1, 1.6), (2, -6.)].into_iter().any(|(bit, offset)| {
                                        rules & bit != 0
                                            && (y + 0.5 - baseline - offset).abs() <= 1.1
                                    })
                            }),
                            "unexpected rule pixel at {x},{y}"
                        );
                    }
                }
                for f in &words {
                    let [x, y] = f.baseline;
                    let interior = x.ceil() as usize..(x + f.width).floor() as usize;
                    let rows = |offset: f32| {
                        let top = (y + offset - 0.6).floor() as usize;
                        let bottom = (y + offset + 0.6).ceil() as usize;
                        (top..bottom).flat_map(|row| {
                            interior.clone().map(move |col| 4 * (row * 180 + col) + 3)
                        })
                    };
                    assert!(rows(-10.).any(|i| plain[i] == 255));
                    for (bit, offset) in [(1, 1.6), (2, -6.)] {
                        let changed = rows(offset).filter(|&i| pixels[i] > plain[i]).count();
                        if rules & bit == 0 {
                            assert_eq!(changed, 0);
                        } else {
                            assert!(changed > interior.len() / 2);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn two_weighted_runs_paint_over_the_paragraph_and_an_earlier_float() {
    let float = |x| {
        block(&[
            vec![5, 0],
            px(1, 24.),
            px(2, 24.),
            number(31, x),
            color([0, 255, 0]),
            vec![40, 1],
        ])
    };
    let world = |weight: &str| {
        block(&[
            text(" World")[2..].to_vec(),
            vec![17, 0, 255, 0, 0],
            [19].into_iter()
                .chain((weight.len() as u16).to_be_bytes())
                .chain(weight.bytes())
                .collect(),
        ])
    };
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(
                1,
                7,
                block(&[
                    px(1, 160.),
                    px(2, 40.),
                    color([0, 0, 128]),
                    number(16, 16.),
                    vec![17, 0, 255, 255, 255],
                ]),
                &[2, 3, 4],
            ),
            node(2, 4, float(0.), &[]),
            node(3, 5, text("Hello"), &[]),
            node(4, 5, world("bold"), &[]),
        ]))
        .unwrap();
    let original = draw(&mut r).to_vec();
    let hello = bounds(&r, 3);
    assert_eq!(hello.x, 24.);
    let split = (hello.x + hello.width).ceil() as usize;
    let red = |pixels: &[u8]| {
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(i, p)| i % 180 >= split && **p == [255, 0, 0, 255])
            .count()
    };
    let bold = red(&original);
    assert!(bold > 0);
    r.tree.patch(&set(4, 5, world("regular"))).unwrap();
    draw(&mut r);
    assert!((1..bold).contains(&red(r.pixels())));
    for (before, after) in original
        .as_chunks::<720>()
        .0
        .iter()
        .zip(r.pixels().as_chunks::<720>().0.iter())
    {
        assert_eq!(&before[..split * 4], &after[..split * 4]);
    }
    r.tree.patch(&set(4, 5, world("bold"))).unwrap();
    assert!(draw(&mut r) == original);
    for x in [0, 24, 0] {
        r.tree.patch(&set(2, 4, float(x as f64))).unwrap();
        draw(&mut r);
        assert_eq!(bounds(&r, 3), hello);
        assert_eq!(r.hit_at(x as f32 + 1., 1.), Some((2, 1., 1.)));
        let pixels = r.pixels().as_chunks::<4>().0;
        assert_eq!(pixels[x], [0, 255, 0, 255]);
        assert_eq!(pixels[30 * 180], [0, 0, 128, 255]);
        let white = |p: &[u8]| {
            p.as_chunks::<4>()
                .0
                .as_chunks::<180>()
                .0
                .iter()
                .take(24)
                .flat_map(|line| &line[24..48])
                .filter(|p| **p == [255; 4])
                .count()
        };
        assert!(white(&original) > 0);
        assert_eq!(white(r.pixels()), white(&original));
        assert_eq!(red(r.pixels()), bold);
        check_fresh(&r);
    }
}
