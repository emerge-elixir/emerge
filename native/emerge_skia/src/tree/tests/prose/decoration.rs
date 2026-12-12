use super::*;
use motion::materials::gradient;

fn corners(tag: u8, values: [f64; 4]) -> Bytes {
    [tag, 1]
        .into_iter()
        .chain(values.into_iter().flat_map(f64::to_be_bytes))
        .collect()
}
fn uniform(tag: u8, v: f64) -> Bytes {
    [vec![tag, 0], v.to_be_bytes().to_vec()].concat()
}
fn phrase(fields: &[Bytes], parent: &[Bytes], ink: bool) -> Raster {
    let page = [
        px(1, 120.),
        uniform(3, 20.),
        number(16, 20.),
        number(4, 20.),
        vec![30, 1],
        vec![17, 1, 255, 255, 255, if ink { 255 } else { 0 }],
    ];
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 7, block(&[&page[..], parent].concat()), &[2]),
            node(2, 4, block(fields), &[3]),
            node(3, 5, text("WWW AA"), &[]),
        ]))
        .unwrap();
    draw(&mut r);
    r
}
fn lines(r: &Raster) -> [Rect; 2] {
    let f = r.tree.layers.paragraphs.fragments(r.tree.elements.ids[&1]);
    assert_eq!(f.len(), 2);
    let [a, b] = [f[0].bounds, f[1].bounds];
    assert!(a.width > b.width && a.y + a.height < b.y);
    [a, b]
}
fn shadow([x, y, blur, spread]: [f64; 4], color: &[u8], inset: bool) -> Bytes {
    [x, y, blur, spread]
        .into_iter()
        .flat_map(f64::to_be_bytes)
        .chain(color.iter().copied())
        .chain([inset.into()])
        .collect()
}

#[test]
fn each_continuation_matches_a_separate_ordinary_decorated_box() {
    let stops = gradient(&[[255, 0, 0, 255], [0, 0, 255, 120], [0, 255, 0, 255]], 25.);
    for style in 0..=2 {
        for radius in [uniform(13, 6.), corners(13, [8., 1., 4., 0.])] {
            for ink in [&[0, 0, 0, 255][..], &stops[1..]] {
                let fields = [
                    corners(14, [1., 2., 3., 4.]),
                    radius.clone(),
                    vec![51, style],
                    [&[15][..], ink].concat(),
                    [
                        vec![52, 3],
                        shadow([-1., 2., 2., 2.], ink, false),
                        shadow([0., 2., 2., 2.], ink, true),
                        shadow([1., 2., 2., 2.], ink, false),
                    ]
                    .concat(),
                ];
                let inline = phrase(&fields, &[], false);
                let frames = lines(&inline);
                let labeled = phrase(&fields, &[], true);
                assert_eq!(lines(&labeled), frames);
                for b in frames {
                    let mut ordinary = Raster::default();
                    let position = [
                        px(1, b.width.into()),
                        px(2, b.height.into()),
                        number(31, b.x.into()),
                        number(32, b.y.into()),
                    ];
                    ordinary
                        .tree
                        .upload(&upload(&[node(
                            1,
                            4,
                            block(&[&fields[..], &position[..]].concat()),
                            &[],
                        )]))
                        .unwrap();
                    draw(&mut ordinary);
                    // The 20px inter-line gap keeps each shadow in its own strip.
                    let rows = (b.y.floor() as usize - 9) * 720
                        ..((b.y + b.height).ceil() as usize + 9) * 720;
                    let strip = &inline.pixels()[rows.clone()];
                    assert!(strip.iter().any(|&v| v != 0));
                    assert!(strip == &ordinary.pixels()[rows.clone()], "{style}, {b:?}");
                    assert!(
                        labeled.pixels()[rows]
                            .as_chunks::<4>()
                            .0
                            .contains(&[255; 4])
                    );
                }
            }
        }
    }
}

#[test]
fn backgrounds_restart_per_line_and_are_not_inherited_from_the_paragraph() {
    let gradient = gradient(&[[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]], 0.);
    let base = [corners(13, [12., 0., 4., 0.]), uniform(3, 5.)];
    let mut r = phrase(&base, &[], true);
    let clear = r.pixels().to_vec();
    let boxes = lines(&r);
    let pixel =
        |r: &Raster, x: f32, y: f32| r.pixels().as_chunks::<4>().0[y as usize * 180 + x as usize];
    for background in [color([0, 255, 0]), [&[12, 0][..], &gradient[1..]].concat()] {
        let graded = background[2] == 3;
        let fields = [&base[..], &[background]].concat();
        r.tree.patch(&set(2, 4, block(&fields))).unwrap();
        draw(&mut r);
        assert_eq!(lines(&r), boxes);
        for b in boxes {
            let y = b.y.ceil() + 1.;
            assert_eq!(pixel(&r, b.x.ceil() + 1., y), [0; 4]);
            let [red, g, blue, a] = pixel(&r, b.x + b.width / 2., y);
            assert!(red < 20 && blue < 20 && g > 200 && a == 255);
            let x = (b.x + 0.8 * b.width).floor();
            let expected = if graded {
                510. * (x + 0.5 - (b.x + b.width / 2.)) / b.width.hypot(b.height)
            } else {
                0.
            };
            assert!((pixel(&r, x, y)[2] as f32 - expected).abs() < 2.);
        }
        check_fresh(&r);
    }
    r.tree.patch(&set(2, 4, block(&base))).unwrap();
    assert!(draw(&mut r) == clear);
    let host = vec![12, 0, 1, 30, 80, 150, 128];
    for with_shadow in [false, true] {
        let fields = base
            .iter()
            .cloned()
            .chain(with_shadow.then(|| {
                [
                    vec![52, 1],
                    shadow([0., 6., 0., 0.], &[0, 255, 0, 0], false),
                ]
                .concat()
            }))
            .collect::<Vec<_>>();
        let r = phrase(&fields, std::slice::from_ref(&host), true);
        let paper = pixel(&r, 5., 5.);
        assert_eq!(paper[3], 128);
        for b in lines(&r) {
            let x = b.x + b.width / 2.;
            assert_eq!(pixel(&r, x, b.y.ceil() + 2.), paper);
            let below = pixel(&r, x, b.y + b.height + 2.);
            assert_eq!(below, if with_shadow { [255, 0, 0, 255] } else { paper });
        }
    }
}

#[test]
fn a_late_border_covers_shifted_glyphs_above_inset_fill_and_outer_shadow() {
    let fields = [
        uniform(14, 4.),
        color([255, 0, 0]),
        [
            vec![52, 2],
            shadow([0., 0., 0., 4.], &[0, 255, 255, 0], false),
            shadow([22., 0., 0., 0.], &[0, 0, 255, 0], true),
        ]
        .concat(),
    ];
    let mut r = phrase(&fields, &[], true);
    // Move the text across the inner edge. Both shadow and glyph reach the
    // future blue border; only the outer part of the glyph may be covered.
    r.tree
        .patch(&set(
            3,
            5,
            block(&[text("WWW AA")[2..].to_vec(), number(31, -4.)]),
        ))
        .unwrap();
    let before = draw(&mut r).to_vec();
    let boxes = lines(&r);
    let painted = [&fields[..], &[vec![15, 0, 0, 0, 255]]].concat();
    r.tree.patch(&set(2, 4, block(&painted))).unwrap();
    draw(&mut r);
    assert_eq!(lines(&r), boxes);
    check_fresh(&r);
    for b in boxes {
        let x = b.x.ceil() as usize;
        let y = b.y.ceil() as usize;
        let right = (b.x + b.width).floor() as usize;
        let old = before.as_chunks::<4>().0;
        let new = r.pixels().as_chunks::<4>().0;
        assert_eq!(new[y * 180 + x - 3], [255, 255, 0, 255]);
        assert_eq!(new[(y + 5) * 180 + right - 6], [255, 0, 0, 255]);
        assert_eq!(new[(y + 5) * 180 + x + 6], [0, 255, 0, 255]);
        let rows = y + 5..(b.y + b.height).floor() as usize - 5;
        assert!(rows.clone().any(|row| {
            old[row * 180 + x..row * 180 + x + 3]
                .iter()
                .any(|p| p[0] > 100)
        }));
        for row in rows.clone() {
            assert_eq!(new[row * 180 + x..row * 180 + x + 3], [[0, 0, 255, 255]; 3]);
        }
        assert!(
            rows.into_iter()
                .any(|row| new[row * 180 + x + 5..row * 180 + x + 20].contains(&[255; 4]))
        );
    }
    r.tree.patch(&set(2, 4, block(&fields))).unwrap();
    assert!(draw(&mut r) == before);
}
