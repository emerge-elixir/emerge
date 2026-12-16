use super::*;
use crate::tree::images::Site;

fn file(name: &str, fit: u8) -> Bytes {
    [vec![12, 2], path(name)[1..].to_vec(), vec![fit]].concat()
}

#[test]
fn replacing_a_backdrop_preserves_a_pending_foreground_and_its_intrinsic_size() {
    let mut r = Raster::default();
    let mut l = loader();
    let attrs = |bg| block(&[file(bg, 1), path(GRID), vec![1, 0], vec![40, 1]]);
    r.tree
        .upload(&upload(&[
            node(1, 3, block(&[px(1, 80.)]), &[2, 3]),
            node(2, 9, attrs(WIDE), &[]),
            node(3, 4, block(&[px(2, 10.)]), &[]),
        ]))
        .unwrap();
    let (fg, request) = r.tree.next_image().unwrap();
    r.tree.patch(&set(2, 9, attrs(BLUE))).unwrap();
    assert!(l.fulfill(request, |s| r.tree.complete_image(&fg, s)));
    let fg_only = draw(&mut r).to_vec();
    assert_eq!(bounds(&r, 3).y, 48.);
    let (stale, _) = r.tree.next_image().unwrap();
    r.tree.patch(&set(2, 9, attrs(WIDE))).unwrap();
    assert!(!r.tree.complete_image(&stale, Source::Failed));
    load(&mut r.tree, &mut l);
    assert!(r.tree.next_image().is_none());
    assert!(draw(&mut r) != fg_only);
    assert_eq!(bounds(&r, 3).y, 48.);
    assert!(!ran(&r, Measure, 2) && !ran(&r, Reflow, 2));
    assert_eq!(r.hit_at(2., 43.), Some((2, 2., 43.)));
}

#[test]
fn two_sites_in_a_recording_rebind_and_pin_independently() {
    for headroom in [0, 80] {
        let mut p = Publisher::new(headroom);
        let mut live = Tree::for_session(0);
        let mut detached = Tree::with_headroom(headroom);
        let mut fast = image_loader(true, 4);
        let mut slow = image_loader(true, 4);
        let attrs = |front, bg, mode| {
            block(&[
                px(1, 50.),
                px(2, 30.),
                [vec![3, 0], 4f64.to_be_bytes().to_vec()].concat(),
                path(front),
                file(bg, mode),
                vec![40, 1],
            ])
        };
        let wire = upload(&[
            node(1, 3, block(&[px(1, 50.), px(2, 24.), vec![7, 1]]), &[2]),
            node(2, 9, attrs(GRID, WIDE, 1), &[]),
        ]);
        let edits = [
            (wire, 2),
            (set(2, 9, attrs(GRID, BLUE, 1)), 1),
            // Repeat only on X: even a uniform bitmap leaves empty rows.
            (set(2, 9, attrs(GRID, BLUE, 3)), 0),
            (set(2, 9, attrs(WIDE, BLUE, 3)), 1),
            (set(2, 9, attrs(GRID, WIDE, 1)), 2),
        ];
        let pins = edits
            .into_iter()
            .map(|(edit, opens)| {
                p.apply(&edit, 1.).unwrap().install(&mut live);
                detached.patch(&edit).unwrap();
                for (tree, loader) in [(&mut live, &mut fast), (&mut detached, &mut slow)] {
                    for _ in 0..opens {
                        load(tree, loader);
                    }
                    assert!(!tree.needs_images());
                    tree.refresh(50., 24., 1.).unwrap();
                    while tree.waiting_for_pixels() {
                        load(tree, loader);
                    }
                    tree.refresh(50., 24., 1.).unwrap();
                }
                let expected = detached.seal().unwrap().rasterize().unwrap();
                let frame = live.seal().unwrap();
                assert!(frame.rasterize().unwrap() == expected);
                (frame, expected)
            })
            .collect::<Vec<_>>();
        assert!(pins[0].1 == pins[4].1);
        for (i, pair) in pins.windows(2).enumerate() {
            assert!(pair[0].1 != pair[1].1, "edit {} must repaint", i + 1);
        }
        for (frame, pixels) in pins {
            assert!(frame.rasterize().unwrap() == pixels);
        }
    }
}

#[test]
fn fitted_bitmap_tiles_keep_the_intrinsic_period_at_reduced_paint_scale() {
    // GRID has 10 x 6 source pixels. At half scale a cold fit decodes 5 x 3
    // pixels and each tile must still occupy exactly 5 x 3 device pixels.
    let decode = |tree: &mut Tree, l: &mut Loader, w: f32, h: f32| {
        load(tree, l);
        tree.refresh(w, h, 1.).unwrap();
        fit(tree, l, (5, 3));
        tree.refresh(w, h, 1.).unwrap();
        tree.seal().unwrap()
    };
    let mut tile = Tree::default();
    tile.upload(&upload(&[node(
        1,
        9,
        block(&[path(GRID), px(1, 5.), px(2, 3.)]),
        &[],
    )]))
    .unwrap();
    let bytes = decode(&mut tile, &mut image_loader(true, 0), 5., 3.)
        .rasterize()
        .unwrap();
    for mode in [2, 3, 4] {
        let attrs = |zoom| {
            block(&[
                px(1, 40.),
                px(2, 24.),
                number(34, zoom),
                file(GRID, mode),
                vec![40, 1],
            ])
        };
        let wire = upload(&[
            node(2, 3, block(&[px(1, 40.), px(2, 24.), vec![7, 1]]), &[1]),
            node(1, 4, attrs(0.5), &[]),
        ]);
        let mut eager = Tree::default();
        eager.upload(&wire).unwrap();
        load(&mut eager, &mut loader());
        eager.refresh(40., 24., 1.).unwrap();
        let full = eager.seal().unwrap().rasterize().unwrap();
        for headroom in [0, 80] {
            let mut live = Tree::for_session(headroom);
            let mut detached = Tree::with_headroom(headroom);
            let mut p = Publisher::new(headroom);
            p.apply(&wire, 1.).unwrap().install(&mut live);
            detached.upload(&wire).unwrap();
            for (installed, tree) in [(true, &mut live), (false, &mut detached)] {
                let mut loader = image_loader(true, 0);
                let scene = decode(tree, &mut loader, 40., 24.);
                let image = scene.rasterize().unwrap();
                for y in 0..12 {
                    for x in 0..20 {
                        let offset = 4 * ((y + 6) * 40 + x + 10);
                        let texel = 4 * ((y % 3) * 5 + x % 5);
                        let expected = if mode == 3 && y >= 3 || mode == 4 && x >= 5 {
                            &[0; 4][..]
                        } else {
                            &bytes[texel..texel + 4]
                        };
                        assert_eq!(
                            &image[offset..offset + 4],
                            expected,
                            "mode {mode} at {x},{y}"
                        );
                    }
                }
                assert_eq!(scene.hits.target_at(scene.viewport, 12., 8.).unwrap().1, 1);
                assert!(scene.hits.target_at(scene.viewport, 9., 8.).is_none());
                if !installed {
                    continue; // detached export needs only one reader
                }
                // A larger shared decode changes the filter input, not the
                // period or the already sealed reader's pixels.
                let mut patch_zoom = |t: &mut Tree, zoom| {
                    p.apply(&set(1, 4, attrs(zoom)), 1.).unwrap().install(t);
                    t.refresh(40., 24., 1.).unwrap();
                };
                patch_zoom(tree, 1.);
                fit(tree, &mut loader, (10, 6));
                tree.refresh(40., 24., 1.).unwrap();
                let large = tree.seal().unwrap();
                patch_zoom(tree, 0.5);
                assert!(!tree.waiting_for_pixels());
                assert!(tree.seal().unwrap().rasterize().unwrap() == full);
                assert!(scene.rasterize().unwrap() == image);
                drop(large);
            }
        }
    }
}

#[test]
fn same_file_shares_a_decode_but_a_different_file_does_not_share_failure() {
    let mut t = Tree::with_headroom(0);
    let mut l = image_loader(true, 2);
    let attrs = |fg| block(&[px(1, 20.), px(2, 20.), file(WIDE, 1), path(fg)]);
    t.upload(&upload(&[node(1, 9, attrs(WIDE), &[])])).unwrap();
    load(&mut t, &mut l);
    load(&mut t, &mut l);
    t.refresh(20., 20., 1.).unwrap();
    fit(&mut t, &mut l, (40, 20));
    let pinned = t.seal().unwrap();
    let first = pinned.rasterize().unwrap();
    t.patch(&set(1, 9, attrs(GRID))).unwrap();
    load(&mut t, &mut l);
    t.refresh(20., 20., 1.).unwrap();
    let (job, req) = t.next_image().unwrap();
    assert!(matches!(req, Request::Fit(_, size) if size == (10, 6).into()));
    assert!(t.complete_image(&job, Source::Failed));
    let k = t.elements.ids[&1];
    assert!(matches!(t.elements.images.source(k), Source::Failed));
    assert!(matches!(
        t.elements.images.source_at(Site::Background(k)),
        Source::Sized(_)
    ));
    assert!(pinned.rasterize().unwrap() == first);
}
