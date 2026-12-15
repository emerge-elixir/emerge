use super::*;

fn transition(opening: bool, px_value: f64, repeat: &[u8]) -> Bytes {
    let mut keys = [block(&[px(2, px_value)]), block(&[vec![2, 1]])];
    if !opening {
        keys.reverse();
    }
    let mut spec = keyframes(&keys, 1000., "linear", repeat);
    spec[0] = if opening { 66 } else { 67 };
    spec
}
fn body() -> Bytes {
    block(&[
        transition(false, 0., &[0]),
        vec![1, 0],
        vec![2, 1],
        vec![7, 1],
        vec![40, 1],
        transition(true, 0., &[0]),
    ])
}
fn leaf(h: f64) -> Bytes {
    block(&[vec![1, 0], px(2, h), color([255, 0, 0]), vec![40, 1]])
}
fn group(h: f64) -> Bytes {
    upload(&[
        node(1, 3, block(&[vec![1, 0], vec![2, 0]]), &[2, 4]),
        node(2, 3, body(), &[3]),
        node(3, 4, leaf(h), &[]),
        node(
            4,
            4,
            block(&[vec![1, 0], px(2, 8.), color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ])
}

fn check(t: &mut Tree, at: Instant, scale: f32, height: f32, ghost: bool) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(48. * scale, 112. * scale, scale).unwrap();
    let s = t.seal().unwrap();
    let h = height * scale;
    assert_eq!(t.layers.frames[t.elements.ids[&4]].y, h);
    let pixels = s.rasterize().unwrap();
    for y in 0..(112. * scale) as usize {
        let cy = y as f32 + 0.5;
        let (ink, hit) = if cy < h {
            ([255, 0, 0, 255], (!ghost).then_some((3, cy / scale)))
        } else if cy < h + 8. * scale {
            ([0, 0, 255, 255], Some((4, (cy - h) / scale)))
        } else {
            ([0; 4], None)
        };
        let i = 4 * (y * (48. * scale) as usize + 3);
        assert_eq!(&pixels[i..i + 4], &ink, "y={y} h={h}");
        let found = s
            .hits
            .target_at(s.viewport, 3.5, cy)
            .map(|(_, id, _, local_y)| (id, local_y as f32));
        assert_eq!(found, hit, "y={y} h={h}");
        if ghost && cy < h {
            assert!(s.hits.listener_at(s.viewport, 3.5, cy).is_none());
        }
    }
    s
}

#[test]
fn a_disclosure_reflows_on_its_original_clock_and_exits_from_the_installed_clip() {
    let start = Instant::now();
    let ms = |m| start + Duration::from_millis(m);
    for scale in [0.5, 1., 2.] {
        let mut detached = Tree::default();
        detached.upload_scaled(&group(64.), scale).unwrap();
        check(&mut detached, start, scale, 64., false);
        assert!(!detached.motion_active());
        for interrupt in [false, true] {
            let mut p = Publisher::new(0);
            let mut t = Tree::for_session(0);
            p.apply(&group(64.), scale)
                .unwrap()
                .install_at(&mut t, start);
            check(&mut t, start, scale, 0., false);
            check(&mut t, ms(100), scale, 0., false);
            t.motion_endpoints().observe(ms(100));
            check(&mut t, ms(350), scale, 16., false);
            // A sparse edit to just the row changes the endpoint, not the clock.
            p.apply(&set(3, 4, leaf(96.)), scale)
                .unwrap()
                .install_at(&mut t, ms(600));
            let midway = check(&mut t, ms(600), scale, 48., false);
            let (shown, h) = if interrupt {
                check(&mut t, ms(850), scale, 72., false);
                (midway, 48.)
            } else {
                let full = check(&mut t, ms(1100), scale, 96., false);
                t.motion_endpoints().observe(ms(1100));
                assert!(!t.motion_active());
                (full, 96.)
            };
            let pinned = shown.rasterize().unwrap();
            p.apply_with_frame(&order(1, 3, &[4]), scale, None, shown.exit_frame.clone())
                .unwrap()
                .install_at(&mut t, ms(1200));
            check(&mut t, ms(1200), scale, h, true);
            let retry = check(&mut t, ms(1400), scale, h, true);
            assert_eq!(retry.rasterize().unwrap(), pinned);
            t.motion_endpoints().observe(ms(1400));
            check(&mut t, ms(1900), scale, h / 2., true);
            check(&mut t, ms(2400), scale, 0., true);
            assert!(t.motion_active());
            check(&mut t, ms(2500), scale, 0., true);
            t.motion_endpoints().observe(ms(2500));
            assert!(!t.motion_active());
            assert_eq!(shown.rasterize().unwrap(), pinned);
            assert_eq!(shown.hits.target_at(shown.viewport, 3., 3.).unwrap().1, 3);
        }
    }
}

#[test]
fn a_disclosure_refuses_competing_axes_repeats_and_unbounded_pixels_atomically() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    p.apply(&group(64.), 1.).unwrap().install_at(&mut t, start);
    check(&mut t, start, 1., 0., false);
    t.motion_endpoints().observe(start);
    for bad in [
        block(&[vec![1, 0], px(2, 24.)]),
        block(&[vec![1, 0], vec![2, 1], transition(true, 0., &[1])]),
        block(&[vec![1, 0], vec![2, 1], transition(true, 65537., &[0])]),
        block(&[vec![1, 0], vec![2, 1], transition(false, 65537., &[0])]),
        block(&[
            vec![1, 0],
            vec![2, 1],
            transition(true, 0., &[0]),
            sidebar::policy("height", 100., "linear"),
        ]),
    ] {
        assert!(p.apply(&set(2, 3, bad), 1.).is_err());
    }
    check(&mut t, start + Duration::from_millis(500), 1., 32., false);
}

#[test]
fn a_long_disclosure_captures_the_measured_height_not_the_literal_key_limit() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let ms = |m| start + Duration::from_millis(m);
    p.apply(&group(80_000.), 1.)
        .unwrap()
        .install_at(&mut t, start);
    check(&mut t, start, 1., 0., false);
    t.motion_endpoints().observe(start);
    // Replace the exit while opening; removing the entrance declaration
    // must not cancel the captured clock or change its content operand.
    let exit_to_eight = exit(keyframes(
        &[block(&[vec![2, 1]]), block(&[px(2, 8.)])],
        1000.,
        "ease_in",
        &[0],
    ));
    let attrs = block(&[exit_to_eight, vec![1, 0], vec![2, 1], vec![7, 1]]);
    p.apply(&set(2, 3, attrs), 1.)
        .unwrap()
        .install_at(&mut t, ms(250));
    check(&mut t, ms(500), 1., 40_000., false);
    let shown = check(&mut t, ms(1000), 1., 80_000., false);
    t.motion_endpoints().observe(ms(1000));
    assert!(!t.motion_active());
    p.apply_with_frame(&order(1, 3, &[4]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(1100));
    check(&mut t, ms(1100), 1., 80_000., true);
    t.motion_endpoints().observe(ms(1100));
    check(&mut t, ms(1600), 1., 70_001., true);
    check(&mut t, ms(2100), 1., 8., true);
}
