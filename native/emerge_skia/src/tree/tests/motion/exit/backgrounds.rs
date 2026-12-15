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

fn recolor() -> Bytes {
    exit(keyframes(
        &[
            block(&[number(31, 44.), color([255, 0, 255])]),
            block(&[vec![12, 0, 1, 0, 0, 200, 255], number(31, 4.)]),
            block(&[number(31, 0.), color([0, 200, 0])]),
        ],
        200.,
        "linear",
        &[0],
    ))
}

#[test]
fn a_color_exit_replaces_only_key_zero_with_the_installed_background() {
    for headroom in [0, 80] {
        for mode in [0, 65, 66] {
            let start = Instant::now();
            let ms = |n| start + Duration::from_millis(n);
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            let mut fields = vec![px(1, 20.), px(2, 10.), vec![40, 1], fade()];
            if mode != 0 {
                let mut animation = keyframes(
                    &[block(&[color([200, 0, 0])]), block(&[color([0, 200, 0])])],
                    100.,
                    "linear",
                    &[0],
                );
                animation[0] = mode;
                fields.extend([color([255, 255, 255]), animation]);
            }
            p.apply(&strip(block(&fields)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            present_initial(&mut t, start, 80., 10., 1.);
            let shown = draw(&mut t, ms(50));
            let front = shown.rasterize().unwrap();
            let card = shown.hits.target_at(shown.viewport, 6., 2.).unwrap().0;
            if mode != 0 {
                assert_eq!(&front[..4], [100, 100, 0, 255]);
                assert_ne!(draw(&mut t, ms(75)).rasterize().unwrap(), front);
            }
            // A new exit policy wins, but its unseen red base does not.
            p.apply(&set_bar(bar(&[recolor()])), 1.)
                .unwrap()
                .install_at(&mut t, ms(80));
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, ms(90));
            let ghost = draw(&mut t, ms(90));
            t.motion_endpoints().observe(ms(100));
            let mid = draw(&mut t, ms(150));
            let key = draw(&mut t, ms(200));
            let end = draw(&mut t, ms(300));
            assert_eq!(ghost.rasterize().unwrap(), front);
            let expected = if mode == 0 {
                [0, 0, 50, 128]
            } else {
                [50, 50, 100, 255]
            };
            assert_eq!(&mid.rasterize().unwrap()[8..12], &expected);
            assert_eq!(&key.rasterize().unwrap()[16..20], &[0, 0, 200, 255]);
            assert_eq!(&end.rasterize().unwrap()[..4], &[0, 200, 0, 255]);
            for scene in [&ghost, &mid, &key, &end] {
                assert!(!scene.hits.has_target(card));
                assert!(scene.hits.target_at(scene.viewport, 6., 2.).is_none());
            }
            assert!(shown.hits.has_target(card));
            assert_eq!(shown.rasterize().unwrap(), front);
        }
    }
}

#[test]
fn a_color_exit_never_treats_an_installed_gradient_as_absent() {
    let at = Instant::now();
    let ramp = [
        vec![12, 0],
        materials::gradient(&[[255, 0, 0, 255], [0, 0, 255, 255]], 0.)[1..].to_vec(),
    ]
    .concat();
    let doc = strip(card(ramp.clone(), false));
    let mut p = Publisher::new(80);
    let mut t = Tree::for_session(80);
    let mut d = Tree::default();
    d.upload(&doc).unwrap();
    p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let front = shown.rasterize().unwrap();
    let solid = block(&[color([20, 30, 40])]);
    for field in [
        ramp.clone(),
        state(46, std::slice::from_ref(&ramp)),
        state(59, std::slice::from_ref(&ramp)),
        keyframes(&[solid, block(&[ramp])], 100., "linear", &[0]),
    ] {
        let bad = set_bar(block(&[px(1, 20.), px(2, 10.), recolor(), field]));
        let err = d.patch(&bad).unwrap_err();
        assert!(err.contains("cannot start from a gradient"), "{err}");
        assert_eq!(p.apply(&bad, 1.).err().unwrap(), err);
        assert_eq!(d.encode(), doc);
    }
    let good = set_bar(bar(&[recolor()]));
    d.patch(&good).unwrap();
    p.apply(&good, 1.).unwrap().install_at(&mut t, at);
    let remove = patch(2, 0, &[]);
    // The policy has changed but the old gradient is still on screen.
    let err = p
        .apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .err()
        .unwrap();
    assert!(err.contains("cannot start from a gradient"), "{err}");
    let red = draw(&mut t, at);
    p.apply_with_frame(&remove, 1., None, red.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    let ghost = draw(&mut t, at);
    assert_eq!(&ghost.rasterize().unwrap()[..4], &[255, 0, 0, 255]);
    t.motion_endpoints().observe(at);
    let mid = draw(&mut t, at + Duration::from_millis(50));
    assert_eq!(&mid.rasterize().unwrap()[8..12], &[128, 0, 100, 255]);
    assert_eq!(shown.rasterize().unwrap(), front);
}

#[test]
fn a_frozen_file_blends_premultiplied_pixels_including_holes_and_uncovered_margins() {
    let mut l = loader();
    let start = Instant::now();
    let ms = |n| start + Duration::from_millis(n);
    for headroom in [0, 80] {
        for (name, fit) in [
            (GRID, 0),
            (WIDE, 1),
            (GRID, 2),
            ("test_assets/single_axis_wide.svg", 0),
            ("sample_assets/tile_quad.svg", 3),
        ] {
            let mut file = art(name);
            *file.last_mut().unwrap() = fit;
            let destination = vec![12, 0, 1, 200, 100, 40, 128];
            let policy = exit(keyframes(
                &[
                    block(&[color([0, 255, 0])]),
                    block(std::slice::from_ref(&destination)),
                ],
                100.,
                "linear",
                &[0],
            ));
            let field = |bg, extra| strip(block(&[px(1, 20.), px(2, 10.), vec![40, 1], bg, extra]));
            let wire = field(file, policy);
            let mut d = Tree::default();
            d.upload(&wire).unwrap();
            load(&mut d, &mut l);
            let first = draw(&mut d, start).rasterize().unwrap();
            let mut d = Tree::default();
            d.upload(&field(destination, fade())).unwrap();
            let last = draw(&mut d, start).rasterize().unwrap();
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, start);
            load(&mut t, &mut l);
            let shown = draw(&mut t, start);
            let id = shown.hits.target_at(shown.viewport, 6., 2.).unwrap().0;
            t.refresh_images();
            let stale = t.next_image().unwrap().0;
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, ms(10));
            assert!(!t.complete_image(&stale, Source::Failed));
            let ghost = draw(&mut t, ms(10));
            t.motion_endpoints().observe(ms(20));
            let half = draw(&mut t, ms(70));
            let later = draw(&mut t, ms(95));
            let terminal = draw(&mut t, ms(120));
            assert_eq!(shown.rasterize().unwrap(), first);
            assert_eq!(ghost.rasterize().unwrap(), first);
            assert_eq!(terminal.rasterize().unwrap(), last);
            for (scene, weight) in [(&half, 0.5), (&later, 0.75)] {
                assert!(!scene.hits.has_target(id));
                let pixels = scene.rasterize().unwrap();
                for (i, (&a, &b)) in first.iter().zip(&last).enumerate() {
                    let expected = f64::from(a) * (1. - weight) + f64::from(b) * weight;
                    let actual = pixels[i];
                    assert!(
                        (f64::from(actual) - expected).abs() <= 1.5,
                        "{name} fit {fit} byte {i}: {actual} vs {expected}"
                    );
                }
            }
            assert!(shown.hits.has_target(id));
            assert!(!t.needs_images());
        }
    }
}

fn to_file(name: &str) -> Bytes {
    let policy = exit(keyframes(
        &[
            block(&[color([0, 255, 0])]),
            block(&[art(name)]),
            block(&[color([0, 0, 255])]),
        ],
        200.,
        "linear",
        &[0],
    ));
    bar(&[policy])
}

#[test]
fn the_installed_destination_is_hidden_until_the_cut_and_frozen_across_both_segments() {
    let mut l = loader();
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for headroom in [0, 80] {
        let wire = strip(to_file(GRID));
        let mut d = Tree::default();
        d.upload(&wire).unwrap();
        assert_eq!(d.encode(), wire);
        assert!(!d.needs_images());
        let red = draw(&mut d, at).rasterize().unwrap();
        let mut picture = Tree::default();
        picture.upload(&strip(card(art(GRID), false))).unwrap();
        load(&mut picture, &mut l);
        let image = draw(&mut picture, at).rasterize().unwrap();
        let mut t = Tree::for_session(headroom);
        let mut p = Publisher::new(headroom);
        p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
        assert_eq!(draw(&mut t, at).rasterize().unwrap(), red);
        load(&mut t, &mut l);
        let shown = draw(&mut t, ms(10));
        assert_eq!(shown.rasterize().unwrap(), red);
        t.refresh_images();
        let stale = t.next_image().unwrap().0;
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(20));
        assert!(!t.complete_image(&stale, Source::Failed));
        assert_eq!(draw(&mut t, ms(20)).rasterize().unwrap(), red);
        t.motion_endpoints().observe(ms(30));
        let entering = draw(&mut t, ms(80));
        let file = draw(&mut t, ms(130));
        let leaving = draw(&mut t, ms(180));
        let end = draw(&mut t, ms(230));
        let blue = end.rasterize().unwrap();
        assert_eq!(&blue[..4], &[0, 0, 255, 255]);
        assert_eq!(file.rasterize().unwrap(), image);
        for (mid, base) in [(&entering, &red), (&leaving, &blue)] {
            let pixels = mid.rasterize().unwrap();
            for ((&a, &b), x) in image.iter().zip(base).zip(pixels) {
                assert!((i16::from(a) + i16::from(b) - 2 * i16::from(x)).abs() <= 3);
            }
            assert!(mid.hits.target_at(mid.viewport, 6., 2.).is_none());
        }
        assert_eq!(shown.rasterize().unwrap(), red);
        assert!(!t.needs_images());
    }
}

#[test]
fn a_changed_exit_destination_cannot_replay_an_old_file_or_a_stale_ticket() {
    let mut l = loader();
    let at = Instant::now();
    let mut t = Tree::for_session(0);
    let mut p = Publisher::new(0);
    let wire = strip(to_file(GRID));
    p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
    load(&mut t, &mut l);
    let shown = draw(&mut t, at);
    let mut d = Tree::default();
    d.upload(&wire).unwrap();
    let policy = |source| {
        exit(keyframes(
            &[block(&[color([0; 3])]), block(&[art(source)])],
            100.,
            "linear",
            &[0],
        ))
    };
    for conflict in [
        block(&[art(WIDE), policy(GRID)]),
        bar(&[state(46, &[art(WIDE)]), policy(GRID)]),
        bar(&[exit(keyframes(
            &[
                block(&[color([0; 3])]),
                block(&[art(GRID)]),
                block(&[art(WIDE)]),
            ],
            100.,
            "linear",
            &[0],
        ))]),
    ] {
        let bad = set_bar(conflict);
        let err = d.patch(&bad).unwrap_err();
        assert!(err.contains("source and fit"), "{err}");
        assert_eq!(p.apply(&bad, 1.).err().unwrap(), err);
        assert_eq!(d.encode(), wire);
    }
    let target = crate::tree::images::Site::Background(t.elements.ids[&2]);
    t.refresh_images();
    let stale = t.next_image().unwrap().0;
    p.apply(&set_bar(to_file(WIDE)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    assert!(matches!(
        t.elements.images.source_at(target),
        Source::Pending
    ));
    assert!(!t.complete_image(&stale, Source::Failed));
    let remove = patch(2, 0, &[]);
    let err = p
        .apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
        .err()
        .unwrap();
    assert!(err.contains("not in the installed frame"), "{err}");
    load(&mut t, &mut l);
    let updated = draw(&mut t, at);
    assert_eq!(updated.rasterize().unwrap(), shown.rasterize().unwrap());
    p.apply_with_frame(&remove, 1., None, updated.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    let ghost = draw(&mut t, at);
    t.motion_endpoints().observe(at);
    let file = draw(&mut t, at + Duration::from_millis(100));
    let mut ordinary = Tree::default();
    ordinary.upload(&strip(card(art(WIDE), false))).unwrap();
    load(&mut ordinary, &mut l);
    assert_eq!(
        file.rasterize().unwrap(),
        draw(&mut ordinary, at).rasterize().unwrap()
    );
    assert_eq!(ghost.rasterize().unwrap(), shown.rasterize().unwrap());
}

#[test]
fn long_color_exits_require_common_nonterminal_stride_before_publication() {
    let row = block(&[color([0, 0, 200])]);
    let long = block(&[vec![12, 0, 1, 0, 200, 0, 255]]);
    let wire = |variant| {
        let mut rows = vec![row.clone(); 33];
        rows[variant] = long.clone();
        strip(bar(&[exit(keyframes(&rows, 320., "linear", &[0]))]))
    };
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let mut d = Tree::default();
    let invalid = wire(1);
    assert!(d.upload(&invalid).unwrap_err().contains("stride"));
    assert!(p.apply(&invalid, 1.).err().unwrap().contains("stride"));
    let at = Instant::now();
    let valid = wire(32);
    d.upload(&valid).unwrap();
    p.apply(&valid, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    let ghost = draw(&mut t, at);
    t.motion_endpoints().observe(at);
    let mid = draw(&mut t, at + Duration::from_millis(315));
    assert_eq!(&mid.rasterize().unwrap()[..4], &[0, 100, 100, 255]);
    assert_eq!(ghost.rasterize().unwrap(), shown.rasterize().unwrap());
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
