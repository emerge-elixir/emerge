use super::*;

const W: u8 = 1;
const H: u8 = 2;
const A: u8 = crate::tree::motion::fields::Field::ALPHA;
const ALL: u8 = W | H | A;

fn card([w, h, a]: [f64; 3], x: f64, capture: u8, changed: u8, paint: bool) -> Bytes {
    let times = [
        (W, ("width", 400., "linear")),
        (H, ("height", 800., "ease_in")),
        (A, ("alpha", 1600., "linear")),
    ]
    .into_iter()
    .filter_map(|(bit, t)| (changed & bit != 0).then_some(t))
    .collect::<Vec<_>>();
    let keys = || {
        let row = |w, h, a| {
            block(
                &[(W, px(1, w)), (H, px(2, h)), (A, number(35, a))]
                    .into_iter()
                    .filter_map(|(bit, v)| (capture & bit != 0).then_some(v))
                    .collect::<Vec<_>>(),
            )
        };
        let mut rows = keyframes(
            &[row(10., 6., 1.), row(30., 14., 0.25)],
            400.,
            "linear",
            &[0],
        );
        rows[0] = 66;
        rows
    };
    attrs(
        w,
        h,
        x,
        [
            Some(number(35, a)),
            (!times.is_empty()).then(|| sidebar::policies(&times)),
            paint.then(|| scalar_spec(31, &[8., 24.], 800., "linear", &[0])),
            (capture != 0).then(keys),
        ]
        .into_iter()
        .flatten()
        .collect(),
    )
}
fn pose(t: &mut Tree, at: Instant, wha: [f64; 3], x: f64) -> paint::Scene {
    ordinary_pose(t, at, doc(card(wha, x, 0, 0, false)), [120., 64.])
}
#[test]
fn height_or_both_axes_and_opacity_follow_independent_clocks_only_after_release_install() {
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    for (capture, keep, paint) in [
        (ALL, ALL, true),
        (H | A, H | A, false),
        (ALL, H | A, false),
        (ALL, W | A, false),
        (ALL, A, true),
        (ALL, W | H, false),
        (ALL, H, false),
    ] {
        let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
        p.apply(
            &doc(card([40., 18., 0.625], 0., capture, capture, true)),
            1.,
        )
        .unwrap()
        .install_at(&mut t, start);
        let w = |v, plain| if capture & W != 0 { v } else { plain };
        let first = pose(&mut t, start, [w(10., 40.), 6., 1.], 0.);
        present(&t, &first, start);
        drop(first);
        p.apply(&set(3, 4, card([70., 38., 0.75], 0., 0, capture, true)), 1.)
            .unwrap()
            .install_at(&mut t, at(200));
        drop(pose(&mut t, at(200), [w(20., 70.), 10., 0.625], 0.));
        let old = pose(&mut t, at(400), [w(30., 70.), 14., 0.25], 8.);
        let pixels = old.rasterize().unwrap();
        let stale = t.motion_endpoints();
        p.apply(&set(3, 4, card([78., 46., 1.], 0., 0, keep, paint)), 1.)
            .unwrap()
            .install_at(&mut t, at(600));
        stale.observe(at(650));
        assert!(t.motion_active());
        for (ms, w, h, a, x) in [
            (900, 30., 14., 0.25, 8.),
            (1100, 54., 14.5, 0.34375, 12.),
            (1300, 78., 18., 0.4375, 16.),
            (1700, 78., 46., 0.625, 24.),
            (2500, 78., 46., 1., 24.),
        ] {
            let wha = [
                if keep & W != 0 { w } else { 78. },
                if keep & H != 0 { h } else { 46. },
                if keep & A != 0 { a } else { 1. },
            ];
            let s = pose(&mut t, at(ms), wha, if paint { x } else { 0. });
            present(&t, &s, at(ms));
            assert_eq!(
                t.motion_active(),
                ms < if keep & A != 0 { 2500 } else { 1700 }
            );
        }
        assert!(pixels == old.rasterize().unwrap());
    }
}
#[test]
fn an_unfunded_third_operand_cannot_replace_the_pending_pair() {
    let full = doc(card([40., 18., 0.5], 0., ALL, W | H, true));
    let measured = storage::Storage::default();
    let cap = {
        let mut p = Publisher::with_storage(0, measured.clone());
        let _cold = p.apply(&full, 1.).unwrap();
        measured.workspace.bytes().0
    };
    let mut p =
        Publisher::with_storage(0, storage::Storage::with_limits(1 << 20, 2 * cap, 1 << 20));
    let mut t = Tree::for_session(0);
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&full, 1.).unwrap().install_at(&mut t, start);
    let pin = pose(&mut t, start, [10., 6., 1.], 0.);
    present(&t, &pin, start);
    let pixels = pin.rasterize().unwrap();
    let refuse = |p: &mut Publisher, t: &Tree, target| {
        let before = t.encode();
        assert_eq!(
            p.apply(&set(3, 4, card(target, 0., 0, ALL, true)), 1.)
                .err()
                .as_deref(),
            Some(storage::LIMIT)
        );
        assert!(t.encode() == before);
        assert!(pin.rasterize().unwrap() == pixels);
    };
    refuse(&mut p, &t, [78., 46., 1.]);
    assert!(t.encode() == full);
    p.apply(&set(3, 4, card([78., 46., 0.5], 0., 0, W | H, true)), 1.)
        .unwrap()
        .install_at(&mut t, at(200));
    drop(pose(&mut t, at(200), [20., 10., 0.625], 0.));
    // A group that is ready to release must survive exhaustion on either
    // side of sealing. Even delivery doesn't itself collect the old clock.
    t.sample_motion(at(400));
    refuse(&mut p, &t, [98., 54., 1.]);
    let release = pose(&mut t, at(400), [30., 14., 0.5], 8.);
    let receipt = t.motion_endpoints();
    let end = receipt.single_point();
    refuse(&mut p, &t, [98., 54., 1.]);
    assert!(t.motion_active());
    assert!(end.ptr_eq(&t.motion_endpoints().single_point()));
    release.size_frame.observe(at(400));
    receipt.observe(at(400));
    drop(receipt);
    refuse(&mut p, &t, [98., 54., 1.]);
    assert_eq!(end.upgrade().unwrap().get(), Some(&at(400)));
    assert!(t.motion_active());
    assert!(end.upgrade().is_none());
    drop(release);
    for (ms, width, height, x) in [
        (600, 54., 14.5, 12.),
        (800, 78., 18., 16.),
        (1200, 78., 46., 24.),
    ] {
        let s = pose(&mut t, at(ms), [width, height, 0.5], x);
        present(&t, &s, at(ms));
        assert_eq!(t.motion_active(), ms < 1200);
    }
    assert!(pixels == pin.rasterize().unwrap());
}

#[test]
fn a_later_edit_uses_installed_opacity_and_leaves_the_width_clock_running() {
    let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    p.apply(&doc(card([40., 18., 0.625], 0., ALL, ALL, true)), 1.)
        .unwrap()
        .install_at(&mut t, start);
    let first = pose(&mut t, start, [10., 6., 1.], 0.);
    present(&t, &first, start);
    drop(first);
    p.apply(&set(3, 4, card([78., 18., 1.], 0., 0, ALL, true)), 1.)
        .unwrap()
        .install_at(&mut t, at(200));
    // Height has no new goal. Release to its authored 18px, not the last key's 14px.
    for (ms, w, h, a, x) in [
        (200, 20., 10., 0.625, 0.),
        (400, 30., 18., 0.25, 8.),
        (600, 54., 18., 0.34375, 12.),
    ] {
        let s = pose(&mut t, at(ms), [w, h, a], x);
        present(&t, &s, at(ms));
        assert!(t.motion_active());
    }
    drop(pose(&mut t, at(700), [66., 18., 0.390625], 14.));
    p.apply(&set(3, 4, card([78., 46., 0.125], 0., 0, ALL, true)), 1.)
        .unwrap()
        .install_at(&mut t, at(700));
    let first = pose(&mut t, at(700), [66., 18., 0.34375], 14.);
    present(&t, &first, at(700));
    drop(first);
    drop(pose(&mut t, at(900), [78., 18.4375, 0.31640625], 18.));
    drop(pose(&mut t, at(2300), [78., 46., 0.125], 24.));
}

#[test]
fn dropping_the_entrance_declaration_does_not_grant_an_uncaptured_width() {
    let (mut p, mut t) = (Publisher::new(0), Tree::for_session(0));
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let old = doc(card([40., 18., 0.625], 0., H | A, H | A, true));
    p.apply(&old, 1.).unwrap().install_at(&mut t, start);
    let first = pose(&mut t, start, [40., 6., 1.], 0.);
    present(&t, &first, start);
    drop(first);
    // Even retaining its plain pixel goal cannot introduce a width policy.
    let edit = set(3, 4, card([40., 46., 1.], 0., 0, ALL, true));
    assert!(p.apply(&edit, 1.).err().unwrap().contains("captured enter"));
    assert!(t.encode() == old);
    p.apply(&set(3, 4, card([40., 46., 1.], 0., 0, H | A, true)), 1.)
        .unwrap()
        .install_at(&mut t, at(200));
    drop(pose(&mut t, at(200), [40., 10., 0.625], 0.));
    let s = pose(&mut t, at(400), [40., 14., 0.25], 8.);
    present(&t, &s, at(400));
    assert!(t.motion_active());
    drop(pose(&mut t, at(600), [40., 14.5, 0.34375], 12.));
}
