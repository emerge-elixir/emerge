use super::*;
mod interleaved;
mod shadows;
pub(super) fn corners(tag: u8, values: [f64; 4]) -> Bytes {
    [tag, 1]
        .into_iter()
        .chain(values.into_iter().flat_map(f64::to_be_bytes))
        .collect()
}
pub(super) fn uniform(tag: u8, v: f64) -> Bytes {
    [vec![tag, 0], v.to_be_bytes().to_vec()].concat()
}
pub(super) fn shadow([x, y, blur, spread]: [f64; 4], color: &[u8], inset: bool) -> Bytes {
    [x, y, blur, spread]
        .into_iter()
        .flat_map(f64::to_be_bytes)
        .chain(color.iter().copied())
        .chain([inset.into()])
        .collect()
}

fn clipped(radius: f64, inner: Option<(f64, f64)>) -> Raster {
    let clip = |id, child, x, y, radius: f64, zoom| {
        node(
            id,
            3,
            block(&[
                px(1, 18.),
                px(2, 9.),
                number(31, x),
                number(32, y),
                [vec![13, 0], radius.to_be_bytes().to_vec()].concat(),
                number(34, zoom),
            ]),
            &[child],
        )
    };
    let fill = node(
        3,
        4,
        block(&[
            px(1, 24.),
            px(2, 16.),
            number(31, -2.),
            number(32, -2.5),
            color([51, 102, 204]),
            vec![40, 1],
        ]),
        &[],
    );
    let doc = if let Some((inner_radius, zoom)) = inner {
        upload(&[
            clip(1, 2, 2., 2.5, radius, 1.),
            clip(2, 3, 0., 0., inner_radius, zoom),
            fill,
        ])
    } else {
        upload(&[clip(1, 3, 2., 2.5, radius, 1.), fill])
    };
    let mut r = Raster::default();
    r.tree.upload(&doc).unwrap();
    r.draw(24., 16., 1.).unwrap();
    r
}

#[test]
fn repeating_a_fractional_clip_preserves_every_pixel_and_pick() {
    for radius in [0., 4.] {
        let once = clipped(radius, None);
        let twice = clipped(radius, Some((radius, 1.)));
        for r in [&once, &twice] {
            let pixels = r.pixels().as_chunks::<4>().0;
            assert_eq!(pixels[6 * 24 + 10], [51, 102, 204, 255]);
            assert_eq!(pixels[24 + 10], [0; 4]);
            if radius > 0. {
                assert!((1..255).contains(&pixels[11 * 24 + 6][3]));
            }
            assert_eq!(r.hit_at(10., 6.), Some((3, 10., 6.)));
            assert_eq!(r.hit_at(10., 2.), None);
            assert_eq!(r.hit_at(2.5, 3.).is_none(), radius > 0.);
        }
        assert!(once.pixels() == twice.pixels(), "radius {radius}");
    }
}

#[test]
fn equal_local_boxes_still_clip_with_different_radii_or_across_a_scale() {
    let alpha = |r: &Raster, x: usize, y: usize| r.pixels()[(y * 24 + x) * 4 + 3];
    let outer = clipped(1., None);
    let rounder = clipped(1., Some((4., 1.)));
    assert!(alpha(&rounder, 2, 3) < alpha(&outer, 2, 3));
    assert!(outer.hit_at(2.5, 3.).is_some());
    assert!(rounder.hit_at(2.5, 3.).is_none());

    // At half scale the inner top-left corner is at (6.5,4.75), well
    // inside the stationary outer mask. Its own arc must still cut the ink.
    let scaled = clipped(4., Some((4., 0.5)));
    assert!(alpha(&scaled, 7, 5) < 255);
    assert_eq!(alpha(&scaled, 10, 6), 255);
    assert!(scaled.hit_at(6.6, 4.9).is_none());
}

fn border(widths: [f64; 4], style: Option<u8>) -> Raster {
    let stroke = corners(14, widths);
    let attrs = [px(1, 100.), px(2, 50.), stroke]
        .into_iter()
        .chain(
            style
                .into_iter()
                .flat_map(|s| [vec![15, 1, 0, 0, 255, 128], vec![51, s]]),
        )
        .collect::<Vec<_>>();
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 4, block(&attrs), &[2]),
            node(2, 4, block(&[vec![1, 0], vec![2, 0], vec![40, 1]]), &[]),
        ]))
        .unwrap();
    r.draw(102., 52., 1.).unwrap();
    r
}

#[test]
fn asymmetric_and_single_edges_cover_the_ring_exactly_once() {
    for widths in [
        [1., 2., 3., 4.],
        [2.; 4],
        [4., 1., 4., 1.],
        [4., 1., 3., 2.],
        [4.; 4],
        [3., 0., 0., 0.],
        [0., 3., 0., 0.],
        [0., 0., 3., 0.],
        [0., 0., 0., 3.],
    ] {
        let [t, r, b, l] = widths.map(|v| v as usize);
        for style in 0..=2 {
            let image = border(widths, Some(style));
            let pixels = image.pixels().as_chunks::<4>().0;
            for (i, p) in pixels.iter().enumerate() {
                let (x, y) = (i % 102, i / 102);
                let edge = x < 100 && y < 50 && (x < l || x >= 100 - r || y < t || y >= 50 - b);
                if !edge {
                    assert_eq!(p, &[0; 4], "{widths:?} {style} outside at {x},{y}");
                } else if style == 0 {
                    assert_eq!(p, &[0, 0, 128, 128], "{widths:?} at {x},{y}");
                } else {
                    assert!(p[3] <= 128, "{widths:?} double blend at {x},{y}");
                }
            }
            for (size, from, step, count) in [
                (t, 0, 1, 100),
                (r, 99, 102, 50),
                (b, 49 * 102, 1, 100),
                (l, 0, 102, 50),
            ] {
                if size != 0 {
                    assert!((0..count).any(|i| pixels[from + i * step][3] == 128));
                }
            }
        }
    }
}

#[test]
fn uncolored_widths_inset_the_child_without_adding_ink() {
    let r = border([4., 1., 3., 2.], None);
    assert!(r.pixels().iter().all(|&b| b == 0));
    assert_eq!(
        bounds(&r, 2),
        Rect {
            x: 2.,
            y: 4.,
            width: 97.,
            height: 43.
        }
    );
    assert_eq!(r.hit_at(1., 4.), None);
    assert_eq!(r.hit_at(3., 5.), Some((2, 1., 1.)));
}

// Deliberately larger than every host, with its painted origin at the viewport
// origin. Local picks can then be checked independently of border and padding.
fn overdraw([x, y, w, h]: [f64; 4], sides: [f64; 4], corners: [f64; 4], pad: f64) -> Raster {
    let quad = |tag, u: [f64; 4]| {
        if u == [u[0]; 4] {
            uniform(tag, u[0])
        } else {
            self::corners(tag, u)
        }
    };
    let style = [px(1, w), px(2, h), number(31, x), number(32, y)]
        .into_iter()
        .chain((sides != [0.; 4]).then(|| quad(14, sides)))
        .chain((corners != [0.; 4]).then(|| quad(13, corners)))
        .chain((pad > 0.).then(|| quad(3, [pad; 4])))
        .collect::<Vec<_>>();
    let child = block(&[
        px(1, 120.),
        px(2, 80.),
        number(31, -x - sides[3] - pad),
        number(32, -y - sides[0] - pad),
        color([255, 0, 0]),
        vec![40, 1],
    ]);
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 3, block(&style), &[2]),
            node(2, 4, child, &[]),
        ]))
        .unwrap();
    r.draw(120., 80., 1.).unwrap();
    r
}

#[test]
fn linear_host_masks_subtract_the_border_but_not_padding_and_move_as_one_shape() {
    let zero = [0.; 4];
    for (sides, corners, pad, inner, radii) in [
        (zero, zero, 0., [0., 0., 100., 50.], zero),
        (zero, zero, 10., [0., 0., 100., 50.], zero),
        ([1., 2., 3., 4.], zero, 0., [4., 1., 94., 46.], zero),
        ([2.; 4], [10.; 4], 0., [2., 2., 96., 46.], [8.; 4]),
        (
            [3.; 4],
            [12., 8., 4., 16.],
            10.,
            [3., 3., 94., 44.],
            [9., 5., 1., 13.],
        ),
        ([5.; 4], [3.; 4], 0., [5., 5., 90., 40.], zero),
        (zero, [8.; 4], 0., [0., 0., 100., 50.], [8.; 4]),
        (zero, [4.; 4], 0., [0., 0., 30., 40.], [4.; 4]),
    ] {
        let [dx, dy, w, h] = inner;
        let width = w + sides[1] + sides[3];
        let height = h + sides[0] + sides[2];
        let draw = |x, y| overdraw([x, y, width, height], sides, corners, pad);
        let before = draw(10., 20.);
        let moved = draw(7., 15.);
        let (left, top) = (7. + dx, 15. + dy);
        let plain = overdraw([left, top, w, h], zero, radii, 0.);
        assert!(moved.pixels() == plain.pixels(), "{inner:?} {radii:?}");
        let old = before.pixels().as_chunks::<4>().0;
        let new = moved.pixels().as_chunks::<4>().0;
        for y in 0..75 {
            for x in 0..117 {
                let pixel = new[120 * y + x];
                assert_eq!(pixel, old[120 * (y + 5) + x + 3]);
                let (u, v) = (x as f64 + 0.5, y as f64 + 0.5);
                let (a, b) = (u - left, v - top);
                let r = radii[match (a < w / 2., b < h / 2.) {
                    (true, true) => 0,
                    (false, true) => 1,
                    (false, false) => 2,
                    (true, false) => 3,
                }];
                let distance = (r - a.min(w - a)).max(0.).hypot((r - b.min(h - b)).max(0.));
                let inside = distance <= r;
                assert_eq!(
                    moved.hit_at(u as f32, v as f32),
                    inside.then_some((2, u, v)),
                    "{inner:?} {radii:?} at {u},{v}"
                );
                // The ordinary control above checks exact antialiasing on the arc.
                if r == 0. || (distance - r).abs() > 1. {
                    assert_eq!(pixel, if inside { [255, 0, 0, 255] } else { [0; 4] });
                }
            }
        }
    }
}

fn decorated(fields: &[Bytes]) -> Bytes {
    let geometry = [px(1, 104.), px(2, 36.), number(31, 8.), number(32, 12.)];
    let mut r = Raster::default();
    let attrs = block(&[&geometry[..], fields].concat());
    r.tree.upload(&upload(&[node(1, 4, attrs, &[])])).unwrap();
    r.draw(120., 60., 1.).unwrap().to_vec()
}
fn pixel(data: &[u8], x: usize, y: usize) -> [u8; 4] {
    data.as_chunks::<4>().0[120 * y + x]
}

#[test]
fn rounding_only_the_top_left_reaches_both_shadows_and_the_border() {
    let radius = corners(13, [12., 0., 0., 0.]);
    let cast = |inset| {
        decorated(&[
            radius.clone(),
            [
                vec![52, 1],
                shadow([0., 0., 0., 4.], &[0, 255, 255, 255], inset),
            ]
            .concat(),
        ])
    };
    let stroke = decorated(&[
        radius.clone(),
        corners(14, [4., 5., 6., 7.]),
        vec![15, 0, 255, 255, 255],
    ]);
    for image in [stroke, cast(true)] {
        assert_eq!(pixel(&image, 9, 13), [0; 4]);
        for (x, y) in [(109, 13), (109, 46), (9, 46)] {
            assert_eq!(pixel(&image, x, y), [255; 4]);
        }
        assert_eq!(pixel(&image, 60, 30), [0; 4]);
    }
    let outer = cast(false);
    assert_eq!(pixel(&outer, 7, 11), [0; 4]);
    for (x, y) in [(114, 10), (114, 49), (5, 49)] {
        assert!(pixel(&outer, x, y)[3] > 240);
    }
}

#[test]
fn unequal_rounded_strokes_keep_the_arc_and_stay_inside_the_box() {
    for style in 0..=2 {
        let image = decorated(&[
            uniform(13, 8.),
            corners(14, [4., 1., 4., 1.]),
            vec![15, 0, 120, 200, 160],
            vec![51, style],
        ]);
        if style == 0 {
            // Four pixels of top stroke meet just one on the right.
            assert!(pixel(&image, 108, 14)[3] >= 96);
        }
        for (i, p) in image.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = (i % 120, i / 120);
            let outside = !(8..112).contains(&x) || !(12..48).contains(&y);
            let inside = (16..104).contains(&x) && (16..44).contains(&y);
            if outside || inside {
                assert_eq!(*p, [0; 4], "style {style} at {x},{y}");
            }
        }
        for y in [13, 46] {
            assert!((16..104).any(|x| pixel(&image, x, y)[3] > 0));
        }
        for x in [8, 111] {
            assert!((20..40).any(|y| pixel(&image, x, y)[3] > 0));
        }
    }
}

#[test]
fn a_pill_clamps_fill_and_stroke_to_the_same_half_height() {
    let pill = |radius| {
        decorated(&[
            uniform(13, radius),
            uniform(14, 1.),
            vec![15, 0, 214, 220, 236],
            color([255; 3]),
        ])
    };
    let image = pill(999.);
    assert!(image == pill(18.));
    for y in [13, 46] {
        for x in [12, 107] {
            assert!(pixel(&image, x, y)[3] <= 8);
        }
        for x in [20, 99] {
            let [r, _, b, a] = pixel(&image, x, y);
            assert!(a >= 96 && b > r, "missing tinted stroke at {x},{y}");
        }
    }
    assert_eq!(pixel(&image, 60, 30), [255; 4]);
}

#[test]
fn a_uniform_rounded_stroke_and_four_equal_sides_share_the_same_pattern() {
    let spans = [0, 1, 2].map(|style| {
        let render = |width| {
            decorated(&[
                uniform(13, 4.),
                width,
                vec![15, 0, 255, 0, 0],
                vec![51, style],
            ])
        };
        let pixels = render(uniform(14, 2.));
        assert!(pixels == render(corners(14, [2.; 4])));
        assert_eq!(pixel(&pixels, 8, 12), [0; 4]);
        assert_eq!(pixel(&pixels, 60, 14), [0; 4]);
        let row = (16..104).map(|x| pixel(&pixels, x, 12)).collect::<Vec<_>>();
        assert!(row.contains(&[255, 0, 0, 255]));
        if style == 0 {
            assert!(row.iter().all(|p| p == &[255, 0, 0, 255]));
        } else {
            assert!(row.contains(&[0; 4]));
        }
        row.windows(2)
            .filter(|pair| pair[0][3] < 128 && pair[1][3] >= 128)
            .count()
    });
    let [solid, dashes, dots] = spans;
    assert!(solid == 0 && dashes > 1 && dots > dashes, "{spans:?}");
}

#[test]
fn a_block_fill_covers_outer_shadow_but_not_inset_ink() {
    let outer = shadow([2., 2., 8., 4.], &[0, 255, 0, 0], false);
    let inset = shadow([0., 0., 10., 0.], &[0, 0, 0, 255], true);
    let fill = color([255; 3]);
    let cast = decorated(&[[vec![52, 1], outer.clone()].concat()]);
    let opaque = decorated(&[fill.clone(), [vec![52, 1], outer.clone()].concat()]);
    let inner = decorated(&[fill.clone(), [vec![52, 1], inset.clone()].concat()]);
    let both = decorated(&[fill, [vec![52, 2], inset, outer].concat()]);
    let outside = pixel(&cast, 114, 30);
    assert!(outside[0] > 100 && outside[1] == 0 && outside[2] == 0);
    assert_eq!(pixel(&both, 114, 30), outside);
    assert_eq!(pixel(&inner, 114, 30), [0; 4]);
    assert!(pixel(&cast, 111, 30)[0] > 100);
    assert_eq!(pixel(&opaque, 111, 30), [255; 4]);
    let rim = pixel(&inner, 111, 30);
    assert!(rim[0] < 200 && rim[1] == rim[0] && rim[2] == 255 && rim[3] == 255);
    assert_eq!(pixel(&both, 111, 30), rim);
    assert_eq!(pixel(&both, 60, 30), [255; 4]);
}

#[test]
fn a_following_sibling_inherits_no_clip_transform_or_group_alpha() {
    let red = |width, dx, angle, opacity| {
        block(&[
            px(1, width),
            px(2, 10.),
            number(31, dx),
            number(33, angle),
            number(35, opacity),
            color([255, 0, 0]),
            vec![40, 1],
        ])
    };
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(
                1,
                1,
                block(&[px(1, 60.), px(2, 10.), number(4, 10.)]),
                &[2, 4],
            ),
            node(2, 3, block(&[px(1, 20.), px(2, 10.)]), &[3]),
            node(3, 4, red(30., 0., 0., 1.), &[]),
            node(
                4,
                4,
                block(&[px(1, 10.), px(2, 10.), color([0, 0, 255]), vec![40, 1]]),
                &[],
            ),
        ]))
        .unwrap();
    // The Column cuts off the last ten red pixels. In the combined case
    // it instead clips two rows above and below a 14x10 quarter-turn.
    for (width, dx, angle, alpha, left, right) in [
        (30., 0., 0., 255, 0, 20),
        (10., 10., 0., 255, 10, 20),
        (10., 0., 0., 128, 0, 10),
        (14., 8., 90., 128, 10, 20),
        (30., 0., 0., 255, 0, 20),
    ] {
        let opacity = if alpha == 255 { 1. } else { 0.5 };
        r.tree
            .patch(&set(3, 4, red(width, dx, angle, opacity)))
            .unwrap();
        draw(&mut r);
        check_fresh(&r);
        let pixels = r.pixels().as_chunks::<4>().0;
        for y in 0..14 {
            for x in 0..60 {
                let (u, v) = (x as f64 + 0.5, y as f64 + 0.5);
                let (ink, hit) = if y < 10 && (30..40).contains(&x) {
                    ([0, 0, 255, 255], Some((4, u - 30., v)))
                } else if y < 10 && (left..right).contains(&x) {
                    let local = if angle == 90. {
                        (v + 2., 20. - u)
                    } else {
                        (u - dx, v)
                    };
                    ([alpha, 0, 0, alpha], Some((3, local.0, local.1)))
                } else {
                    ([0; 4], None)
                };
                assert_eq!(pixels[y * 180 + x], ink, "at {x},{y} with {angle} degrees");
                assert_eq!(
                    r.hit_at(u as f32, v as f32),
                    hit,
                    "at {x},{y} with {angle} degrees"
                );
            }
        }
    }
}

#[test]
fn a_bare_rounded_background_has_one_antialiased_silhouette() {
    let mut r = Raster::default();
    let fill = block(&[px(1, 100.), px(2, 50.), uniform(13, 8.), color([255, 0, 0])]);
    r.tree.upload(&upload(&[node(1, 4, fill, &[])])).unwrap();
    let once = overdraw([0., 0., 100., 50.], [0.; 4], [8.; 4], 0.);
    let actual = r.draw(120., 80., 1.).unwrap();
    assert!(
        actual
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| (1..255).contains(&p[3]))
    );
    assert!(actual == once.pixels());
}

#[test]
fn the_scroll_frame_stroke_is_outside_the_content_clip() {
    for radius in [0., 8.] {
        let attrs = block(&[
            px(1, 100.),
            px(2, 50.),
            uniform(13, radius),
            uniform(14, 2.),
            vec![15, 0, 255, 0, 0],
            vec![7, 1],
        ]);
        let mut r = Raster::default();
        let child = |h| block(&[px(1, 96.), px(2, h), color([0, 0, 255]), vec![40, 1]]);
        r.tree
            .upload(&upload(&[
                node(1, 3, attrs.clone(), &[2]),
                node(2, 4, child(46.), &[]),
            ]))
            .unwrap();
        let mut stroke = Raster::default();
        stroke
            .tree
            .upload(&upload(&[node(1, 3, attrs, &[])]))
            .unwrap();
        let ring = stroke.draw(100., 50., 1.).unwrap().as_chunks::<4>().0;
        let red = [255, 0, 0, 255];
        assert_eq!(ring[0], if radius == 0. { red } else { [0; 4] });
        for (height, progress) in [(46., 0.), (146., 0.), (146., 1.), (46., 0.)] {
            r.tree.patch(&set(2, 4, child(height))).unwrap();
            if progress > 0. {
                assert!(scrolling::set_input(
                    &mut r.tree,
                    1,
                    [0., progress],
                    1,
                    None
                ));
            }
            let ink = r.draw(100., 50., 1.).unwrap().as_chunks::<4>().0;
            for (p, s) in ink.iter().zip(ring) {
                // Only the stroke contributes red until overflow adds the thumb.
                if height == 46. {
                    assert_eq!(p[0], s[0]);
                }
                if *s == red {
                    assert_eq!(*p, red);
                }
            }
            for i in [50, 150, 4850, 4950, 2500, 2501, 2598, 2599] {
                assert_eq!(ink[i], red);
            }
            assert_eq!(ink[2502], [0, 0, 255, 255]);
            assert_eq!(r.hit_at(1.5, 25.), None);
            assert_eq!(r.hit_at(2.5, 25.), Some((2, 0.5, 23. + 100. * progress)));
            assert_eq!(r.hit_at(2.5, 2.5).is_some(), radius == 0.);
        }
    }
}

#[test]
fn behind_content_inherits_the_asymmetric_inner_mask_of_its_scroll_host() {
    let host = block(&[
        px(1, 100.),
        px(2, 50.),
        number(31, 10.),
        number(32, 20.),
        vec![7, 1],
        corners(14, [2., 3., 4., 5.]),
        corners(13, [15., 11., 10., 17.]),
    ]);
    // The local behind starts at the outer box, not the inner slot.
    let panel = block(&[
        px(1, 120.),
        px(2, 80.),
        number(31, -10.),
        number(32, -20.),
        color([255, 0, 0]),
        vec![40, 1],
    ]);
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            nearby::mounted(node(1, 3, host, &[]), &[(1, 2)]),
            node(2, 4, panel, &[]),
        ]))
        .unwrap();
    let reference = overdraw([15., 22., 92., 44.], [0.; 4], [10., 8., 6., 12.], 0.);
    assert!(r.draw(120., 80., 1.).unwrap() == reference.pixels());
    for x in 0..120 {
        for y in 0..80 {
            let (u, v) = (x as f32 + 0.5, y as f32 + 0.5);
            assert_eq!(r.hit_at(u, v), reference.hit_at(u, v), "{x},{y}");
        }
    }
}

#[test]
fn a_single_fading_primitive_preserves_its_mask_and_hit_box() {
    for (name, kind, fields, clip, point) in [
        (
            "round",
            4,
            vec![
                px(1, 24.),
                px(2, 12.),
                uniform(13, 4.),
                color([51, 102, 153]),
            ],
            40.,
            (8., 6.),
        ),
        (
            "text",
            5,
            vec![
                number(16, 16.),
                vec![17, 0, 32, 48, 64],
                text("alpha text")[2..].to_vec(),
            ],
            120.,
            (8., 6.),
        ),
        (
            "clipped",
            4,
            vec![px(1, 16.), px(2, 16.), color([255, 0, 0])],
            8.,
            (4., 8.),
        ),
    ] {
        let attrs = |alpha| block(&[fields.clone(), vec![vec![40, 1], number(35, alpha)]].concat());
        let mut r = Raster::default();
        r.tree
            .upload(&upload(&[
                node(1, 3, block(&[px(1, clip), px(2, 32.)]), &[2]),
                node(2, kind, attrs(1.), &[]),
            ]))
            .unwrap();
        paint::take_layers();
        let opaque = draw(&mut r).to_vec();
        assert_eq!(paint::take_layers().0, 0);
        assert!(opaque.as_chunks::<4>().0.iter().any(|rgba| rgba[3] > 200));
        for (alpha, byte) in [(0.5, 128u16), (0., 0), (1., 255)] {
            r.tree.patch(&set(2, kind, attrs(alpha))).unwrap();
            let pixels = draw(&mut r);
            let (layers, area) = paint::take_layers();
            eprintln!("{name} opacity {alpha}: {layers} layer(s), {area:?}");
            assert!(layers <= usize::from(byte == 128));
            if layers != 0 {
                assert!(
                    area.width() <= clip as f32 + 1. && area.height() <= 33.,
                    "{name}: {area:?}"
                );
            }
            for (&actual, &source) in pixels.iter().zip(&opaque) {
                let expected = ((u16::from(source) * byte + 127) / 255) as u8;
                assert!(
                    actual.abs_diff(expected) <= 1,
                    "{name}: {source} at {alpha} gave {actual}, expected {expected}"
                );
            }
            assert_eq!(
                r.hit_at(point.0, point.1),
                Some((2, point.0.into(), point.1.into()))
            );
            if name == "clipped" {
                assert_eq!(r.hit_at(12., 8.), None);
                assert_eq!(r.pixels().as_chunks::<4>().0[8 * 180 + 12], [0; 4]);
                assert_eq!(
                    r.pixels().as_chunks::<4>().0[8 * 180 + 4],
                    [byte as u8, 0, 0, byte as u8]
                );
            }
        }
    }
}

#[test]
fn a_single_text_run_can_still_contain_overlapping_ink() {
    let label = |opacity, alpha| {
        let fields = block(&[
            number(16, 16.),
            number(49, -8.),
            number(35, opacity),
            vec![17, 1, 51, 102, 153, alpha],
            text("WWWWW")[2..].to_vec(),
        ]);
        let mut r = Raster::default();
        r.tree.upload(&upload(&[node(1, 5, fields, &[])])).unwrap();
        draw(&mut r).to_vec()
    };
    let opaque = label(1., 255);
    let faded = label(0.5, 255);
    let translucent = label(1., 128);
    let peak = |bytes: &[u8]| bytes.as_chunks::<4>().0.iter().map(|p| p[3]).max().unwrap();
    assert_eq!(peak(&faded), 128);
    assert!(peak(&translucent) > 180);
    for (actual, source) in faded.into_iter().zip(opaque) {
        assert_eq!(u16::from(actual), (u16::from(source) * 128 + 127) / 255);
    }
}
