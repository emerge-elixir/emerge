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
