use super::*;

// A fixed slot keeps the neighboring strip stationary even if the Image collapses.
fn scene(art: Bytes, marker: [u8; 3]) -> Bytes {
    upload(&[
        node(1, 3, block(&[px(1, 40.), px(2, 24.)]), &[2, 4]),
        node(2, 3, block(&[px(1, 40.), px(2, 20.)]), &[3]),
        node(3, 9, art, &[]),
        node(
            4,
            4,
            block(&[px(1, 40.), px(2, 4.), color(marker), vec![40, 1]]),
            &[],
        ),
    ])
}
const STRIP: [u8; 3] = [0, 0, 255];
fn paint(r: &mut Raster) -> &[u8] {
    let pixels = r.draw(40., 24., 1.).unwrap();
    let (art, marker) = pixels.split_at(40 * 20 * 4);
    assert!(
        marker
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == [0, 0, 255, 255])
    );
    art
}

#[test]
fn invalid_bitmap_extents_fail_before_fitting_and_keep_the_neighbor_intact() {
    let bmp = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../priv/test_assets/media.bmp"
    ));
    for sized in [false, true] {
        let mut l = image_loader(sized, 0);
        for (w, h) in [(9i32, 8i32), (0, 8), (9, 0), (-9, 8)] {
            // BITMAPINFOHEADER uses signed dimensions. Negative height is legal (top-down).
            let mut input = *bmp;
            input[18..22].copy_from_slice(&w.to_le_bytes());
            input[22..26].copy_from_slice(&h.to_le_bytes());
            let art = block(&[inline_source(&input, true), px(1, 40.), px(2, 20.)]);
            let mut r = Raster::default();
            r.tree.upload(&scene(art, STRIP)).unwrap();
            let (ticket, req) = r.tree.next_image().unwrap();
            let valid = w > 0 && h > 0;
            assert!(l.fulfill(req, |s| {
                assert_eq!(s.dimensions(), valid.then_some((9., 8.)));
                assert_eq!(s == Source::Failed, !valid);
                r.tree.complete_image(&ticket, s)
            }));
            if valid && sized {
                r.settle(40., 24., 1.).unwrap();
                fit(&mut r.tree, &mut l, (9, 8));
            }
            let pixels = paint(&mut r).as_chunks::<4>().0;
            if valid {
                assert_eq!(pixels[10 * 40 + 20][3], 255);
            } else {
                assert_eq!(pixels[10 * 40 + 2], [254, 242, 242, 255]);
            }
            assert!(r.tree.next_image().is_none());
        }
    }
}

#[test]
fn zero_inner_extent_neither_draws_nor_requests_a_minimum_sized_fit() {
    for mode in [0, 1] {
        let attr = |w, h, pad: f64| {
            block(&[
                path(WIDE),
                px(1, w),
                px(2, h),
                vec![54, mode],
                [vec![3, 0], pad.to_be_bytes().to_vec()].concat(),
            ])
        };
        let mut r = Raster::default();
        let mut l = image_loader(true, 0);
        r.tree.upload(&scene(attr(0., 20., 0.), STRIP)).unwrap();
        load(&mut r.tree, &mut l);
        for (w, h, pad) in [(0., 20., 0.), (40., 0., 0.), (40., 20., 10.)] {
            r.tree.patch(&set(3, 9, attr(w, h, pad))).unwrap();
            assert!(paint(&mut r).iter().all(|b| *b == 0));
            assert!(r.tree.next_image().is_none());
        }
        r.tree.patch(&set(3, 9, attr(40., 20., 0.))).unwrap();
        r.settle(40., 24., 1.).unwrap();
        fit(&mut r.tree, &mut l, (40, 20));
        assert_eq!(paint(&mut r).as_chunks::<4>().0[10 * 40 + 20][3], 255);
        r.tree.patch(&set(3, 9, attr(40., 0., 0.))).unwrap();
        assert!(paint(&mut r).iter().all(|b| *b == 0));
    }
}

#[test]
fn invalid_fit_geometry_rejects_the_whole_replacement() {
    let art = block(&[path(WIDE), px(1, 40.), px(2, 20.), vec![40, 1]]);
    let mut r = Raster::default();
    r.tree.upload(&scene(art, STRIP)).unwrap();
    load(&mut r.tree, &mut loader());
    let before = paint(&mut r).to_vec();
    let accepted = r.tree.encode();
    let replacement = |field| {
        at(
            scene(block(&[path(GRID), vec![54, 1], field]), [255, 0, 0]),
            1,
        )
    };
    for bad in [
        px(1, -1.),
        px(2, -1.),
        px(1, f64::INFINITY),
        px(2, f64::NAN),
        number(31, f64::NAN),
        number(32, f64::NEG_INFINITY),
    ] {
        assert!(r.tree.patch(&replacement(bad)).is_err());
        assert_eq!(r.tree.encode(), accepted);
        assert!(paint(&mut r) == before);
        assert_eq!(r.hit_at(2., 2.), Some((3, 2., 2.)));
        assert_eq!(r.hit_at(2., 22.), Some((4, 2., 2.)));
        assert!(r.tree.next_image().is_none());
    }
    // The same replacement with valid geometry must reach the new source and marker.
    r.tree.patch(&replacement(px(1, 40.))).unwrap();
    load(&mut r.tree, &mut loader());
    let pixels = r.draw(40., 24., 1.).unwrap();
    assert_eq!(pixels.as_chunks::<4>().0[22 * 40 + 2], [255, 0, 0, 255]);
}

#[test]
fn a_borrowed_bitmap_edge_is_paint_only_even_inside_a_recorded_port() {
    use super::super::{boundaries::uniform, scrolling::set_input};
    let card = |inset: f64, bg| {
        block(&[
            px(1, 42.),
            px(2, 22.),
            uniform(13, 6.),
            uniform(14, 1.),
            uniform(3, inset),
            color(bg),
            vec![40, 1],
        ])
    };
    let art = |name| block(&[path(name), vec![1, 0], vec![2, 0], vec![54, 1], vec![40, 1]]);
    let doc = upload(&[
        node(1, 3, block(&[px(1, 52.), px(2, 18.), vec![7, 1]]), &[2]),
        node(2, 4, card(0., STRIP), &[3]),
        node(3, 9, art(WIDE), &[]),
    ]);
    for exhaustive in [false, true] {
        let mut r = Raster::default();
        r.tree.layers.scroll.exhaustive = exhaustive;
        let mut l = image_loader(true, 0);
        r.tree.upload(&doc).unwrap();
        load(&mut r.tree, &mut l);
        r.settle(52., 24., 1.).unwrap();
        fit(&mut r.tree, &mut l, (40, 20));
        let draw = |r: &mut Raster| {
            r.draw(52., 24., 1.).unwrap();
        };
        let pixel = |r: &Raster, x: usize, y: usize| r.pixels().as_chunks::<4>().0[y * 52 + x];
        draw(&mut r);
        let first = r.pixels().to_vec();
        let ink = pixel(&r, 20, 10);
        assert_eq!(ink[3], 255);
        assert_ne!(ink, [0, 0, 255, 255]);
        for (i, pos) in [0., 1., 0.].into_iter().enumerate() {
            if i != 0 {
                assert!(set_input(&mut r.tree, 1, [0., pos], i as u64, None));
                draw(&mut r);
            }
            assert_eq!(pixel(&r, 0, 10), ink);
            assert_eq!(pixel(&r, 41, 10), ink);
            assert_eq!(pixel(&r, 42, 10), [0; 4]);
            assert_eq!(pixel(&r, 20, 18), [0; 4]);
            assert_eq!(r.hit_at(20., 18.5), None);
            let y = 10. + 4. * pos;
            assert_eq!(r.hit_at(0.5, 10.), Some((2, 0.5, y)));
            assert_eq!(r.hit_at(1.5, 10.), Some((3, 0.5, y - 1.)));
        }
        assert_eq!(r.pixels(), first);
        assert_eq!(pixel(&r, 0, 0), [0; 4]);
        r.tree.patch(&set(2, 4, card(0., [255, 255, 255]))).unwrap();
        draw(&mut r);
        assert_eq!(pixel(&r, 0, 10), ink);
        // A genuine gap remains visible; undo restores the same fitted bitmap.
        for inset in [3., 0.] {
            r.tree.patch(&set(2, 4, card(inset, STRIP))).unwrap();
            draw(&mut r);
            assert_eq!(
                pixel(&r, 0, 10),
                if inset == 0. { ink } else { [0, 0, 255, 255] }
            );
        }
        assert_eq!(r.pixels(), first);
        // A vector uses the exact inset, even under the same retained host.
        r.tree
            .patch(&set(3, 9, art("test_assets/single_axis_wide.svg")))
            .unwrap();
        load(&mut r.tree, &mut l);
        draw(&mut r);
        assert_eq!(pixel(&r, 0, 10), [0, 0, 255, 255]);
        assert_eq!(pixel(&r, 1, 10), [255, 0, 0, 255]);
    }
}

#[test]
fn a_scroll_boundary_withdraws_borrowed_ink_without_changing_the_image_box() {
    use super::super::boundaries::uniform;
    let host = |port: bool| {
        block(&[
            px(1, 18.),
            px(2, 18.),
            uniform(14, 1.),
            uniform(13, 4.),
            color(STRIP),
            vec![7, port.into()],
        ])
    };
    let cold = |port| {
        let mut r = Raster::default();
        r.tree
            .upload(&upload(&[
                node(1, 3, host(port), &[2]),
                node(
                    2,
                    9,
                    block(&[path(WIDE), px(1, 16.), px(2, 16.), vec![54, 1], vec![40, 1]]),
                    &[],
                ),
            ]))
            .unwrap();
        load(&mut r.tree, &mut loader());
        r.draw(24., 20., 1.).unwrap();
        r
    };
    let mut r = cold(false);
    let original = r.pixels().to_vec();
    let slot = bounds(&r, 2);
    let at = |r: &Raster, x: usize| r.pixels().as_chunks::<4>().0[24 * 8 + x];
    let image = at(&r, 8);
    assert_ne!(image, [0, 0, 255, 255]);
    for port in [true, false] {
        r.tree.patch(&set(1, 3, host(port))).unwrap();
        let expected = cold(port);
        for again in [false, true] {
            r.prepare(24., 20., 1.)
                .unwrap()
                .submit(|pixels, reused| {
                    assert_eq!(reused, again);
                    assert!(pixels == expected.pixels());
                    Ok(())
                })
                .unwrap();
            assert_eq!(bounds(&r, 2), slot);
            assert!(r.tree.next_image().is_none());
            assert_eq!(at(&r, 0), if port { [0, 0, 255, 255] } else { image });
            assert_eq!(at(&r, 1), image);
            assert_eq!(r.hit_at(0.5, 8.), None);
            assert_eq!(r.hit_at(1.5, 8.), Some((2, 0.5, 7.)));
        }
    }
    assert!(r.pixels() == original);
}

#[test]
fn an_offscreen_bitmap_refresh_updates_its_only_visible_texel_band() {
    use crate::raster_assets::{Input, digest};
    let mut r = Raster::default();
    r.tree
        .upload(&upload(&[
            node(1, 1, block(&[px(1, 26.), px(2, 16.)]), &[2, 3]),
            node(2, 4, nearby::chip(24., 16., [0, 255, 0], true), &[]),
            node(
                3,
                9,
                block(&[
                    path("edge.png"),
                    px(1, 2.),
                    px(2, 16.),
                    vec![54, 1],
                    vec![40, 1],
                ]),
                &[],
            ),
        ]))
        .unwrap();
    let mut l = loader();
    for (refresh, rgba) in [(false, [255, 0, 0, 255]), (true, [0, 0, 255, 255])] {
        if refresh {
            r.tree.refresh_images();
            r.prepare(24., 16., 1.)
                .unwrap()
                .submit(|_, reused| {
                    assert!(reused);
                    Ok(())
                })
                .unwrap();
        }
        let (ticket, _) = r.tree.next_image().unwrap();
        let png = crate::services::png(2, 2, &mut rgba.repeat(4)).unwrap();
        let input = Input::Bytes(digest(&png), r.tree.input_budget.copy(&png).unwrap());
        assert!(l.fulfill(Request::Open(input, false), |s| {
            r.tree.complete_image(&ticket, s)
        }));
        for again in [false, true] {
            r.prepare(24., 16., 1.)
                .unwrap()
                .submit(|pixels, reused| {
                    assert_eq!(reused, again);
                    for (i, &p) in pixels.as_chunks::<4>().0.iter().enumerate() {
                        assert_eq!(p, if i % 24 == 23 { rgba } else { [0, 255, 0, 255] }, "{i}");
                    }
                    Ok(())
                })
                .unwrap();
            assert_eq!(bounds(&r, 3).x, 24.);
            assert_eq!(r.hit_at(23.5, 8.), Some((2, 23.5, 8.)));
        }
    }
}
