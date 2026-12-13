use super::*;

const SVG: &str = "test_assets/single_axis_wide.svg";

fn check_row(r: &Raster, width: f32, ready: bool) {
    assert_eq!((bounds(r, 2).width, bounds(r, 2).height), (width, 68.));
    assert_eq!((bounds(r, 1).width, bounds(r, 3).x), (width + 10., width));
    assert_eq!(
        r.hit_at(width - 1., 5.),
        Some((2, f64::from(width) - 1., 5.))
    );
    assert_eq!(r.hit_at(width + 1., 5.), Some((3, 1., 5.)));
    assert_eq!(r.hit_at(width + 11., 5.), None);
    let scan = &r.pixels().as_chunks::<4>().0[5 * 180..6 * 180];
    for (x, pixel) in scan.iter().enumerate() {
        let expected = match x as f32 - width {
            d if d < 0. && ready => [255, 0, 0, 255],
            0.0..10.0 => [0, 0, 255, 255],
            _ => [0; 4],
        };
        assert_eq!(*pixel, expected, "x={x} width={width}");
    }
}

#[test]
fn same_path_completions_move_a_content_row_and_its_installed_boundary() {
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 1, block(&[]), &[2, 3]),
            node(2, 9, block(&[path(SVG), px(2, 68.), vec![40, 1]]), &[]),
            node(3, 4, nearby::chip(10., 10., [0, 0, 255], true), &[]),
        ]))
        .unwrap();
    let accepted = r.tree.encode();
    draw(&mut r);
    check_row(&r, 64., false);
    load(&mut r.tree, &mut loader());
    draw(&mut r);
    check_row(&r, 136., true);
    r.tree.refresh_images();
    let (ticket, _) = r.tree.next_image().unwrap();
    draw(&mut r);
    check_row(&r, 136., true);
    // Simulate new file contents on the same logical ticket, using the real SVG decoder.
    let tall = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="200"><rect width="100" height="200" fill="red"/></svg>"#;
    use crate::raster_assets::{Input, digest};
    let bytes = Input::Bytes(digest(tall), r.tree.input_budget.copy(tall).unwrap());
    assert!(loader().fulfill(Request::Open(bytes, true), |s| {
        r.tree.complete_image(&ticket, s)
    }));
    assert!(
        r.prepare(180., 170., 1.)
            .unwrap()
            .submit(|_, reuse| {
                assert!(!reuse);
                Err("lost".into())
            })
            .is_err()
    );
    assert_eq!(r.hit_at(137., 5.), Some((3, 1., 5.)));
    assert_eq!(r.hit_at(35., 5.), Some((2, 35., 5.)));
    assert_eq!(
        r.pixels().as_chunks::<4>().0[5 * 180 + 137],
        [0, 0, 255, 255]
    );
    for _ in 0..2 {
        draw(&mut r);
        check_row(&r, 34., true);
    }
    assert_eq!(r.tree.encode(), accepted);
    assert!(!r.tree.needs_images());
}

fn dimensions(r: &mut Raster) -> (f32, f32) {
    r.tree.refresh(800., 600., 1.).unwrap();
    let f = bounds(r, 1);
    (f.width, f.height)
}

#[test]
fn only_known_art_projects_an_axis_not_a_placeholder_or_video_hint() {
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[node(1, 9, block(&[path(SVG)]), &[])]))
        .unwrap();
    let cap = [vec![2, 4, 1], number(2, 68.)].concat();
    let floor = [vec![1, 5, 1], number(2, 68.)].concat();
    for (field, expected) in [
        (vec![1, 0], (800., 64.)),
        (vec![2, 0], (64., 600.)),
        (px(2, 68.), (64., 68.)),
    ] {
        r.tree
            .patch(&set(1, 9, block(&[path(SVG), field])))
            .unwrap();
        assert_eq!(dimensions(&mut r), expected);
    }
    load(&mut r.tree, &mut loader());
    for (fields, expected) in [
        (vec![path(SVG)], (200., 100.)),
        (vec![path(SVG), vec![1, 1], vec![2, 1]], (200., 100.)),
        (vec![path(SVG), px(1, 80.), px(2, 68.)], (80., 68.)),
        (vec![path(SVG), px(2, 68.)], (136., 68.)),
        (vec![path(SVG), cap], (200., 68.)),
        (vec![path(SVG), floor], (200., 100.)),
        (vec![path(SVG), vec![1, 0], px(2, 68.)], (800., 68.)),
        (
            vec![path(SVG), [vec![2], number(3, 2.)].concat()],
            (1200., 600.),
        ),
    ] {
        r.tree.patch(&set(1, 9, block(&fields))).unwrap();
        assert_eq!(dimensions(&mut r), expected);
    }
    let target = vec![62, 0, 1, b'v'];
    let hint = |w: f64, h: f64| [number(55, w), h.to_be_bytes().to_vec()].concat();
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[node(
            1,
            11,
            block(std::slice::from_ref(&target)),
            &[],
        )]))
        .unwrap();
    assert_eq!(dimensions(&mut r), (0., 0.));
    for (field, size, expected) in [
        (px(2, 68.), hint(200., 100.), (200., 68.)),
        (vec![1, 0], hint(200., 100.), (800., 100.)),
        (vec![2, 0], hint(100., 200.), (100., 600.)),
        (vec![1, 0], hint(200., 0.), (800., 0.)),
        (vec![2, 0], hint(0., 200.), (0., 600.)),
    ] {
        r.tree
            .patch(&set(1, 11, block(&[target.clone(), field, size])))
            .unwrap();
        assert_eq!(dimensions(&mut r), expected);
    }
}

#[test]
fn failed_intrinsics_have_no_ratio_and_invalid_fixed_edges_never_replace_a_valid_one() {
    for (width, height, expected) in [
        ("100", "200", 34.),
        ("0", "200", 64.),
        ("200", "0", 64.),
        ("-1", "200", 64.),
        ("NaN", "200", 64.),
        ("200", "Infinity", 64.),
        ("1e309", "1e-309", 64.),
    ] {
        let xml = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"><rect width="100" height="200" fill="red"/></svg>"#
        );
        let mut r = Raster::default();
        r.tree
            .upload(&upload(&[node(
                1,
                9,
                block(&[inline_source(xml.as_bytes(), true), px(2, 68.)]),
                &[],
            )]))
            .unwrap();
        load(&mut r.tree, &mut loader());
        assert_eq!(dimensions(&mut r), (expected, 68.), "{width}×{height}");
    }
    let mut r = Raster::default();
    let leaf = |h| block(&[path(SVG), px(2, h)]);
    r.tree
        .upload(&upload(&[node(1, 9, leaf(68.), &[])]))
        .unwrap();
    load(&mut r.tree, &mut loader());
    for h in [-1., f64::NAN, f64::INFINITY, f64::MAX] {
        assert!(r.tree.patch(&set(1, 9, leaf(h))).is_err());
        assert_eq!(dimensions(&mut r), (136., 68.));
    }
}

#[test]
fn a_height_driven_image_scrolls_to_its_far_edge_and_shrinks_inside_the_port() {
    let host = |h| block(&[px(1, 100.), px(2, h), vec![8, 1]]);
    for kind in [1, 3, 4] {
        let mut r = Raster::default();
        r.tree
            .upload(&upload(&[
                node(1, kind, host(150.), &[2]),
                node(2, 9, block(&[path(SVG), vec![2, 0], vec![40, 1]]), &[]),
            ]))
            .unwrap();
        load(&mut r.tree, &mut loader());
        draw(&mut r);
        assert_eq!(r.hit_at(10., 10.), Some((2, 10., 10.)));
        assert!(scrolling::set_input(&mut r.tree, 1, [1., 0.], 1, None));
        for (height, width, overflow) in [(150., 300., 200.), (60., 120., 20.), (40., 80., 0.)] {
            r.tree.patch(&set(1, kind, host(height))).unwrap();
            draw(&mut r);
            let port = r.tree.layers.scroll.view(r.tree.elements.ids[&1]);
            assert_eq!(bounds(&r, 1).width, 100.);
            assert_eq!(bounds(&r, 2).width, width);
            assert_eq!(port.range, [overflow, 0.]);
            assert_eq!(port.offset(), [overflow, 0.]);
            let edge = width - overflow;
            assert_eq!(
                r.hit_at(edge - 1., 10.),
                Some((2, f64::from(width) - 1., 10.))
            );
            assert_eq!(r.hit_at(edge + 1., 10.), None);
            let pixels = r.pixels().as_chunks::<4>().0;
            let end = 180 * 10 + edge as usize;
            assert_eq!(pixels[end - 1], [255, 0, 0, 255]);
            assert_eq!(pixels[end], [0; 4]);
        }
    }
}

#[test]
fn a_bound_image_remeasures_both_natural_axes_only_when_the_source_size_changes() {
    use crate::raster_assets::{Input, digest};
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[node(
            1,
            9,
            block(&[path("natural.png"), vec![40, 1]]),
            &[],
        )]))
        .unwrap();
    let mut l = loader();
    for (w, h, red, measure) in [
        (10, 20, 255, true),
        (30, 40, 255, true),
        (30, 40, 128, false),
        (10, 20, 255, true),
    ] {
        let (ticket, _) = r.tree.next_image().unwrap();
        let rgba = [red, 0, 0, 255];
        let png = crate::services::png(w, h, &mut rgba.repeat((w * h) as usize)).unwrap();
        let bytes = Input::Bytes(digest(&png), r.tree.input_budget.copy(&png).unwrap());
        assert!(l.fulfill(Request::Open(bytes, false), |s| {
            r.tree.complete_image(&ticket, s)
        }));
        draw(&mut r);
        assert_eq!(ran(&r, Measure, 1), measure);
        if !measure {
            assert_paint_only(&r.tree);
        }
        for pending in [false, true] {
            if pending {
                r.tree.refresh_images();
                assert!(r.tree.needs_images());
                draw(&mut r);
                assert!(r.tree.layers.trace.is_empty());
            }
            assert_eq!(
                (bounds(&r, 1).width, bounds(&r, 1).height),
                (w as f32, h as f32)
            );
            for (i, pixel) in r.pixels().as_chunks::<4>().0.iter().enumerate() {
                let (x, y) = (i % 180, i / 180);
                let inside = x < w as usize && y < h as usize;
                assert_eq!(*pixel, if inside { rgba } else { [0; 4] });
                let (u, v) = (x as f32 + 0.5, y as f32 + 0.5);
                assert_eq!(r.hit_at(u, v), inside.then_some((1, u.into(), v.into())));
            }
        }
    }
}
