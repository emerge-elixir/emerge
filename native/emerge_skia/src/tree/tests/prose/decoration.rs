use super::*;
use motion::materials::gradient;

use super::super::boundaries::{corners, shadow, uniform};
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
#[test]
fn coincident_continuations_keep_two_backgrounds_and_the_wider_hit() {
    let mut r = phrase(&[vec![12, 0, 1, 255, 0, 0, 128], vec![40, 1]], &[], false);
    let [a, _] = lines(&r);
    r.tree
        .patch(&set(
            1,
            7,
            block(&[
                px(1, 120.),
                uniform(3, 20.),
                number(16, 20.),
                number(4, -f64::from(a.height)),
                vec![30, 1],
                vec![17, 1, 255, 255, 255, 0],
            ]),
        ))
        .unwrap();
    draw(&mut r);
    let f = fragments(&r.tree);
    assert_eq!(f[0].bounds.y, f[1].bounds.y);
    let alpha = |x| r.pixels()[4 * (24 * 180 + x) + 3];
    assert_eq!(alpha(60), 192);
    let x = a.x.ceil() as usize + 1;
    assert_eq!(alpha(x), 128);
    assert_eq!(r.hit_at(x as f32, 24.).unwrap().0, 2);
    check_fresh(&r);
}

fn lines(r: &Raster) -> [Rect; 2] {
    let f = r.tree.layers.paragraphs.fragments(r.tree.elements.ids[&1]);
    assert_eq!(f.len(), 2);
    let [a, b] = [f[0].bounds, f[1].bounds];
    assert!(a.width > b.width && a.y + a.height < b.y);
    [a, b]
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

fn wrapped(owner: Bytes, label: &str, size: f64) -> Bytes {
    upload(&[
        node(
            1,
            7,
            block(&[px(1, 180.), uniform(3, 20.), number(16, size), vec![5, 1]]),
            &[2],
        ),
        node(2, 4, owner, &[3]),
        node(3, 5, text(label), &[]),
    ])
}
fn cast_blue(x: f64) -> Bytes {
    [vec![52, 1], shadow([x, 4., 4., 3.], &[0, 0, 0, 255], false)].concat()
}
fn fragments(t: &Tree) -> &[paragraph::Fragment] {
    t.layers.paragraphs.fragments(t.elements.ids[&1])
}

#[test]
fn changing_a_continuations_shadow_and_border_repaints_once_without_rewrapping() {
    let attrs = |offset, red| {
        block(&[
            uniform(14, 2.),
            corners(13, [12., 0., 3., 6.]),
            cast_blue(offset),
            if red {
                vec![15, 0, 255, 0, 0]
            } else {
                vec![15, 0, 0, 0, 255]
            },
        ])
    };
    let doc = |offset, red| {
        wrapped(
            attrs(offset, red),
            "AA BB CC DD EE FF GG HH II JJ KK LL",
            16.,
        )
    };
    let mut warm = Raster::default();
    warm.tree.upload(&doc(0., false)).unwrap();
    let initial = warm.draw(240., 200., 1.).unwrap().to_vec();
    let layout = fragments(&warm.tree).to_vec();
    assert!(layout.first().unwrap().baseline[1] < layout.last().unwrap().baseline[1]);
    let edits = [(0., false), (6., true), (0., true), (0., false)];
    for (index, (offset, red)) in edits.into_iter().enumerate() {
        warm.tree.patch(&set(2, 4, attrs(offset, red))).unwrap();
        let mut cold = Raster::default();
        cold.tree.upload(&doc(offset, red)).unwrap();
        let expected = cold.draw(240., 200., 1.).unwrap();
        assert_eq!(warm.pixels() == expected, index == 0);
        for reuse in [index == 0, true] {
            warm.prepare(240., 200., 1.)
                .unwrap()
                .submit(|actual, reused| {
                    assert_eq!(reused, reuse);
                    assert!(actual == expected);
                    Ok(())
                })
                .unwrap();
            assert_eq!(fragments(&warm.tree), layout);
            assert!(!ran(&warm, Reflow, 1));
        }
    }
    assert!(warm.pixels() == initial);
}

#[test]
fn only_the_moving_inline_border_width_reflows_the_paragraph() {
    use std::time::{Duration, Instant};
    let start = Instant::now();
    for moving in [false, true] {
        let sample = |u: f64| {
            [
                vec![12, 0, 1, 0, 0, 0, (255. * u).round() as u8],
                corners(13, [12. * u, 2., 6., 0.]),
                cast_blue(-4. + 16. * u),
            ]
            .into_iter()
            .chain(moving.then(|| uniform(14, 1. + 5. * u)))
            .collect::<Vec<_>>()
        };
        let page = |fields: Vec<Bytes>| wrapped(block(&fields), "AA BB CC DD EE FF", 24.);
        let blue = vec![15, 0, 0, 0, 255];
        let keys = motion::keyframes(
            &[block(&sample(0.)), block(&sample(1.))],
            100.,
            "linear",
            &[1],
        );
        let mut live = Tree::for_session(0);
        Publisher::new(0)
            .apply(&page(vec![blue.clone(), uniform(14, 2.), keys]), 1.)
            .unwrap()
            .install_at(&mut live, start);
        live.refresh(240., 200., 1.).unwrap();
        let initial = live.seal().unwrap();
        live.motion_endpoints().observe(start);
        let frames = [0, 25, 50, 75, 100, 125].map(|ms| {
            let now = start + Duration::from_millis(ms);
            live.sample_motion(now);
            live.refresh(240., 200., 1.).unwrap();
            if ms > 0 {
                assert_eq!(
                    live.layers
                        .trace
                        .iter()
                        .any(|&(p, id, _)| p == Reflow && id == 1),
                    moving,
                    "{ms} {:?}",
                    live.layers.trace
                );
            }
            let mut cold = Raster::default();
            let fields = sample((ms % 100) as f64 / 100.)
                .into_iter()
                .chain([blue.clone()])
                .chain((!moving).then(|| uniform(14, 2.)))
                .collect();
            cold.tree.upload(&page(fields)).unwrap();
            cold.draw(240., 200., 1.).unwrap();
            assert_eq!(fragments(&live), fragments(&cold.tree));
            let pixels = live.seal().unwrap().rasterize().unwrap();
            assert!(pixels == cold.pixels(), "moving={moving}, ms={ms}");
            pixels
        });
        assert!(frames[0] != frames[1]);
        assert!(frames[0] == frames[4] && frames[1] == frames[5]);
        assert!(initial.rasterize().unwrap() == frames[0]);
    }
}
