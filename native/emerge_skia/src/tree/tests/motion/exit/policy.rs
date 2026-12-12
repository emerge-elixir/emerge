//! The accepted edit decides whether and how to exit. Only an installed
//! drawing supplies the starting pose or advances the lifecycle.
use super::*;

fn card(width: f64, rgb: [u8; 3], duration: Option<u64>) -> Bytes {
    let fields = [
        px(1, width),
        px(2, 10.),
        color(rgb),
        vec![40, 1],
        sidebar::policy("width", 1000., "linear"),
    ];
    let shrink = duration.map(|ms| {
        exit(keyframes(
            &[block(&[px(1, 7.)]), block(&[px(1, 0.)])],
            ms as f64,
            "linear",
            &[0],
        ))
    });
    block(&fields.into_iter().chain(shrink).collect::<Vec<_>>())
}

fn draw(t: &mut Tree, at: Instant) -> paint::Scene {
    t.sample_motion(at);
    t.refresh(80., 10., 1.).unwrap();
    t.seal().unwrap()
}

fn observe(t: &Tree, s: &paint::Scene, at: Instant) {
    s.size_frame.observe(at);
    t.motion_endpoints().observe(at);
}

fn check_cut(s: &paint::Scene, width: usize) {
    let pixels = s.rasterize().unwrap();
    for (i, &pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        let x = i % 80;
        let ink = if x < width {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        };
        assert_eq!(pixel, ink, "x={x}, expected red width {width}");
    }
    for x in 0..80 {
        let hit = s
            .hits
            .target_at(s.viewport, x as f32 + 0.5, 2.)
            .map(|(_, id, u, v)| (id, u, v));
        assert_eq!(hit, (x >= width).then(|| (3, (x - width) as f64 + 0.5, 2.)));
    }
}

fn retry_terminal(p: &mut Publisher, t: &mut Tree, at: Instant) {
    let end = draw(t, at);
    check_cut(&end, 0);
    assert!(!p.has_finished_exit());
    assert!(t.motion_active());
    observe(t, &end, at);
    assert!(p.has_finished_exit());
    assert!(!t.motion_active());

    let mut d = p.cleanup(1., None).unwrap();
    while !d.apply_slice() {}
    d.check_extent().unwrap();
    let release = d.publish();
    p.release(d, true);
    release.install_at(t, at);
    p.collected();
    check_cut(&draw(t, at), 0);
}

fn cut(duration: Option<u64>, widths: [usize; 5], seal_edit: bool) {
    let start = Instant::now();
    let ms = |n| start + Duration::from_millis(n);
    let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
    let red = |width| card(width, [255, 0, 0], Some(1000));
    for (time, wire) in [(0, strip(red(20.))), (1, set_bar(red(60.)))] {
        p.apply(&wire, 1.).unwrap().install_at(&mut t, ms(time));
        let s = draw(&mut t, ms(time));
        observe(&t, &s, ms(time));
    }
    let shown = draw(&mut t, ms(501));
    observe(&t, &shown, ms(501));
    let (key, id, ..) = shown.hits.target_at(shown.viewport, 39.5, 2.).unwrap();
    assert_eq!(id, 2);
    assert_eq!(shown.hits.target_at(shown.viewport, 40.5, 2.).unwrap().1, 3);
    let ink = shown.rasterize().unwrap();
    assert_eq!(&ink[..4], &[255, 0, 0, 255]);

    let edit = set_bar(card(60., [0, 255, 0], duration));
    p.apply(&edit, 1.).unwrap().install_at(&mut t, ms(502));
    let k = t.elements.ids[&2];
    assert_eq!(Attachment(k, t.elements.slots[k].attachment), key);
    if seal_edit {
        let discarded = draw(&mut t, ms(1001));
        assert!(discarded.hits.has_target(key));
        assert_eq!(
            &discarded.rasterize().unwrap()[4 * 59..4 * 60],
            &[0, 255, 0, 255]
        );
    }
    p.apply_with_frame(&patch(2, 0, &[]), 1., None, shown.exit_frame.clone())
        .unwrap()
        .install_at(&mut t, ms(1002));
    check_cut(&draw(&mut t, ms(1002)), widths[0]);
    drop(t.motion_endpoints());
    assert!(shown.hits.has_target(key));

    // Retry after both possible durations, then hold the ready frame another
    // 300 ms. The origin must be installation at 4000, not either drawing.
    let first = draw(&mut t, ms(3700));
    check_cut(&first, widths[0]);
    assert!(!first.hits.has_target(key));
    if duration.is_some() {
        assert!(first.rasterize().unwrap() == ink);
    }
    observe(&t, &first, ms(4000));
    assert_eq!(t.motion_active(), duration.is_some());
    for (elapsed, width) in [500, 1000, 1500, 2000].into_iter().zip(&widths[1..]) {
        let at = ms(4000 + elapsed);
        let s = draw(&mut t, at);
        check_cut(&s, *width);
        assert!(!s.hits.has_target(key));
        assert!(!p.has_finished_exit());
        assert_eq!(t.motion_active(), duration.is_some_and(|d| elapsed <= d));
        if duration == Some(elapsed) {
            drop(t.motion_endpoints());
            drop(s);
            retry_terminal(&mut p, &mut t, at + Duration::from_millis(10));
        } else {
            observe(&t, &s, at);
        }
        assert!(!p.has_finished_exit());
    }
    assert!(!t.motion_active());
    assert!(shown.hits.has_target(key));
    assert!(shown.rasterize().unwrap() == ink);
}

#[test]
fn unchanged_exit_shrinks_the_installed_width_over_one_second() {
    for seal in [false, true] {
        cut(Some(1000), [40, 20, 0, 0, 0], seal);
    }
}

#[test]
fn replaced_exit_shrinks_the_installed_width_over_two_seconds() {
    for seal in [false, true] {
        cut(Some(2000), [40, 30, 20, 10, 0], seal);
    }
}

#[test]
fn cleared_exit_gives_the_whole_row_to_the_peer_without_a_clock() {
    for seal in [false, true] {
        cut(None, [0; 5], seal);
    }
}
