use super::*;
use crate::raster_assets::{Input, Request, Source};
use crate::tree::tests::images::{GRID, WIDE, load, loader, path};

fn art(name: &str) -> Bytes {
    [vec![12, 2], path(name)[1..].to_vec(), vec![0]].concat()
}

fn card(background: Bytes, enter: bool) -> Bytes {
    let mut fields = vec![px(1, 20.), px(2, 10.), vec![40, 1], background, fade()];
    if enter {
        let mut ink = keyframes(
            &[block(&[color([200, 0, 0])]), block(&[color([0, 200, 0])])],
            100.,
            "linear",
            &[0],
        );
        ink[0] = 66;
        fields.push(ink);
    }
    block(&fields)
}

fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(80., 10., 1.).unwrap();
    t.seal().unwrap()
}

#[test]
fn a_hidden_open_tracks_replacement_and_refresh_until_the_entrance_releases() {
    let start = Instant::now();
    let ms = |n| start + Duration::from_millis(n);
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    p.apply(&strip(card(art(WIDE), true)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let first = draw(&mut t, start);
    t.motion_endpoints().observe(start);
    let (old, _) = t.next_image().unwrap();
    p.apply(&set_bar(card(art(GRID), false)), 1.)
        .unwrap()
        .install_at(&mut t, ms(10));
    assert!(!t.complete_image(&old, Source::Failed));
    let (replaced, request) = t.next_image().unwrap();
    assert!(matches!(request, Request::Open(Input::Logical(name), false) if name == GRID));
    t.refresh_images();
    assert!(!t.complete_image(&replaced, Source::Failed));
    let mut l = loader();
    load(&mut t, &mut l);
    let half = draw(&mut t, ms(50));
    assert_eq!(&half.rasterize().unwrap()[..4], &[100, 100, 0, 255]);
    let mut plain = Tree::default();
    plain.upload(&strip(card(art(GRID), false))).unwrap();
    load(&mut plain, &mut l);
    let expected = draw(&mut plain, start).rasterize().unwrap();
    assert!(draw(&mut t, ms(100)).rasterize().unwrap() == expected);
    assert!(t.next_image().is_none());
    assert_eq!(&first.rasterize().unwrap()[..4], &[200, 0, 0, 255]);
}

#[test]
fn an_image_exit_freezes_both_paints_without_live_tickets() {
    let at = Instant::now();
    let mut l = loader();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let attrs = block(&[
        px(1, 20.),
        px(2, 10.),
        art(WIDE),
        path(GRID),
        vec![40, 1],
        fade(),
    ]);
    let doc = upload(&[
        node(1, 1, block(&[px(1, 80.), px(2, 10.)]), &[2]),
        node(2, 9, attrs, &[]),
    ]);
    p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
    load(&mut t, &mut l);
    load(&mut t, &mut l);
    let shown = draw(&mut t, at);
    let pixels = shown.rasterize().unwrap();
    t.refresh_images();
    let (stale, _) = t.next_image().unwrap();
    let cut = at + Duration::from_millis(10);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, cut);
    assert!(!t.complete_image(&stale, Source::Failed));
    t.refresh_images();
    assert!(t.next_image().is_none());
    let ghost = draw(&mut t, cut);
    assert!(ghost.rasterize().unwrap() == pixels);
    assert!(ghost.hits.target_at(ghost.viewport, 1., 1.).is_none());
    assert!(shown.rasterize().unwrap() == pixels);
}

#[test]
fn a_cut_preserves_only_the_installed_background_and_cancels_the_live_open() {
    const SVG: &str = "test_assets/single_axis_wide.svg";
    let start = Instant::now();
    let ms = |n| start + Duration::from_millis(n);
    let mut l = loader();
    let mut warm = Tree::default();
    warm.upload(&strip(card(art(SVG), false))).unwrap();
    load(&mut warm, &mut l);
    let picture = draw(&mut warm, start).rasterize().unwrap();
    for released in [false, true] {
        for queued in [false, true] {
            let mut t = Tree::for_session(0);
            let mut p = Publisher::new(0);
            p.apply(&strip(card(art(SVG), true)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            assert!(t.bind_ready_pictures(&l.pictures));
            assert!(!t.needs_images());
            present_initial(&mut t, start, 80., 10., 1.);
            let shown = draw(&mut t, ms(if released { 100 } else { 50 }));
            let pixels = shown.rasterize().unwrap();
            assert_eq!(pixels == picture, released);
            let k = t.elements.ids[&2];
            t.refresh_images();
            assert!(t.needs_images());
            let stale = (!queued).then(|| t.next_image().unwrap().0);
            // Even a newer, uninstalled release must not replace the displayed ink.
            drop(draw(&mut t, ms(110)));
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, ms(120));
            if let Some(ticket) = stale {
                assert!(!t.complete_image(&ticket, Source::Failed));
            }
            t.refresh_images();
            assert!(t.next_image().is_none());
            assert_eq!(
                t.elements
                    .images
                    .bound(crate::tree::images::Site::Background(k)),
                released
            );
            let ghost = draw(&mut t, ms(120));
            assert!(ghost.rasterize().unwrap() == pixels);
            assert!(ghost.hits.target_at(ghost.viewport, 1., 1.).is_none());
            t.motion_endpoints().observe(ms(120));
            assert_eq!(draw(&mut t, ms(210)).rasterize().unwrap()[3], 128);
            assert!(shown.rasterize().unwrap() == pixels);
        }
    }
}
