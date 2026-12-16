use super::*;

pub(super) fn gradient(colors: &[[u8; 4]], angle: f64) -> Bytes {
    [
        vec![12, 0],
        materials::gradient(colors, angle)[1..].to_vec(),
    ]
    .concat()
}
fn panel(background: Bytes, policy: Bytes) -> Bytes {
    block(&[px(1, 20.), px(2, 10.), vec![40, 1], background, policy])
}
fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(80., 10., 1.).unwrap();
    t.seal().unwrap()
}
fn ordinary(background: Bytes) -> Bytes {
    let mut t = Tree::default();
    t.upload(&strip(panel(background, fade()))).unwrap();
    draw(&mut t, Instant::now()).rasterize().unwrap()
}
fn check_blend(scene: &paint::Scene, a: &[u8], b: &[u8], weight: u16) {
    for ((x, y), value) in a.iter().zip(b).zip(scene.rasterize().unwrap()) {
        let expected = ((4 - weight) * u16::from(*x) + weight * u16::from(*y) + 2) / 4;
        assert!(
            expected.abs_diff(u16::from(value)) <= 1,
            "{x} -> {y} at {weight}/4: {value}"
        );
    }
}

fn ramp_table(keys: &[Bytes], ms: f64) -> Bytes {
    keyframes(
        &keys
            .iter()
            .map(|k| block(std::slice::from_ref(k)))
            .collect::<Vec<_>>(),
        ms,
        "linear",
        &[0],
    )
}

fn border(mut ink: Bytes) -> Bytes {
    assert_eq!(&ink[..2], &[12, 0]);
    ink.remove(0);
    ink[0] = 15;
    ink
}
fn outlined(fields: &[Bytes]) -> Bytes {
    let width = [vec![14, 0], 2f64.to_be_bytes().to_vec()].concat();
    block(&[&[px(1, 20.), px(2, 10.), width, vec![40, 1]][..], fields].concat())
}
fn outline_reference(fields: &[Bytes]) -> Bytes {
    let mut t = Tree::default();
    t.upload(&strip(outlined(fields))).unwrap();
    draw(&mut t, Instant::now()).rasterize().unwrap()
}

#[test]
fn background_and_border_use_distinct_swatches_even_with_identical_budgets() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let a = gradient(&[[200, 0, 0, 255], [0, 200, 0, 255]], 0.);
    let b = gradient(&[[0, 0, 200, 255], [200, 0, 0, 255]], 90.);
    let c = gradient(&[[0, 0, 255, 255], [0, 255, 0, 255], [200, 0, 0, 255]], 0.);
    let before = [a.clone(), border(b.clone())];
    let after = [b.clone(), border(a.clone())];
    let mid = gradient(&[[100, 0, 100, 255], [100, 100, 0, 255]], 45.);
    let first = outline_reference(&before);
    let half = outline_reference(&[mid.clone(), border(mid)]);
    let second = outline_reference(&after);
    let last = outline_reference(&[c.clone(), border(c.clone())]);
    for headroom in [0, 80] {
        let mut p = Publisher::new(headroom);
        let mut t = Tree::for_session(headroom);
        let policy = exit(keyframes(
            &[
                block(&[border(color([255; 3])), color([0; 3])]),
                block(&after),
                block(&[border(c.clone()), c.clone()]),
            ],
            200.,
            "linear",
            &[0],
        ));
        let doc = strip(outlined(&[a.clone(), border(b.clone()), policy]));
        p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
        let shown = draw(&mut t, at);
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, at);
        assert_eq!(draw(&mut t, at).rasterize().unwrap(), first);
        t.motion_endpoints().observe(at);
        let matching = draw(&mut t, ms(50));
        let key = draw(&mut t, ms(100));
        let different = draw(&mut t, ms(150));
        let end = draw(&mut t, ms(200));
        assert_eq!(end.rasterize().unwrap(), last);
        check_blend(&different, &second, &last, 2);
        assert_eq!(key.rasterize().unwrap(), second);
        assert_eq!(matching.rasterize().unwrap(), half);
        assert_eq!(shown.rasterize().unwrap(), first);
        assert!(matching.hits.target_at(matching.viewport, 1., 1.).is_none());
    }
}

#[test]
fn a_border_color_exit_uses_the_installed_regular_sample_or_clear_without_inventing_width() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let red = border(color([200, 0, 0]));
    let green = border(color([0, 200, 0]));
    let blue = border(color([0, 0, 200]));
    for headroom in [0, 80] {
        for (width, animated) in [(true, true), (true, false), (false, false)] {
            let mut p = Publisher::new(headroom);
            let mut t = Tree::for_session(headroom);
            let initial = if animated {
                outlined(&[ramp_table(&[red.clone(), green.clone()], 100.), fade()])
            } else if width {
                outlined(&[fade()])
            } else {
                panel(color([255; 3]), fade())
            };
            p.apply(&strip(initial), 1.).unwrap().install_at(&mut t, at);
            present_initial(&mut t, at, 80., 10., 1.);
            let shown = draw(&mut t, ms(50));
            let front = shown.rasterize().unwrap();
            if animated {
                assert_eq!(&front[..4], &[100, 100, 0, 255]);
            }
            drop(draw(&mut t, ms(75)));
            // New width and border color have not been displayed.
            let policy = exit(ramp_table(&[green.clone(), blue.clone()], 100.));
            p.apply(&set_bar(outlined(&[red.clone(), policy])), 1.)
                .unwrap()
                .install_at(&mut t, ms(80));
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, ms(90));
            let start = draw(&mut t, ms(90));
            t.motion_endpoints().observe(ms(100));
            let mid = draw(&mut t, ms(150));
            let end = draw(&mut t, ms(200));
            assert_eq!(start.rasterize().unwrap(), front);
            let pixels = mid.rasterize().unwrap();
            if width {
                let expected = if animated {
                    [50, 50, 100, 255]
                } else {
                    [0, 0, 50, 128]
                };
                assert_eq!(&pixels[..4], &expected);
                assert_eq!(
                    end.rasterize().unwrap(),
                    outline_reference(std::slice::from_ref(&blue))
                );
            } else {
                assert_eq!(pixels, front);
                assert_eq!(end.rasterize().unwrap(), front);
            }
            assert_eq!(shown.rasterize().unwrap(), front);
        }
    }
}

#[test]
fn a_cut_entrance_keeps_the_pattern_and_edge_widths_under_the_new_border_ink() {
    use crate::tree::tests::boundaries::corners;
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for style in 0..=2 {
        let card = |ink, policy| {
            strip(block(&[
                px(1, 20.),
                px(2, 10.),
                corners(14, [1., 2., 3., 4.]),
                corners(13, [4., 1., 0., 3.]),
                vec![51, style],
                color([255; 3]),
                ink,
                policy,
            ]))
        };
        let reference = |ink| {
            let mut plain = Tree::default();
            plain.upload(&card(border(ink), fade())).unwrap();
            draw(&mut plain, at).rasterize().unwrap()
        };
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        let mut enter = ramp_table(
            &[border(color([200, 0, 0])), border(color([0, 200, 0]))],
            100.,
        );
        enter[0] = 66;
        let blue = gradient(&[[0, 0, 200, 255], [0, 0, 100, 55]], 90.);
        let exit = exit(ramp_table(
            &[border(color([0; 3])), border(blue.clone())],
            100.,
        ));
        p.apply(&card(enter, exit), 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, 80., 10., 1.);
        let shown = draw(&mut t, ms(50));
        let front = reference(color([100, 100, 0]));
        assert_eq!(shown.rasterize().unwrap(), front);
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(50));
        assert_eq!(draw(&mut t, ms(50)).rasterize().unwrap(), front);
        t.motion_endpoints().observe(ms(50));
        let halfway = gradient(&[[50, 50, 100, 255], [50, 50, 50, 155]], 90.);
        assert_eq!(
            draw(&mut t, ms(100)).rasterize().unwrap(),
            reference(halfway)
        );
        assert_eq!(draw(&mut t, ms(150)).rasterize().unwrap(), reference(blue));
    }
}

#[test]
fn the_installed_override_not_a_later_revealed_ramp_supplies_exit_ink() {
    use interaction::styles::{Inbox, Selection};
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let a = gradient(&[[0, 0, 0, 255], [0, 0, 80, 255]], 0.);
    let b = gradient(&[[160, 0, 0, 255], [0, 160, 80, 255]], 90.);
    let overlay = color([0, 200, 0]);
    let tree = strip(bar(&[
        ramp_table(&[a.clone(), b], 100.),
        state(46, std::slice::from_ref(&overlay)),
        exit(ramp_table(&[a, color([200, 0, 0])], 100.)),
    ]));
    for headroom in [0, 80] {
        let mut p = Publisher::new(headroom);
        let mut t = Tree::for_session(headroom);
        p.apply(&tree, 1.).unwrap().install_at(&mut t, at);
        present_initial(&mut t, at, 80., 10., 1.);
        let first = draw(&mut t, at);
        let key = first.hits.target_at(first.viewport, 5., 5.).unwrap().0;
        let inbox = Inbox::default();
        let mut selected = Selection::default();
        selected.over.push(key);
        inbox.post(&selected);
        assert!(inbox.collect(&mut t, false));
        let shown = draw(&mut t, ms(25));
        assert!(shown.rasterize().unwrap() == ordinary(overlay.clone()));
        assert!(!t.sample_motion(ms(75)));
        inbox.post(&Selection::default());
        assert!(inbox.collect(&mut t, false));
        let discarded = draw(&mut t, ms(75));
        assert!(
            discarded.rasterize().unwrap()
                == ordinary(gradient(&[[120, 0, 0, 255], [0, 120, 80, 255]], 67.5))
        );
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(80));
        let ghost = draw(&mut t, ms(80));
        assert!(ghost.rasterize().unwrap() == ordinary(overlay.clone()));
        t.motion_endpoints().observe(ms(80));
        let half = draw(&mut t, ms(130));
        assert!(half.rasterize().unwrap() == ordinary(color([100, 100, 0])));
        assert!(shown.rasterize().unwrap() == ordinary(overlay.clone()));
    }
}

#[test]
fn an_interrupted_regular_ramp_uses_the_installed_swatches_and_latest_destinations() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let a = gradient(&[[200, 0, 0, 255], [0, 200, 0, 255]], 0.);
    let b = gradient(&[[0, 0, 200, 255], [0, 0, 0, 55]], 90.);
    let c = gradient(&[[0, 0, 255, 255], [0, 255, 0, 155], [200, 0, 0, 200]], 0.);
    let mid = gradient(&[[100, 0, 100, 255], [0, 100, 0, 155]], 45.);
    let first = ordinary(mid);
    let second = ordinary(c.clone());
    let last = ordinary(b.clone());
    for headroom in [0, 80] {
        let mut p = Publisher::new(headroom);
        let mut t = Tree::for_session(headroom);
        let regular = ramp_table(&[a.clone(), b.clone()], 100.);
        let old_policy = exit(ramp_table(&[a.clone(), b.clone()], 400.));
        p.apply(&strip(panel(regular, old_policy)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        present_initial(&mut t, at, 80., 10., 1.);
        let shown = draw(&mut t, ms(50));
        assert_eq!(shown.rasterize().unwrap(), first);
        assert_ne!(draw(&mut t, ms(75)).rasterize().unwrap(), first);
        let policy = exit(ramp_table(&[a.clone(), c.clone(), b.clone()], 200.));
        p.apply(&set_bar(bar(&[policy])), 1.)
            .unwrap()
            .install_at(&mut t, ms(80));
        p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
            .unwrap()
            .install_at(&mut t, ms(90));
        let ghost = draw(&mut t, ms(90));
        t.motion_endpoints().observe(ms(100));
        let half = draw(&mut t, ms(150));
        let next = draw(&mut t, ms(200));
        check_blend(&draw(&mut t, ms(250)), &second, &last, 2);
        assert_eq!(draw(&mut t, ms(300)).rasterize().unwrap(), last);
        assert_eq!(next.rasterize().unwrap(), second);
        check_blend(&half, &first, &second, 2);
        assert_eq!(ghost.rasterize().unwrap(), first);
        assert_eq!(shown.rasterize().unwrap(), first);
    }
}

#[test]
fn one_frozen_image_crossfades_with_both_gradients_and_survives_refresh() {
    use crate::tree::tests::images::{GRID, load, loader, path};
    let mut l = loader();
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let a = gradient(&[[200, 0, 0, 255], [0, 200, 0, 155]], 0.);
    let b = gradient(&[[255, 0, 0, 0], [0, 0, 200, 155], [0, 50, 200, 255]], 90.);
    let front = ordinary(a.clone());
    let back = ordinary(b.clone());
    for headroom in [0, 80] {
        for (name, fit) in [
            (GRID, 0),
            (GRID, 2),
            ("test_assets/single_axis_wide.svg", 0),
        ] {
            let file = [vec![12, 2], path(name)[1..].to_vec(), vec![fit]].concat();
            let mut plain = Tree::default();
            plain.upload(&strip(panel(file.clone(), fade()))).unwrap();
            load(&mut plain, &mut l);
            let image = draw(&mut plain, at).rasterize().unwrap();
            let policy = exit(ramp_table(
                &[color([0, 255, 0]), file.clone(), file, b.clone()],
                300.,
            ));
            let wire = strip(panel(a.clone(), policy));
            let mut d = Tree::default();
            d.upload(&wire).unwrap();
            assert!(!d.needs_images());
            assert_eq!(draw(&mut d, at).rasterize().unwrap(), front);
            let mut t = Tree::for_session(headroom);
            let mut p = Publisher::new(headroom);
            p.apply(&wire, 1.).unwrap().install_at(&mut t, at);
            assert_eq!(draw(&mut t, at).rasterize().unwrap(), front);
            load(&mut t, &mut l);
            let shown = draw(&mut t, ms(10));
            t.refresh_images();
            let stale = t.next_image().unwrap().0;
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, ms(20));
            assert!(!t.complete_image(&stale, crate::raster_assets::Source::Failed));
            assert_eq!(draw(&mut t, ms(20)).rasterize().unwrap(), front);
            t.motion_endpoints().observe(ms(30));
            let entering = draw(&mut t, ms(80));
            let full = draw(&mut t, ms(180)); // Between two identical file keys.
            let leaving = draw(&mut t, ms(280));
            let end = draw(&mut t, ms(330));
            assert_eq!(end.rasterize().unwrap(), back);
            assert_eq!(full.rasterize().unwrap(), image);
            check_blend(&entering, &front, &image, 2);
            check_blend(&leaving, &image, &back, 2);
            assert!(leaving.hits.target_at(leaving.viewport, 6., 2.).is_none());
            assert_eq!(shown.rasterize().unwrap(), front);
            assert!(!t.needs_images());
        }
    }
}

#[test]
fn a_nominal_file_key_does_not_replace_the_installed_gradient_or_open_artwork() {
    use crate::tree::tests::images::{GRID, path};
    let at = Instant::now();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let a = gradient(&[[200, 0, 0, 255], [0, 200, 0, 255]], 0.);
    let nominal = [vec![12, 2], path(GRID)[1..].to_vec(), vec![0]].concat();
    let policy = exit(keyframes(
        &[
            block(&[nominal, px(1, 50.), number(35, 0.)]),
            block(&[number(35, 1.), px(1, 20.), color([0, 0, 200])]),
        ],
        100.,
        "linear",
        &[0],
    ));
    p.apply(&strip(panel(a, policy)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    let shown = draw(&mut t, at);
    assert!(t.next_image().is_none());
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    assert_eq!(
        draw(&mut t, at).rasterize().unwrap(),
        shown.rasterize().unwrap()
    );
    t.motion_endpoints().observe(at);
    let half = draw(&mut t, at + Duration::from_millis(50));
    assert_eq!(
        half.rasterize().unwrap(),
        ordinary(gradient(&[[100, 0, 100, 255], [0, 100, 100, 255]], 0.))
    );
}

#[test]
fn long_border_rows_check_every_key_and_the_actual_installed_source_before_cutting() {
    let at = Instant::now();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let mut d = Tree::default();
    let large = border(gradient(&[[0; 4]; 257], 0.));
    let doc = strip(outlined(&[large.clone(), fade()]));
    d.upload(&doc).unwrap();
    p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    let a = border(color([200, 0, 0]));
    let b = border(gradient(&[[0, 0, 200, 255], [0, 200, 0, 255]], 90.));
    let policy = |index, item| {
        let mut keys = vec![a.clone(); 33];
        keys[index] = item;
        exit(ramp_table(&keys, 320.))
    };
    for (fields, reason) in [
        (vec![policy(1, b.clone())], "stride"),
        (vec![policy(32, large.clone())], "exceeds 256 stops"),
        (
            vec![state(46, &[large]), policy(32, b.clone())],
            "exceeds 256 stops",
        ),
    ] {
        let bad = set_bar(outlined(&fields));
        assert!(d.patch(&bad).unwrap_err().contains(reason));
        assert!(p.apply(&bad, 1.).err().unwrap().contains(reason));
        assert_eq!(d.encode(), doc);
    }
    let good = set_bar(outlined(&[policy(32, b.clone())]));
    d.patch(&good).unwrap();
    p.apply(&good, 1.).unwrap().install_at(&mut t, at);
    let remove = patch(2, 0, &[]);
    assert!(
        p.apply_with_frame(&remove, 1., None, shown.exit_frame.clone())
            .err()
            .unwrap()
            .contains("exceeds 256 stops")
    );
    let accepted = draw(&mut t, at);
    p.apply_with_frame(&remove, 1., None, accepted.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    drop(draw(&mut t, at));
    t.motion_endpoints().observe(at);
    let mid = draw(&mut t, at + Duration::from_millis(315));
    let expected = border(gradient(&[[100, 0, 100, 255], [100, 100, 0, 255]], 90.));
    assert_eq!(mid.rasterize().unwrap(), outline_reference(&[expected]));
    assert_eq!(
        draw(&mut t, at + Duration::from_millis(320))
            .rasterize()
            .unwrap(),
        outline_reference(&[b])
    );
}

#[test]
fn direct_row_lookup_keeps_the_longer_terminal_gradient_and_rejects_bad_rows() {
    let at = Instant::now();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let mut d = Tree::default();
    let a = gradient(&[[200, 0, 0, 255], [0, 200, 0, 255]], 0.);
    let b = gradient(&[[255, 0, 0, 0], [0, 0, 200, 155], [0, 50, 200, 255]], 90.);
    let doc = |at, last: Bytes| {
        let mut rows = vec![a.clone(); 33];
        rows[at] = last;
        strip(bar(&[exit(ramp_table(&rows, 320.))]))
    };
    for (row, value, reason) in [
        (1, b.clone(), "stride"),
        (32, gradient(&[[0; 4]; 257], 0.), "exceeds 256 stops"),
        (
            32,
            gradient(&[[0; 4]; 1], 0.),
            "invalid gradient stop count",
        ),
    ] {
        let bad = doc(row, value);
        assert!(d.upload(&bad).unwrap_err().contains(reason));
        assert!(p.apply(&bad, 1.).err().unwrap().contains(reason));
    }
    let valid = doc(32, b.clone());
    d.upload(&valid).unwrap();
    p.apply(&valid, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    drop(draw(&mut t, at));
    t.motion_endpoints().observe(at);
    let half = draw(&mut t, at + Duration::from_millis(315));
    check_blend(&half, &ordinary(a), &ordinary(b), 2);
}

#[test]
fn removing_the_parent_freezes_its_already_crossfading_child() {
    let at = Instant::now();
    let ms = |m| at + Duration::from_millis(m);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let a = gradient(&[[230, 0, 0, 255]; 256], 0.);
    let b = gradient(&[[0, 0, 255, 255]; 255], 90.);
    let border_a = border(gradient(&[[0, 230, 0, 255]; 255], 0.));
    let border_b = border(gradient(&[[0, 0, 230, 255]; 256], 90.));
    let policy = exit(keyframes(
        &[block(&[a.clone(), border_a.clone()]), block(&[border_b, b])],
        100.,
        "linear",
        &[0],
    ));
    let doc = upload(&[
        node(1, 3, block(&[]), &[2]),
        node(2, 3, bar(&[fade()]), &[3]),
        node(3, 4, outlined(&[a, border_a, policy]), &[]),
    ]);
    p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
    let shown = draw(&mut t, at);
    p.apply_with_frame(&patch(3, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, at);
    drop(draw(&mut t, at));
    t.motion_endpoints().observe(at);
    let half = draw(&mut t, ms(50));
    let ink = half.rasterize().unwrap();
    let inside = 4 * (80 * 4 + 5);
    assert!(ink[1] > 100 && ink[2] > 100);
    assert!(ink[inside] > 100 && ink[inside + 2] > 100);
    drop(draw(&mut t, ms(80)));
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, half.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(90));
    let parent = draw(&mut t, ms(90));
    assert_eq!(parent.rasterize().unwrap(), ink);
    t.motion_endpoints().observe(ms(90));
    let fading = draw(&mut t, ms(180)).rasterize().unwrap();
    for i in [1, 2, inside, inside + 2] {
        assert!(fading[i].abs_diff(ink[i] / 2) <= 1);
    }
    assert_eq!(half.rasterize().unwrap(), ink);
}

#[test]
fn interpolate_matching_stops_and_crossfade_unlike_rendered_ramps() {
    let a = gradient(&[[200, 0, 0, 255], [0, 200, 0, 255]], 0.);
    let b = gradient(&[[0, 0, 200, 255], [0, 0, 0, 55]], 90.);
    let mid = gradient(&[[100, 0, 100, 255], [0, 100, 0, 155]], 45.);
    let c = gradient(&[[240, 40, 0, 125], [0, 220, 0, 255], [0, 0, 255, 0]], 180.);
    let solid = color([0, 0, 200]);
    let lifted = gradient(&[[100, 0, 100, 255], [0, 100, 100, 255]], 0.);
    for headroom in [0, 80] {
        for (start, end, half) in [
            (&a, &b, Some(&mid)),
            (&a, &c, None),
            (&c, &b, None),
            (&solid, &a, Some(&lifted)),
            (&a, &solid, Some(&lifted)),
        ] {
            let at = Instant::now();
            let mut p = Publisher::new(headroom);
            let mut t = Tree::for_session(headroom);
            let policy = exit(keyframes(
                &[
                    block(&[number(31, 14.), color([255, 0, 255])]),
                    block(&[end.clone(), number(31, 0.)]),
                ],
                100.,
                "linear",
                &[0],
            ));
            let doc = strip(panel(start.clone(), policy));
            p.apply(&doc, 1.).unwrap().install_at(&mut t, at);
            let shown = draw(&mut t, at);
            let front = ordinary(start.clone());
            let back = ordinary(end.clone());
            assert_eq!(shown.rasterize().unwrap(), front);
            p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, at);
            let ghost = draw(&mut t, at);
            t.motion_endpoints().observe(at);
            let sample = |t: &mut Tree, ms| draw(t, at + Duration::from_millis(ms));
            let quarter = sample(&mut t, 25);
            let middle = sample(&mut t, 50);
            let last = sample(&mut t, 100);
            assert_eq!(last.rasterize().unwrap(), back);
            if let Some(half) = half {
                assert_eq!(middle.rasterize().unwrap(), ordinary(half.clone()));
            } else {
                check_blend(&quarter, &front, &back, 1);
                check_blend(&middle, &front, &back, 2);
            }
            assert_eq!(ghost.rasterize().unwrap(), front);
            assert_eq!(
                ghost.dither_policy().unwrap(),
                shown.dither_policy().unwrap()
            );
            assert_eq!(last.dither_policy().unwrap().is_none(), end == &solid);
            assert_eq!(shown.rasterize().unwrap(), front);
            assert!(shown.hits.target_at(shown.viewport, 6., 2.).is_some());
            assert!(middle.hits.target_at(middle.viewport, 6., 2.).is_none());
        }
    }
}
