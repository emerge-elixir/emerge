use super::*;

fn entrance() -> Bytes {
    let mut enter = keyframes(
        &[
            block(&[px(1, 10.), px(2, 6.)]),
            block(&[px(1, 30.), px(2, 14.)]),
        ],
        400.,
        "linear",
        &[0],
    );
    enter[0] = 66;
    enter
}
fn attrs(w: f64, h: f64, x: f64, policies: Vec<Bytes>) -> Bytes {
    block(
        &[
            &[
                px(1, w),
                px(2, h),
                number(31, x),
                color([255, 0, 0]),
                vec![40, 1],
            ][..],
            &policies,
        ]
        .concat(),
    )
}
fn declaration(w: f64, h: f64, mask: u8, paint: bool, enter: bool) -> Bytes {
    let fields = [("width", 400., "linear"), ("height", 800., "ease_in")];
    let times = fields
        .into_iter()
        .enumerate()
        .filter_map(|(i, f)| (mask & (1 << i) != 0).then_some(f))
        .collect::<Vec<_>>();
    attrs(
        w,
        h,
        0.,
        [
            (!times.is_empty()).then(|| sidebar::policies(&times)),
            paint.then(|| scalar_spec(31, &[8., 24.], 1600., "linear", &[0])),
            enter.then(entrance),
        ]
        .into_iter()
        .flatten()
        .collect(),
    )
}
fn doc(card: Bytes) -> Bytes {
    // The horizontal peer and the next line are independent ordinary readers.
    upload(&[
        node(1, 3, block(&[px(1, 120.), px(2, 64.)]), &[2, 5]),
        node(2, 1, block(&[px(1, 120.)]), &[3, 4]),
        node(3, 4, card, &[]),
        node(
            4,
            4,
            block(&[px(1, 3.), px(2, 3.), color([0, 255, 0]), vec![40, 1]]),
            &[],
        ),
        node(
            5,
            4,
            block(&[px(1, 120.), px(2, 3.), color([0, 0, 255]), vec![40, 1]]),
            &[],
        ),
    ])
}
fn show(t: &mut Tree, when: Instant, w: f64, h: f64, x: f64) -> paint::Scene {
    ordinary_pose(t, when, doc(attrs(w, h, x, vec![])), [120., 64.])
}

#[test]
fn a_discarded_box_release_starts_neither_axis_or_paint() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for paint in [false, true] {
        let x = |v| if paint { v } else { 0. };
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&doc(declaration(40., 18., 3, paint, true)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let first = show(&mut t, start, 10., 6., 0.);
        present(&t, &first, start);
        drop(first);
        p.apply(&set(3, 4, declaration(62., 38., 3, paint, true)), 1.)
            .unwrap()
            .install_at(&mut t, at(200));
        drop(show(&mut t, at(200), 20., 10., 0.));
        let pin = show(&mut t, at(400), 30., 14., x(8.));
        let saved = pin.rasterize().unwrap();
        let stale = t.motion_endpoints();
        p.apply(&set(3, 4, declaration(70., 38., 3, paint, false)), 1.)
            .unwrap()
            .install_at(&mut t, at(600));
        stale.observe(at(650));
        assert!(t.motion_active());
        for (ms, w, h, dx) in [
            (900, 30., 14., 8.),
            (1100, 50., 14.375, 10.),
            (1300, 70., 17., 12.),
            (1700, 70., 38., 16.),
            (2500, 70., 38., 24.),
        ] {
            let s = show(&mut t, at(ms), w, h, x(dx));
            present(&t, &s, at(ms));
            assert_eq!(t.motion_active(), ms < if paint { 2500 } else { 1700 });
        }
        assert!(pin.rasterize().unwrap() == saved);
    }
}

#[test]
fn withdrawing_a_pending_box_member_keeps_the_other_source_and_ignores_the_obsolete_release() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for (start_paint, mask, keep_paint) in [
        (true, 1, false),
        (true, 2, true),
        (true, 3, false),
        (false, 1, false),
    ] {
        let mut p = Publisher::new(0);
        let mut t = Tree::for_session(0);
        p.apply(&doc(declaration(40., 18., 3, start_paint, true)), 1.)
            .unwrap()
            .install_at(&mut t, start);
        let first = show(&mut t, start, 10., 6., 0.);
        present(&t, &first, start);
        drop(first);
        p.apply(&set(3, 4, declaration(70., 38., 3, start_paint, true)), 1.)
            .unwrap()
            .install_at(&mut t, at(100));
        let _old = show(&mut t, at(400), 30., 14., if start_paint { 8. } else { 0. });
        let stale = t.motion_endpoints();
        p.apply(
            &set(3, 4, declaration(70., 38., mask, keep_paint, true)),
            1.,
        )
        .unwrap()
        .install_at(&mut t, at(500));
        stale.observe(at(510));
        assert!(t.motion_active());
        let next = show(
            &mut t,
            at(1000),
            if mask & 1 != 0 { 30. } else { 70. },
            if mask & 2 != 0 { 14. } else { 38. },
            if keep_paint { 8. } else { 0. },
        );
        present(&t, &next, at(1000));
        drop(next);
        assert!(t.motion_active());
        drop(show(
            &mut t,
            at(1200),
            if mask & 1 != 0 { 50. } else { 70. },
            if mask & 2 != 0 { 14.375 } else { 38. },
            if keep_paint { 10. } else { 0. },
        ));
    }
}

#[test]
fn a_second_deferred_axis_must_fit_before_the_first_one_can_be_retargeted() {
    let full = doc(declaration(40., 18., 1, true, true));
    let generous = storage::Storage::default();
    let cap = {
        let mut p = Publisher::with_storage(0, generous.clone());
        let _cold = p.apply(&full, 1.).unwrap();
        generous.workspace.bytes().0
    };
    let mut p =
        Publisher::with_storage(0, storage::Storage::with_limits(1 << 20, 2 * cap, 1 << 20));
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&full, 1.).unwrap().install_at(&mut t, start);
    let pin = show(&mut t, start, 10., 6., 0.);
    present(&t, &pin, start);
    let saved = pin.rasterize().unwrap();
    assert_eq!(
        p.apply(&set(3, 4, declaration(70., 18., 3, true, true)), 1.)
            .err()
            .as_deref(),
        Some(storage::LIMIT)
    );
    assert!(t.encode() == full);
    p.apply(&set(3, 4, declaration(70., 18., 1, true, false)), 1.)
        .unwrap()
        .install_at(&mut t, at(200));
    drop(show(&mut t, at(200), 20., 10., 0.));
    let s = show(&mut t, at(400), 30., 18., 8.);
    present(&t, &s, at(400));
    drop(s);
    assert!(t.motion_active());
    drop(show(&mut t, at(600), 50., 18., 10.));
    assert!(saved == pin.rasterize().unwrap());
}

#[test]
fn an_unchanged_axis_releases_to_its_authored_size_then_retargets_without_restarting_its_peer() {
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&doc(declaration(40., 18., 3, true, true)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let first = show(&mut t, start, 10., 6., 0.);
    present(&t, &first, start);
    drop(first);
    p.apply(&set(3, 4, declaration(70., 18., 3, true, true)), 1.)
        .unwrap()
        .install_at(&mut t, at(200));
    drop(show(&mut t, at(200), 20., 10., 0.));
    let release = show(&mut t, at(400), 30., 18., 8.);
    present(&t, &release, at(400));
    drop(release);
    assert!(t.motion_active());
    let half = show(&mut t, at(600), 50., 18., 10.);
    present(&t, &half, at(600));
    drop(half);
    p.apply(&set(3, 4, declaration(70., 34., 3, true, false)), 1.)
        .unwrap()
        .install_at(&mut t, at(600));
    let change = show(&mut t, at(600), 50., 18., 10.);
    present(&t, &change, at(600));
    drop(change);
    drop(show(&mut t, at(800), 70., 18.25, 12.));
    drop(show(&mut t, at(1400), 70., 34., 18.));
}

mod fade;
