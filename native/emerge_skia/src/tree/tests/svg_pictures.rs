use super::images::inline_source as source;
use super::*;
use crate::raster_assets::{Loader, Request, Source};

fn svg(i: u64) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 8"><rect width="16" height="8" fill="rgb({i},0,255)"/></svg>"#
    )
}
#[test]
fn refused_definition_does_not_replace_a_live_source_or_an_outstanding_ticket() {
    let mut t = Tree::default();
    let old = svg(2);
    let new = svg(3);
    t.upload(&upload(&[node(
        1,
        9,
        block(&[source(old.as_bytes(), true)]),
        &[],
    )]))
    .unwrap();
    let before = t.encode();
    let (ticket, req) = t.next_image().unwrap();
    let next = set(1, 9, block(&[source(new.as_bytes(), true)]));
    // Hold a lease (not a giant test allocation) to model overlapping stages.
    let pressure = t
        .input_budget
        .reserve(256 * 1024 * 1024 - old.len() - 256 - 1)
        .unwrap();
    assert!(t.patch(&next).is_err());
    drop(pressure);
    assert!(t.patch(&next[..next.len() - 1]).is_err());
    assert!(
        t.patch(&set(1, 9, block(&[source(new.as_bytes(), false)])))
            .is_err()
    );
    assert_eq!(t.encode(), before);
    assert!(images::loader().fulfill(req, |s| t.complete_image(&ticket, s)));
    t.patch(&next).unwrap();
    let (stale, req) = t.next_image().unwrap();
    t.patch(&patch(1, 0, &[])).unwrap();
    // A detached job still owns its verified bytes, but no publication rights.
    assert!(!images::loader().fulfill(req, |s| t.complete_image(&stale, s)));
    assert!(
        t.patch(&upload(&[node(
            1,
            9,
            block(&[source(new.as_bytes(), false)]),
            &[]
        )]))
        .is_err()
    );
}

#[test]
fn expired_export_deadline_reports_timeout_without_publishing_pixels() {
    let bytes = upload(&[node(1, 9, block(&[source(svg(0).as_bytes(), true)]), &[])]);
    let result =
        crate::services::render_tree_offscreen(&bytes, 16, 8, 1., Default::default(), || {
            Ok((
                crate::raster_assets::Settings {
                    sources: vec![format!("{}/../../priv", env!("CARGO_MANIFEST_DIR"))],
                    ..Default::default()
                },
                true,
                std::time::Duration::ZERO,
            ))
        });
    let error = result.unwrap_err();
    assert!(error.contains("timed out"), "{error}");
}

fn settle(r: &mut Raster, l: &mut Loader) {
    while let Some((ticket, request)) = r.tree.next_image() {
        assert!(
            matches!(request, Request::Open(..)),
            "no fitted-pixel jobs for SVGs"
        );
        l.fulfill(request, |s| {
            assert!(matches!(s, Source::Picture(_)));
            r.tree.complete_image(&ticket, s)
        });
    }
}

#[test]
fn mixed_sizes_record_once_per_resident_content_not_per_occurrence_or_edit() {
    for distinct in [false, true] {
        let mut l = images::image_loader(true, 0);
        let mut r = Raster::default();
        let ids: Vec<_> = (2..130).collect();
        let item = |i: u64, w, cover, tint, define| {
            let mut fields = vec![
                source(svg(if distinct { i } else { 0 }).as_bytes(), define),
                vec![64, 1],
                px(1, w),
                px(2, 9.),
                vec![54, u8::from(cover)],
                number(33, if tint { 45. } else { 0. }),
                number(34, if tint { 1.75 } else { 1. }),
            ];
            if tint {
                fields.push(vec![63, 0, 255, 0, 0]);
            }
            block(&fields)
        };
        // Reference before definition in record order, including with zero idle cache.
        let nodes: Vec<_> = std::iter::once(node(1, 2, block(&[px(1, 600.)]), &ids))
            .chain(ids.iter().map(|&i| {
                node(
                    i,
                    9,
                    item(i, (i % 9 + 5) as f64, false, false, distinct || i == 129),
                    &[],
                )
            }))
            .collect();
        r.tree.upload(&upload(&nodes)).unwrap();
        settle(&mut r, &mut l);
        let n = if distinct { 128 } else { 1 };
        assert_eq!(l.pictures.counts(), (n, n));
        let original = r.draw(640., 180., 1.).unwrap().to_vec();
        assert!(original.as_chunks::<4>().0.iter().any(|p| p[2] == 255));
        for (w, cover, tint, scale) in [
            (32., true, true, 1.5),
            (18., false, true, 2.),
            (7., false, false, 1.),
        ] {
            r.tree
                .patch(&set(2, 9, item(2, w, cover, tint, false)))
                .unwrap();
            assert!(!r.tree.needs_images());
            let pixels = r.draw(640., 180., scale).unwrap();
            if tint {
                assert!(pixels.as_chunks::<4>().0.contains(&[255, 0, 0, 255]));
            }
            assert!(r.tree.next_image().is_none());
        }
        assert_eq!(r.pixels(), original);
        assert_eq!(l.pictures.counts(), (n, n));
        r.tree
            .patch(&set(2, 9, block(&[source(svg(240).as_bytes(), true)])))
            .unwrap();
        settle(&mut r, &mut l);
        assert_eq!(l.pictures.counts(), (n + 1, n + 1));
    }
}

#[test]
fn changing_background_tile_extent_or_axis_reuses_the_leaf_picture() {
    const NAME: &str = "sample_assets/tile_quad.svg";
    let xml = include_bytes!("../../../../../priv/sample_assets/tile_quad.svg");
    let host = |fit, w| {
        block(&[
            px(1, w),
            px(2, 100.),
            [
                vec![12, 2, 1],
                (NAME.len() as u16).to_be_bytes().to_vec(),
                NAME.as_bytes().to_vec(),
                vec![fit],
            ]
            .concat(),
        ])
    };
    let mut r = Raster::default();
    let mut l = images::image_loader(true, 0);
    r.tree
        .upload(&upload(&[
            node(1, 4, host(2, 180.), &[2]),
            node(2, 9, block(&[source(xml, true)]), &[]),
        ]))
        .unwrap();
    settle(&mut r, &mut l);
    for (mode, w, color) in [
        (2, 180., [255, 255, 0, 255]),
        (3, 80., [0; 4]),
        (4, 75., [0; 4]),
        (2, 180., [255, 255, 0, 255]),
    ] {
        r.tree.patch(&set(1, 4, host(mode, w))).unwrap();
        let pixels = draw(&mut r);
        let index = 4 * (17 * 180 + 17);
        assert_eq!(pixels[index..index + 4], color);
        assert!(r.tree.next_image().is_none());
        assert_eq!(l.pictures.counts(), (1, 1));
    }
}

#[test]
fn file_and_bytes_share_the_sealed_picture_but_not_the_declaration_or_hit_lifetime() {
    const NAME: &str = "test_assets/single_axis_wide.svg";
    let xml = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../priv")
            .join(NAME),
    )
    .unwrap();
    for submit in [false, true] {
        let mut l = images::image_loader(true, 0);
        let mut r = Raster::default();
        r.tree.upload(&images::story(NAME, 1.)).unwrap();
        settle(&mut r, &mut l);
        let a = draw(&mut r).to_vec();
        let inline = |define| block(&[source(&xml, define), vec![64, 1], vec![1, 0], vec![40, 1]]);
        r.tree.patch(&set(2, 9, inline(true))).unwrap();
        r.tree.bind_ready_pictures(&l.pictures);
        assert!(!r.tree.needs_images());
        assert_eq!(draw(&mut r), a);
        r.tree.patch(&set(1, 3, block(&[px(1, 160.)]))).unwrap();
        let mut sealed = r.prepare(180., 170., 1.).unwrap();
        let b = sealed.accepted().replay_drawing();
        assert_ne!(a, b);
        let tree = &mut sealed.accepted().tree;
        tree.patch(&patch(1, 0, &[])).unwrap();
        // B is pinned but clear ended the inline declaration. Neither a sealed
        // picture nor the worker cache grants the right to use a wire reference.
        assert!(
            tree.patch(&upload(&[node(8, 9, inline(false), &[])]))
                .is_err()
        );
        tree.patch(&upload(&[node(8, 9, inline(true), &[])]))
            .unwrap();
        tree.bind_ready_pictures(&l.pictures);
        assert!(!tree.needs_images());
        assert_eq!(sealed.accepted().hit_at(2., 42.), Some((3, 2., 2.)));
        assert_eq!(
            sealed
                .submit(|p, _| {
                    assert_eq!(p, b);
                    if submit {
                        Ok(())
                    } else {
                        Err("refused".into())
                    }
                })
                .is_ok(),
            submit
        );
        assert_eq!(r.pixels(), if submit { &b } else { &a });
        assert_eq!(
            r.hit_at(2., if submit { 82. } else { 42. }),
            Some((3, 2., 2.))
        );
        draw(&mut r);
        assert_eq!(r.hit_at(2., 42.), Some((8, 2., 42.)));
        assert_eq!(l.pictures.counts(), (1, 1));
    }
}

#[test]
fn a_vector_removed_before_first_draw_survives_idle_eviction_only_while_pinned() {
    const NAME: &str = "test_assets/cache_complex.svg";
    let mut l = Loader::new(crate::raster_assets::Settings {
        sources: vec![format!("{}/../../priv", env!("CARGO_MANIFEST_DIR"))],
        svg_tree_max_entries: 1,
        svg_tree_max_bytes: 1 << 20,
        ..Default::default()
    })
    .unwrap();
    let wire = |w, h, fit| {
        upload(&[node(
            1,
            9,
            block(&[
                images::path(NAME),
                vec![64, 1],
                px(1, w),
                px(2, h),
                vec![54, fit],
            ]),
            &[],
        )])
    };
    let evict = |l: &mut Loader| {
        assert!(matches!(
            l.load("test_assets/single_axis_wide.svg".into()),
            Source::Picture(_)
        ))
    };
    // Never draw the first declaration. Subsequent iterations leave the
    // newly loaded picture idle for the next size or fit.
    {
        let mut r = Raster::default();
        r.tree.upload(&wire(16., 8., 0)).unwrap();
        settle(&mut r, &mut l);
        r.tree.patch(&patch(1, 0, &[])).unwrap();
    }
    for (w, h) in [(24., 24.), (68., 68.), (200., 200.), (68., 34.)] {
        let draw_at = |r: &mut Raster| {
            r.tree.refresh(w as f32, h as f32, 1.).unwrap();
            r.tree.seal().unwrap()
        };
        let render = |fit| {
            let full = wire(w, h, fit);
            let mut cold = Raster::default();
            cold.tree.upload(&full).unwrap();
            settle(&mut cold, &mut images::loader());
            draw_at(&mut cold).rasterize().unwrap()
        };
        for fit in [0, 1] {
            let expected = render(fit);
            assert!(expected.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
            let full = wire(w, h, fit);
            let pinned = {
                let mut r = Raster::default();
                r.tree.upload(&full).unwrap();
                r.tree.bind_ready_pictures(&l.pictures);
                assert!(!r.tree.needs_images());
                draw_at(&mut r)
            };
            evict(&mut l);
            assert!(pinned.rasterize().unwrap() == expected);
            drop(pinned);
            assert!(l.pictures.named(NAME).is_none());
            let mut r = Raster::default();
            r.tree.upload(&full).unwrap();
            r.tree.bind_ready_pictures(&l.pictures);
            assert!(r.tree.needs_images());
            settle(&mut r, &mut l);
            assert!(draw_at(&mut r).rasterize().unwrap() == expected);
        }
        if w != h {
            assert!(render(0) != render(1));
        }
    }
}

#[test]
fn a_template_requires_an_svg_leaf_and_never_admits_a_background_tile_fit() {
    let attrs = |name: &str, expected: u8, fit: u8| {
        block(&[
            images::path(name),
            vec![64, expected],
            vec![54, fit],
            vec![63, 0, 0, 255, 255],
            px(1, 8.),
            px(2, 8.),
            vec![40, 1],
        ])
    };
    let full = |a| upload(&[node(1, 9, a, &[])]);
    let art = "sample_assets/tile_quad.svg";
    let mut r = Raster::default();
    r.tree.upload(&full(attrs(art, 1, 1))).unwrap();
    settle(&mut r, &mut images::loader());
    let cyan = [0, 255, 255, 255].repeat(64);
    assert_eq!(r.draw(8., 8., 1.).unwrap(), cyan);
    let original = r.tree.encode();
    for (a, reason) in (2..=4)
        .map(|fit| (attrs(art, 1, fit), "invalid image fit for this site"))
        .chain([(
            attrs(images::GRID, 0, 1),
            "template color requires an SVG leaf",
        )])
    {
        let wire = full(a.clone());
        assert_eq!(Tree::default().upload(&wire).unwrap_err(), reason);
        for edit in [wire, set(1, 9, a)] {
            assert_eq!(r.tree.patch(&edit).unwrap_err(), reason);
            assert_eq!(r.tree.encode(), original);
            assert!(r.tree.next_image().is_none());
            assert_eq!(r.draw(8., 8., 1.).unwrap(), cyan);
            assert_eq!(r.hit_at(7.5, 7.5), Some((1, 7.5, 7.5)));
        }
    }
}
