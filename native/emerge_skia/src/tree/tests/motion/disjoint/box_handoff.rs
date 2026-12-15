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

#[test]
fn a_translation_hands_off_only_its_captured_fields_at_installation() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for paired in [false, true] {
        for size in [false, true] {
            let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
            let card = |x, w, enter: bool| {
                let row = |x, w| {
                    block(
                        &std::iter::once(number(31, x))
                            .chain(size.then(|| px(1, w)))
                            .collect::<Vec<_>>(),
                    )
                };
                let mut entrance = keyframes(&[row(2., 10.), row(18., 30.)], 400., "linear", &[0]);
                entrance[0] = 66;
                let fields = if size {
                    vec![("width", 400., "linear"), ("move_x", 800., "ease_in")]
                } else {
                    vec![("move_x", 800., "ease_in")]
                };
                attrs(
                    w,
                    12.,
                    x,
                    std::iter::once(sidebar::policies(&fields))
                        .chain(enter.then_some(entrance))
                        .chain(paired.then(|| scalar_spec(32, &[0., 8.], 400., "linear", &[0])))
                        .collect(),
                )
            };
            p.apply(&doc(card(0., 36., true)), 1.)
                .unwrap()
                .install_at(&mut t, start);
            let pose = |t: &mut Tree, ms, w, x, y| {
                ordinary_pose(
                    t,
                    at(ms),
                    doc(attrs(w, 12., x, vec![number(32, y)])),
                    [120., 64.],
                )
            };
            let observed = pose(&mut t, 0, if size { 10. } else { 36. }, 2., 0.);
            present(&t, &observed, start);
            p.apply(&set(3, 4, card(50., 52., false)), 1.)
                .unwrap()
                .install_at(&mut t, at(200));
            let w = |v| if size { v } else { 52. };
            let pin = pose(&mut t, 400, w(30.), 18., 0.);
            let pixels = pin.rasterize().unwrap();
            let stale = t.motion_endpoints();
            p.apply(&set(3, 4, card(-14., 62., false)), 1.)
                .unwrap()
                .install_at(&mut t, at(600));
            stale.observe(at(650));
            for (ms, width, x, y) in [
                (900, 30., 18., 0.),
                (1100, 46., 17.5, 4.),
                (1300, 62., 14., 8.),
                (1700, 62., -14., 8.),
            ] {
                let s = pose(
                    &mut t,
                    ms,
                    if size { width } else { 62. },
                    x,
                    if paired { y } else { 0. },
                );
                present(&t, &s, at(ms));
                assert_eq!(t.motion_active(), ms < 1700);
            }
            assert!(!t.motion_active());
            assert!(pixels == pin.rasterize().unwrap());
        }
    }
}

#[test]
fn installed_turn_and_zoom_release_to_distinct_clocks_while_focus_selects_border_ink() {
    use interaction::styles::{Inbox, Selection};
    let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let paint = |r, g| vec![15, 0, r, g, 0];
    let card = |angle, zoom, dx, focused, mut policies: Vec<Bytes>| {
        policies.extend([
            number(33, angle),
            number(34, zoom),
            [vec![14, 0], 2f64.to_be_bytes().to_vec()].concat(),
            if focused {
                paint(0, 255)
            } else {
                paint(160, 0)
            },
        ]);
        attrs(24., 12., dx, policies)
    };
    let policy = |angle, zoom, enter| {
        let mut policies = vec![
            sidebar::policies(&[("rotate", 400., "linear"), ("scale", 800., "linear")]),
            scalar_spec(31, &[12., 36.], 1200., "linear", &[0]),
            state(59, &[paint(0, 255)]),
        ];
        if enter {
            let mut s = keyframes(
                &[
                    block(&[number(33, 0.), number(34, 1.)]),
                    block(&[number(33, 60.), number(34, 1.5)]),
                ],
                400.,
                "linear",
                &[0],
            );
            s[0] = 66;
            policies.push(s);
        }
        card(angle, zoom, 0., false, policies)
    };
    let show = |t: &mut Tree, ms, angle, zoom, x, focus| {
        ordinary_pose(
            t,
            at(ms),
            doc(card(angle, zoom, x, focus, vec![])),
            [120., 64.],
        )
    };
    p.apply(&doc(policy(10., 1., true)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let first = show(&mut t, 0, 0., 1., 0., false);
    present(&t, &first, start);
    let focus = Selection {
        focus: first
            .hits
            .match_at(first.viewport, 5., 5., u32::MAX)
            .map(|h| h.key),
        ..Default::default()
    };
    let inbox = Inbox::default();
    assert!(inbox.post(&focus) && inbox.collect(&mut t, false));
    p.apply(&set(3, 4, policy(100., 2., false)), 1.)
        .unwrap()
        .install_at(&mut t, at(200));
    drop(show(&mut t, 200, 30., 1.25, 0., true));
    let pin = show(&mut t, 400, 60., 1.5, 12., true);
    let saved = pin.rasterize().unwrap();
    let stale = t.motion_endpoints();
    p.apply(&set(3, 4, policy(180., 2.5, false)), 1.)
        .unwrap()
        .install_at(&mut t, at(600));
    stale.observe(at(650));
    for (ms, angle, zoom, x) in [
        (900, 60., 1.5, 12.),
        (1100, 120., 1.75, 16.),
        (1300, 180., 2., 20.),
        (1700, 180., 2.5, 28.),
        (2100, 180., 2.5, 36.),
    ] {
        let s = show(&mut t, ms, angle, zoom, x, true);
        present(&t, &s, at(ms));
        assert_eq!(t.motion_active(), ms < 2100);
    }
    assert!(!t.motion_active());
    assert!(inbox.post(&Selection::default()) && inbox.collect(&mut t, false));
    drop(show(&mut t, 2200, 180., 2.5, 36., false));
    assert!(pin.rasterize().unwrap() == saved);
}

#[test]
fn a_whole_turn_does_not_quantize_the_captured_or_changed_operand() {
    let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let card = |angle, entering: bool| {
        let mut enter = scalar_spec(33, &[180., 360.], 200., "linear", &[0]);
        enter[0] = 66;
        attrs(
            24.,
            12.,
            16.,
            std::iter::once(number(33, angle))
                .chain([sidebar::policy("rotate", 400., "linear")])
                .chain(entering.then_some(enter))
                .collect(),
        )
    };
    p.apply(&doc(card(0., true)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let show = |t: &mut Tree, ms, angle| {
        ordinary_pose(
            t,
            at(ms),
            doc(attrs(24., 12., 16., vec![number(33, angle)])),
            [120., 64.],
        )
    };
    let s = show(&mut t, 0, 180.);
    present(&t, &s, start);
    p.apply(&set(3, 4, card(720., false)), 1.)
        .unwrap()
        .install_at(&mut t, at(100));
    for (ms, angle) in [
        (100, 270.),
        (200, 360.),
        (300, 450.),
        (400, 540.),
        (600, 720.),
    ] {
        let s = show(&mut t, ms, angle);
        present(&t, &s, at(ms));
        assert_eq!(t.motion_active(), ms < 600);
    }
}

#[test]
fn sparse_style_edits_check_the_mounted_entrance_not_the_new_declaration() {
    let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut enter = keyframes(
        &[
            block(&[color([0, 0, 0]), number(33, 0.)]),
            block(&[color([200, 0, 0]), number(33, 60.)]),
        ],
        400.,
        "linear",
        &[0],
    );
    enter[0] = 66;
    p.apply(&doc(attrs(20., 12., 16., vec![enter])), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let show = |t: &mut Tree, ms, c, angle| {
        ordinary_pose(
            t,
            at(ms),
            doc(attrs(
                20.,
                12.,
                16.,
                vec![color([c, 0, 0]), number(33, angle)],
            )),
            [120., 64.],
        )
    };
    let pin = show(&mut t, 0, 0, 0.);
    present(&t, &pin, start);
    let saved = pin.rasterize().unwrap();
    let plain = attrs(20., 12., 16., vec![state(60, &[number(35, 0.5)])]);
    p.apply(&set(3, 4, plain.clone()), 1.)
        .unwrap()
        .install_at(&mut t, at(100));
    // No tag 66 or authored transform remains. A transform override is still
    // unsupported on this capture; an ink override can mask its background.
    let bad = attrs(20., 12., 16., vec![state(60, &[number(33, 45.)])]);
    assert!(
        p.apply(&set(3, 4, bad), 1.)
            .err()
            .unwrap()
            .contains("captured enter")
    );
    assert!(t.encode() == doc(plain));
    let ink = attrs(20., 12., 16., vec![state(60, &[color([0, 255, 0])])]);
    p.apply(&set(3, 4, ink), 1.)
        .unwrap()
        .install_at(&mut t, at(150));
    drop(show(&mut t, 200, 100, 30.));
    assert!(saved == pin.rasterize().unwrap());
}

#[test]
fn a_regular_reversal_after_enter_keeps_the_release_and_independent_geometry_clocks() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let mut p = Publisher::new(0);
    let mut t = Tree::for_session(0);
    p.apply(&doc(declaration(40., 18., 3, true, true)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let first = show(&mut t, start, 10., 6., 0.);
    present(&t, &first, start);
    p.apply(&set(3, 4, declaration(70., 38., 3, true, true)), 1.)
        .unwrap()
        .install_at(&mut t, at(200));
    for (ms, w, h, x) in [(400, 30., 14., 8.), (600, 50., 14.375, 10.)] {
        let s = show(&mut t, at(ms), w, h, x);
        present(&t, &s, at(ms));
        assert!(t.motion_active());
    }
    let mut edit = |t: &mut Tree, ms, end| {
        let spec = attrs(
            70.,
            38.,
            0.,
            vec![
                sidebar::policies(&[("width", 400., "linear"), ("height", 800., "ease_in")]),
                scalar_spec(31, &[8., end], 1600., "linear", &[0]),
            ],
        );
        p.apply(&set(3, 4, spec), 1.).unwrap().install_at(t, at(ms));
    };
    edit(&mut t, 600, 40.);
    t.sample_motion(at(600));
    assert!(t.layout(120., 64., f32::MAX).is_err());
    edit(&mut t, 800, 24.);
    for (ms, w, h, x) in [
        (800, 70., 17., 12.),
        (1200, 70., 38., 16.),
        (2000, 70., 38., 24.),
    ] {
        let s = show(&mut t, at(ms), w, h, x);
        present(&t, &s, at(ms));
        assert_eq!(t.motion_active(), ms < 2000);
    }
}
