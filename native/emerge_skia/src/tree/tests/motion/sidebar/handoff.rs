use super::*;

fn entering_width(width: f64, keep: bool, change: bool, swapped: bool) -> Bytes {
    let mut fields = vec![px(1, width), px(2, 20.), color([255, 0, 0]), vec![40, 1]];
    if change {
        fields.push(policy("width", 1000., "linear"));
    }
    if keep {
        let mut enter = keyframes(
            &[block(&[px(1, 20.)]), block(&[px(1, 40.)])],
            1000.,
            "linear",
            &[0],
        );
        enter[0] = 66;
        fields.insert(if swapped { 0 } else { fields.len() }, enter);
    }
    block(&fields)
}

#[test]
fn a_pixel_enter_hands_only_the_latest_width_to_its_installed_release() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for (swapped, delay) in [(false, 0), (true, 500)] {
        let attrs = |w, e, c| entering_width(w, e, c, swapped);
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&row(attrs(40., true, swapped)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        verify(&frame(&mut t, at), 20);
        t.motion_endpoints().observe(at);
        p.apply(&set(2, 4, attrs(100., true, true)), 1.)
            .unwrap()
            .install_at(&mut t, ms(250));
        let pin = frame(&mut t, ms(250));
        verify(&pin, 25);
        p.apply(&set(2, 4, attrs(50., false, true)), 1.)
            .unwrap()
            .install_at(&mut t, ms(500));
        verify(&frame(&mut t, ms(500)), 30);
        verify(&frame(&mut t, ms(1000)), 40);
        drop(t.motion_endpoints());
        assert!(t.motion_active());
        verify(&frame(&mut t, ms(1000 + delay)), 40);
        t.motion_endpoints().observe(ms(1000 + delay));
        assert!(t.motion_active());
        let half = frame(&mut t, ms(1500 + delay));
        verify(&half, 45);
        half.size_frame.observe(ms(1500 + delay));
        let end = frame(&mut t, ms(2000 + delay));
        verify(&end, 50);
        end.size_frame.observe(ms(2000 + delay));
        assert!(!t.motion_active());
        verify(&pin, 25);
    }
}

#[test]
fn a_first_width_change_distinguishes_a_discarded_plain_release_from_a_displayed_one() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    for (installed, retired) in [(false, false), (true, false), (true, true)] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&row(entering_width(80., true, false, false)), 1.)
            .unwrap()
            .install_at(&mut t, at);
        verify(&frame(&mut t, at), 20);
        t.motion_endpoints().observe(at);
        verify(&frame(&mut t, ms(1000)), 80);
        let old = t.motion_endpoints();
        if installed {
            old.observe(ms(1000));
            if retired {
                assert!(!t.motion_active());
            }
        }
        p.apply(&set(2, 4, attrs(50., 1000.)), 1.)
            .unwrap()
            .install_at(&mut t, ms(1000));
        let from = if installed { 80 } else { 40 };
        verify(&frame(&mut t, ms(1000)), from);
        old.observe(ms(1000));
        assert!(t.motion_active());
        let delayed = frame(&mut t, ms(1300));
        verify(&delayed, from);
        delayed.size_frame.observe(ms(1300));
        t.motion_endpoints().observe(ms(1300));
        assert!(t.motion_active());
        verify(&frame(&mut t, ms(1800)), (from + 50) / 2);
    }
}

#[test]
fn a_changed_unobserved_plain_width_is_not_a_proven_first_change_source() {
    let at = Instant::now();
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&row(entering_width(80., true, false, false)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    verify(&frame(&mut t, at), 20);
    t.motion_endpoints().observe(at);
    p.apply(&set(2, 4, entering_width(100., true, false, false)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    assert!(
        p.apply(&set(2, 4, attrs(50., 1000.)), 1.)
            .err()
            .unwrap()
            .contains("attach pixel-width change")
    );
    verify(&frame(&mut t, at + Duration::from_millis(500)), 30);
    verify(&frame(&mut t, at + Duration::from_millis(1000)), 100);
}

#[test]
fn withdrawing_a_pending_change_retires_its_unshown_release() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&row(entering_width(80., true, true, false)), 1.)
        .unwrap()
        .install_at(&mut t, at);
    verify(&frame(&mut t, at), 20);
    t.motion_endpoints().observe(at);
    p.apply(&set(2, 4, attrs(100., 1000.)), 1.)
        .unwrap()
        .install_at(&mut t, ms(250));
    let release = frame(&mut t, ms(1000));
    verify(&release, 40);
    let retired = t.motion_endpoints();
    p.apply(&set(2, 4, entering_width(76., false, false, false)), 1.)
        .unwrap()
        .install_at(&mut t, ms(1100));
    retired.observe(ms(1200));
    assert!(t.motion_active());
    verify(&frame(&mut t, ms(2000)), 76);
    t.motion_endpoints().observe(ms(2000));
    assert!(!t.motion_active());
    verify(&release, 40);
}

#[test]
fn a_deferred_width_claims_no_ink_or_opacity_from_the_entrance() {
    let at = Instant::now();
    let ms = |n| at + Duration::from_millis(n);
    let mut enter = keyframes(
        &[
            block(&[px(1, 20.), color([0, 255, 0]), number(35, 0.)]),
            block(&[number(35, 1.), px(1, 40.), color([0, 0, 255])]),
        ],
        1000.,
        "linear",
        &[0],
    );
    enter[0] = 66;
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(
        &row(block(&[
            px(1, 40.),
            px(2, 20.),
            color([255, 0, 0]),
            vec![40, 1],
            enter,
        ])),
        1.,
    )
    .unwrap()
    .install_at(&mut t, at);
    let first = frame(&mut t, at);
    t.motion_endpoints().observe(at);
    p.apply(&set(2, 4, attrs(50., 1000.)), 1.)
        .unwrap()
        .install_at(&mut t, ms(250));
    let half = frame(&mut t, ms(500));
    let ink = half.rasterize().unwrap();
    assert_eq!(&ink[..4], &[0, 64, 64, 128]);
    assert_eq!(
        half.hits
            .target_at(half.viewport, 32., 4.)
            .map(|(_, i, x, _)| (i, x)),
        Some((3, 2.))
    );
    verify(&frame(&mut t, ms(1000)), 40);
    t.motion_endpoints().observe(ms(1000));
    assert!(t.motion_active());
    verify(&frame(&mut t, ms(1500)), 45);
    assert_eq!(half.rasterize().unwrap(), ink);
    assert_eq!(&first.rasterize().unwrap()[..4], &[0; 4]);
}
